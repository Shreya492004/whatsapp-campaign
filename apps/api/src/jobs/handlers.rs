//! Job kinds and their handlers. Every handler is idempotent.

use serde::Deserialize;

use crate::integrations::mail::Email;
use crate::jobs::queue::Job;
use crate::jobs::worker::{JobError, JobResult};
use crate::state::AppState;
use crate::tenancy::{job_org, OrgId};

pub const MAIL_SEND: &str = "mail.send";
pub const META_EVENT: &str = "meta.event";

fn payload<T: for<'de> Deserialize<'de>>(job: &Job) -> Result<T, JobError> {
    serde_json::from_value(job.payload.clone())
        .map_err(|e| JobError::Permanent(anyhow::anyhow!("bad {} payload: {e}", job.kind)))
}

fn org(job: &Job) -> Result<OrgId, JobError> {
    job_org(job)
        .ok_or_else(|| JobError::Permanent(anyhow::anyhow!("{} job has no business", job.kind)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MetaEventPayload {
    event_id: i64,
}

pub async fn dispatch(state: &AppState, job: &Job) -> JobResult {
    match job.kind.as_str() {
        // At-least-once: a crash after sending and before completing may send
        // the email twice; acceptable for notifications.
        MAIL_SEND => {
            let email: Email = payload(job)?;
            state.mailer.send(email).await.map_err(JobError::Retry)
        }
        META_EVENT => {
            let p: MetaEventPayload = payload(job)?;
            crate::webhooks::process::run(state, &org(job)?, p.event_id).await
        }
        other => crate::jobs::extra::dispatch(state, job, other).await,
    }
}
