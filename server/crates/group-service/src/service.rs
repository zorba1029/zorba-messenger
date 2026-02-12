//! Group service — orchestrates PostgreSQL, ScyllaDB, and Redis for group operations

use crate::error::GroupError;
use crate::models::*;
use crate::{db, scylla as scylla_ops};
use chrono::Utc;
use messenger_common::{redis_keys, ConversationId, GroupId, UserId};
use rand::Rng;
use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use scylla::Session;
use sqlx::PgPool;
use std::sync::Arc;
use tracing::{debug, info, warn};

/// Maximum groups a user can create per day
const MAX_GROUPS_PER_DAY: i64 = 10;

/// GroupService orchestrates group lifecycle across PG, ScyllaDB, and Redis
pub struct GroupService {
    pg_pool: PgPool,
    scylla: Arc<Session>,
    redis: ConnectionManager,
}

impl GroupService {
    pub fn new(pg_pool: PgPool, scylla: Arc<Session>, redis: ConnectionManager) -> Self {
        Self {
            pg_pool,
            scylla,
            redis,
        }
    }

    /// Create a new group with the actor as owner
    pub async fn create_group(
        &self,
        actor_id: UserId,
        req: CreateGroupRequest,
    ) -> Result<GroupResponse, GroupError> {
        // Rate limit check
        self.check_create_rate_limit(&actor_id).await?;

        // Validate name
        let name = req.name.trim().to_string();
        if name.is_empty() || name.len() > 100 {
            return Err(GroupError::Validation(
                "group name must be 1-100 characters".to_string(),
            ));
        }

        let group_id = GroupId::new();
        let conversation_id = ConversationId::new();
        let now = Utc::now();

        let group = Group {
            id: group_id,
            conversation_id,
            name,
            description: req.description,
            avatar_url: req.avatar_url,
            owner_id: actor_id,
            settings: serde_json::json!({}),
            member_count: 1, // owner
            created_at: now,
            updated_at: now,
        };

        // Create group in PostgreSQL
        let group = db::create_group(&self.pg_pool, &group).await?;

        // Create conversation in ScyllaDB (type=1 for group)
        scylla_ops::create_conversation(&self.scylla, conversation_id, 1).await?;

        // Add creator as owner in PG
        db::add_member(&self.pg_pool, group_id, actor_id, "owner", None).await?;

        // Add creator as owner in ScyllaDB (role=2)
        scylla_ops::add_conversation_member(
            &self.scylla,
            conversation_id,
            actor_id,
            MemberRole::Owner.to_scylla_role(),
        )
        .await?;

        // Add initial members if provided
        for member_id in &req.member_ids {
            if *member_id == actor_id {
                continue; // Skip creator, already added
            }
            match self
                .add_single_member(group_id, conversation_id, *member_id, Some(actor_id))
                .await
            {
                Ok(_) => {}
                Err(e) => {
                    warn!(
                        "Failed to add initial member {} to group {}: {}",
                        member_id, group_id, e
                    );
                }
            }
        }

        info!(
            "Created group {} with conversation {}",
            group_id, conversation_id
        );

        Ok(GroupResponse::from(group))
    }

    /// Get group info
    pub async fn get_group(&self, group_id: GroupId) -> Result<GroupResponse, GroupError> {
        let group = db::get_group(&self.pg_pool, group_id)
            .await?
            .ok_or(GroupError::NotFound)?;

        Ok(GroupResponse::from(group))
    }

    /// Update group metadata (requires admin+ role)
    pub async fn update_group(
        &self,
        actor_id: UserId,
        group_id: GroupId,
        req: UpdateGroupRequest,
    ) -> Result<GroupResponse, GroupError> {
        let actor_role = self.get_actor_role(group_id, actor_id).await?;
        if !actor_role.can_edit_info() {
            return Err(GroupError::Forbidden(
                "insufficient permissions to edit group".to_string(),
            ));
        }

        if let Some(ref name) = req.name {
            let trimmed = name.trim();
            if trimmed.is_empty() || trimmed.len() > 100 {
                return Err(GroupError::Validation(
                    "group name must be 1-100 characters".to_string(),
                ));
            }
        }

        let group = db::update_group(
            &self.pg_pool,
            group_id,
            req.name.as_deref(),
            req.description.as_deref(),
            req.avatar_url.as_deref(),
            req.settings.as_ref(),
        )
        .await?;

        debug!("Updated group {} by user {}", group_id, actor_id);

        Ok(GroupResponse::from(group))
    }

