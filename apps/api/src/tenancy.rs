//! Tenant isolation.
//!
//! [`OrgId`] is the only way to name a business in repository code, and it
//! can only be produced here:
//! * [`OrgCtx`] — the request extractor that verifies the access token, the
//!   session and the caller's membership of the `X-Org-Id` business;
//! * [`create_organization`] — registration, which inserts a brand-new
//!   business inside the caller's transaction;
//! * [`resolve_invitation`] — a public invitation link, whose secret id is
//!   the credential;
//! * [`resolve_phone_number_id`] / [`resolve_waba_phone`] — signature-verified
//!   Meta webhooks;
//! * [`job_org`] — a queued job, which was itself enqueued with an `OrgId`.
//!
//! `OrgId` deliberately implements no `Deserialize`, `FromStr`, `From<Uuid>`
//! or `sqlx::Decode`, so it cannot be built from a request body, a path
//! parameter or a query row. Every tenant repository function takes
//! `&OrgId` and filters by it.
//!
//! `users` and `user_sessions` are not tenant data (a person can belong to
//! several businesses), so their repository functions take a user id instead.

use std::fmt;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use serde::{Serialize, Serializer};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::app::ORG_ID_HEADER;
use crate::auth::tokens;
use crate::error::{ApiError, ApiResult};
use crate::permissions::{has_permission, Permission, Role};
use crate::state::AppState;

/// A business (organization) id that has been checked against the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OrgId(Uuid);

impl OrgId {
    pub fn as_uuid(&self) -> Uuid {
        self.0
    }

    /// Test-only escape hatch for in-crate repository tests.
    #[cfg(test)]
    pub(crate) fn for_tests(id: Uuid) -> Self {
        Self(id)
    }
}

impl fmt::Display for OrgId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Serialize for OrgId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

/// types/team.ts `Actor`: the signed-in member of the active business.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Actor {
    /// The membership id (`Member.id`), not the user id.
    pub id: Uuid,
    pub name: String,
    pub role: Role,
}

/// The permission a route requires, attached by the route table
/// (`routes::org`) and checked by [`OrgCtx`] before the request body is read.
#[derive(Debug, Clone, Copy)]
pub struct RequiredPermission(pub Option<Permission>);

/// An authenticated member acting inside one business.
#[derive(Debug, Clone)]
pub struct OrgCtx {
    pub org: OrgId,
    pub actor: Actor,
    pub user_id: Uuid,
    pub session_id: Uuid,
}

impl OrgCtx {
    pub fn org(&self) -> &OrgId {
        &self.org
    }

    pub fn can(&self, permission: Permission) -> bool {
        has_permission(self.actor.role, permission)
    }

    /// `requirePermission` from serviceUtils.ts.
    pub fn require(&self, permission: Permission) -> ApiResult<()> {
        if self.can(permission) {
            Ok(())
        } else {
            Err(forbidden_permission())
        }
    }
}

pub fn forbidden_permission() -> ApiError {
    ApiError::forbidden("You don't have permission to do that.")
}

pub fn deactivated() -> ApiError {
    ApiError::forbidden("Your access to this organization was deactivated. Contact your admin.")
        .with_code("member_deactivated")
}

pub fn not_a_member() -> ApiError {
    ApiError::forbidden("You don't have access to this organization.").with_code("not_a_member")
}

fn org_header(parts: &Parts) -> ApiResult<Uuid> {
    let raw = parts.headers.get(&ORG_ID_HEADER).ok_or_else(|| {
        ApiError::bad_request("Choose an organization first.").with_code("org_required")
    })?;
    raw.to_str()
        .ok()
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
        .ok_or_else(|| {
            ApiError::bad_request("The organization id is invalid.").with_code("org_invalid")
        })
}

impl FromRequestParts<AppState> for OrgCtx {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> ApiResult<Self> {
        if let Some(ctx) = parts.extensions.get::<OrgCtx>() {
            return Ok(ctx.clone());
        }
        // Fail closed: a handler using OrgCtx must be registered through the
        // route table, which states the permission it needs.
        let required = parts
            .extensions
            .get::<RequiredPermission>()
            .copied()
            .ok_or_else(|| {
                tracing::error!(path = %parts.uri.path(), "OrgCtx used on a route that is not in the route table");
                ApiError::internal()
            })?;

        let claims = tokens::verify_bearer(parts, &state.tokens)?;
        let org_id = org_header(parts)?;

        let row = sqlx::query!(
            r#"SELECT u.name AS user_name,
                      m.id AS "member_id?", m.role AS "role?", m.status AS "status?"
               FROM user_sessions s
               JOIN users u ON u.id = s.user_id
               LEFT JOIN organization_members m
                      ON m.user_id = u.id AND m.organization_id = $3
               WHERE s.id = $1 AND s.user_id = $2
                 AND s.revoked_at IS NULL AND s.expires_at > now()"#,
            claims.sid,
            claims.sub,
            org_id
        )
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(tokens::session_ended)?;

