//! Sending. Replaces the web demo's simulated engine (campaignEngine.ts) with
//! the real flow:
//!
//! * `start` resolves the audience with the shared rules, keeps only opted-in
//!   contacts, and writes one recipient row per contact (unique per campaign,
//!   so nobody is queued twice) with its template values resolved.
//! * The `campaign.send` job sends in batches. Each batch reserves the
//!   number's send window (`whatsapp_accounts.next_send_at`, locked row), so
//!   every campaign on the same number together stays within its rate.
//! * A recipient is marked `sending` (committed) before Meta is called. If the
//!   worker dies mid-call the outcome is unknown; such recipients are marked
//!   failed rather than resent, so a customer never gets the message twice.
//! * Delivery, read and failure come only from Meta's status webhooks.

use std::collections::HashMap;

use chrono::{Duration, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::campaigns::repo;
use crate::contacts::repo as contacts;
use crate::error::{ApiError, ApiResult};
use crate::integrations::meta::{Ctx, OutboundMessage};
use crate::jobs::queue::{self, NewJob};
use crate::jobs::worker::JobResult;
use crate::notifications::{self, Kind};
use crate::rules::audience::{is_eligible, resolve_audience, resolve_source, Audience};
use crate::rules::segments::Groups;
use crate::rules::templates::placeholders_in;
use crate::state::AppState;
use crate::tenancy::OrgId;
use crate::webhooks::meta::MetaEvent;

pub const SEND_JOB: &str = "campaign.send";
pub const START_JOB: &str = "campaign.start";
/// A `sending` recipient older than this is treated as interrupted.
const SENDING_STALE_SECS: i64 = 300;

pub struct Resolved {
    /// (contact id, name, phone, rule view) of every opted-in match.
    pub eligible: Vec<(Uuid, String, String, crate::rules::segments::RuleContact)>,
    pub matched: usize,
}

/// `resolveAudience` + `isEligible` against this business's contacts.
pub async fn resolve(
    conn: &mut sqlx::PgConnection,
    org: &OrgId,
    audience: &Audience,
) -> ApiResult<Resolved> {
    let all = contacts::list(&mut *conn, org).await?;
    let views: Vec<_> = all.iter().map(|c| c.rule_view()).collect();
    let segments: HashMap<String, Groups> = contacts::segments(&mut *conn, org)
        .await?
        .into_iter()
        .map(|s| (s.id.to_string(), s.groups))
        .collect();
    let idx = resolve_audience(audience, &views, &segments);
    let eligible = idx
        .iter()
        .filter(|&&i| is_eligible(&views[i]))
        .map(|&i| {
            (
                all[i].id,
                all[i].name.clone(),
                all[i].phone.clone(),
                views[i].clone(),
            )
        })
        .collect();
    Ok(Resolved {
        eligible,
        matched: idx.len(),
    })
}

/// Starts sending now: recipients, status, first send job. Inside the
/// caller's transaction.
pub async fn start(tx: &mut sqlx::PgConnection, org: &OrgId, campaign_id: Uuid) -> ApiResult<()> {
    let c = repo::row_for_update(tx, org, campaign_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Campaign not found."))?;
    let audience: Audience =
        serde_json::from_value(c.audience).map_err(|e| ApiError::from(anyhow::anyhow!(e)))?;
    let variable_map: HashMap<String, String> =
        serde_json::from_value(c.variable_map).unwrap_or_default();
    let body = match c.template_id {
        Some(t) => crate::templates::repo::get(&mut *tx, org, t)
            .await?
            .map(|t| t.body)
            .unwrap_or_default(),
        None => String::new(),
    };
    let mut indexes: Vec<u32> = placeholders_in(&body);
    indexes.sort_unstable();
    indexes.dedup();

    let r = resolve(tx, org, &audience).await?;
    for (contact_id, name, phone, view) in &r.eligible {
        let params: Vec<String> = indexes
            .iter()
            .map(|i| {
                variable_map
                    .get(&i.to_string())
                    .map(|source| resolve_source(view, source, "—"))
                    .unwrap_or_else(|| "—".into())
            })
            .collect();
        sqlx::query!(
            "INSERT INTO campaign_recipients (organization_id, campaign_id, contact_id, name, phone, params)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (organization_id, campaign_id, contact_id) DO NOTHING",
            org.as_uuid(),
            campaign_id,
            contact_id,
            name,
            phone,
            json!(params)
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query!(
        "UPDATE campaigns SET status = 'processing', started_at = COALESCE(started_at, now()), excluded = $3
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        campaign_id,
        (r.matched - r.eligible.len()) as i32
    )
    .execute(&mut *tx)
    .await?;
    enqueue_send(tx, org, campaign_id, None).await
}

pub async fn enqueue_send(
    tx: impl sqlx::PgExecutor<'_>,
    org: &OrgId,
    campaign_id: Uuid,
    at: Option<chrono::DateTime<Utc>>,
) -> ApiResult<()> {
    let job = NewJob::new(SEND_JOB, &json!({ "campaignId": campaign_id }))?
        .org(org)
        .unique(format!("campaign-send:{campaign_id}:{}", Uuid::new_v4()))
        .max_attempts(10);
    let job = match at {
        Some(t) => job.at(t),
        None => job,
    };
    queue::enqueue(tx, job).await?;
    Ok(())
}

/// The scheduled-time job: starts the campaign if it is still scheduled.
pub async fn run_start(state: &AppState, org: &OrgId, campaign_id: Uuid) -> JobResult {
    let mut tx = state.db.begin().await?;
    let Some(c) = repo::row_for_update(&mut tx, org, campaign_id).await? else {
        return Ok(());
    };
    if c.status != "scheduled" {
        return Ok(()); // cancelled or already started
    }
    start(&mut tx, org, campaign_id).await?;
    tx.commit().await?;
    Ok(())
}

struct Claimed {
    id: Uuid,
    phone: String,
    params: serde_json::Value,
}

async fn fail_campaign(
    state: &AppState,
    org: &OrgId,
    campaign_id: Uuid,
    reason: &str,
) -> JobResult {
    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "UPDATE campaign_recipients SET status = 'failed', error = $3, failed_at = now(), updated_at = now()
         WHERE organization_id = $1 AND campaign_id = $2 AND status = 'queued'",
        org.as_uuid(),
        campaign_id,
        reason
    )
    .execute(&mut *tx)
    .await?;
    repo::set_status(&mut tx, org, campaign_id, "failed").await?;
    tx.commit().await?;
    Ok(())
}

/// One batch of the `campaign.send` job.
pub async fn run_send(state: &AppState, org: &OrgId, campaign_id: Uuid) -> JobResult {
    let Some(c) = repo::row(&state.db, org, campaign_id).await? else {
        return Ok(());
    };
    if c.status != "processing" {
        return Ok(()); // paused, cancelled, finished: stop here
    }

    // Interrupted sends: outcome unknown, so never resend.
    sqlx::query!(
        "UPDATE campaign_recipients
         SET status = 'failed', failed_at = now(), updated_at = now(),
             error = 'Delivery status unknown after an interruption; not resent to avoid a duplicate.'
         WHERE organization_id = $1 AND campaign_id = $2 AND status = 'sending'
           AND sending_at < now() - make_interval(secs => $3)",
        org.as_uuid(),
        campaign_id,
        SENDING_STALE_SECS as f64
    )
    .execute(&state.db)
    .await?;

    let template = match c.template_id {
        Some(t) => crate::templates::repo::get(&state.db, org, t).await?,
        None => None,
    };
    let Some(template) = template else {
        return fail_campaign(state, org, campaign_id, "The template was deleted.").await;
    };
    let Some(account_id) = c.account_id else {
        return fail_campaign(
            state,
            org,
            campaign_id,
            "The WhatsApp number was disconnected.",
        )
        .await;
    };

    // Reserve this number's next send window and claim a batch.
    let mut tx = state.db.begin().await?;
    let acct = sqlx::query!(
        "SELECT status, send_rate_per_sec, next_send_at, waba_id, phone_number_id, access_token_enc
         FROM whatsapp_accounts WHERE organization_id = $1 AND id = $2 FOR UPDATE",
        org.as_uuid(),
        account_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(acct) = acct else {
        drop(tx);
        return fail_campaign(
            state,
            org,
            campaign_id,
            "The WhatsApp number was disconnected.",
        )
        .await;
    };
    if acct.status != "connected" {
        // Wait for a reconnect instead of failing everyone.
        tx.commit().await?;
        enqueue_send(
            &state.db,
            org,
            campaign_id,
            Some(Utc::now() + Duration::seconds(60)),
        )
        .await?;
        return Ok(());
    }
    let now = Utc::now();
    if acct.next_send_at > now {
        tx.commit().await?;
        enqueue_send(&state.db, org, campaign_id, Some(acct.next_send_at)).await?;
        return Ok(());
    }
    let batch = sqlx::query_as!(
        Claimed,
        "UPDATE campaign_recipients SET status = 'sending', sending_at = now(), updated_at = now()
         WHERE id IN (
           SELECT id FROM campaign_recipients
           WHERE organization_id = $1 AND campaign_id = $2 AND status = 'queued'
           ORDER BY id LIMIT $3 FOR UPDATE SKIP LOCKED)
         RETURNING id, phone, params",
        org.as_uuid(),
        campaign_id,
        acct.send_rate_per_sec as i64
    )
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE whatsapp_accounts SET next_send_at = now() + interval '1 second'
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        account_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let token = acct
        .access_token_enc
        .as_deref()
        .and_then(|t| state.secrets.decrypt_string(t).ok())
        .unwrap_or_default();
    let ctx = Ctx {
        waba_id: &acct.waba_id,
        phone_number_id: &acct.phone_number_id,
        access_token: &token,
    };
    for r in batch {
        let params: Vec<String> = serde_json::from_value(r.params).unwrap_or_default();
        let message = OutboundMessage::Template {
            name: template.name.clone(),
            language: template.language.clone(),
            params,
        };
        match state.meta.send_message(&ctx, &r.phone, &message).await {
            Ok(sent) => {
                sqlx::query!(
                    "UPDATE campaign_recipients
                     SET status = 'sent', provider_message_id = $3, sent_at = now(), updated_at = now()
                     WHERE organization_id = $1 AND id = $2 AND status = 'sending'",
                    org.as_uuid(),
                    r.id,
                    sent.provider_message_id
                )
                .execute(&state.db)
                .await?;
            }
            Err(e) if e.retryable => {
                // Meta did not take it: safe to try again in a later batch.
                sqlx::query!(
                    "UPDATE campaign_recipients SET status = 'queued', sending_at = NULL, updated_at = now()
                     WHERE organization_id = $1 AND id = $2 AND status = 'sending'",
                    org.as_uuid(),
                    r.id
                )
                .execute(&state.db)
                .await?;
            }
            Err(e) => {
                sqlx::query!(
                    "UPDATE campaign_recipients
                     SET status = 'failed', error = $3, failed_at = now(), updated_at = now()
                     WHERE organization_id = $1 AND id = $2 AND status = 'sending'",
                    org.as_uuid(),
                    r.id,
                    format!("{} · {}", e.code, e.message)
                )
                .execute(&state.db)
                .await?;
            }
        }
    }

    let left = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM campaign_recipients
           WHERE organization_id = $1 AND campaign_id = $2 AND status IN ('queued', 'sending')"#,
        org.as_uuid(),
        campaign_id
    )
    .fetch_one(&state.db)
    .await?;
    if left > 0 {
        enqueue_send(
            &state.db,
            org,
            campaign_id,
            Some(Utc::now() + Duration::seconds(1)),
        )
        .await?;
    } else {
        complete(state, org, campaign_id).await?;
    }
    Ok(())
}

/// Everyone has been sent to (or failed): the campaign is completed.
async fn complete(state: &AppState, org: &OrgId, campaign_id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let Some(c) = repo::row_for_update(&mut tx, org, campaign_id).await? else {
        return Ok(());
    };
    if c.status != "processing" {
        return Ok(());
    }
    repo::set_status(&mut tx, org, campaign_id, "completed").await?;
    let s = repo::stats(&mut *tx, org, Some(campaign_id))
        .await?
        .remove(&campaign_id)
        .unwrap_or_default();
    let (kind, title) = if s.failed > 0 {
        (Kind::FailedMessages, "Campaign finished with failures")
    } else {
        (Kind::Campaign, "Campaign completed")
    };
    notifications::notify(
        &mut tx,
        org,
        kind,
        title,
        &format!(
            "\"{}\": {} delivered, {} failed of {}.",
            c.name, s.delivered, s.failed, s.total
        ),
        Some(&format!("/app/campaigns/{campaign_id}")),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

fn rank(status: &str) -> i32 {
    match status {
        "queued" | "sending" => 0,
        "sent" => 1,
        "delivered" => 2,
        "read" => 3,
        _ => -1,
    }
}

/// A Meta status webhook for a campaign message. Statuses only move forward
/// (sent → delivered → read); a failure counts only before delivery.
pub async fn apply_status(state: &AppState, org: &OrgId, event: &MetaEvent) -> ApiResult<bool> {
    let MetaEvent::Status {
        wamid,
        status,
        timestamp,
        error_code,
        error_title,
        ..
    } = event
    else {
        return Ok(false);
    };
    let Some(current) = sqlx::query!(
        "SELECT id, status FROM campaign_recipients WHERE organization_id = $1 AND provider_message_id = $2",
        org.as_uuid(),
        wamid
    )
    .fetch_optional(&state.db)
    .await?
    else {
        return Ok(false);
    };
    let at = chrono::DateTime::from_timestamp(*timestamp, 0).unwrap_or_else(Utc::now);
    let apply = match status.as_str() {
        "failed" => rank(&current.status) <= 1,
        s => rank(s) > rank(&current.status),
    };
    if !apply {
        return Ok(true);
    }
    let error = (status == "failed").then(|| match (error_code, error_title) {
        (Some(c), Some(t)) => format!("{c} · {t}"),
        (Some(c), None) => c.clone(),
        (None, Some(t)) => t.clone(),
        (None, None) => "Meta could not deliver this message.".into(),
    });
    sqlx::query!(
        "UPDATE campaign_recipients SET status = $3, error = $4, updated_at = $5,
                delivered_at = CASE WHEN $3 IN ('delivered', 'read') THEN COALESCE(delivered_at, $5) ELSE delivered_at END,
                read_at = CASE WHEN $3 = 'read' THEN $5 ELSE read_at END,
                failed_at = CASE WHEN $3 = 'failed' THEN $5 ELSE failed_at END
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        current.id,
        status,
        error,
        at
    )
    .execute(&state.db)
    .await?;
    Ok(true)
}