    /// Delete a group (owner only)
    pub async fn delete_group(
        &self,
        actor_id: UserId,
        group_id: GroupId,
    ) -> Result<(), GroupError> {
        let actor_role = self.get_actor_role(group_id, actor_id).await?;
        if !actor_role.can_delete_group() {
            return Err(GroupError::Forbidden(
                "only the owner can delete the group".to_string(),
            ));
        }

        // Get conversation_id before deleting
        let group = db::get_group(&self.pg_pool, group_id)
            .await?
            .ok_or(GroupError::NotFound)?;

        // Get all members to remove from ScyllaDB
        let members = db::list_members(&self.pg_pool, group_id).await?;

        // Remove all members from ScyllaDB
        for member in &members {
            let _ = scylla_ops::remove_conversation_member(
                &self.scylla,
                group.conversation_id,
                member.user_id,
            )
            .await;
        }

        // Delete group from PG (cascades to group_members and group_invites)
        db::delete_group(&self.pg_pool, group_id).await?;

        info!("Deleted group {} by owner {}", group_id, actor_id);

        Ok(())
    }

    /// Add members to a group (requires admin+ role)
    pub async fn add_members(
        &self,
        actor_id: UserId,
        group_id: GroupId,
        req: AddMembersRequest,
    ) -> Result<Vec<GroupMemberResponse>, GroupError> {
        let actor_role = self.get_actor_role(group_id, actor_id).await?;
        if !actor_role.can_add_members() {
            return Err(GroupError::Forbidden(
                "insufficient permissions to add members".to_string(),
            ));
        }

        let group = db::get_group(&self.pg_pool, group_id)
            .await?
            .ok_or(GroupError::NotFound)?;

        // Validate that all user IDs refer to existing users
        if !req.user_ids.is_empty() {
            let all_exist = db::users_exist(&self.pg_pool, &req.user_ids).await?;
            if !all_exist {
                return Err(GroupError::Validation(
                    "one or more user IDs do not exist".to_string(),
                ));
            }
        }

        let mut added = Vec::new();
        for user_id in &req.user_ids {
            match self
                .add_single_member(group_id, group.conversation_id, *user_id, Some(actor_id))
                .await
            {
                Ok(member) => added.push(GroupMemberResponse::from(member)),
                Err(GroupError::AlreadyMember) => {
                    debug!("User {} already a member of group {}", user_id, group_id);
                }
                Err(e) => return Err(e),
            }
        }

        Ok(added)
    }

    /// Remove a member from a group (admin+ can't remove higher role)
    pub async fn remove_member(
        &self,
        actor_id: UserId,
        group_id: GroupId,
        target_id: UserId,
    ) -> Result<(), GroupError> {
        let actor_role = self.get_actor_role(group_id, actor_id).await?;
        if !actor_role.can_remove_members() {
            return Err(GroupError::Forbidden(
                "insufficient permissions to remove members".to_string(),
            ));
        }

        let target_role = self.get_actor_role(group_id, target_id).await?;
        if !actor_role.outranks(&target_role) {
            return Err(GroupError::Forbidden(
                "cannot remove a member with equal or higher role".to_string(),
            ));
        }

        let group = db::get_group(&self.pg_pool, group_id)
            .await?
            .ok_or(GroupError::NotFound)?;

        // Remove from PG
        db::remove_member(&self.pg_pool, group_id, target_id).await?;
        db::increment_member_count(&self.pg_pool, group_id, -1).await?;

        // Remove from ScyllaDB
        scylla_ops::remove_conversation_member(&self.scylla, group.conversation_id, target_id)
            .await?;

        debug!(
            "Removed member {} from group {} by {}",
            target_id, group_id, actor_id
        );

        Ok(())
    }

