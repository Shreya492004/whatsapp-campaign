//! types/team.ts shapes.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::audit::AuditEntry;
use crate::permissions::Role;
use crate::tenancy::Actor;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemberStatus {
    Active,
    Deactivated,
}

impl MemberStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            MemberStatus::Active => "active",
            MemberStatus::Deactivated => "deactivated",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub role: Role,
    pub status: MemberStatus,
    pub joined_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InvitationStatus {
    Pending,
    Expired,
    Revoked,
    Accepted,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub id: Uuid,
    pub email: String,
    pub role: Role,
    pub invited_by: String,
    pub sent_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub status: InvitationStatus,
}

/// types/team.ts `TeamSnapshot`. `seatLimit` is `null` for Custom (the web
/// mock used `Infinity`, which JSON cannot carry; the client maps it back).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamSnapshot {
    pub members: Vec<Member>,
    pub invitations: Vec<Invitation>,
    pub audit: Vec<AuditEntry>,
    pub seat_limit: Option<i64>,
    pub seats_used: i64,
    pub plan_name: String,
}

#[derive(Debug, Deserialize)]
pub struct InviteRequest {
    pub email: String,
    pub role: Role,
}

#[derive(Debug, Deserialize)]
pub struct RoleRequest {
    pub role: Role,
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: MemberStatus,
}

/// What the public invitation page shows before sign-in.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicInvitation {
    pub invitation: Invitation,
    pub org_id: Uuid,
    pub org_name: String,
}

#[derive(Debug, Deserialize)]
pub struct AcceptRequest {
    pub name: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptResponse {
    pub access_token: String,
    pub expires_in: i64,
    pub org_id: Uuid,
    pub actor: Actor,
}
