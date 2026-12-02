//! services/sequencesService.ts on the server, with the same messages.

use std::collections::HashMap;

use chrono::Utc;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit;
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::rules::sequences::step_offset_ms;
use crate::sequences::engine::{self, enrollments, next_step_at, sequences, tick};
use crate::sequences::{
    Enrollment, EnrollmentRow, Entry, Sequence, SequenceDraft, SequenceRow, SequenceStats,
    StepStats, MAX_STEPS,
};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

const DAY_MS: i64 = 86_400_000;

fn not_found() -> ApiError {
    ApiError::not_found("Sequence not found.")
}

fn stats(seq: &Sequence, all: &[Enrollment]) -> SequenceStats {
    let mine: Vec<&Enrollment> = all.iter().filter(|e| e.sequence_id == seq.id).collect();
    let count = |f: &dyn Fn(&Enrollment) -> bool| mine.iter().filter(|e| f(e)).count() as i64;
    SequenceStats {
        enrolled: mine.len() as i64,
        active: count(&|e| e.status == "active"),
        completed: count(&|e| e.status == "completed"),
        exited: count(&|e| e.status == "exited"),
        steps: (0..seq.steps.len() as i32)
            .map(|i| StepStats {
                sent: count(&|e| e.sent > i),
                waiting: count(&|e| e.status == "active" && e.sent == i),
            })
            .collect(),
    }
}

async fn ticked(state: &AppState, org: &OrgId) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    tick(&mut tx, org, Utc::now()).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn list(state: &AppState, ctx: &OrgCtx) -> ApiResult<Vec<SequenceRow>> {
    ticked(state, ctx.org()).await?;
    let mut conn = state.db.acquire().await?;
    let all = enrollments(&mut conn, ctx.org(), None).await?;
    Ok(sequences(&mut conn, ctx.org())
        .await?
        .into_iter()
        .map(|s| SequenceRow {
            stats: stats(&s, &all),
            sequence: s,
        })
        .collect())
}

pub async fn get(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
) -> ApiResult<(SequenceRow, Vec<EnrollmentRow>)> {
    ticked(state, ctx.org()).await?;
    let mut conn = state.db.acquire().await?;
    let seq = sequences(&mut conn, ctx.org())
        .await?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(not_found)?;
    let mine = enrollments(&mut conn, ctx.org(), Some(id)).await?;
    let names: HashMap<Uuid, String> = sqlx::query!(
        "SELECT id, name FROM contacts WHERE organization_id = $1 AND id = ANY($2)",
        ctx.org().as_uuid(),
        &mine.iter().map(|e| e.contact_id).collect::<Vec<_>>()
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|r| (r.id, r.name))
    .collect();
    let rows = mine
        .iter()
        .map(|e| EnrollmentRow {
            contact_name: names
                .get(&e.contact_id)
                .cloned()
                .unwrap_or_else(|| "Deleted contact".into()),
            next_step_at: next_step_at(e, &seq),
            enrollment: e.clone(),
        })
        .collect();
    Ok((
        SequenceRow {
            stats: stats(&seq, &mine),
            sequence: seq,
        },
        rows,
    ))
}

async fn validate(conn: &mut PgConnection, org: &OrgId, draft: &SequenceDraft) -> ApiResult<()> {
    if draft.name.trim().is_empty() {
        return Err(ApiError::validation("Give the sequence a name."));
    }
    match &draft.entry {
        Entry::Tag { tag_id } => {
            let tags = crate::contacts::repo::tags(&mut *conn, org).await?;
            if !tags.iter().any(|t| t.id.to_string() == *tag_id) {
                return Err(ApiError::validation("Choose the tag that enrols contacts."));
            }
        }
        Entry::Segment { segment_id } => {
            let segments = crate::contacts::repo::segments(&mut *conn, org).await?;
            if !segments.iter().any(|s| s.id.to_string() == *segment_id) {
                return Err(ApiError::validation(
                    "Choose the list that enrols contacts.",
                ));
            }
        }
    }
    if draft.steps.is_empty() {
        return Err(ApiError::validation("Add at least one message."));
    }
    if draft.steps.len() > MAX_STEPS {
        return Err(ApiError::validation(format!(
            "A sequence can have at most {MAX_STEPS} messages."
        )));
    }
    let timings: Vec<_> = draft
        .steps
        .iter()
        .map(|s| crate::rules::sequences::StepTiming {
            delay: s.delay,
            unit: s.unit.clone(),
        })
        .collect();
    for (i, s) in draft.steps.iter().enumerate() {
        let n = i + 1;
        let template = match Uuid::parse_str(&s.template_id) {
            Ok(id) => crate::templates::repo::get(&mut *conn, org, id).await?,
            Err(_) => None,
        };
        let Some(template) = template else {
            return Err(ApiError::validation(format!(
                "Message {n}: choose a template."
            )));
        };
        if template.status != "approved" {
            return Err(ApiError::validation(format!(
                "Message {n}: \"{}\" isn't approved, so it can't be sent.",
                template.name
            )));
        }
        if !matches!(s.unit.as_str(), "minutes" | "hours" | "days") {
            return Err(ApiError::validation(format!(
                "Message {n}: choose minutes, hours or days."
            )));
        }
        if s.delay < 0 {
            return Err(ApiError::validation(format!(
                "Message {n}: the wait must be a whole number, 0 or more."
            )));
        }
        if i > 0 && s.delay == 0 {
            return Err(ApiError::validation(format!(
                "Message {n}: wait at least 1 minute after the previous message."
            )));
        }
        if s.delay > 525_600 || step_offset_ms(&timings, i) > 365 * DAY_MS {
            return Err(ApiError::validation("A sequence can last at most a year."));
        }
    }
    Ok(())
}

