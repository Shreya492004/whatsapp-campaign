//! Job kinds owned by feature modules (CSV import/export, template sync,
//! campaign sending, sequences …). Each module's `dispatch` returns `None`
//! for kinds it does not own.

use crate::jobs::queue::Job;
use crate::jobs::worker::{JobError, JobResult};
use crate::state::AppState;
use crate::tenancy::job_org;

pub async fn dispatch(state: &AppState, job: &Job, kind: &str) -> JobResult {
    if let Some(org) = job_org(job) {
        let p = &job.payload;
        if let Some(r) = crate::contacts::csv_jobs::dispatch(state, &org, kind, p).await {
            return r;
        }
        if let Some(r) = crate::templates::jobs::dispatch(state, &org, kind, p).await {
            return r;
        }
        if let Some(r) = crate::campaigns::jobs::dispatch(state, &org, kind, p).await {
            return r;
        }
        if let Some(r) = crate::automation::jobs::dispatch(state, &org, kind, p).await {
            return r;
        }
    }
    Err(JobError::Permanent(anyhow::anyhow!(
        "unknown job kind {kind:?}"
    )))
}
