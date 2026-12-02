//! CSV import and export as background jobs.
//!
//! The browser previews a file (`preview_import`), then submits the rows;
//! the `contacts.import` job re-validates every row on the server, creates the
//! contacts and tags in one transaction, and records the result. Exports run
//! as `contacts.export` and keep the CSV until it is downloaded. The web
//! service polls both until they finish.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit;
use crate::contacts::repo::{self, NewContact};
use crate::contacts::ImportRow;
use crate::entitlements::{self, CsvExport};
use crate::error::{ApiError, ApiResult};
use crate::jobs::queue::{self, NewJob};
use crate::jobs::worker::{JobError, JobResult};
use crate::rules::csv;
use crate::rules::phone::{is_valid_email, is_valid_phone, normalize_email, normalize_phone};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

pub const IMPORT_JOB: &str = "contacts.import";
pub const EXPORT_JOB: &str = "contacts.export";
/// Rows in a "limited" plan export (`EXPORT_LIMIT_ROWS`).
pub const EXPORT_LIMIT_ROWS: usize = 100;
const MAX_IMPORT_ROWS: usize = 50_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRequest {
    pub rows: Vec<ImportRow>,
    pub consent_source: String,
    #[serde(default)]
    pub file_bytes: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStatus {
    pub id: Uuid,
    /// queued | running | done | failed
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub csv: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunRef {
    run_id: Uuid,
}

pub async fn start_import(
    state: &AppState,
    ctx: &OrgCtx,
    req: ImportRequest,
) -> ApiResult<RunStatus> {
    if req.rows.len() > MAX_IMPORT_ROWS {
        return Err(ApiError::validation(format!(
            "Import at most {MAX_IMPORT_ROWS} rows at a time."
        )));
    }
    let source = req.consent_source.trim();
    if source.is_empty() {
        return Err(ApiError::validation(
            "Say where these contacts gave consent.",
        ));
    }
    let mut tx = state.db.begin().await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO contact_imports (organization_id, rows, consent_source, file_bytes, actor_member_id, actor_name)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
        ctx.org().as_uuid(),
        serde_json::to_value(&req.rows).unwrap_or_default(),
        source,
        req.file_bytes.max(0),
        ctx.actor.id,
        ctx.actor.name
    )
    .fetch_one(&mut *tx)
    .await?;
    let job = NewJob::new(IMPORT_JOB, &RunRef { run_id: id })?
        .org(ctx.org())
        .unique(format!("contacts-import:{id}"))
        .max_attempts(3);
    queue::enqueue(&mut *tx, job).await?;
    tx.commit().await?;
    Ok(RunStatus {
        id,
        status: "queued".into(),
        created: None,
        skipped: None,
        csv: None,
        truncated: None,
        error: None,
    })
}

pub async fn import_status(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<RunStatus> {
    let r = sqlx::query!(
        "SELECT status, created_count, skipped_count, error FROM contact_imports
         WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("This import no longer exists."))?;
    Ok(RunStatus {
        id,
        status: r.status,
        created: r.created_count.map(i64::from),
        skipped: r.skipped_count.map(i64::from),
        csv: None,
        truncated: None,
        error: r.error,
    })
}

/// The `contacts.import` job. Everything happens in one transaction, so a
/// retry after a crash starts from scratch and a finished run is skipped.
pub async fn run_import(state: &AppState, org: &OrgId, run_id: Uuid) -> JobResult {
    let mut tx = state.db.begin().await?;
    let run = sqlx::query!(
        "SELECT status, rows, consent_source, file_bytes, actor_member_id, actor_name
         FROM contact_imports WHERE organization_id = $1 AND id = $2 FOR UPDATE",
        org.as_uuid(),
        run_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| JobError::Permanent(anyhow::anyhow!("import {run_id} not found")))?;
    if run.status == "done" {
        return Ok(());
    }
    let rows: Vec<ImportRow> = serde_json::from_value(run.rows)
        .map_err(|e| JobError::Permanent(anyhow::anyhow!("bad import rows: {e}")))?;

    let created = import_rows(&mut tx, org, &rows, &run.consent_source).await?;
    sqlx::query!(
        "UPDATE organizations SET storage_used_bytes = storage_used_bytes + $2 WHERE id = $1",
        org.as_uuid(),
        run.file_bytes
    )
    .execute(&mut *tx)
    .await?;
    let by = match run.actor_member_id {
        Some(id) => audit::By::Member {
            id,
            name: &run.actor_name,
        },
        None => audit::By::System,
    };
    audit::record(
        &mut *tx,
        org,
        by,
        "contacts",
        &format!("imported {created} contacts from CSV"),
    )
    .await?;
    sqlx::query!(
        "UPDATE contact_imports SET status = 'done', created_count = $3, skipped_count = $4, finished_at = now()
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        run_id,
        created as i32,
        (rows.len() - created) as i32
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// `importRows`, re-validating on the server (the browser's preview is only a
/// convenience). Returns how many contacts were created.
async fn import_rows(
    tx: &mut PgConnection,
    org: &OrgId,
    rows: &[ImportRow],
    consent_source: &str,
) -> ApiResult<usize> {
    let ent = entitlements::lock(tx, org).await?;
    let mut tags: HashMap<String, Uuid> = repo::tags(&mut *tx, org)
        .await?
        .into_iter()
        .map(|t| (t.name.to_lowercase(), t.id))
        .collect();
    let tag_limit = ent.plan.limits.tags;
    let mut seen = HashSet::new();
    let mut created = 0;
    let now = chrono::Utc::now();
    for row in rows {
        let name = row.name.trim();
        let phone = normalize_phone(&row.phone);
        let email = row.email.trim();
        if name.is_empty()
            || !is_valid_phone(&row.phone)
            || !seen.insert(phone.clone())
            || (!email.is_empty() && !is_valid_email(email))
        {
            continue;
        }
        let mut tag_ids = Vec::new();
        for tag_name in &row.tags {
            let key = tag_name.trim().to_lowercase();
            if key.is_empty() {
                continue;
            }
            let id = match tags.get(&key) {
                Some(id) => Some(*id),
                None if tag_limit.is_none_or(|l| (tags.len() as i64) < l) => {
                    let tag = repo::insert_tag(tx, org, tag_name.trim()).await?;
                    tags.insert(key, tag.id);
                    Some(tag.id)
                }
                None => None,
            };
            tag_ids.extend(id);
        }
        let email = (!email.is_empty()).then(|| normalize_email(email));
        let inserted = repo::insert(
            tx,
            org,
            NewContact {
                name,
                phone: &phone,
                email: email.as_deref(),
                fields: &HashMap::new(),
                consent: "opted_in",
                consent_source: Some(consent_source),
                consent_at: Some(now),
                opted_out_at: None,
            },
        )
        .await?;
        // An existing contact with this number is skipped, not overwritten.
        if let Some(id) = inserted {
            repo::set_tags(tx, org, id, &tag_ids).await?;
            created += 1;
        }
    }
    Ok(created)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub contact_ids: Vec<Uuid>,
}

pub async fn start_export(
    state: &AppState,
    ctx: &OrgCtx,
    req: ExportRequest,
) -> ApiResult<RunStatus> {
    let mut tx = state.db.begin().await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO contact_exports (organization_id, contact_ids, actor_member_id, actor_name)
         VALUES ($1, $2, $3, $4) RETURNING id",
        ctx.org().as_uuid(),
        serde_json::to_value(&req.contact_ids).unwrap_or_default(),
        ctx.actor.id,
        ctx.actor.name
    )
    .fetch_one(&mut *tx)
    .await?;
    let job = NewJob::new(EXPORT_JOB, &RunRef { run_id: id })?
        .org(ctx.org())
        .unique(format!("contacts-export:{id}"))
        .max_attempts(3);
    queue::enqueue(&mut *tx, job).await?;
    tx.commit().await?;
    Ok(RunStatus {
        id,
        status: "queued".into(),
        created: None,
        skipped: None,
        csv: None,
        truncated: None,
        error: None,
    })
}

pub async fn export_status(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<RunStatus> {
    let r = sqlx::query!(
        "SELECT status, csv, truncated, error FROM contact_exports WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("This export no longer exists."))?;
    Ok(RunStatus {
        id,
        status: r.status,
        created: None,
        skipped: None,
        csv: r.csv,
        truncated: r.truncated,
        error: r.error,
    })
}

/// The `contacts.export` job (`exportCsv`).
pub async fn run_export(state: &AppState, org: &OrgId, run_id: Uuid) -> JobResult {
    let mut tx = state.db.begin().await?;
    let run = sqlx::query!(
        "SELECT status, contact_ids, actor_member_id, actor_name FROM contact_exports
         WHERE organization_id = $1 AND id = $2 FOR UPDATE",
        org.as_uuid(),
        run_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| JobError::Permanent(anyhow::anyhow!("export {run_id} not found")))?;
    if run.status == "done" {
        return Ok(());
    }
    let ids: Vec<Uuid> = serde_json::from_value(run.contact_ids).unwrap_or_default();
    let ent = entitlements::load(&mut tx, org).await?;
    let contacts = repo::by_ids(&mut *tx, org, &ids).await?;
    let limited = ent.plan.features.csv_export == CsvExport::Limited;
    let rows: Vec<_> = if limited {
        contacts.iter().take(EXPORT_LIMIT_ROWS).collect()
    } else {
        contacts.iter().collect()
    };
    let tag_names: HashMap<Uuid, String> = repo::tags(&mut *tx, org)
        .await?
        .into_iter()
        .map(|t| (t.id, t.name))
        .collect();
    let field_keys: Vec<String> = repo::custom_fields(&mut *tx, org)
        .await?
        .into_iter()
        .map(|f| f.key)
        .collect();
    let ts = |t: Option<chrono::DateTime<chrono::Utc>>| {
        t.map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
            .unwrap_or_default()
    };
    let mut header: Vec<String> = [
        "name",
        "phone",
        "email",
        "tags",
        "consent",
        "consent_source",
        "consent_at",
        "opted_out_at",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    header.extend(field_keys.iter().cloned());
    header.push("created_at".into());
    let body: Vec<Vec<String>> = rows
        .iter()
        .map(|c| {
            let mut r = vec![
                c.name.clone(),
                c.phone.clone(),
                c.email.clone().unwrap_or_default(),
                c.tag_ids
                    .iter()
                    .map(|t| tag_names.get(t).cloned().unwrap_or_default())
                    .collect::<Vec<_>>()
                    .join(";"),
                c.consent.clone(),
                c.consent_source.clone().unwrap_or_default(),
                ts(c.consent_at),
                ts(c.opted_out_at),
            ];
            r.extend(
                field_keys
                    .iter()
                    .map(|k| c.fields.get(k).cloned().unwrap_or_default()),
            );
            r.push(ts(Some(c.created_at)));
            r
        })
        .collect();
    let csv_text = csv::to_csv(&header, &body);
    let by = match run.actor_member_id {
        Some(id) => audit::By::Member {
            id,
            name: &run.actor_name,
        },
        None => audit::By::System,
    };
    audit::record(
        &mut *tx,
        org,
        by,
        "contacts",
        &format!("exported {} contacts to CSV", rows.len()),
    )
    .await?;
    sqlx::query!(
        "UPDATE contact_exports SET status = 'done', csv = $3, row_count = $4, truncated = $5, finished_at = now()
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        run_id,
        csv_text,
        rows.len() as i32,
        rows.len() < ids.len()
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Job dispatch for this module.
pub async fn dispatch(
    state: &AppState,
    org: &OrgId,
    kind: &str,
    payload: &serde_json::Value,
) -> Option<JobResult> {
    if kind != IMPORT_JOB && kind != EXPORT_JOB {
        return None;
    }
    let run: RunRef = match serde_json::from_value(payload.clone()) {
        Ok(r) => r,
        Err(e) => {
            return Some(Err(JobError::Permanent(anyhow::anyhow!(
                "bad payload: {e}"
            ))))
        }
    };
    Some(if kind == IMPORT_JOB {
        run_import(state, org, run.run_id).await
    } else {
        run_export(state, org, run.run_id).await
    })
}
