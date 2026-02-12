//! Device management routes — push notification token registration

use crate::state::AppState;
use axum::{
    extract::{Path, State},
    http::{Extensions, StatusCode},
    routing::{delete, get},
    Json, Router,
};
use messenger_common::{AppError, UserId};

/// Device routes
pub fn device_routes() -> Router<AppState> {
    Router::new()
        .route("/users/me/devices", get(list_devices).post(register_device))
        .route("/users/me/devices/{id}", delete(unregister_device))
}

/// POST /users/me/devices — register a device for push notifications
async fn register_device(
    State(state): State<AppState>,
    extensions: Extensions,
    Json(req): Json<messenger_push_service::RegisterDeviceRequest>,
) -> Result<(StatusCode, Json<messenger_push_service::DeviceResponse>), AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let device = state
        .push_service
        .register_device(*user_id, req)
        .await
        .map_err(|e| AppError::Database(format!("failed to register device: {}", e)))?;

    Ok((
        StatusCode::CREATED,
        Json(messenger_push_service::DeviceResponse::from(device)),
    ))
}

/// GET /users/me/devices — list user's registered devices
async fn list_devices(
    State(state): State<AppState>,
    extensions: Extensions,
) -> Result<Json<Vec<messenger_push_service::DeviceResponse>>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let devices = state
        .push_service
        .list_devices(*user_id)
        .await
        .map_err(|e| AppError::Database(format!("failed to list devices: {}", e)))?;

    Ok(Json(
        devices
            .into_iter()
            .map(messenger_push_service::DeviceResponse::from)
            .collect(),
    ))
}

/// DELETE /users/me/devices/:id — unregister a device
async fn unregister_device(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let device_id: uuid::Uuid = id
        .parse()
        .map_err(|_| AppError::Validation("invalid device_id".to_string()))?;

    state
        .push_service
        .unregister_device(device_id, *user_id)
        .await
        .map_err(|e| AppError::Database(format!("failed to unregister device: {}", e)))?;

    Ok(StatusCode::NO_CONTENT)
}
