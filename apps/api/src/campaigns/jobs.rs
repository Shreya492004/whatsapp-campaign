//! `campaign.start` (scheduled time reached) and `campaign.send` (one paced batch).

use serde::Deserialize;
use uuid::Uuid;

use crate::campaigns::engine::{run_send, run_start, SEND_JOB, START_JOB};
use crate::jobs::worker::{JobError, JobResult};
use crate::state::AppState;
use crate::tenancy::OrgId;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payload {
    campaign_id: Uuid,
}

pub async fn dispatch(
    state: &AppState,
    org: &OrgId,
    kind: &str,
    payload: &serde_json::Value,
) -> Option<JobResult> {
    if kind != SEND_JOB && kind != START_JOB {
        return None;
    }
    let p: Payload = match serde_json::from_value(payload.clone()) {
        Ok(p) => p,
        Err(e) => {
            return Some(Err(JobError::Permanent(anyhow::anyhow!(
                "bad payload: {e}"
            ))))
        }
    };
    Some(if kind == SEND_JOB {
        run_send(state, org, p.campaign_id).await
    } else {
        run_start(state, org, p.campaign_id).await
    })
}
