//! Request and response bodies for /api/v1/auth and /api/v1/sessions.
//! Shapes follow services/authService.ts and types/settings.ts.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::tenancy::Actor;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    pub business_name: String,
    pub owner_name: String,
    pub email: String,
    pub phone: String,
    pub timezone: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChooseOrgRequest {
    pub org_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub current: String,
    pub next: String,
}

/// authService.ts `Membership`: one person's access to one business.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Membership {
    pub org_id: Uuid,
    pub org_name: String,
    pub actor: Actor,
    pub active: bool,
}

/// authService.ts `LoginResult`, minus the staff case (Super Admin stays on
/// the web mock).
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum LoginResult {
    Org { org_id: Uuid, actor: Actor },
    Choose { memberships: Vec<Membership> },
}

/// Login response: the access token plus the `LoginResult` fields.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    pub access_token: String,
    /// Seconds until the access token expires.
    pub expires_in: i64,
    #[serde(flatten)]
    pub result: LoginResult,
}

/// Registration and choose-org response: `{ orgId, actor }` plus a token.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrgSessionResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in: Option<i64>,
    pub org_id: Uuid,
    pub actor: Actor,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenResponse {
    pub access_token: String,
    pub expires_in: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: Uuid,
    pub name: String,
    pub email: String,
}

/// GET /auth/me: who is signed in and the businesses they can open
/// (`myMemberships`: active ones only).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeResponse {
    pub user: UserDto,
    pub memberships: Vec<Membership>,
}

/// types/settings.ts `UserSession`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSession {
    pub id: Uuid,
    pub device: String,
    pub location: String,
    pub last_active_at: DateTime<Utc>,
    pub current: bool,
}
