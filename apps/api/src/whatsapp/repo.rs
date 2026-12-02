use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::tenancy::OrgId;
use crate::whatsapp::{ConnectionError, WhatsAppAccount};

struct Row {
    id: Uuid,
    business_name: String,
    display_name: String,
    phone_number: String,
    waba_id: String,
    phone_number_id: String,
    status: String,
    verification: String,
    quality: String,
    messaging_limit: String,
    is_default: bool,
    connected_at: chrono::DateTime<chrono::Utc>,
    connected_by: String,
    last_webhook_at: Option<chrono::DateTime<chrono::Utc>>,
    error: Option<serde_json::Value>,
}

impl From<Row> for WhatsAppAccount {
    fn from(r: Row) -> Self {
        WhatsAppAccount {
            id: r.id,
            business_name: r.business_name,
            display_name: r.display_name,
            phone_number: r.phone_number,
            waba_id: r.waba_id,
            phone_number_id: r.phone_number_id,
            status: r.status,
            verification: r.verification,
            quality: r.quality,
            messaging_limit: r.messaging_limit,
            is_default: r.is_default,
            connected_at: r.connected_at,
            connected_by: r.connected_by,
            last_webhook_at: r.last_webhook_at,
            error: r
                .error
                .and_then(|e| serde_json::from_value::<ConnectionError>(e).ok()),
        }
    }
}

pub async fn list(db: impl PgExecutor<'_>, org: &OrgId) -> ApiResult<Vec<WhatsAppAccount>> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT id, business_name, display_name, phone_number, waba_id, phone_number_id, status,
                verification, quality, messaging_limit, is_default, connected_at, connected_by,
                last_webhook_at, error
         FROM whatsapp_accounts WHERE organization_id = $1
         ORDER BY connected_at, id",
        org.as_uuid()
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(Into::into)
    .collect())
}

pub async fn find_for_update(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
) -> ApiResult<Option<WhatsAppAccount>> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT id, business_name, display_name, phone_number, waba_id, phone_number_id, status,
                verification, quality, messaging_limit, is_default, connected_at, connected_by,
                last_webhook_at, error
         FROM whatsapp_accounts WHERE organization_id = $1 AND id = $2
         FOR UPDATE",
        org.as_uuid(),
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    .map(Into::into))
}

pub async fn count(conn: &mut PgConnection, org: &OrgId) -> ApiResult<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM whatsapp_accounts WHERE organization_id = $1"#,
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn phone_taken(conn: &mut PgConnection, org: &OrgId, e164: &str) -> ApiResult<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM whatsapp_accounts
            WHERE organization_id = $1 AND phone_e164 = $2) AS "x!""#,
        org.as_uuid(),
        e164
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn has_default(conn: &mut PgConnection, org: &OrgId) -> ApiResult<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM whatsapp_accounts
            WHERE organization_id = $1 AND is_default) AS "x!""#,
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub struct NewAccount<'a> {
    pub business_name: &'a str,
    pub display_name: &'a str,
    pub phone_number: &'a str,
    pub phone_e164: &'a str,
    pub waba_id: &'a str,
    pub phone_number_id: &'a str,
    pub verification: &'a str,
    pub quality: &'a str,
    pub messaging_limit: &'a str,
    pub send_rate_per_sec: i32,
    pub is_default: bool,
    pub connected_by: &'a str,
    pub access_token_enc: &'a [u8],
}

/// Inserts the account. A phone number id already connected (to any
/// business) becomes `Ok(None)`.
pub async fn insert(
    conn: &mut PgConnection,
    org: &OrgId,
    a: NewAccount<'_>,
) -> ApiResult<Option<WhatsAppAccount>> {
    Ok(sqlx::query_as!(
        Row,
        "INSERT INTO whatsapp_accounts
           (organization_id, business_name, display_name, phone_number, phone_e164, waba_id,
            phone_number_id, status, verification, quality, messaging_limit, send_rate_per_sec,
            is_default, connected_by, last_webhook_at, access_token_enc)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'connected', $8, $9, $10, $11, $12, $13, now(), $14)
         ON CONFLICT (phone_number_id) DO NOTHING
         RETURNING id, business_name, display_name, phone_number, waba_id, phone_number_id, status,
                   verification, quality, messaging_limit, is_default, connected_at, connected_by,
                   last_webhook_at, error",
        org.as_uuid(),
        a.business_name,
        a.display_name,
        a.phone_number,
        a.phone_e164,
        a.waba_id,
        a.phone_number_id,
        a.verification,
        a.quality,
        a.messaging_limit,
        a.send_rate_per_sec,
        a.is_default,
        a.connected_by,
        a.access_token_enc
    )
    .fetch_optional(&mut *conn)
    .await?
    .map(Into::into))
}

pub async fn mark_connected(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    access_token_enc: Option<&[u8]>,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE whatsapp_accounts
         SET status = 'connected', error = NULL, last_webhook_at = now(),
             access_token_enc = COALESCE($3, access_token_enc)
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        access_token_enc
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn set_default(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<()> {
    // Clear first so the one-default index never sees two.
    sqlx::query!(
        "UPDATE whatsapp_accounts SET is_default = false WHERE organization_id = $1 AND is_default",
        org.as_uuid()
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE whatsapp_accounts SET is_default = true WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn delete(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM whatsapp_accounts WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The first working account, oldest first (the next default sender).
pub async fn first_connected(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM whatsapp_accounts
         WHERE organization_id = $1 AND status = 'connected'
         ORDER BY connected_at, id LIMIT 1",
        org.as_uuid()
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// What sending needs: Meta ids, the decrypted token comes from the caller.
pub struct SendingAccount {
    pub id: Uuid,
    pub waba_id: String,
    pub phone_number_id: String,
    pub status: String,
    pub send_rate_per_sec: i32,
    pub access_token_enc: Option<Vec<u8>>,
}

pub async fn sending_account(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    id: Uuid,
) -> ApiResult<Option<SendingAccount>> {
    Ok(sqlx::query_as!(
        SendingAccount,
        "SELECT id, waba_id, phone_number_id, status, send_rate_per_sec, access_token_enc
         FROM whatsapp_accounts WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .fetch_optional(db)
    .await?)
}

/// Records that Meta reached us for this number (webhook heartbeat).
pub async fn touch_webhook(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    phone_number_id: &str,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE whatsapp_accounts SET last_webhook_at = now()
         WHERE organization_id = $1 AND phone_number_id = $2",
        org.as_uuid(),
        phone_number_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_quality(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    phone_number_id: &str,
    quality: Option<&str>,
    messaging_limit: Option<&str>,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE whatsapp_accounts
         SET quality = COALESCE($3, quality), messaging_limit = COALESCE($4, messaging_limit)
         WHERE organization_id = $1 AND phone_number_id = $2",
        org.as_uuid(),
        phone_number_id,
        quality,
        messaging_limit
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Meta reported a token or account problem: the number stops sending.
pub async fn set_error(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    id: Uuid,
    error: &ConnectionError,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE whatsapp_accounts SET status = 'error', error = $3
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        serde_json::to_value(error).unwrap_or_default()
    )
    .execute(db)
    .await?;
    Ok(())
}
