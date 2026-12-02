//! Where campaigns reference tags, fields, saved lists and templates
//! (contactUsage.ts, templatesService.remove). Only campaigns that haven't
//! finished choosing or sending to their audience count.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::ApiResult;
use crate::tenancy::OrgId;

/// Campaigns still to choose or send to their audience (`PENDING`).
const PENDING: [&str; 2] = ["scheduled", "processing"];

pub async fn tag_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    tag_id: Uuid,
) -> ApiResult<Vec<String>> {
    let names = sqlx::query_scalar!(
        "SELECT name FROM campaigns
         WHERE organization_id = $1 AND status = ANY($2) AND audience->>'type' = 'tags'
           AND audience->'tagIds' ? $3
         ORDER BY created_at",
        org.as_uuid(),
        &PENDING.map(String::from)[..],
        tag_id.to_string()
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(names
        .into_iter()
        .map(|n| format!("campaign \"{n}\""))
        .collect())
}

/// Drafts count here too: their variable map would silently go blank.
pub async fn field_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    source: &str,
) -> ApiResult<Vec<String>> {
    let names = sqlx::query_scalar!(
        "SELECT name FROM campaigns c
         WHERE organization_id = $1 AND status IN ('draft', 'scheduled', 'processing')
           AND EXISTS (SELECT 1 FROM jsonb_each_text(c.variable_map) v WHERE v.value = $2)
         ORDER BY created_at",
        org.as_uuid(),
        source
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(names
        .into_iter()
        .map(|n| format!("campaign \"{n}\""))
        .collect())
}

pub async fn segment_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    segment_id: Uuid,
) -> ApiResult<Vec<String>> {
    let names = sqlx::query_scalar!(
        "SELECT name FROM campaigns
         WHERE organization_id = $1 AND status = ANY($2) AND audience->>'type' = 'segment'
           AND audience->>'segmentId' = $3
         ORDER BY created_at",
        org.as_uuid(),
        &PENDING.map(String::from)[..],
        segment_id.to_string()
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(names
        .into_iter()
        .map(|n| format!("campaign \"{n}\""))
        .collect())
}

/// Whether a scheduled or sending campaign uses this template.
pub async fn template_in_use(
    conn: &mut PgConnection,
    org: &OrgId,
    template_id: Uuid,
) -> ApiResult<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM campaigns
             WHERE organization_id = $1 AND template_id = $2 AND status = ANY($3)) AS "x!""#,
        org.as_uuid(),
        template_id,
        &PENDING.map(String::from)[..]
    )
    .fetch_one(&mut *conn)
    .await?)
}
