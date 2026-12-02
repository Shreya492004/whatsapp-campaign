use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::campaigns::{Campaign, CampaignDraft, CampaignRecipient, CampaignStats};
use crate::error::ApiResult;
use crate::rules::audience::Audience;
use crate::tenancy::OrgId;

pub struct Row {
    pub id: Uuid,
    pub name: String,
    pub account_id: Option<Uuid>,
    pub template_id: Option<Uuid>,
    pub audience: serde_json::Value,
    pub variable_map: serde_json::Value,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub timezone: String,
    pub status: String,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub excluded: i32,
}

impl Row {
    pub fn into_campaign(self, stats: CampaignStats) -> Campaign {
        Campaign {
            id: self.id,
            name: self.name,
            account_id: self.account_id.map(|a| a.to_string()).unwrap_or_default(),
            template_id: self.template_id.map(|t| t.to_string()).unwrap_or_default(),
            audience: serde_json::from_value(self.audience).unwrap_or(Audience {
                kind: "all".into(),
                tag_ids: vec![],
                segment_id: None,
            }),
            variable_map: serde_json::from_value::<BTreeMap<String, String>>(self.variable_map)
                .unwrap_or_default(),
            scheduled_at: self.scheduled_at,
            timezone: self.timezone,
            status: self.status,
            created_by: self.created_by,
            created_at: self.created_at,
            started_at: self.started_at,
            completed_at: self.completed_at,
            stats: CampaignStats {
                excluded: self.excluded as i64,
                ..stats
            },
        }
    }
}

pub async fn rows(db: impl PgExecutor<'_>, org: &OrgId) -> ApiResult<Vec<Row>> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT id, name, account_id, template_id, audience, variable_map, scheduled_at, timezone, status,
                created_by, created_at, started_at, completed_at, excluded
         FROM campaigns WHERE organization_id = $1 ORDER BY created_at DESC, id",
        org.as_uuid()
    )
    .fetch_all(db)
    .await?)
}

pub async fn row(db: impl PgExecutor<'_>, org: &OrgId, id: Uuid) -> ApiResult<Option<Row>> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT id, name, account_id, template_id, audience, variable_map, scheduled_at, timezone, status,
                created_by, created_at, started_at, completed_at, excluded
         FROM campaigns WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn row_for_update(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
) -> ApiResult<Option<Row>> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT id, name, account_id, template_id, audience, variable_map, scheduled_at, timezone, status,
                created_by, created_at, started_at, completed_at, excluded
         FROM campaigns WHERE organization_id = $1 AND id = $2 FOR UPDATE",
        org.as_uuid(),
        id
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// Stats per campaign, from its recipients (`computeStats`).
pub async fn stats(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    only: Option<Uuid>,
) -> ApiResult<HashMap<Uuid, CampaignStats>> {
    let rows = sqlx::query!(
        r#"SELECT campaign_id,
                  count(*) AS "total!",
                  count(*) FILTER (WHERE status IN ('queued', 'sending')) AS "queued!",
                  count(*) FILTER (WHERE status IN ('sent', 'delivered', 'read')) AS "sent!",
                  count(*) FILTER (WHERE status IN ('delivered', 'read')) AS "delivered!",
                  count(*) FILTER (WHERE status = 'read') AS "read!",
                  count(*) FILTER (WHERE status = 'failed') AS "failed!",
                  count(*) FILTER (WHERE replied_at IS NOT NULL) AS "replied!"
           FROM campaign_recipients
           WHERE organization_id = $1 AND ($2::uuid IS NULL OR campaign_id = $2)
           GROUP BY campaign_id"#,
        org.as_uuid(),
        only
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            (
                r.campaign_id,
                CampaignStats {
                    total: r.total,
                    queued: r.queued,
                    sent: r.sent,
                    delivered: r.delivered,
                    read: r.read,
                    failed: r.failed,
                    replied: r.replied,
                    excluded: 0,
                },
            )
        })
        .collect())
}

pub async fn get(db: &sqlx::PgPool, org: &OrgId, id: Uuid) -> ApiResult<Option<Campaign>> {
    let Some(r) = row(db, org, id).await? else {
        return Ok(None);
    };
    let s = stats(db, org, Some(id))
        .await?
        .remove(&id)
        .unwrap_or_default();
    Ok(Some(r.into_campaign(s)))
}

pub async fn recipients(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    campaign: Uuid,
) -> ApiResult<Vec<CampaignRecipient>> {
    Ok(sqlx::query!(
        "SELECT campaign_id, contact_id, name, phone, status, error, updated_at
         FROM campaign_recipients WHERE organization_id = $1 AND campaign_id = $2
         ORDER BY name, id",
        org.as_uuid(),
        campaign
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| CampaignRecipient {
        campaign_id: r.campaign_id,
        contact_id: r.contact_id.map(|c| c.to_string()).unwrap_or_default(),
        name: r.name,
        phone: r.phone,
        // `sending` is internal; the web app knows it as still queued.
        status: if r.status == "sending" {
            "queued".into()
        } else {
            r.status
        },
        error: r.error,
        updated_at: r.updated_at,
    })
    .collect())
}

fn json<T: serde::Serialize>(v: &T) -> serde_json::Value {
    serde_json::to_value(v).unwrap_or_default()
}

pub async fn insert_draft(
    conn: &mut PgConnection,
    org: &OrgId,
    d: &CampaignDraft,
    account: Option<Uuid>,
    template: Option<Uuid>,
    created_by: &str,
    timezone: &str,
) -> ApiResult<Uuid> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO campaigns (organization_id, name, account_id, template_id, audience, variable_map, created_by, timezone)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        org.as_uuid(),
        d.name.trim(),
        account,
        template,
        json(&d.audience),
        json(&d.variable_map),
        created_by,
        timezone
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn update_draft(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    d: &CampaignDraft,
    account: Option<Uuid>,
    template: Option<Uuid>,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE campaigns SET name = $3, account_id = $4, template_id = $5, audience = $6, variable_map = $7
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        d.name.trim(),
        account,
        template,
        json(&d.audience),
        json(&d.variable_map)
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn set_status(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    status: &str,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE campaigns SET status = $3,
                completed_at = CASE WHEN $3 IN ('completed', 'failed', 'cancelled') THEN COALESCE(completed_at, now()) ELSE completed_at END
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        status
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn delete(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM campaigns WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}
