//! Background jobs owned by automation: automatic messages, delayed agent
//! notifications and the sequence scheduler.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use uuid::Uuid;

use crate::automation::pipeline::{notify_agent, NOTIFY};
use crate::automation::send::{self, SendPayload};
use crate::jobs::worker::{JobError, JobResult};
use crate::rules::inbox::AUTOMATIC_AUTHOR;
use crate::sequences::engine;
use crate::state::AppState;
use crate::tenancy::OrgId;

fn parse<T: for<'de> Deserialize<'de>>(
    kind: &str,
    payload: &serde_json::Value,
) -> Result<T, JobError> {
    serde_json::from_value(payload.clone())
        .map_err(|e| JobError::Permanent(anyhow::anyhow!("bad {kind} payload: {e}")))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotifyPayload {
    conversation_id: Uuid,
    since: DateTime<Utc>,
    workflow_id: Uuid,
}

/// "A conversation is unanswered for 30 minutes".
async fn run_notify(state: &AppState, org: &OrgId, p: NotifyPayload) -> JobResult {
    let mut tx = state.db.begin().await?;
    let Some(c) = sqlx::query!(
        "SELECT c.assignee_member_id, c.status, k.name FROM conversations c
         JOIN contacts k ON k.organization_id = c.organization_id AND k.id = c.contact_id
         WHERE c.organization_id = $1 AND c.id = $2",
        org.as_uuid(),
        p.conversation_id
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(());
    };
    let answered = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM messages WHERE organization_id = $1 AND conversation_id = $2
             AND direction = 'out' AND author IS DISTINCT FROM $3 AND at >= $4) AS "x!""#,
        org.as_uuid(),
        p.conversation_id,
        AUTOMATIC_AUTHOR,
        p.since
    )
    .fetch_one(&mut *tx)
    .await?;
    let wf = sqlx::query!(
        "SELECT name, enabled, config FROM workflows WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        p.workflow_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(wf) = wf.filter(|w| w.enabled) else {
        return Ok(());
    };
    if answered || c.status == "resolved" {
        return Ok(());
    }
    let email = wf.config["channel"].as_str() == Some("email");
    match c.assignee_member_id {
        Some(m) => {
            notify_agent(
                &mut tx,
                org,
                m,
                email,
                &c.name,
                "A conversation is waiting for a reply",
            )
            .await?
        }
        None => {
            crate::notifications::notify(
                &mut tx,
                org,
                crate::notifications::Kind::System,
                "An unassigned conversation is waiting for a reply",
                &format!("Conversation with {}.", c.name),
                Some("/app/inbox"),
            )
            .await?
        }
    }
    sqlx::query!(
        "INSERT INTO workflow_runs (organization_id, workflow_id, workflow_name, contact_name, result, detail)
         VALUES ($1, $2, $3, $4, 'success', 'Notified about a conversation unanswered for 30 minutes.')",
        org.as_uuid(),
        p.workflow_id,
        wf.name,
        c.name
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE workflows SET runs = runs + 1, last_run_at = now() WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        p.workflow_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Runs `kind` if this module owns it.
pub async fn dispatch(
    state: &AppState,
    org: &OrgId,
    kind: &str,
    payload: &serde_json::Value,
) -> Option<JobResult> {
    Some(match kind {
        send::SEND => match parse::<SendPayload>(kind, payload) {
            Ok(p) => send::run(state, org, p).await,
            Err(e) => Err(e),
        },
        NOTIFY => match parse::<NotifyPayload>(kind, payload) {
            Ok(p) => run_notify(state, org, p).await,
            Err(e) => Err(e),
        },
        engine::SEND => match parse::<engine::SendPayload>(kind, payload) {
            Ok(p) => engine::run_send(state, org, p).await,
            Err(e) => Err(e),
        },
        engine::TICK => engine::run_tick(state, org).await,
        _ => return None,
    })
}
