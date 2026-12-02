//! Users, memberships and sessions. `users` and `user_sessions` are global (a
//! person can belong to several businesses), so those functions take a user
//! id; membership writes inside one business take an [`OrgId`].

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::auth::dto::{Membership, UserSession};
use crate::auth::tokens::REFRESH_TOKEN_TTL_DAYS;
use crate::error::{ApiError, ApiResult};
use crate::permissions::Role;
use crate::tenancy::{Actor, OrgId};

pub struct UserRow {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub password_hash: String,
}

pub async fn find_user_by_email(
    db: impl PgExecutor<'_>,
    email: &str,
) -> ApiResult<Option<UserRow>> {
    Ok(sqlx::query_as!(
        UserRow,
        "SELECT id, name, email, password_hash FROM users WHERE email = $1",
        email
    )
    .fetch_optional(db)
    .await?)
}

pub async fn find_user(db: impl PgExecutor<'_>, user_id: Uuid) -> ApiResult<UserRow> {
    Ok(sqlx::query_as!(
        UserRow,
        "SELECT id, name, email, password_hash FROM users WHERE id = $1",
        user_id
    )
    .fetch_one(db)
    .await?)
}

/// Inserts a user. A taken email becomes `Ok(None)`.
pub async fn insert_user(
    tx: &mut PgConnection,
    email: &str,
    name: &str,
    password_hash: &str,
) -> ApiResult<Option<Uuid>> {
    let id = sqlx::query_scalar!(
        "INSERT INTO users (email, name, password_hash) VALUES ($1, $2, $3)
         ON CONFLICT (email) DO NOTHING RETURNING id",
        email,
        name,
        password_hash
    )
    .fetch_optional(&mut *tx)
    .await?;
    Ok(id)
}

pub async fn set_password(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    password_hash: &str,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE users SET password_hash = $2 WHERE id = $1",
        user_id,
        password_hash
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn insert_member(
    tx: &mut PgConnection,
    org: &OrgId,
    user_id: Uuid,
    role: Role,
) -> ApiResult<Uuid> {
    let id = sqlx::query_scalar!(
        "INSERT INTO organization_members (organization_id, user_id, role, status, last_login_at)
         VALUES ($1, $2, $3, 'active', now()) RETURNING id",
        org.as_uuid(),
        user_id,
        role.as_str()
    )
    .fetch_one(&mut *tx)
    .await?;
    Ok(id)
}

/// Every business this user belongs to (active and deactivated), by name.
pub async fn memberships(db: impl PgExecutor<'_>, user_id: Uuid) -> ApiResult<Vec<Membership>> {
    let rows = sqlx::query!(
        r#"SELECT m.organization_id, o.name AS org_name, m.id, u.name AS user_name, m.role, m.status
           FROM organization_members m
           JOIN organizations o ON o.id = m.organization_id
           JOIN users u ON u.id = m.user_id
           WHERE m.user_id = $1
           ORDER BY o.name, o.id"#,
        user_id
    )
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(Membership {
                org_id: r.organization_id,
                org_name: r.org_name,
                actor: Actor {
                    id: r.id,
                    name: r.user_name,
                    role: r.role.parse::<Role>().map_err(ApiError::from)?,
                },
                active: r.status == "active",
            })
        })
        .collect()
}

/// `touchLogin`: records the sign-in on the membership.
pub async fn touch_login(db: impl PgExecutor<'_>, member_id: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE organization_members SET last_login_at = now() WHERE id = $1",
        member_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub struct NewSession<'a> {
    pub user_id: Uuid,
    pub token_hash: &'a [u8],
    pub device: &'a str,
    pub user_agent: Option<&'a str>,
    pub ip: &'a str,
}

pub async fn create_session(db: impl PgExecutor<'_>, s: NewSession<'_>) -> ApiResult<Uuid> {
    let id = sqlx::query_scalar!(
        "INSERT INTO user_sessions (user_id, token_hash, device, user_agent, ip, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(days => $6))
         RETURNING id",
        s.user_id,
        s.token_hash,
        s.device,
        s.user_agent,
        s.ip,
        REFRESH_TOKEN_TTL_DAYS as i32
    )
    .fetch_one(db)
    .await?;
    Ok(id)
}

