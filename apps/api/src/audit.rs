//! The per-business audit log (types/team.ts `AuditEntry`). Ported from
//! `recordAudit` / `listAudit` in services/serviceUtils.ts and
//! `settingsService.activity`.

use axum::extract::State;
use axum::http::Method;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::error::{ApiJson, ApiQuery, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::{Actor, OrgCtx, OrgId};

/// Most entries returned by one listing.
pub const LIST_LIMIT: i64 = 500;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub id: Uuid,
    pub actor: String,
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
    pub at: DateTime<Utc>,
}

/// Who did it. The name is stored as-is so history survives renames.
pub enum By<'a> {
    Member {
        id: Uuid,
        name: &'a str,
    },
    /// Background work and integrations ("System" in the web seed data).
    System,
}

impl<'a> From<&'a Actor> for By<'a> {
    fn from(actor: &'a Actor) -> Self {
        By::Member {
            id: actor.id,
            name: &actor.name,
        }
    }
}

pub async fn record(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    by: By<'_>,
    resource: &str,
    action: &str,
) -> ApiResult<()> {
    let (member_id, name) = match by {
        By::Member { id, name } => (Some(id), name),
        By::System => (None, "System"),
    };
    sqlx::query!(
        "INSERT INTO audit_log (organization_id, actor_member_id, actor_name, resource, action)
         VALUES ($1, $2, $3, $4, $5)",
        org.as_uuid(),
        member_id,
        name,
        resource,
        action
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Newest first; optionally one module's entries only.
pub async fn list(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    resource: Option<&str>,
) -> ApiResult<Vec<AuditEntry>> {
    Ok(sqlx::query_as!(
        AuditEntry,
        r#"SELECT id, actor_name AS actor, action, resource, created_at AS at
           FROM audit_log
           WHERE organization_id = $1 AND ($2::text IS NULL OR resource = $2)
           ORDER BY created_at DESC, id DESC
           LIMIT $3"#,
        org.as_uuid(),
        resource,
        LIST_LIMIT
    )
    .fetch_all(db)
    .await?)
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub resource: Option<String>,
}

/// GET /api/v1/audit-logs — `settingsService.activity`.
async fn list_handler(
    ctx: OrgCtx,
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<ListQuery>,
) -> ApiResult<ApiJson<Vec<AuditEntry>>> {
    let resource = q.resource.as_deref().filter(|r| !r.is_empty());
    Ok(ApiJson(list(&state.db, ctx.org(), resource).await?))
}

pub fn routes() -> Vec<RouteDef> {
    vec![org(
        Method::GET,
        "/audit-logs",
        Some(Permission::SettingsAudit),
        list_handler,
    )]
}
