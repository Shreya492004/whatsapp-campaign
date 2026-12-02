//! `templates.submit`: sends a pending template to Meta for review.
//! Idempotent: a template that already has Meta's id is left alone.

use serde::Deserialize;
use uuid::Uuid;

use crate::integrations::meta::{Ctx, TemplateSubmission};
use crate::jobs::worker::{JobError, JobResult};
use crate::state::AppState;
use crate::templates::repo;
use crate::templates::service::status_from_meta;
use crate::tenancy::OrgId;
use crate::whatsapp::repo as accounts;

pub const SUBMIT_JOB: &str = "templates.submit";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payload {
    template_id: Uuid,
}

async fn reject(state: &AppState, org: &OrgId, id: Uuid, reason: &str) -> JobResult {
    repo::set_review(&state.db, org, id, "rejected", Some(reason), None).await?;
    Ok(())
}

pub async fn submit(state: &AppState, org: &OrgId, id: Uuid) -> JobResult {
    let Some(t) = repo::get_row(&state.db, org, id).await? else {
        return Ok(()); // deleted meanwhile
    };
    if t.status != "pending" || t.provider_template_id.is_some() {
        return Ok(());
    }
    let sending = match t.account_id {
        Some(a) => accounts::sending_account(&state.db, org, a).await?,
        None => None,
    };
    let Some(sending) = sending else {
        return reject(
            state,
            org,
            id,
            "The WhatsApp number for this template is no longer connected.",
        )
        .await;
    };
    let token = sending
        .access_token_enc
        .as_deref()
        .and_then(|t| state.secrets.decrypt_string(t).ok())
        .unwrap_or_default();
    let template: crate::templates::MessageTemplate = t.into();
    let submission = TemplateSubmission {
        name: template.name.clone(),
        language: template.language.clone(),
        category: template.category.clone(),
        body: template.body.clone(),
        header: (template.header_format == "text").then(|| template.header.clone()),
        footer: (!template.footer.is_empty()).then(|| template.footer.clone()),
        buttons: template.buttons.iter().map(|b| b.text.clone()).collect(),
    };
    let ctx = Ctx {
        waba_id: &sending.waba_id,
        phone_number_id: &sending.phone_number_id,
        access_token: &token,
    };
    match state.meta.submit_template(&ctx, &submission).await {
        Ok(review) => {
            let status = status_from_meta(&review.status).unwrap_or("pending");
            repo::set_review(
                &state.db,
                org,
                id,
                status,
                review.rejection_reason.as_deref(),
                Some(&review.provider_template_id),
            )
            .await?;
            Ok(())
        }
        Err(e) if e.retryable => Err(JobError::Retry(e.into())),
        Err(e) => reject(state, org, id, &e.message).await,
    }
}

pub async fn dispatch(
    state: &AppState,
    org: &OrgId,
    kind: &str,
    payload: &serde_json::Value,
) -> Option<JobResult> {
    if kind != SUBMIT_JOB {
        return None;
    }
    Some(match serde_json::from_value::<Payload>(payload.clone()) {
        Ok(p) => submit(state, org, p.template_id).await,
        Err(e) => Err(JobError::Permanent(anyhow::anyhow!("bad payload: {e}"))),
    })
}