        let (Some(member_id), Some(role), Some(status)) = (row.member_id, row.role, row.status)
        else {
            return Err(not_a_member());
        };
        if status != "active" {
            return Err(deactivated());
        }
        let role: Role = role.parse().map_err(ApiError::from)?;

        let ctx = OrgCtx {
            org: OrgId(org_id),
            actor: Actor {
                id: member_id,
                name: row.user_name,
                role,
            },
            user_id: claims.sub,
            session_id: claims.sid,
        };
        if let Some(permission) = required.0 {
            ctx.require(permission)?;
        }
        parts.extensions.insert(ctx.clone());
        Ok(ctx)
    }
}

/// The business an invitation link belongs to. Holding the link (a random
/// 122-bit id sent to the invitee) is the proof of access, so this is the
/// third sanctioned `OrgId` source, used only by the public invitation pages.
pub async fn resolve_invitation(
    db: impl sqlx::PgExecutor<'_>,
    invitation_id: Uuid,
) -> ApiResult<Option<OrgId>> {
    Ok(sqlx::query_scalar!(
        "SELECT organization_id FROM invitations WHERE id = $1",
        invitation_id
    )
    .fetch_optional(db)
    .await?
    .map(OrgId))
}

/// The business that connected this Meta phone number id. Used only for
/// signature-verified webhooks (fourth sanctioned source).
pub async fn resolve_phone_number_id(
    db: impl sqlx::PgExecutor<'_>,
    phone_number_id: &str,
) -> ApiResult<Option<OrgId>> {
    Ok(sqlx::query_scalar!(
        "SELECT organization_id FROM whatsapp_accounts WHERE phone_number_id = $1",
        phone_number_id
    )
    .fetch_optional(db)
    .await?
    .map(OrgId))
}

/// Same, for events that name the WABA and display number instead.
pub async fn resolve_waba_phone(
    db: impl sqlx::PgExecutor<'_>,
    waba_id: &str,
    phone_e164: &str,
) -> ApiResult<Option<OrgId>> {
    Ok(sqlx::query_scalar!(
        "SELECT organization_id FROM whatsapp_accounts WHERE waba_id = $1 AND phone_e164 = $2",
        waba_id,
        phone_e164
    )
    .fetch_optional(db)
    .await?
    .map(OrgId))
}

/// The business whose template Meta reviewed (signature-verified webhook).
pub async fn resolve_template(
    db: impl sqlx::PgExecutor<'_>,
    provider_template_id: &str,
) -> ApiResult<Option<OrgId>> {
    Ok(sqlx::query_scalar!(
        "SELECT organization_id FROM message_templates WHERE provider_template_id = $1",
        provider_template_id
    )
    .fetch_optional(db)
    .await?
    .map(OrgId))
}

/// The business a queued job belongs to. Jobs are only enqueued with an
/// `OrgId` (see `jobs::queue::NewJob::org`), so the stored id was already
/// checked when the job was created (fifth sanctioned source).
pub fn job_org(job: &crate::jobs::queue::Job) -> Option<OrgId> {
    job.organization_id.map(OrgId)
}

/// Business profile fields captured at sign-up.
pub struct NewOrganization<'a> {
    pub name: &'a str,
    pub email: &'a str,
    pub phone: &'a str,
    pub timezone: &'a str,
}

/// Inserts a new business and returns its id. The only `OrgId` source other
/// than [`OrgCtx`]; used by registration inside its transaction.
pub async fn create_organization(
    tx: &mut PgConnection,
    input: NewOrganization<'_>,
) -> ApiResult<OrgId> {
    let id = sqlx::query_scalar!(
        "INSERT INTO organizations (name, email, phone, timezone)
         VALUES ($1, $2, $3, $4) RETURNING id",
        input.name,
        input.email,
        input.phone,
        input.timezone
    )
    .fetch_one(&mut *tx)
    .await?;
    Ok(OrgId(id))
}

/// Businesses with a running drip sequence, for the periodic scheduler
/// (sixth sanctioned source: the scheduler only acts on each business's own
/// rows through the `OrgId` it gets here).
pub async fn orgs_with_running_sequences(db: impl sqlx::PgExecutor<'_>) -> ApiResult<Vec<OrgId>> {
    Ok(
        sqlx::query_scalar!("SELECT DISTINCT organization_id FROM sequences WHERE enabled")
            .fetch_all(db)
            .await?
            .into_iter()
            .map(OrgId)
            .collect(),
    )
}

/// The business that started a payment checkout (signature-verified payment
/// webhook; seventh sanctioned source).
pub async fn resolve_checkout(
    db: impl sqlx::PgExecutor<'_>,
    provider_ref: &str,
) -> ApiResult<Option<OrgId>> {
    Ok(sqlx::query_scalar!(
        "SELECT organization_id FROM payment_checkouts WHERE provider_ref = $1",
        provider_ref
    )
    .fetch_optional(db)
    .await?
    .map(OrgId))
}
