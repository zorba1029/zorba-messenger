//! JWT authentication middleware

use axum::{extract::Request, http::header, middleware::Next, response::Response};
use messenger_common::AppError;

/// JWT auth middleware
#[allow(dead_code)]
pub async fn auth_middleware(req: Request, next: Next) -> Result<Response, AppError> {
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

    let _token = &auth_header[7..];

    // TODO: Validate JWT token and extract user_id
    // For now, just pass through

    Ok(next.run(req).await)
}
