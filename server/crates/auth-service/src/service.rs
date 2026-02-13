//! Auth service business logic

use crate::{
    db, jwt,
    models::{
        CheckNicknameResponse, CompleteRegistrationResponse, RefreshResponse, RegisterResponse,
        VerifyResponse,
    },
    otp, password,
};
use messenger_common::{AppConfig, AppError, UserId};
use redis::aio::ConnectionManager as RedisConnectionManager;
use redis::AsyncCommands;
use sqlx::PgPool;

/// Authentication service
pub struct AuthService {
    pub pg_pool: PgPool,
    pub redis: RedisConnectionManager,
    pub config: AppConfig,
}

impl AuthService {
    /// Create new AuthService
    pub fn new(pg_pool: PgPool, redis: RedisConnectionManager, config: AppConfig) -> Self {
        Self {
            pg_pool,
            redis,
            config,
        }
    }

    /// Register or login with phone number - sends OTP
    pub async fn register(&self, phone_number: &str) -> Result<RegisterResponse, AppError> {
        // Validate phone number format (basic check)
        if phone_number.is_empty() || !phone_number.starts_with('+') {
            return Err(AppError::Validation(
                "phone number must start with + and country code".to_string(),
            ));
        }

        let otp_code = if otp::is_dev_mode() {
            otp::dev_otp()
        } else {
            otp::generate_otp()
        };

        // Store OTP in Redis with rate limiting
        let mut redis_conn = self.redis.clone();
        otp::store_otp(&mut redis_conn, phone_number, &otp_code).await?;

        // In production, send SMS via Twilio/SNS here
        // For dev, return the OTP in response
        let response = RegisterResponse {
            message: "OTP sent to your phone".to_string(),
            otp_code: if otp::is_dev_mode() {
                Some(otp_code)
            } else {
                None
            },
        };

        Ok(response)
    }

    /// Verify OTP and issue tokens
    pub async fn verify(
        &self,
        phone_number: &str,
        otp_code: &str,
        device_name: Option<String>,
        platform: Option<String>,
        push_token: Option<String>,
    ) -> Result<VerifyResponse, AppError> {
        // Validate OTP
        let mut redis_conn = self.redis.clone();
        let valid = otp::validate_otp(&mut redis_conn, phone_number, otp_code).await?;

        if !valid {
            return Err(AppError::Unauthorized("invalid OTP code".to_string()));
        }

        // Create or get user
        let result = db::create_or_get_user(&self.pg_pool, phone_number).await?;

        // Create device
        let device = db::upsert_device(
            &self.pg_pool,
            result.user.id,
            device_name,
            platform,
            push_token,
        )
        .await?;

        // Generate tokens
        let access_token = jwt::create_access_token(
            result.user.id,
            device.id,
            &self.config.auth.jwt_secret,
            self.config.auth.access_token_ttl_seconds,
        )?;

        let refresh_token = jwt::create_refresh_token(
            result.user.id,
            device.id,
            &self.config.auth.jwt_secret,
            self.config.auth.refresh_token_ttl_seconds,
        )?;

        // Store refresh token in database
        let expires_at = chrono::Utc::now()
            + chrono::Duration::seconds(self.config.auth.refresh_token_ttl_seconds);
        db::store_refresh_token(
            &self.pg_pool,
            result.user.id,
            device.id,
            &refresh_token,
            expires_at,
        )
        .await?;

        Ok(VerifyResponse {
            access_token,
            refresh_token,
            user_id: result.user.id,
            device_id: device.id,
            expires_in: self.config.auth.access_token_ttl_seconds,
            registration_complete: result.registration_complete,
        })
    }

    /// Refresh access token
    pub async fn refresh(&self, refresh_token: &str) -> Result<RefreshResponse, AppError> {
        // Validate and rotate refresh token
        let (user_id, device_id) =
            db::validate_and_rotate_refresh_token(&self.pg_pool, refresh_token).await?;

        // Generate new tokens
        let new_access_token = jwt::create_access_token(
            user_id,
            device_id,
            &self.config.auth.jwt_secret,
            self.config.auth.access_token_ttl_seconds,
        )?;

        let new_refresh_token = jwt::create_refresh_token(
            user_id,
            device_id,
            &self.config.auth.jwt_secret,
            self.config.auth.refresh_token_ttl_seconds,
        )?;

        // Store new refresh token
        let expires_at = chrono::Utc::now()
            + chrono::Duration::seconds(self.config.auth.refresh_token_ttl_seconds);
        db::store_refresh_token(
            &self.pg_pool,
            user_id,
            device_id,
            &new_refresh_token,
            expires_at,
        )
        .await?;

        Ok(RefreshResponse {
            access_token: new_access_token,
            refresh_token: new_refresh_token,
            expires_in: self.config.auth.access_token_ttl_seconds,
        })
    }

