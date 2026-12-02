//! In-app notifications (`notify` in services/serviceUtils.ts and
//! services/notificationsService.ts). Each kind goes to certain roles; each
//! member's settings decide whether it shows in the app and whether it is
//! also emailed.

use axum::extract::State;
use axum::http::{Method, StatusCode};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{ApiJson, ApiResult};
use crate::jobs::queue::{self, NewJob};
use crate::permissions::Role;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Campaign,
    FailedMessages,
    Invitation,
    Billing,
    System,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Campaign => "campaign",
            Kind::FailedMessages => "failed_messages",
            Kind::Invitation => "invitation",
            Kind::Billing => "billing",
            Kind::System => "system",
        }
    }
}

/// `AUDIENCE`: which roles receive which kinds.
pub fn audience(kind: &str) -> &'static [Role] {
    match kind {
        "campaign" | "failed_messages" => &[Role::Owner, Role::Admin, Role::Marketer],
        "invitation" | "billing" => &[Role::Owner, Role::Admin],
        _ => &[
            Role::Owner,
            Role::Admin,
            Role::Marketer,
            Role::Agent,
            Role::Viewer,
        ],
    }
}

fn kinds_for(role: Role) -> Vec<&'static str> {
    crate::settings::NOTIFICATION_KINDS
        .into_iter()
        .filter(|k| audience(k).contains(&role))
        .collect()
}

pub async fn notify(
    conn: &mut PgConnection,
    org: &OrgId,
    kind: Kind,
    title: &str,
    body: &str,
    link: Option<&str>,
) -> ApiResult<()> {
    sqlx::query!(
        "INSERT INTO notifications (organization_id, kind, title, body, link)
         VALUES ($1, $2, $3, $4, $5)",
        org.as_uuid(),
        kind.as_str(),
        title,
        body,
        link
    )
    .execute(&mut *conn)
    .await?;
    // Email the members of the right roles who asked for it.
    let roles: Vec<String> = audience(kind.as_str())
        .iter()
        .map(|r| r.as_str().to_owned())
        .collect();
    let members = sqlx::query!(
        "SELECT u.email, m.notification_prefs FROM organization_members m JOIN users u ON u.id = m.user_id
         WHERE m.organization_id = $1 AND m.status = 'active' AND m.role = ANY($2)",
        org.as_uuid(),
        &roles
    )
    .fetch_all(&mut *conn)
    .await?;
    for m in members {
        let prefs = crate::settings::effective_prefs(&m.notification_prefs);
        if prefs[kind.as_str()]["email"].as_bool() != Some(true) {
            continue;
        }
        let mail = crate::integrations::mail::Email {
            to: m.email,
            subject: title.to_owned(),
            text: format!("{body}\n\nOpen Zenvora to see more."),
        };
        queue::enqueue(
            &mut *conn,
            NewJob::new(crate::jobs::handlers::MAIL_SEND, &mail)?
                .org(org)
                .max_attempts(5),
        )
        .await?;
    }
    Ok(())
}

pub fn routes() -> Vec<RouteDef> {
    vec![
        org(Method::GET, "/notifications", None, list),
        org(Method::POST, "/notifications/read", None, mark_read),
    ]
}

/// types/settings.ts `AppNotification` (readBy holds the caller when read).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppNotification {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub at: DateTime<Utc>,
    pub link: Option<String>,
    pub read_by: Vec<Uuid>,
}

async fn list(ctx: OrgCtx, State(s): State<AppState>) -> ApiResult<ApiJson<Vec<AppNotification>>> {
    let prefs = sqlx::query_scalar!(
        "SELECT notification_prefs FROM organization_members WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        ctx.actor.id
    )
    .fetch_one(&s.db)
    .await?;
    let prefs = crate::settings::effective_prefs(&prefs);
    let kinds: Vec<String> = kinds_for(ctx.actor.role)
        .into_iter()
        .filter(|k| prefs[*k]["inApp"].as_bool() != Some(false))
        .map(str::to_owned)
        .collect();
    let rows = sqlx::query!(
        r#"SELECT n.id, n.kind, n.title, n.body, n.created_at, n.link, r.member_id AS "read?"
           FROM notifications n
           LEFT JOIN notification_reads r ON r.organization_id = n.organization_id AND r.notification_id = n.id AND r.member_id = $2
           WHERE n.organization_id = $1 AND n.kind = ANY($3)
           ORDER BY n.created_at DESC LIMIT 200"#,
        ctx.org().as_uuid(),
        ctx.actor.id,
        &kinds
    )
    .fetch_all(&s.db)
    .await?;
    Ok(ApiJson(
        rows.into_iter()
            .map(|r| AppNotification {
                id: r.id,
                kind: r.kind,
                title: r.title,
                body: r.body,
                at: r.created_at,
                link: r.link,
                read_by: r.read.into_iter().collect(),
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
struct Ids {
    ids: Vec<Uuid>,
}

async fn mark_read(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiJson(b): ApiJson<Ids>,
) -> ApiResult<StatusCode> {
    sqlx::query!(
        "INSERT INTO notification_reads (organization_id, notification_id, member_id)
         SELECT $1, n.id, $2 FROM notifications n WHERE n.organization_id = $1 AND n.id = ANY($3)
         ON CONFLICT DO NOTHING",
        ctx.org().as_uuid(),
        ctx.actor.id,
        &b.ids
    )
    .execute(&s.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
