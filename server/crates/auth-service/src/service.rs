//! Auth service business logic

use crate::{
    db, jwt,
    models::{RefreshResponse, RegisterResponse, VerifyResponse},
    otp,
};
use messenger_common::{AppConfig, AppError};
use redis::aio::ConnectionManager as RedisConnectionManager;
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
        let user = db::create_or_get_user(&self.pg_pool, phone_number).await?;

        // Create device
        let device =
            db::upsert_device(&self.pg_pool, user.id, device_name, platform, push_token).await?;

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

        // Store refresh token in database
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
}
