//! Group management routes

use crate::state::AppState;
use axum::{
    extract::{Path, State},
    http::Extensions,
    routing::{delete, get, post, put},
    Json, Router,
};
use messenger_common::{AppError, GroupId, UserId};
use messenger_group_service::{
    AddMembersRequest, ChangeRoleRequest, CreateGroupRequest, GroupMemberResponse, GroupResponse,
    InviteResponse, UpdateGroupRequest,
};

/// Group routes
pub fn group_routes() -> Router<AppState> {
    Router::new()
        .route("/groups", post(create_group).get(list_user_groups))
        .route(
            "/groups/{id}",
            get(get_group).put(update_group).delete(delete_group),
        )
        .route("/groups/{id}/members", get(list_members).post(add_members))
        .route("/groups/{id}/members/{uid}", delete(remove_member))
        .route("/groups/{id}/members/{uid}/role", put(change_role))
        .route("/groups/{id}/invite", post(create_invite))
        .route("/groups/join/{code}", post(join_via_invite))
}

/// POST /api/v1/groups — create a new group
async fn create_group(
    State(state): State<AppState>,
    extensions: Extensions,
    Json(req): Json<CreateGroupRequest>,
) -> Result<Json<GroupResponse>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let resp = state.group_service.create_group(*user_id, req).await?;
    Ok(Json(resp))
}

/// GET /api/v1/groups — list groups the user belongs to
async fn list_user_groups(
    State(state): State<AppState>,
    extensions: Extensions,
) -> Result<Json<Vec<GroupResponse>>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let resp = state.group_service.list_user_groups(*user_id).await?;
    Ok(Json(resp))
}

/// GET /api/v1/groups/:id — get group info
async fn get_group(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<GroupResponse>, AppError> {
    let group_id: GroupId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid group_id".to_string()))?;

    let resp = state.group_service.get_group(group_id).await?;
    Ok(Json(resp))
}

/// PUT /api/v1/groups/:id — update group info
async fn update_group(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
    Json(req): Json<UpdateGroupRequest>,
) -> Result<Json<GroupResponse>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let group_id: GroupId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid group_id".to_string()))?;

    let resp = state
        .group_service
        .update_group(*user_id, group_id, req)
        .await?;
    Ok(Json(resp))
}

/// DELETE /api/v1/groups/:id — delete group (owner only)
async fn delete_group(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let group_id: GroupId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid group_id".to_string()))?;

    state.group_service.delete_group(*user_id, group_id).await?;
    Ok(Json(serde_json::json!({"deleted": true})))
}

/// GET /api/v1/groups/:id/members — list group members
async fn list_members(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<GroupMemberResponse>>, AppError> {
    let group_id: GroupId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid group_id".to_string()))?;

    let resp = state.group_service.list_members(group_id).await?;
    Ok(Json(resp))
}

/// POST /api/v1/groups/:id/members — add members to group
async fn add_members(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
    Json(req): Json<AddMembersRequest>,
) -> Result<Json<Vec<GroupMemberResponse>>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let group_id: GroupId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid group_id".to_string()))?;

    let resp = state
        .group_service
        .add_members(*user_id, group_id, req)
        .await?;
    Ok(Json(resp))
}

/// DELETE /api/v1/groups/:id/members/:uid — remove member or leave group
async fn remove_member(
    State(state): State<AppState>,
    extensions: Extensions,
    Path((id, uid)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let group_id: GroupId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid group_id".to_string()))?;

    let target_id: UserId = uid
        .parse()
        .map_err(|_| AppError::Validation("invalid user_id".to_string()))?;

    // If removing yourself, it's a leave; otherwise it's a remove
    if target_id == *user_id {
        state.group_service.leave_group(*user_id, group_id).await?;
    } else {
        state
            .group_service
            .remove_member(*user_id, group_id, target_id)
            .await?;
    }

    Ok(Json(serde_json::json!({"removed": true})))
}

/// PUT /api/v1/groups/:id/members/:uid/role — change member role
async fn change_role(
    State(state): State<AppState>,
    extensions: Extensions,
    Path((id, uid)): Path<(String, String)>,
    Json(req): Json<ChangeRoleRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let group_id: GroupId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid group_id".to_string()))?;

    let target_id: UserId = uid
        .parse()
        .map_err(|_| AppError::Validation("invalid user_id".to_string()))?;

    state
        .group_service
        .change_role(*user_id, group_id, target_id, &req.role)
        .await?;

    Ok(Json(serde_json::json!({"updated": true})))
}

/// POST /api/v1/groups/:id/invite — create an invite link
async fn create_invite(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
) -> Result<Json<InviteResponse>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let group_id: GroupId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid group_id".to_string()))?;

    let resp = state
        .group_service
        .create_invite(*user_id, group_id)
        .await?;
    Ok(Json(resp))
}

/// POST /api/v1/groups/join/:code — join group via invite code
async fn join_via_invite(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(code): Path<String>,
) -> Result<Json<GroupResponse>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let resp = state.group_service.join_via_invite(*user_id, &code).await?;
    Ok(Json(resp))
}
