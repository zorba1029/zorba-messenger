//! PostgreSQL CRUD operations for groups, members, and invites

use crate::error::GroupError;
use crate::models::{Group, GroupInvite, GroupMember};
use messenger_common::{ConversationId, GroupId, UserId};
use sqlx::{PgPool, Row};

/// Create a new group, returning the created group
pub async fn create_group(pool: &PgPool, group: &Group) -> Result<Group, GroupError> {
    let row = sqlx::query(
        "INSERT INTO groups (id, conversation_id, name, description, avatar_url, owner_id, settings, member_count, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id, conversation_id, name, description, avatar_url, owner_id, settings, member_count, created_at, updated_at",
    )
    .bind(group.id.0)
    .bind(group.conversation_id.0)
    .bind(&group.name)
    .bind(&group.description)
    .bind(&group.avatar_url)
    .bind(group.owner_id.0)
    .bind(&group.settings)
    .bind(group.member_count)
    .bind(group.created_at)
    .bind(group.updated_at)
    .fetch_one(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to create group: {}", e)))?;

    Ok(row_to_group(&row))
}

/// Get a group by its ID
pub async fn get_group(pool: &PgPool, group_id: GroupId) -> Result<Option<Group>, GroupError> {
    let row = sqlx::query(
        "SELECT id, conversation_id, name, description, avatar_url, owner_id, settings, member_count, created_at, updated_at
         FROM groups WHERE id = $1",
    )
    .bind(group_id.0)
    .fetch_optional(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to get group: {}", e)))?;

    Ok(row.map(|r| row_to_group(&r)))
}

/// Get a group by its conversation ID
pub async fn get_group_by_conversation(
    pool: &PgPool,
    conv_id: ConversationId,
) -> Result<Option<Group>, GroupError> {
    let row = sqlx::query(
        "SELECT id, conversation_id, name, description, avatar_url, owner_id, settings, member_count, created_at, updated_at
         FROM groups WHERE conversation_id = $1",
    )
    .bind(conv_id.0)
    .fetch_optional(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to get group by conversation: {}", e)))?;

    Ok(row.map(|r| row_to_group(&r)))
}

/// Update group metadata using COALESCE to only change provided fields
pub async fn update_group(
    pool: &PgPool,
    group_id: GroupId,
    name: Option<&str>,
    description: Option<&str>,
    avatar_url: Option<&str>,
    settings: Option<&serde_json::Value>,
) -> Result<Group, GroupError> {
    let row = sqlx::query(
        "UPDATE groups SET
            name = COALESCE($2, name),
            description = COALESCE($3, description),
            avatar_url = COALESCE($4, avatar_url),
            settings = COALESCE($5, settings),
            updated_at = NOW()
         WHERE id = $1
         RETURNING id, conversation_id, name, description, avatar_url, owner_id, settings, member_count, created_at, updated_at",
    )
    .bind(group_id.0)
    .bind(name)
    .bind(description)
    .bind(avatar_url)
    .bind(settings)
    .fetch_optional(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to update group: {}", e)))?
    .ok_or(GroupError::NotFound)?;

    Ok(row_to_group(&row))
}

/// Delete a group by ID
pub async fn delete_group(pool: &PgPool, group_id: GroupId) -> Result<(), GroupError> {
    let result = sqlx::query("DELETE FROM groups WHERE id = $1")
        .bind(group_id.0)
        .execute(pool)
        .await
        .map_err(|e| GroupError::Database(format!("failed to delete group: {}", e)))?;

    if result.rows_affected() == 0 {
        return Err(GroupError::NotFound);
    }

    Ok(())
}

/// Add a member to a group
pub async fn add_member(
    pool: &PgPool,
    group_id: GroupId,
    user_id: UserId,
    role: &str,
    invited_by: Option<UserId>,
) -> Result<GroupMember, GroupError> {
    let row = sqlx::query(
        "INSERT INTO group_members (group_id, user_id, role, joined_at, invited_by)
         VALUES ($1, $2, $3, NOW(), $4)
         RETURNING group_id, user_id, role, joined_at, invited_by",
    )
    .bind(group_id.0)
    .bind(user_id.0)
    .bind(role)
    .bind(invited_by.map(|u| u.0))
    .fetch_one(pool)
    .await
    .map_err(|e| {
        let msg = e.to_string();
        if msg.contains("duplicate key") || msg.contains("unique constraint") {
            GroupError::AlreadyMember
        } else {
            GroupError::Database(format!("failed to add member: {}", e))
        }
    })?;

    Ok(row_to_member(&row))
}

/// Remove a member from a group
pub async fn remove_member(
    pool: &PgPool,
    group_id: GroupId,
    user_id: UserId,
) -> Result<(), GroupError> {
    let result = sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND user_id = $2")
        .bind(group_id.0)
        .bind(user_id.0)
        .execute(pool)
        .await
        .map_err(|e| GroupError::Database(format!("failed to remove member: {}", e)))?;

    if result.rows_affected() == 0 {
        return Err(GroupError::NotMember);
    }

    Ok(())
}

/// Get a specific member of a group
pub async fn get_member(
    pool: &PgPool,
    group_id: GroupId,
    user_id: UserId,
) -> Result<Option<GroupMember>, GroupError> {
    let row = sqlx::query(
        "SELECT group_id, user_id, role, joined_at, invited_by
         FROM group_members WHERE group_id = $1 AND user_id = $2",
    )
    .bind(group_id.0)
    .bind(user_id.0)
    .fetch_optional(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to get member: {}", e)))?;

    Ok(row.map(|r| row_to_member(&r)))
}

/// List all members of a group
pub async fn list_members(
    pool: &PgPool,
    group_id: GroupId,
) -> Result<Vec<GroupMember>, GroupError> {
    let rows = sqlx::query(
        "SELECT group_id, user_id, role, joined_at, invited_by
         FROM group_members WHERE group_id = $1
         ORDER BY joined_at ASC",
    )
    .bind(group_id.0)
    .fetch_all(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to list members: {}", e)))?;

    Ok(rows.iter().map(row_to_member).collect())
}

/// Update a member's role
pub async fn update_member_role(
    pool: &PgPool,
    group_id: GroupId,
    user_id: UserId,
    new_role: &str,
) -> Result<(), GroupError> {
    let result =
        sqlx::query("UPDATE group_members SET role = $3 WHERE group_id = $1 AND user_id = $2")
            .bind(group_id.0)
            .bind(user_id.0)
            .bind(new_role)
            .execute(pool)
            .await
            .map_err(|e| GroupError::Database(format!("failed to update member role: {}", e)))?;

    if result.rows_affected() == 0 {
        return Err(GroupError::NotMember);
    }

    Ok(())
}

/// Atomically increment (or decrement) the member count on a group
pub async fn increment_member_count(
    pool: &PgPool,
    group_id: GroupId,
    delta: i32,
) -> Result<(), GroupError> {
    sqlx::query(
        "UPDATE groups SET member_count = member_count + $2, updated_at = NOW() WHERE id = $1",
    )
    .bind(group_id.0)
    .bind(delta)
    .execute(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to update member count: {}", e)))?;

    Ok(())
}

/// Create a group invite
pub async fn create_invite(pool: &PgPool, invite: &GroupInvite) -> Result<GroupInvite, GroupError> {
    let row = sqlx::query(
        "INSERT INTO group_invites (id, group_id, code, created_by, max_uses, use_count, expires_at, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, group_id, code, created_by, max_uses, use_count, expires_at, created_at",
    )
    .bind(invite.id)
    .bind(invite.group_id.0)
    .bind(&invite.code)
    .bind(invite.created_by.0)
    .bind(invite.max_uses)
    .bind(invite.use_count)
    .bind(invite.expires_at)
    .bind(invite.created_at)
    .fetch_one(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to create invite: {}", e)))?;

    Ok(row_to_invite(&row))
}

/// Look up an invite by its code
pub async fn get_invite_by_code(
    pool: &PgPool,
    code: &str,
) -> Result<Option<GroupInvite>, GroupError> {
    let row = sqlx::query(
        "SELECT id, group_id, code, created_by, max_uses, use_count, expires_at, created_at
         FROM group_invites WHERE code = $1",
    )
    .bind(code)
    .fetch_optional(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to get invite: {}", e)))?;

    Ok(row.map(|r| row_to_invite(&r)))
}

/// Increment the use count of an invite
pub async fn increment_invite_use(pool: &PgPool, invite_id: uuid::Uuid) -> Result<(), GroupError> {
    sqlx::query("UPDATE group_invites SET use_count = use_count + 1 WHERE id = $1")
        .bind(invite_id)
        .execute(pool)
        .await
        .map_err(|e| GroupError::Database(format!("failed to increment invite use: {}", e)))?;

    Ok(())
}

/// Add a member and increment the group's member_count in a single transaction.
/// This ensures count stays consistent even if the process crashes mid-operation.
pub async fn add_member_with_count_increment(
    pool: &PgPool,
    group_id: GroupId,
    user_id: UserId,
    role: &str,
    invited_by: Option<UserId>,
) -> Result<GroupMember, GroupError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| GroupError::Database(format!("failed to begin transaction: {}", e)))?;

    let row = sqlx::query(
        "INSERT INTO group_members (group_id, user_id, role, joined_at, invited_by)
         VALUES ($1, $2, $3, NOW(), $4)
         RETURNING group_id, user_id, role, joined_at, invited_by",
    )
    .bind(group_id.0)
    .bind(user_id.0)
    .bind(role)
    .bind(invited_by.map(|u| u.0))
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        let msg = e.to_string();
        if msg.contains("duplicate key") || msg.contains("unique constraint") {
            GroupError::AlreadyMember
        } else {
            GroupError::Database(format!("failed to add member: {}", e))
        }
    })?;

    sqlx::query(
        "UPDATE groups SET member_count = member_count + 1, updated_at = NOW() WHERE id = $1",
    )
    .bind(group_id.0)
    .execute(&mut *tx)
    .await
    .map_err(|e| GroupError::Database(format!("failed to update member count: {}", e)))?;

    tx.commit()
        .await
        .map_err(|e| GroupError::Database(format!("failed to commit transaction: {}", e)))?;

    Ok(row_to_member(&row))
}

/// Check that all given user IDs exist in the users table
pub async fn users_exist(pool: &PgPool, user_ids: &[UserId]) -> Result<bool, GroupError> {
    let ids: Vec<uuid::Uuid> = user_ids.iter().map(|u| u.0).collect();
    let row = sqlx::query("SELECT COUNT(*) as cnt FROM users WHERE id = ANY($1)")
        .bind(&ids)
        .fetch_one(pool)
        .await
        .map_err(|e| GroupError::Database(format!("failed to check user existence: {}", e)))?;

    let count: i64 = row.get("cnt");
    Ok(count == user_ids.len() as i64)
}

/// List all groups a user belongs to
pub async fn list_groups_for_user(
    pool: &PgPool,
    user_id: UserId,
) -> Result<Vec<Group>, GroupError> {
    let rows = sqlx::query(
        "SELECT g.id, g.conversation_id, g.name, g.description, g.avatar_url, g.owner_id, g.settings, g.member_count, g.created_at, g.updated_at
         FROM groups g
         INNER JOIN group_members gm ON g.id = gm.group_id
         WHERE gm.user_id = $1
         ORDER BY g.updated_at DESC",
    )
    .bind(user_id.0)
    .fetch_all(pool)
    .await
    .map_err(|e| GroupError::Database(format!("failed to list groups for user: {}", e)))?;

    Ok(rows.iter().map(row_to_group).collect())
}

// -- Helper functions to map rows to structs --

fn row_to_group(row: &sqlx::postgres::PgRow) -> Group {
    Group {
        id: GroupId(row.get("id")),
        conversation_id: ConversationId(row.get("conversation_id")),
        name: row.get("name"),
        description: row.get("description"),
        avatar_url: row.get("avatar_url"),
        owner_id: UserId(row.get("owner_id")),
        settings: row.get("settings"),
        member_count: row.get("member_count"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

fn row_to_member(row: &sqlx::postgres::PgRow) -> GroupMember {
    GroupMember {
        group_id: GroupId(row.get("group_id")),
        user_id: UserId(row.get("user_id")),
        role: row.get("role"),
        joined_at: row.get("joined_at"),
        invited_by: row.get::<Option<uuid::Uuid>, _>("invited_by").map(UserId),
    }
}

fn row_to_invite(row: &sqlx::postgres::PgRow) -> GroupInvite {
    GroupInvite {
        id: row.get("id"),
        group_id: GroupId(row.get("group_id")),
        code: row.get("code"),
        created_by: UserId(row.get("created_by")),
        max_uses: row.get("max_uses"),
        use_count: row.get("use_count"),
        expires_at: row.get("expires_at"),
        created_at: row.get("created_at"),
    }
}