fn json<T: serde::Serialize>(v: &T) -> serde_json::Value {
    serde_json::to_value(v).unwrap_or_default()
}

pub async fn save(
    state: &AppState,
    ctx: &OrgCtx,
    draft: SequenceDraft,
    id: Option<Uuid>,
) -> ApiResult<Sequence> {
    let mut tx = state.db.begin().await?;
    validate(&mut tx, ctx.org(), &draft).await?;
    let name = draft.name.trim().to_owned();
    let saved_id = match id {
        Some(id) => {
            // Count what was due under the old schedule before it changes.
            tick(&mut tx, ctx.org(), Utc::now()).await?;
            let exists = sequences(&mut tx, ctx.org()).await?.iter().any(|s| s.id == id);
            if !exists {
                return Err(not_found());
            }
            // Removing steps can't un-send messages; clamp progress so nobody points past the end.
            let len = draft.steps.len() as i32;
            sqlx::query!(
                "UPDATE sequence_enrollments SET sent = $3, status = 'completed', updated_at = now()
                 WHERE organization_id = $1 AND sequence_id = $2 AND status = 'active' AND sent >= $3",
                ctx.org().as_uuid(),
                id,
                len
            )
            .execute(&mut *tx)
            .await?;
            sqlx::query!(
                "UPDATE sequences SET name = $3, entry = $4, steps = $5, exit_on_reply = $6, updated_at = now()
                 WHERE organization_id = $1 AND id = $2",
                ctx.org().as_uuid(),
                id,
                name,
                json(&draft.entry),
                json(&draft.steps),
                draft.exit_on_reply
            )
            .execute(&mut *tx)
            .await?;
            id
        }
        None => sqlx::query_scalar!(
            "INSERT INTO sequences (organization_id, name, entry, steps, exit_on_reply) VALUES ($1, $2, $3, $4, $5)
             RETURNING id",
            ctx.org().as_uuid(),
            name,
            json(&draft.entry),
            json(&draft.steps),
            draft.exit_on_reply
        )
        .fetch_one(&mut *tx)
        .await?,
    };
    let saved = sequences(&mut tx, ctx.org())
        .await?
        .into_iter()
        .find(|s| s.id == saved_id)
        .ok_or_else(not_found)?;
    // Shorter waits must not release several messages at once.
    if saved.enabled {
        engine::hold_overdue(&mut tx, ctx.org(), &saved, Utc::now()).await?;
    }
    let line = format!(
        "{} sequence \"{name}\"",
        if id.is_some() { "updated" } else { "created" }
    );
    audit::record(&mut *tx, ctx.org(), (&ctx.actor).into(), "campaigns", &line).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Returns how many contacts who waited through a pause got their next message now.
pub async fn set_enabled(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    enabled: bool,
) -> ApiResult<i64> {
    let mut tx = state.db.begin().await?;
    let seq = sequences(&mut tx, ctx.org())
        .await?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(not_found)?;
    if seq.enabled == enabled {
        return Ok(0);
    }
    let now = Utc::now();
    if enabled {
        entitlements::load(&mut tx, ctx.org())
            .await?
            .require_active_subscription()?;
        let draft = SequenceDraft {
            name: seq.name.clone(),
            entry: seq.entry.clone(),
            steps: seq.steps.clone(),
            exit_on_reply: seq.exit_on_reply,
        };
        validate(&mut tx, ctx.org(), &draft).await?;
    } else {
        // Messages due before the pause still count as sent.
        tick(&mut tx, ctx.org(), now).await?;
    }
    sqlx::query!(
        "UPDATE sequences SET enabled = $3, updated_at = now() WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        enabled
    )
    .execute(&mut *tx)
    .await?;
    let line = format!(
        "{} sequence \"{}\"",
        if enabled { "started" } else { "paused" },
        seq.name
    );
    audit::record(&mut *tx, ctx.org(), (&ctx.actor).into(), "campaigns", &line).await?;
    if !enabled {
        tx.commit().await?;
        return Ok(0);
    }
    let seq = Sequence {
        enabled: true,
        ..seq
    };
    let moved = engine::hold_overdue(&mut tx, ctx.org(), &seq, now).await?;
    let progress = |list: &[Enrollment]| -> HashMap<Uuid, i32> {
        list.iter().map(|e| (e.contact_id, e.sent)).collect()
    };
    let before = progress(&enrollments(&mut tx, ctx.org(), Some(id)).await?);
    tick(&mut tx, ctx.org(), now).await?;
    let after = progress(&enrollments(&mut tx, ctx.org(), Some(id)).await?);
    tx.commit().await?;
    Ok(moved
        .iter()
        .filter(|c| after.get(c).copied().unwrap_or(0) > before.get(c).copied().unwrap_or(0))
        .count() as i64)
}

pub async fn remove(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let name = sqlx::query_scalar!(
        "DELETE FROM sequences WHERE organization_id = $1 AND id = $2 RETURNING name",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(not_found)?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "campaigns",
        &format!("deleted sequence \"{name}\""),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