    /// Leave a group (owner cannot leave — must transfer ownership first)
    pub async fn leave_group(&self, actor_id: UserId, group_id: GroupId) -> Result<(), GroupError> {
        let actor_role = self.get_actor_role(group_id, actor_id).await?;
        if actor_role == MemberRole::Owner {
            return Err(GroupError::Forbidden(
                "owner cannot leave the group — transfer ownership first".to_string(),
            ));
        }

        let group = db::get_group(&self.pg_pool, group_id)
            .await?
            .ok_or(GroupError::NotFound)?;

        // Remove from PG
        db::remove_member(&self.pg_pool, group_id, actor_id).await?;
        db::increment_member_count(&self.pg_pool, group_id, -1).await?;

        // Remove from ScyllaDB
        scylla_ops::remove_conversation_member(&self.scylla, group.conversation_id, actor_id)
            .await?;

        debug!("User {} left group {}", actor_id, group_id);

        Ok(())
    }

    /// Change a member's role (owner only)
    pub async fn change_role(
        &self,
        actor_id: UserId,
        group_id: GroupId,
        target_id: UserId,
        new_role: &str,
    ) -> Result<(), GroupError> {
        let actor_role = self.get_actor_role(group_id, actor_id).await?;
        if !actor_role.can_manage_roles() {
            return Err(GroupError::Forbidden(
                "only the owner can manage roles".to_string(),
            ));
        }

        let parsed_role = MemberRole::parse(new_role)
            .ok_or_else(|| GroupError::Validation(format!("invalid role: {}", new_role)))?;

        if parsed_role == MemberRole::Owner {
            return Err(GroupError::Validation(
                "use ownership transfer instead of role change".to_string(),
            ));
        }

        let group = db::get_group(&self.pg_pool, group_id)
            .await?
            .ok_or(GroupError::NotFound)?;

        // Update in PG
        db::update_member_role(&self.pg_pool, group_id, target_id, new_role).await?;

        // Update in ScyllaDB
        scylla_ops::update_member_role(
            &self.scylla,
            group.conversation_id,
            target_id,
            parsed_role.to_scylla_role(),
        )
        .await?;

        debug!(
            "Changed role of {} in group {} to {} by {}",
            target_id, group_id, new_role, actor_id
        );

        Ok(())
    }

    /// Create a group invite link (admin+ role)
    pub async fn create_invite(
        &self,
        actor_id: UserId,
        group_id: GroupId,
    ) -> Result<InviteResponse, GroupError> {
        let actor_role = self.get_actor_role(group_id, actor_id).await?;
        if !actor_role.can_create_invite() {
            return Err(GroupError::Forbidden(
                "insufficient permissions to create invite".to_string(),
            ));
        }

        // Verify group exists
        let _ = db::get_group(&self.pg_pool, group_id)
            .await?
            .ok_or(GroupError::NotFound)?;

        let now = Utc::now();
        let invite = GroupInvite {
            id: uuid::Uuid::now_v7(),
            group_id,
            code: generate_invite_code(),
            created_by: actor_id,
            max_uses: None,
            use_count: 0,
            expires_at: Some(now + chrono::Duration::days(7)),
            created_at: now,
        };

        let invite = db::create_invite(&self.pg_pool, &invite).await?;

        debug!(
            "Created invite {} for group {} by {}",
            invite.code, group_id, actor_id
        );

        Ok(InviteResponse::from(invite))
    }

