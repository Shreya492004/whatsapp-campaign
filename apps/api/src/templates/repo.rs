use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::rules::templates::TemplateInput;
use crate::templates::MessageTemplate;
use crate::tenancy::OrgId;

pub struct Row {
    pub id: Uuid,
    pub name: String,
    pub language: String,
    pub category: String,
    pub account_id: Option<Uuid>,
    pub header_format: String,
    pub header: String,
    pub header_media_name: Option<String>,
    pub body: String,
    pub footer: String,
    pub buttons: serde_json::Value,
    pub variables: serde_json::Value,
    pub auth: Option<serde_json::Value>,
    pub status: String,
    pub rejection_reason: Option<String>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    pub provider_template_id: Option<String>,
}

impl From<Row> for MessageTemplate {
    fn from(r: Row) -> Self {
        MessageTemplate {
            id: r.id,
            name: r.name,
            language: r.language,
            category: r.category,
            account_id: r.account_id.map(|a| a.to_string()).unwrap_or_default(),
            header_format: r.header_format,
            header: r.header,
            header_media_name: r.header_media_name,
            body: r.body,
            footer: r.footer,
            buttons: serde_json::from_value(r.buttons).unwrap_or_default(),
            variables: serde_json::from_value(r.variables).unwrap_or_default(),
            auth: r.auth.and_then(|a| serde_json::from_value(a).ok()),
            status: r.status,
            rejection_reason: r.rejection_reason,
            submitted_at: r.submitted_at,
            updated_at: r.updated_at,
        }
    }
}

pub async fn list(db: impl PgExecutor<'_>, org: &OrgId) -> ApiResult<Vec<MessageTemplate>> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT id, name, language, category, account_id, header_format, header, header_media_name, body,
                footer, buttons, variables, auth, status, rejection_reason, submitted_at, updated_at,
                provider_template_id
         FROM message_templates WHERE organization_id = $1
         ORDER BY created_at DESC, id",
        org.as_uuid()
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(Into::into)
    .collect())
}

pub async fn get_row(db: impl PgExecutor<'_>, org: &OrgId, id: Uuid) -> ApiResult<Option<Row>> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT id, name, language, category, account_id, header_format, header, header_media_name, body,
                footer, buttons, variables, auth, status, rejection_reason, submitted_at, updated_at,
                provider_template_id
         FROM message_templates WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn get(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    id: Uuid,
) -> ApiResult<Option<MessageTemplate>> {
    Ok(get_row(db, org, id).await?.map(Into::into))
}

pub async fn name_taken(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    name: &str,
    language: &str,
    except: Option<Uuid>,
) -> ApiResult<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM message_templates
             WHERE organization_id = $1 AND name = $2 AND language = $3
               AND ($4::uuid IS NULL OR id <> $4)) AS "x!""#,
        org.as_uuid(),
        name,
        language,
        except
    )
    .fetch_one(db)
    .await?)
}

fn json<T: serde::Serialize>(v: &T) -> serde_json::Value {
    serde_json::to_value(v).unwrap_or_default()
}

fn conflict_on_dup(e: sqlx::Error) -> ApiError {
    match &e {
        sqlx::Error::Database(d) if d.code().as_deref() == Some("23505") => {
            ApiError::conflict("A template with this name and language already exists.")
        }
        _ => ApiError::from(e),
    }
}

/// Inserts a draft; returns its id.
pub async fn insert_draft(
    conn: &mut PgConnection,
    org: &OrgId,
    t: &TemplateInput,
    account: Option<Uuid>,
) -> ApiResult<Uuid> {
    sqlx::query_scalar!(
        "INSERT INTO message_templates
           (organization_id, name, language, category, account_id, header_format, header, header_media_name,
            body, footer, buttons, variables, auth, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 'draft')
         RETURNING id",
        org.as_uuid(),
        t.name,
        t.language,
        t.category,
        account,
        t.header_format,
        t.header,
        t.header_media_name,
        t.body,
        t.footer,
        json(&t.buttons),
        json(&t.variables),
        t.auth.as_ref().map(json)
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(conflict_on_dup)
}

/// Overwrites a draft/rejected/paused template; it becomes a draft again.
pub async fn update_draft(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    t: &TemplateInput,
    account: Option<Uuid>,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE message_templates
         SET name = $3, language = $4, category = $5, account_id = $6, header_format = $7, header = $8,
             header_media_name = $9, body = $10, footer = $11, buttons = $12, variables = $13, auth = $14,
             status = 'draft', rejection_reason = NULL, provider_template_id = NULL, updated_at = now()
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        t.name,
        t.language,
        t.category,
        account,
        t.header_format,
        t.header,
        t.header_media_name,
        t.body,
        t.footer,
        json(&t.buttons),
        json(&t.variables),
        t.auth.as_ref().map(json)
    )
    .execute(&mut *conn)
    .await
    .map_err(conflict_on_dup)?;
    Ok(())
}

pub async fn mark_submitted(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
) -> ApiResult<DateTime<Utc>> {
    Ok(sqlx::query_scalar!(
        "UPDATE message_templates
         SET status = 'pending', submitted_at = now(), updated_at = now(), rejection_reason = NULL,
             provider_template_id = NULL
         WHERE organization_id = $1 AND id = $2
         RETURNING submitted_at AS \"submitted_at!\"",
        org.as_uuid(),
        id
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn delete(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM message_templates WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Records Meta's review. Returns whether anything changed.
pub async fn set_review(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    id: Uuid,
    status: &str,
    reason: Option<&str>,
    provider_template_id: Option<&str>,
) -> ApiResult<bool> {
    Ok(sqlx::query!(
        "UPDATE message_templates
         SET status = $3, rejection_reason = $4,
             provider_template_id = COALESCE($5, provider_template_id), updated_at = now()
         WHERE organization_id = $1 AND id = $2
           AND (status IS DISTINCT FROM $3 OR rejection_reason IS DISTINCT FROM $4
                OR ($5::text IS NOT NULL AND provider_template_id IS DISTINCT FROM $5))",
        org.as_uuid(),
        id,
        status,
        reason,
        provider_template_id
    )
    .execute(db)
    .await?
    .rows_affected()
        > 0)
}

/// Pending templates that Meta knows about (they have a provider id).
pub async fn pending_with_provider(
    db: impl PgExecutor<'_>,
    org: &OrgId,
) -> ApiResult<Vec<(Uuid, Option<Uuid>, String)>> {
    Ok(sqlx::query!(
        r#"SELECT id, account_id, provider_template_id AS "provider!" FROM message_templates
           WHERE organization_id = $1 AND status = 'pending' AND provider_template_id IS NOT NULL"#,
        org.as_uuid()
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.id, r.account_id, r.provider))
    .collect())
}

pub async fn id_by_provider(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    provider: &str,
) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM message_templates WHERE organization_id = $1 AND provider_template_id = $2",
        org.as_uuid(),
        provider
    )
    .fetch_optional(db)
    .await?)
}
