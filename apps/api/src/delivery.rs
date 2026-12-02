//! What incoming Meta events do to messages and conversations.
//!
//! * `apply_status` — delivery receipts for messages we sent: campaign
//!   recipients first, then inbox messages.
//! * `receive_message` — a customer's message (the inbound pipeline).
//!
//! Both must be idempotent: the job queue may run an event twice.

use crate::error::ApiResult;
use crate::state::AppState;
use crate::tenancy::OrgId;
use crate::webhooks::meta::MetaEvent;

pub async fn apply_status(state: &AppState, org: &OrgId, event: &MetaEvent) -> ApiResult<()> {
    if crate::campaigns::engine::apply_status(state, org, event).await? {
        return Ok(());
    }
    crate::inbox::delivery::apply_status(state, org, event).await
}

pub async fn receive_message(state: &AppState, org: &OrgId, event: &MetaEvent) -> ApiResult<()> {
    crate::automation::pipeline::receive(state, org, event).await
}