    /// Join a group via invite code
    pub async fn join_via_invite(
        &self,
        actor_id: UserId,
        invite_code: &str,
    ) -> Result<GroupResponse, GroupError> {
        let invite = db::get_invite_by_code(&self.pg_pool, invite_code)
            .await?
            .ok_or(GroupError::NotFound)?;

        // Check expiry
        if let Some(expires_at) = invite.expires_at {
            if expires_at < Utc::now() {
                return Err(GroupError::Validation("invite has expired".to_string()));
            }
        }

        // Check max uses
        if let Some(max_uses) = invite.max_uses {
            if invite.use_count >= max_uses {
                return Err(GroupError::Validation(
                    "invite has reached maximum uses".to_string(),
                ));
            }
        }

        let group = db::get_group(&self.pg_pool, invite.group_id)
            .await?
            .ok_or(GroupError::NotFound)?;

        // Add member (will error if already a member)
        self.add_single_member(
            group.id,
            group.conversation_id,
            actor_id,
            Some(invite.created_by),
        )
        .await?;

        // Increment invite use count
        db::increment_invite_use(&self.pg_pool, invite.id).await?;

        info!(
            "User {} joined group {} via invite {}",
            actor_id, group.id, invite_code
        );

        Ok(GroupResponse::from(group))
    }

    /// List all members of a group
    pub async fn list_members(
        &self,
        group_id: GroupId,
    ) -> Result<Vec<GroupMemberResponse>, GroupError> {
        let members = db::list_members(&self.pg_pool, group_id).await?;
        Ok(members.into_iter().map(GroupMemberResponse::from).collect())
    }

    /// List all groups a user belongs to
    pub async fn list_user_groups(
        &self,
        user_id: UserId,
    ) -> Result<Vec<GroupResponse>, GroupError> {
        let groups = db::list_groups_for_user(&self.pg_pool, user_id).await?;
        Ok(groups.into_iter().map(GroupResponse::from).collect())
    }

    // -- Private helpers --

    /// Get the actor's MemberRole, or return NotMember error
    async fn get_actor_role(
        &self,
        group_id: GroupId,
        user_id: UserId,
    ) -> Result<MemberRole, GroupError> {
        let member = db::get_member(&self.pg_pool, group_id, user_id)
            .await?
            .ok_or(GroupError::NotMember)?;

        MemberRole::parse(&member.role).ok_or_else(|| {
            GroupError::Database(format!("invalid role in database: {}", member.role))
        })
    }

    /// Add a single member to both PG and ScyllaDB, increment count atomically
    async fn add_single_member(
        &self,
        group_id: GroupId,
        conversation_id: ConversationId,
        user_id: UserId,
        invited_by: Option<UserId>,
    ) -> Result<GroupMember, GroupError> {
        // Add to PG and increment member_count in a single transaction
        let member = db::add_member_with_count_increment(
            &self.pg_pool,
            group_id,
            user_id,
            "member",
            invited_by,
        )
        .await?;

        // Add to ScyllaDB (role=0 for member)
        scylla_ops::add_conversation_member(
            &self.scylla,
            conversation_id,
            user_id,
            MemberRole::Member.to_scylla_role(),
        )
        .await?;

        Ok(member)
    }

    /// Check rate limit for group creation (max 10 per day per user)
    async fn check_create_rate_limit(&self, user_id: &UserId) -> Result<(), GroupError> {
        let key = redis_keys::group_create_rate(user_id);
        let mut conn = self.redis.clone();

        let count: i64 = conn
            .incr(&key, 1)
            .await
            .map_err(|e| GroupError::Database(format!("redis rate limit check failed: {}", e)))?;

        if count == 1 {
            // First creation today — set expiry
            let _: () = conn
                .expire(&key, 86400)
                .await
                .map_err(|e| GroupError::Database(format!("redis expire failed: {}", e)))?;
        }

        if count > MAX_GROUPS_PER_DAY {
            return Err(GroupError::RateLimited);
        }

        Ok(())
    }
}

/// Generate an 8-character alphanumeric invite code
fn generate_invite_code() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    (0..8)
        .map(|_| {
            let idx = rng.gen_range(0..CHARSET.len());
            CHARSET[idx] as char
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_invite_code_length() {
        let code = generate_invite_code();
        assert_eq!(code.len(), 8);
    }

    #[test]
    fn test_generate_invite_code_alphanumeric() {
        let code = generate_invite_code();
        assert!(code.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn test_generate_invite_code_unique() {
        let code1 = generate_invite_code();
        let code2 = generate_invite_code();
        // Extremely unlikely to collide with 62^8 possibilities
        assert_ne!(code1, code2);
    }
}
