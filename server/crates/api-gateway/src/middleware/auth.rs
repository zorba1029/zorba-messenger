//! JWT authentication middleware

use crate::state::AppState;
use axum::{
    extract::{Request, State},
    http::header,
    middleware::Next,
    response::Response,
};
use messenger_common::{AppError, UserId};

/// JWT auth middleware — validates Bearer token and injects UserId into request extensions
pub async fn auth_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    // Skip auth for certain paths
    let path = req.uri().path();
    if path.starts_with("/api/v1/auth/")
        || path.starts_with("/swagger-ui")
        || path.starts_with("/api-docs")
        || path == "/health"
        || path == "/ready"
    {
        return Ok(next.run(req).await);
    }

    // Extract Bearer token
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| AppError::Unauthorized("missing authorization header".to_string()))?;

    if !auth_header.starts_with("Bearer ") {
        return Err(AppError::Unauthorized(
            "invalid authorization header format".to_string(),
        ));
    }

    let token = &auth_header[7..];

    // Validate JWT token
    let claims = messenger_auth_service::jwt::validate_token(token, &state.config.auth.jwt_secret)?;

    // Parse user_id from claims and inject into request extensions
    let user_id: UserId = claims
        .sub
        .parse()
        .map_err(|_| AppError::Unauthorized("invalid user_id in token".to_string()))?;

    req.extensions_mut().insert(user_id);

    Ok(next.run(req).await)
}