pub struct Rotated {
    pub session_id: Uuid,
    pub user_id: Uuid,
}

/// Swaps the refresh token in one statement, so two concurrent refreshes with
/// the same token cannot both succeed. Slides the 30-day expiry.
pub async fn rotate_session(
    db: impl PgExecutor<'_>,
    old_hash: &[u8],
    new_hash: &[u8],
) -> ApiResult<Option<Rotated>> {
    Ok(sqlx::query_as!(
        Rotated,
        r#"UPDATE user_sessions
           SET previous_token_hash = token_hash,
               token_hash = $2,
               rotated_at = now(),
               last_active_at = now(),
               expires_at = now() + make_interval(days => $3)
           WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > now()
           RETURNING id AS session_id, user_id"#,
        old_hash,
        new_hash,
        REFRESH_TOKEN_TTL_DAYS as i32
    )
    .fetch_optional(db)
    .await?)
}

pub struct ReplayedToken {
    pub session_id: Uuid,
    pub rotated_at: Option<DateTime<Utc>>,
    pub revoked: bool,
}

/// A live session whose *previous* refresh token is `hash`.
pub async fn find_by_previous_token(
    db: impl PgExecutor<'_>,
    hash: &[u8],
) -> ApiResult<Option<ReplayedToken>> {
    Ok(sqlx::query_as!(
        ReplayedToken,
        r#"SELECT id AS session_id, rotated_at, (revoked_at IS NOT NULL) AS "revoked!"
           FROM user_sessions WHERE previous_token_hash = $1"#,
        hash
    )
    .fetch_optional(db)
    .await?)
}

pub async fn revoke_session(
    db: impl PgExecutor<'_>,
    session_id: Uuid,
    reason: &str,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE user_sessions SET revoked_at = now(), revoked_reason = $2
         WHERE id = $1 AND revoked_at IS NULL",
        session_id,
        reason
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Revokes the session holding this refresh token (current or previous).
pub async fn revoke_by_token(db: impl PgExecutor<'_>, hash: &[u8], reason: &str) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE user_sessions SET revoked_at = now(), revoked_reason = $2
         WHERE (token_hash = $1 OR previous_token_hash = $1) AND revoked_at IS NULL",
        hash,
        reason
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The user's live sessions, newest activity first.
pub async fn list_sessions(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    current: Uuid,
) -> ApiResult<Vec<UserSession>> {
    Ok(sqlx::query_as!(
        UserSession,
        r#"SELECT id, device, location, last_active_at, (id = $2) AS "current!"
           FROM user_sessions
           WHERE user_id = $1 AND revoked_at IS NULL AND expires_at > now()
           ORDER BY (id = $2) DESC, last_active_at DESC"#,
        user_id,
        current
    )
    .fetch_all(db)
    .await?)
}

/// Signs out one of the user's other sessions. The current one is kept, as in
/// the web app. Only sessions owned by `user_id` are touched.
pub async fn revoke_other_session(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    current: Uuid,
    target: Uuid,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE user_sessions SET revoked_at = now(), revoked_reason = 'signed_out_by_user'
         WHERE user_id = $1 AND id = $3 AND id <> $2 AND revoked_at IS NULL",
        user_id,
        current,
        target
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Signs out every session of the user except the current one.
pub async fn revoke_all_other_sessions(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    current: Uuid,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE user_sessions SET revoked_at = now(), revoked_reason = 'signed_out_by_user'
         WHERE user_id = $1 AND id <> $2 AND revoked_at IS NULL",
        user_id,
        current
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn signups_enabled(db: impl PgExecutor<'_>) -> ApiResult<bool> {
    Ok(
        sqlx::query_scalar!("SELECT enabled FROM platform_flags WHERE key = 'new_signups'")
            .fetch_optional(db)
            .await?
            .unwrap_or(true),
    )
}
