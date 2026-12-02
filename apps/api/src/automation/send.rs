//! Automatic messages (keyword replies, welcome, away, chatbot lines,
//! follow-ups, the default action).
//!
//! The pipeline never calls Meta itself: it queues an `automation.send` job in
//! its own transaction, keyed by the inbound message and the rule, so a
//! replayed webhook can't queue a second reply. The job stores the message
//! (status unset) before calling Meta; a retry that finds that row knows the
//! first attempt was interrupted and marks it failed instead of sending again
//! (at most once).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::integrations::meta::{Ctx, OutboundMessage};
use crate::jobs::queue::{self, NewJob};
use crate::jobs::worker::{JobError, JobResult};
use crate::rules::inbox::{is_window_open, AUTOMATIC_AUTHOR};
use crate::state::AppState;
use crate::tenancy::OrgId;
use crate::whatsapp::repo::SendingAccount;

pub const SEND: &str = "automation.send";

/// What must still be true when a delayed message is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Guard {
    /// Send unconditionally (inside the window).
    None,
    /// No agent has written since the customer's message (default action).
    NoAgentReply,
    /// The customer hasn't written again since (follow-up).
    NoCustomerReply,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendPayload {
    pub conversation_id: Uuid,
    /// The stored message's id, chosen when queued (makes the job idempotent).
    pub message_id: Uuid,
    pub text: String,
    pub guard: Guard,
    /// When the customer's message that caused this arrived.
    pub since: DateTime<Utc>,
    /// Loop-prevention key, recorded when actually sent (e.g. "default").
    pub rule_key: Option<String>,
}

/// Queues an automatic message inside the caller's transaction.
pub async fn enqueue(
    conn: &mut PgConnection,
    org: &OrgId,
    unique: String,
    payload: SendPayload,
    run_at: Option<DateTime<Utc>>,
) -> ApiResult<()> {
    let mut job = NewJob::new(SEND, &payload)?
        .org(org)
        .unique(unique)
        .max_attempts(5);
    if let Some(at) = run_at {
        job = job.at(at);
    }
    queue::enqueue(&mut *conn, job).await?;
    Ok(())
}

/// The account to send from: the preferred one when connected, else the
/// first connected one.
pub async fn account_for(
    conn: &mut PgConnection,
    org: &OrgId,
    preferred: Option<Uuid>,
) -> ApiResult<Option<SendingAccount>> {
    if let Some(id) = preferred {
        if let Some(a) = crate::whatsapp::repo::sending_account(&mut *conn, org, id).await? {
            if a.status == "connected" {
                return Ok(Some(a));
            }
        }
    }
    match crate::whatsapp::repo::first_connected(&mut *conn, org).await? {
        Some(id) => crate::whatsapp::repo::sending_account(&mut *conn, org, id).await,
        None => Ok(None),
    }
}

/// Sends one message through Meta and returns its id.
pub async fn via_meta(
    state: &AppState,
    account: &SendingAccount,
    to: &str,
    message: &OutboundMessage,
) -> Result<String, crate::integrations::meta::MetaError> {
    let token = account
        .access_token_enc
        .as_deref()
        .and_then(|t| state.secrets.decrypt_string(t).ok())
        .unwrap_or_default();
    let ctx = Ctx {
        waba_id: &account.waba_id,
        phone_number_id: &account.phone_number_id,
        access_token: &token,
    };
    Ok(state
        .meta
        .send_message(&ctx, to, message)
        .await?
        .provider_message_id)
}

