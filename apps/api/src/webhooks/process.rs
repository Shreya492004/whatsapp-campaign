//! Processing of stored Meta events (the `meta.event` job). Each branch is
//! idempotent: replaying an event leaves the same state.

use crate::error::ApiResult;
use crate::jobs::worker::{JobError, JobResult};
use crate::state::AppState;
use crate::tenancy::OrgId;
use crate::webhooks::meta::MetaEvent;
use crate::whatsapp::repo as accounts;

fn quality_rating(event: &str) -> Option<&'static str> {
    match event {
        "UPGRADE" | "UNFLAGGED" => Some("high"),
        "FLAGGED" => Some("medium"),
        "DOWNGRADE" => Some("low"),
        _ => None,
    }
}

fn limit_label(tier: &str) -> Option<&'static str> {
    match tier {
        "TIER_250" => Some("250 business-initiated / 24h"),
        "TIER_1K" => Some("1K business-initiated / 24h"),
        "TIER_10K" => Some("10K business-initiated / 24h"),
        "TIER_100K" => Some("100K business-initiated / 24h"),
        "TIER_UNLIMITED" => Some("Unlimited business-initiated / 24h"),
        _ => None,
    }
}

async fn apply(state: &AppState, org: &OrgId, event: &MetaEvent) -> ApiResult<()> {
    match event {
        MetaEvent::TemplateStatus {
            provider_template_id,
            event,
            reason,
        } => {
            let id = crate::templates::repo::id_by_provider(&state.db, org, provider_template_id)
                .await?;
            let status = crate::templates::service::status_from_meta(event);
            if let (Some(id), Some(status)) = (id, status) {
                let reason = (status == "rejected" || status == "paused").then(|| {
                    reason
                        .clone()
                        .unwrap_or_else(|| "Meta did not give a reason.".into())
                });
                crate::templates::repo::set_review(
                    &state.db,
                    org,
                    id,
                    status,
                    reason.as_deref(),
                    None,
                )
                .await?;
            }
            Ok(())
        }
        MetaEvent::Status {
            phone_number_id, ..
        } => {
            accounts::touch_webhook(&state.db, org, phone_number_id).await?;
            crate::delivery::apply_status(state, org, event).await
        }
        MetaEvent::Message {
            phone_number_id, ..
        } => {
            accounts::touch_webhook(&state.db, org, phone_number_id).await?;
            crate::delivery::receive_message(state, org, event).await
        }
        MetaEvent::Quality {
            waba_id,
            display_phone_number,
            event,
            current_limit,
        } => {
            let pnid = sqlx::query_scalar!(
                "SELECT phone_number_id FROM whatsapp_accounts
                 WHERE organization_id = $1 AND waba_id = $2
                   AND phone_e164 = '+' || ltrim($3, '+')",
                org.as_uuid(),
                waba_id,
                display_phone_number
            )
            .fetch_optional(&state.db)
            .await?;
            if let Some(pnid) = pnid {
                accounts::set_quality(
                    &state.db,
                    org,
                    &pnid,
                    quality_rating(event),
                    current_limit.as_deref().and_then(limit_label),
                )
                .await?;
                accounts::touch_webhook(&state.db, org, &pnid).await?;
            }
            Ok(())
        }
    }
}

/// The `meta.event` job.
pub async fn run(state: &AppState, org: &OrgId, event_id: i64) -> JobResult {
    let row = sqlx::query!(
        "SELECT payload, processed_at FROM webhook_events
         WHERE id = $1 AND organization_id = $2",
        event_id,
        org.as_uuid()
    )
    .fetch_optional(&state.db)
    .await?;
    let Some(row) = row else {
        return Err(JobError::Permanent(anyhow::anyhow!(
            "webhook event {event_id} not found"
        )));
    };
    if row.processed_at.is_some() {
        return Ok(());
    }
    let event: MetaEvent = serde_json::from_value(row.payload)
        .map_err(|e| JobError::Permanent(anyhow::anyhow!("bad stored event: {e}")))?;
    apply(state, org, &event).await?;
    sqlx::query!(
        "UPDATE webhook_events SET processed_at = now() WHERE id = $1",
        event_id
    )
    .execute(&state.db)
    .await?;
    Ok(())
}
