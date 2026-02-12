//! Group service data models, request/response types, and role permissions

use chrono::{DateTime, Utc};
use messenger_common::{ConversationId, GroupId, UserId};
use serde::{Deserialize, Serialize};

/// Group metadata stored in PostgreSQL
#[derive(Debug, Serialize, Deserialize)]
pub struct Group {
    pub id: GroupId,
    pub conversation_id: ConversationId,
    pub name: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub owner_id: UserId,
    pub settings: serde_json::Value,
    pub member_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Group member record from PostgreSQL
#[derive(Debug, Serialize, Deserialize)]
pub struct GroupMember {
    pub group_id: GroupId,
    pub user_id: UserId,
    pub role: String,
    pub joined_at: DateTime<Utc>,
    pub invited_by: Option<UserId>,
}

/// Group invite record from PostgreSQL
#[derive(Debug, Serialize, Deserialize)]
pub struct GroupInvite {
    pub id: uuid::Uuid,
    pub group_id: GroupId,
    pub code: String,
    pub created_by: UserId,
    pub max_uses: Option<i32>,
    pub use_count: i32,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// Role in a group with hierarchical permissions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemberRole {
    Owner,
    Admin,
    Member,
}

impl MemberRole {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "owner" => Some(Self::Owner),
            "admin" => Some(Self::Admin),
            "member" => Some(Self::Member),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }

    pub fn can_edit_info(&self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_add_members(&self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_remove_members(&self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_manage_roles(&self) -> bool {
        matches!(self, Self::Owner)
    }

    pub fn can_delete_group(&self) -> bool {
        matches!(self, Self::Owner)
    }

    pub fn can_create_invite(&self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    /// Returns true if this role outranks the other role.
    /// Owner > Admin > Member
    pub fn outranks(&self, other: &Self) -> bool {
        self.rank() > other.rank()
    }

    fn rank(&self) -> u8 {
        match self {
            Self::Owner => 2,
            Self::Admin => 1,
            Self::Member => 0,
        }
    }

    /// Convert to ScyllaDB role tinyint (0=member, 1=admin, 2=owner)
    pub fn to_scylla_role(&self) -> i8 {
        match self {
            Self::Member => 0,
            Self::Admin => 1,
            Self::Owner => 2,
        }
    }
}

// -- Request types --

#[derive(Debug, Deserialize)]
pub struct CreateGroupRequest {
    pub name: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub member_ids: Vec<UserId>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateGroupRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub settings: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct AddMembersRequest {
    pub user_ids: Vec<UserId>,
}

#[derive(Debug, Deserialize)]
pub struct ChangeRoleRequest {
    pub role: String,
}

// -- Response types --

#[derive(Debug, Serialize, Deserialize)]
pub struct GroupResponse {
    pub id: GroupId,
    pub conversation_id: ConversationId,
    pub name: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub owner_id: UserId,
    pub member_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Group> for GroupResponse {
    fn from(g: Group) -> Self {
        Self {
            id: g.id,
            conversation_id: g.conversation_id,
            name: g.name,
            description: g.description,
            avatar_url: g.avatar_url,
            owner_id: g.owner_id,
            member_count: g.member_count,
            created_at: g.created_at,
            updated_at: g.updated_at,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GroupMemberResponse {
    pub user_id: UserId,
    pub role: String,
    pub joined_at: DateTime<Utc>,
}

impl From<GroupMember> for GroupMemberResponse {
    fn from(m: GroupMember) -> Self {
        Self {
            user_id: m.user_id,
            role: m.role,
            joined_at: m.joined_at,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InviteResponse {
    pub code: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub max_uses: Option<i32>,
    pub use_count: i32,
}

impl From<GroupInvite> for InviteResponse {
    fn from(i: GroupInvite) -> Self {
        Self {
            code: i.code,
            expires_at: i.expires_at,
            max_uses: i.max_uses,
            use_count: i.use_count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_member_role_from_str() {
        assert_eq!(MemberRole::parse("owner"), Some(MemberRole::Owner));
        assert_eq!(MemberRole::parse("admin"), Some(MemberRole::Admin));
        assert_eq!(MemberRole::parse("member"), Some(MemberRole::Member));
        assert_eq!(MemberRole::parse("invalid"), None);
        assert_eq!(MemberRole::parse(""), None);
    }

    #[test]
    fn test_member_role_as_str_roundtrip() {
        for role in [MemberRole::Owner, MemberRole::Admin, MemberRole::Member] {
            let s = role.as_str();
            let parsed = MemberRole::parse(s);
            assert_eq!(parsed, Some(role));
        }
    }

    #[test]
    fn test_owner_permissions() {
        let owner = MemberRole::Owner;
        assert!(owner.can_edit_info());
        assert!(owner.can_add_members());
        assert!(owner.can_remove_members());
        assert!(owner.can_manage_roles());
        assert!(owner.can_delete_group());
        assert!(owner.can_create_invite());
    }

    #[test]
    fn test_admin_permissions() {
        let admin = MemberRole::Admin;
        assert!(admin.can_edit_info());
        assert!(admin.can_add_members());
        assert!(admin.can_remove_members());
        assert!(!admin.can_manage_roles());
        assert!(!admin.can_delete_group());
        assert!(admin.can_create_invite());
    }

    #[test]
    fn test_member_permissions() {
        let member = MemberRole::Member;
        assert!(!member.can_edit_info());
        assert!(!member.can_add_members());
        assert!(!member.can_remove_members());
        assert!(!member.can_manage_roles());
        assert!(!member.can_delete_group());
        assert!(!member.can_create_invite());
    }

    #[test]
    fn test_outranks_ordering() {
        let owner = MemberRole::Owner;
        let admin = MemberRole::Admin;
        let member = MemberRole::Member;

        assert!(owner.outranks(&admin));
        assert!(owner.outranks(&member));
        assert!(admin.outranks(&member));

        assert!(!admin.outranks(&owner));
        assert!(!member.outranks(&owner));
        assert!(!member.outranks(&admin));

        // Same role does not outrank itself
        assert!(!owner.outranks(&owner));
        assert!(!admin.outranks(&admin));
        assert!(!member.outranks(&member));
    }

    #[test]
    fn test_to_scylla_role() {
        assert_eq!(MemberRole::Member.to_scylla_role(), 0);
        assert_eq!(MemberRole::Admin.to_scylla_role(), 1);
        assert_eq!(MemberRole::Owner.to_scylla_role(), 2);
    }
}
