//! Media upload routes — presigned URL workflow

use crate::state::AppState;
use axum::{
    extract::{Path, State},
    http::{Extensions, StatusCode},
    routing::{get, post},
    Json, Router,
};
use messenger_common::{AppError, UserId};

/// Media routes
pub fn media_routes() -> Router<AppState> {
    Router::new()
        .route("/media/upload", post(initiate_upload))
        .route("/media/upload/{id}/complete", post(complete_upload))
        .route("/media/{id}", get(get_media))
}

/// POST /media/upload — initiate a presigned upload
async fn initiate_upload(
    State(state): State<AppState>,
    extensions: Extensions,
    Json(req): Json<messenger_media_service::InitiateUploadRequest>,
) -> Result<
    (
        StatusCode,
        Json<messenger_media_service::InitiateUploadResponse>,
    ),
    AppError,
> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let response = state
        .media_service
        .initiate_upload(*user_id, req)
        .await
        .map_err(AppError::from)?;

    Ok((StatusCode::CREATED, Json(response)))
}

/// POST /media/upload/:id/complete — confirm upload completed
async fn complete_upload(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
) -> Result<Json<messenger_media_service::CompleteUploadResponse>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let upload_id: uuid::Uuid = id
        .parse()
        .map_err(|_| AppError::Validation("invalid upload_id".to_string()))?;

    let response = state
        .media_service
        .complete_upload(*user_id, upload_id)
        .await
        .map_err(AppError::from)?;

    Ok(Json(response))
}

/// GET /media/:id — get media metadata + download URL
async fn get_media(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
) -> Result<Json<messenger_media_service::MediaMetadataResponse>, AppError> {
    let _user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let upload_id: uuid::Uuid = id
        .parse()
        .map_err(|_| AppError::Validation("invalid upload_id".to_string()))?;

    let response = state
        .media_service
        .get_download_url(upload_id)
        .await
        .map_err(AppError::from)?;

    Ok(Json(response))
}
