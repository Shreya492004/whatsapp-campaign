//! Delivery receipts for messages sent from the inbox. Statuses only move
//! forward (sent → delivered → read); a failure counts only before delivery.

use crate::error::ApiResult;
use crate::state::AppState;
use crate::tenancy::OrgId;
use crate::webhooks::meta::MetaEvent;

pub async fn apply_status(state: &AppState, org: &OrgId, event: &MetaEvent) -> ApiResult<()> {
    let MetaEvent::Status {
        wamid,
        status,
        error_code,
        error_title,
        ..
    } = event
    else {
        return Ok(());
    };
    let error = (status == "failed").then(|| match (error_code, error_title) {
        (Some(c), Some(t)) => format!("{c} · {t}"),
        (Some(c), None) => c.clone(),
        (None, Some(t)) => t.clone(),
        (None, None) => "Meta could not deliver this message.".into(),
    });
    sqlx::query!(
        "UPDATE messages SET status = $3, error = COALESCE($4, error)
         WHERE organization_id = $1 AND provider_message_id = $2 AND direction = 'out'
           AND CASE $3
                 WHEN 'delivered' THEN status IN ('sent')
                 WHEN 'read' THEN status IN ('sent', 'delivered')
                 WHEN 'failed' THEN status IN ('sent')
                 ELSE false
               END",
        org.as_uuid(),
        wamid,
        status,
        error
    )
    .execute(&state.db)
    .await?;
    Ok(())
}