    /// Login with email or nickname + password
    pub async fn login(
        &self,
        identifier: &str,
        pwd: &str,
        device_name: Option<String>,
        platform: Option<String>,
    ) -> Result<VerifyResponse, AppError> {
        // Rate limiting: 10 attempts per hour per identifier
        let rate_key = format!("login_attempts:{}", identifier.to_lowercase());
        let mut redis_conn = self.redis.clone();
        let attempts: i64 = redis_conn.get(&rate_key).await.unwrap_or(0);
        if attempts >= 10 {
            return Err(AppError::Validation(
                "too many login attempts, try again later".to_string(),
            ));
        }

        // Detect email vs nickname by @ presence
        let user = if identifier.contains('@') {
            let email_hash = db::hash_email(identifier);
            db::find_user_by_email_hash(&self.pg_pool, &email_hash).await?
        } else {
            db::find_user_by_nickname(&self.pg_pool, identifier).await?
        };

        let user = match user {
            Some(u) => u,
            None => {
                // Timing-safe: run dummy argon2 verify to prevent enumeration
                password::dummy_verify();
                self.increment_login_attempts(&rate_key).await;
                return Err(AppError::Unauthorized("invalid credentials".to_string()));
            }
        };

        // Verify password
        let password_hash = db::get_password_hash(&self.pg_pool, user.id).await?;
        let valid = match password_hash {
            Some(ref hash) => password::verify_password(pwd, hash)?,
            None => {
                password::dummy_verify();
                false
            }
        };

        if !valid {
            self.increment_login_attempts(&rate_key).await;
            return Err(AppError::Unauthorized("invalid credentials".to_string()));
        }

        // Create device
        let device = db::upsert_device(&self.pg_pool, user.id, device_name, platform, None).await?;

        // Generate tokens
        let access_token = jwt::create_access_token(
            user.id,
            device.id,
            &self.config.auth.jwt_secret,
            self.config.auth.access_token_ttl_seconds,
        )?;

        let refresh_token = jwt::create_refresh_token(
            user.id,
            device.id,
            &self.config.auth.jwt_secret,
            self.config.auth.refresh_token_ttl_seconds,
        )?;

        // Store refresh token
        let expires_at = chrono::Utc::now()
            + chrono::Duration::seconds(self.config.auth.refresh_token_ttl_seconds);
        db::store_refresh_token(
            &self.pg_pool,
            user.id,
            device.id,
            &refresh_token,
            expires_at,
        )
        .await?;

        Ok(VerifyResponse {
            access_token,
            refresh_token,
            user_id: user.id,
            device_id: device.id,
            expires_in: self.config.auth.access_token_ttl_seconds,
            registration_complete: true,
        })
    }

    /// Complete registration: set nickname + password + optional email
    pub async fn complete_registration(
        &self,
        user_id: UserId,
        nickname: &str,
        pwd: &str,
        email: Option<&str>,
        display_name: Option<&str>,
    ) -> Result<CompleteRegistrationResponse, AppError> {
        // Validate inputs
        password::validate_nickname(nickname)?;
        password::validate_password(pwd)?;

        // Hash password
        let password_hash = password::hash_password(pwd)?;

        // Hash email if provided, and compute masked version
        let email_hash = email.map(db::hash_email);
        let email_masked = email.map(db::mask_email);

        // Update user
        db::complete_registration(
            &self.pg_pool,
            user_id,
            nickname,
            &password_hash,
            email_hash.as_deref(),
            display_name,
            email_masked.as_deref(),
        )
        .await?;

        Ok(CompleteRegistrationResponse {
            user_id,
            nickname: nickname.to_string(),
            display_name: Some(display_name.unwrap_or(nickname).to_string()),
        })
    }

    /// Check nickname availability
    pub async fn check_nickname(&self, nickname: &str) -> Result<CheckNicknameResponse, AppError> {
        password::validate_nickname(nickname)?;
        let available = db::is_nickname_available(&self.pg_pool, nickname).await?;
        Ok(CheckNicknameResponse { available })
    }

    /// Increment login attempt counter in Redis
    async fn increment_login_attempts(&self, key: &str) {
        let mut redis_conn = self.redis.clone();
        let _: Result<(), _> = redis::pipe()
            .cmd("INCR")
            .arg(key)
            .cmd("EXPIRE")
            .arg(key)
            .arg(3600) // 1 hour TTL
            .query_async(&mut redis_conn)
            .await;
    }
}
