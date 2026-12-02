//! The sequence scheduler (`tick` in sequencesService.ts) and the
//! `sequence.send` job.
//!
//! `tick` enrols new audience members, exits contacts who opted out, left the
//! audience or replied, and advances each enrolment by elapsed time. Every
//! step it moves past gets one `sequence.send` job (unique per sequence,
//! contact and step). The job claims a `sequence_sends` row before calling
//! Meta, so a step is sent at most once.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::contacts::Contact;
use crate::error::ApiResult;
use crate::integrations::meta::OutboundMessage;
use crate::jobs::queue::{self, NewJob};
use crate::jobs::worker::JobResult;
use crate::rules::audience::{is_eligible, resolve_source};
use crate::rules::segments::{matches_groups, Groups};
use crate::rules::sequences::{advance, due_at, hold_shift_ms};
use crate::sequences::{Enrollment, Entry, Sequence, Step};
use crate::state::AppState;
use crate::tenancy::OrgId;

pub const SEND: &str = "sequence.send";
pub const TICK: &str = "sequences.tick";

pub async fn sequences(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<Sequence>> {
    let rows = sqlx::query!(
        "SELECT id, name, enabled, entry, steps, exit_on_reply, created_at, updated_at
         FROM sequences WHERE organization_id = $1 ORDER BY created_at",
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            Some(Sequence {
                id: r.id,
                name: r.name,
                enabled: r.enabled,
                entry: serde_json::from_value(r.entry).ok()?,
                steps: serde_json::from_value::<Vec<Step>>(r.steps).ok()?,
                exit_on_reply: r.exit_on_reply,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
        })
        .collect())
}

pub async fn enrollments(
    conn: &mut PgConnection,
    org: &OrgId,
    sequence: Option<Uuid>,
) -> ApiResult<Vec<Enrollment>> {
    Ok(sqlx::query_as!(
        Enrollment,
        "SELECT sequence_id, contact_id, enrolled_at, sent, shift_ms, status, exit_reason, updated_at
         FROM sequence_enrollments WHERE organization_id = $1 AND ($2::uuid IS NULL OR sequence_id = $2)
         ORDER BY enrolled_at DESC",
        org.as_uuid(),
        sequence
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// `inAudience`.
pub fn in_audience(contact: &Contact, entry: &Entry, segments: &HashMap<String, Groups>) -> bool {
    match entry {
        Entry::Tag { tag_id } => contact.tag_ids.iter().any(|t| t.to_string() == *tag_id),
        Entry::Segment { segment_id } => segments
            .get(segment_id)
            .is_some_and(|g| matches_groups(&contact.rule_view(), g)),
    }
}

async fn segment_map(conn: &mut PgConnection, org: &OrgId) -> ApiResult<HashMap<String, Groups>> {
    Ok(crate::contacts::repo::segments(&mut *conn, org)
        .await?
        .into_iter()
        .map(|s| (s.id.to_string(), s.groups))
        .collect())
}

/// Every customer message time per contact, oldest first.
async fn inbound_times(
    conn: &mut PgConnection,
    org: &OrgId,
) -> ApiResult<HashMap<Uuid, Vec<DateTime<Utc>>>> {
    let rows = sqlx::query!(
        "SELECT c.contact_id, m.at FROM messages m
         JOIN conversations c ON c.organization_id = m.organization_id AND c.id = m.conversation_id
         WHERE m.organization_id = $1 AND m.direction = 'in'
         ORDER BY m.at",
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut out: HashMap<Uuid, Vec<DateTime<Utc>>> = HashMap::new();
    for r in rows {
        out.entry(r.contact_id).or_default().push(r.at);
    }
    Ok(out)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendPayload {
    pub sequence_id: Uuid,
    pub contact_id: Uuid,
    pub step: i32,
}

/// Serializes ticks for one business for the rest of the transaction.
async fn lock(conn: &mut PgConnection, org: &OrgId) -> ApiResult<()> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtext('sequences:' || $1::text))",
        org.as_uuid().to_string()
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// `tick`, inside the caller's transaction.
pub async fn tick(conn: &mut PgConnection, org: &OrgId, now: DateTime<Utc>) -> ApiResult<()> {
    lock(conn, org).await?;
    let seqs = sequences(conn, org).await?;
    if !seqs.iter().any(|s| s.enabled) {
        return Ok(());
    }
    let contacts: HashMap<Uuid, Contact> = crate::contacts::repo::list(&mut *conn, org)
        .await?
        .into_iter()
        .map(|c| (c.id, c))
        .collect();
    let segments = segment_map(conn, org).await?;
    for seq in seqs.iter().filter(|s| s.enabled) {
        let newcomers: Vec<Uuid> = contacts
            .values()
            .filter(|c| is_eligible(&c.rule_view()) && in_audience(c, &seq.entry, &segments))
            .map(|c| c.id)
            .collect();
        sqlx::query!(
            "INSERT INTO sequence_enrollments (organization_id, sequence_id, contact_id, enrolled_at)
             SELECT $1, $2, unnest($3::uuid[]), $4
             ON CONFLICT DO NOTHING",
            org.as_uuid(),
            seq.id,
            &newcomers,
            now
        )
        .execute(&mut *conn)
        .await?;
    }
    let replies = inbound_times(conn, org).await?;
    let by_id: HashMap<Uuid, &Sequence> = seqs.iter().map(|s| (s.id, s)).collect();
    for e in enrollments(conn, org, None).await? {
        if e.status != "active" {
            continue;
        }
        // Paused sequences don't send. On resume, hold_overdue spaces out what was missed.
        let Some(seq) = by_id.get(&e.sequence_id).filter(|s| s.enabled) else {
            continue;
        };
        let Some(contact) = contacts.get(&e.contact_id) else {
            continue;
        };
        let exit = if contact.consent == "opted_out" {
            Some("opted_out")
        } else if !in_audience(contact, &seq.entry, &segments) {
            Some("left_audience")
        } else {
            None
        };
        if let Some(reason) = exit {
            set_state(conn, org, &e, e.sent, "exited", Some(reason)).await?;
            continue;
        }
        let reply_at = if seq.exit_on_reply {
            replies
                .get(&e.contact_id)
                .and_then(|t| t.iter().find(|at| **at > e.enrolled_at).copied())
        } else {
            None
        };
        let steps = seq.timings();
        let a = advance(
            e.enrolled_at,
            e.shift_ms,
            e.sent as usize,
            &steps,
            now,
            reply_at,
        );
        if a.sent == e.sent as usize && a.status == e.status {
            continue;
        }
        for step in e.sent as usize..a.sent {
            let payload = SendPayload {
                sequence_id: seq.id,
                contact_id: e.contact_id,
                step: step as i32,
            };
            let key = format!("seqsend:{}:{}:{step}", seq.id, e.contact_id);
            queue::enqueue(
                &mut *conn,
                NewJob::new(SEND, &payload)?
                    .org(org)
                    .unique(key)
                    .max_attempts(5),
            )
            .await?;
        }
        set_state(conn, org, &e, a.sent as i32, a.status, a.exit_reason).await?;
    }
    Ok(())
}

async fn set_state(
    conn: &mut PgConnection,
    org: &OrgId,
    e: &Enrollment,
    sent: i32,
    status: &str,
    exit_reason: Option<&str>,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE sequence_enrollments SET sent = $4, status = $5, exit_reason = $6, updated_at = now()
         WHERE organization_id = $1 AND sequence_id = $2 AND contact_id = $3",
        org.as_uuid(),
        e.sequence_id,
        e.contact_id,
        sent,
        status,
        exit_reason
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// `holdOverdue`: moves overdue schedules forward so the next message is due
/// at `at` and later ones keep their gaps. Returns the contacts it moved.
pub async fn hold_overdue(
    conn: &mut PgConnection,
    org: &OrgId,
    seq: &Sequence,
    at: DateTime<Utc>,
) -> ApiResult<Vec<Uuid>> {
    let steps = seq.timings();
    let mut moved = Vec::new();
    for e in enrollments(conn, org, Some(seq.id)).await? {
        if e.status != "active" || e.sent as usize >= steps.len() {
            continue;
        }
        let late = hold_shift_ms(e.enrolled_at, e.shift_ms, e.sent as usize, &steps, at);
        if late <= 0 {
            continue;
        }
        sqlx::query!(
            "UPDATE sequence_enrollments SET shift_ms = shift_ms + $4
             WHERE organization_id = $1 AND sequence_id = $2 AND contact_id = $3",
            org.as_uuid(),
            seq.id,
            e.contact_id,
            late
        )
        .execute(&mut *conn)
        .await?;
        moved.push(e.contact_id);
    }
    Ok(moved)
}

/// When an active enrolment's next step is due.
pub fn next_step_at(e: &Enrollment, seq: &Sequence) -> Option<DateTime<Utc>> {
    let steps = seq.timings();
    (e.status == "active" && (e.sent as usize) < steps.len())
        .then(|| due_at(e.enrolled_at, e.shift_ms, &steps, e.sent as usize))
}

/// The `sequences.tick` job: one business, now.
pub async fn run_tick(state: &AppState, org: &OrgId) -> JobResult {
    let mut tx = state.db.begin().await?;
    tick(&mut tx, org, Utc::now()).await?;
    tx.commit().await?;
    Ok(())
}

/// Queues a tick for every business with a running sequence (called by the
/// worker about once a minute; the per-minute key drops duplicates).
pub async fn schedule_ticks(state: &AppState) -> ApiResult<usize> {
    let orgs = crate::tenancy::orgs_with_running_sequences(&state.db).await?;
    let minute = Utc::now().timestamp() / 60;
    for org in &orgs {
        let job = NewJob::new(TICK, &serde_json::json!({}))?
            .org(org)
            .unique(format!("seqtick:{org}:{minute}"))
            .max_attempts(1);
        queue::enqueue(&state.db, job).await?;
    }
    Ok(orgs.len())
}

async fn finish(
    state: &AppState,
    org: &OrgId,
    p: &SendPayload,
    status: &str,
    pid: Option<&str>,
    error: Option<&str>,
) -> JobResult {
    sqlx::query!(
        "UPDATE sequence_sends SET status = $5, provider_message_id = $6, error = $7
         WHERE organization_id = $1 AND sequence_id = $2 AND contact_id = $3 AND step = $4",
        org.as_uuid(),
        p.sequence_id,
        p.contact_id,
        p.step,
        status,
        pid,
        error
    )
    .execute(&state.db)
    .await?;
    Ok(())
}

/// The `sequence.send` job.
pub async fn run_send(state: &AppState, org: &OrgId, p: SendPayload) -> JobResult {
    let claimed = sqlx::query_scalar!(
        "INSERT INTO sequence_sends (organization_id, sequence_id, contact_id, step) VALUES ($1, $2, $3, $4)
         ON CONFLICT DO NOTHING RETURNING step",
        org.as_uuid(),
        p.sequence_id,
        p.contact_id,
        p.step
    )
    .fetch_optional(&state.db)
    .await;
    let claimed = match claimed {
        Ok(c) => c,
        // The sequence was deleted (foreign key): nothing to send.
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if claimed.is_none() {
        // A previous attempt claimed it; if it never finished, don't risk a duplicate.
        sqlx::query!(
            "UPDATE sequence_sends SET status = 'failed', error = 'Sending was interrupted; not retried to avoid a duplicate.'
             WHERE organization_id = $1 AND sequence_id = $2 AND contact_id = $3 AND step = $4 AND status = 'sending'",
            org.as_uuid(),
            p.sequence_id,
            p.contact_id,
            p.step
        )
        .execute(&state.db)
        .await?;
        return Ok(());
    }
    let mut conn = state.db.acquire().await?;
    let seq = sequences(&mut conn, org)
        .await?
        .into_iter()
        .find(|s| s.id == p.sequence_id);
    let Some(step) = seq.as_ref().and_then(|s| s.steps.get(p.step as usize)) else {
        return finish(
            state,
            org,
            &p,
            "failed",
            None,
            Some("The sequence changed and this message no longer exists."),
        )
        .await;
    };
    let Some(contact) = crate::contacts::repo::get(&mut *conn, org, p.contact_id).await? else {
        return finish(
            state,
            org,
            &p,
            "failed",
            None,
            Some("The contact was deleted."),
        )
        .await;
    };
    if !is_eligible(&contact.rule_view()) {
        return finish(
            state,
            org,
            &p,
            "failed",
            None,
            Some("The contact hasn't opted in."),
        )
        .await;
    }
    if crate::entitlements::load(&mut conn, org)
        .await?
        .require_active_subscription()
        .is_err()
    {
        return finish(
            state,
            org,
            &p,
            "failed",
            None,
            Some("Sending is paused for your subscription."),
        )
        .await;
    }
    let template = match Uuid::parse_str(&step.template_id) {
        Ok(id) => crate::templates::repo::get(&mut *conn, org, id).await?,
        Err(_) => None,
    };
    let Some(template) = template.filter(|t| t.status == "approved") else {
        return finish(
            state,
            org,
            &p,
            "failed",
            None,
            Some("The template isn't approved."),
        )
        .await;
    };
    let account = crate::automation::send::account_for(
        &mut conn,
        org,
        Uuid::parse_str(&template.account_id).ok(),
    )
    .await?;
    let Some(account) = account else {
        return finish(
            state,
            org,
            &p,
            "failed",
            None,
            Some("No connected WhatsApp number."),
        )
        .await;
    };
    drop(conn);
    let view = contact.rule_view();
    let values: HashMap<u32, String> = template
        .variables
        .iter()
        .map(|v| (v.index, resolve_source(&view, &v.source, &v.sample)))
        .collect();
    let mut idx: Vec<u32> = values.keys().copied().collect();
    idx.sort_unstable();
    let params = idx.iter().map(|i| values[i].clone()).collect();
    let message = OutboundMessage::Template {
        name: template.name.clone(),
        language: template.language.clone(),
        params,
    };
    match crate::automation::send::via_meta(state, &account, &contact.phone, &message).await {
        Ok(pid) => finish(state, org, &p, "sent", Some(&pid), None).await,
        Err(e) => finish(state, org, &p, "failed", None, Some(&e.message)).await,
    }
}