/// Recent automatic reply under this rule (loop prevention: one per contact
/// per rule per 24 hours).
pub async fn recently_sent(
    conn: &mut PgConnection,
    org: &OrgId,
    contact: Uuid,
    rule_key: &str,
) -> ApiResult<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM auto_reply_log WHERE organization_id = $1 AND contact_id = $2
             AND rule_key = $3 AND sent_at > now() - interval '1 day') AS "x!""#,
        org.as_uuid(),
        contact,
        rule_key
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn log_sent(
    conn: &mut PgConnection,
    org: &OrgId,
    contact: Uuid,
    rule_key: &str,
) -> ApiResult<()> {
    sqlx::query!(
        "INSERT INTO auto_reply_log (organization_id, contact_id, rule_key) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        org.as_uuid(),
        contact,
        rule_key
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

fn skip(reason: &str) -> JobResult {
    tracing::info!(reason, "automatic message skipped");
    Ok(())
}

/// The `automation.send` job.
pub async fn run(state: &AppState, org: &OrgId, p: SendPayload) -> JobResult {
    let mut tx = state.db.begin().await?;
    let existing = sqlx::query!(
        "SELECT status FROM messages WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        p.message_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(m) = existing {
        if m.status.is_none() {
            // Claimed by an attempt that didn't finish: Meta may have sent it.
            sqlx::query!(
                "UPDATE messages SET status = 'failed', error = 'Sending was interrupted; not retried to avoid a duplicate.'
                 WHERE organization_id = $1 AND id = $2",
                org.as_uuid(),
                p.message_id
            )
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
        }
        return Ok(());
    }
    let Some(c) = sqlx::query!(
        "SELECT c.contact_id, c.account_id, c.blocked, c.last_customer_message_at, k.phone
         FROM conversations c JOIN contacts k ON k.organization_id = c.organization_id AND k.id = c.contact_id
         WHERE c.organization_id = $1 AND c.id = $2",
        org.as_uuid(),
        p.conversation_id
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return skip("conversation deleted");
    };
    if c.blocked {
        return skip("contact blocked");
    }
    if !is_window_open(c.last_customer_message_at, Utc::now()) {
        return skip("24-hour window closed");
    }
    let ent = crate::entitlements::load(&mut tx, org).await?;
    if ent.require_active_subscription().is_err() {
        return skip("subscription inactive");
    }
    let blocked_by_guard = match p.guard {
        Guard::None => false,
        Guard::NoAgentReply => sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM messages WHERE organization_id = $1 AND conversation_id = $2
                 AND direction = 'out' AND author IS DISTINCT FROM $3 AND at >= $4) AS "x!""#,
            org.as_uuid(),
            p.conversation_id,
            AUTOMATIC_AUTHOR,
            p.since
        )
        .fetch_one(&mut *tx)
        .await?,
        Guard::NoCustomerReply => sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM messages WHERE organization_id = $1 AND conversation_id = $2
                 AND direction = 'in' AND at > $3) AS "x!""#,
            org.as_uuid(),
            p.conversation_id,
            p.since
        )
        .fetch_one(&mut *tx)
        .await?,
    };
    if blocked_by_guard {
        return skip("someone replied in the meantime");
    }
    if let Some(key) = &p.rule_key {
        if recently_sent(&mut tx, org, c.contact_id, key).await? {
            return skip("already sent in the last 24 hours");
        }
        log_sent(&mut tx, org, c.contact_id, key).await?;
    }
    let Some(account) = account_for(&mut tx, org, c.account_id).await? else {
        return skip("no connected WhatsApp number");
    };
    // Claim: the row exists (status unset) before Meta is called.
    sqlx::query!(
        "INSERT INTO messages (id, organization_id, conversation_id, direction, text, author)
         VALUES ($1, $2, $3, 'out', $4, $5)",
        p.message_id,
        org.as_uuid(),
        p.conversation_id,
        p.text,
        AUTOMATIC_AUTHOR
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE conversations SET last_message_at = now(), last_message_preview = $3 WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        p.conversation_id,
        p.text
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let outcome = via_meta(
        state,
        &account,
        &c.phone,
        &OutboundMessage::Text {
            body: p.text.clone(),
        },
    )
    .await;
    let (status, pid, error) = match outcome {
        Ok(pid) => ("sent", Some(pid), None),
        Err(e) => ("failed", None, Some(e.message)),
    };
    sqlx::query!(
        "UPDATE messages SET status = $3, provider_message_id = $4, error = $5 WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        p.message_id,
        status,
        pid,
        error
    )
    .execute(&state.db)
    .await
    .map_err(|e| JobError::Permanent(e.into()))?;
    Ok(())
}

pub fn not_connected() -> ApiError {
    ApiError::conflict("Connect a WhatsApp number first.")
}
