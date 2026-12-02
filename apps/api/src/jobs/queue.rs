//! The Postgres job queue.
//!
//! * `enqueue` is idempotent when given a `unique_key` (ON CONFLICT DO NOTHING),
//!   and can run inside the caller's transaction so the job commits (or not)
//!   with the change that caused it.
//! * `claim` takes due jobs with `FOR UPDATE SKIP LOCKED`, so several workers
//!   never run the same job.
//! * A failed job is retried with exponential backoff until `max_attempts`.
//! * `recover_stale` returns jobs whose worker died (lock older than the
//!   lease) to the queue.
//!
//! Handlers must be idempotent: a job can run again after a crash.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::tenancy::OrgId;

#[derive(Debug, Clone)]
pub struct Job {
    pub id: i64,
    pub kind: String,
    pub organization_id: Option<Uuid>,
    pub payload: serde_json::Value,
    pub attempts: i32,
    pub max_attempts: i32,
}

pub struct NewJob<'a> {
    pub kind: &'a str,
    pub org: Option<&'a OrgId>,
    pub payload: serde_json::Value,
    pub unique_key: Option<String>,
    pub run_at: Option<DateTime<Utc>>,
    pub max_attempts: i32,
}

impl<'a> NewJob<'a> {
    pub fn new(kind: &'a str, payload: &impl Serialize) -> ApiResult<Self> {
        Ok(Self {
            kind,
            org: None,
            payload: serde_json::to_value(payload)
                .map_err(|e| ApiError::from(anyhow::anyhow!(e)))?,
            unique_key: None,
            run_at: None,
            max_attempts: 8,
        })
    }

    pub fn org(mut self, org: &'a OrgId) -> Self {
        self.org = Some(org);
        self
    }

    pub fn unique(mut self, key: impl Into<String>) -> Self {
        self.unique_key = Some(key.into());
        self
    }

    pub fn at(mut self, run_at: DateTime<Utc>) -> Self {
        self.run_at = Some(run_at);
        self
    }

    pub fn max_attempts(mut self, n: i32) -> Self {
        self.max_attempts = n;
        self
    }
}

/// Returns the new job's id, or `None` when a job with the same unique key exists.
pub async fn enqueue(db: impl PgExecutor<'_>, job: NewJob<'_>) -> ApiResult<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO jobs (kind, organization_id, payload, unique_key, run_at, max_attempts)
         VALUES ($1, $2, $3, $4, COALESCE($5, now()), $6)
         ON CONFLICT (unique_key) DO NOTHING
         RETURNING id",
        job.kind,
        job.org.map(OrgId::as_uuid),
        job.payload,
        job.unique_key,
        job.run_at,
        job.max_attempts
    )
    .fetch_optional(db)
    .await?)
}

/// Claims up to `limit` due jobs for this worker.
pub async fn claim(db: impl PgExecutor<'_>, worker: &str, limit: i64) -> ApiResult<Vec<Job>> {
    Ok(sqlx::query_as!(
        Job,
        "UPDATE jobs SET status = 'running', locked_at = now(), locked_by = $1,
                attempts = attempts + 1, updated_at = now()
         WHERE id IN (
           SELECT id FROM jobs
           WHERE status = 'queued' AND run_at <= now()
           ORDER BY run_at, id
           LIMIT $2
           FOR UPDATE SKIP LOCKED)
         RETURNING id, kind, organization_id, payload, attempts, max_attempts",
        worker,
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn complete(db: impl PgExecutor<'_>, id: i64) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE jobs SET status = 'done', finished_at = now(), updated_at = now(),
                locked_at = NULL, locked_by = NULL, last_error = NULL
         WHERE id = $1",
        id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Seconds before retry `attempt` (1-based): 2, 4, 8 … capped at one hour.
pub fn backoff_secs(attempt: i32) -> f64 {
    let exp = 2f64.powi(attempt.clamp(1, 12));
    exp.min(3600.0)
}

/// Records a failure. Retries later unless `permanent` or out of attempts.
pub async fn fail(
    db: impl PgExecutor<'_>,
    job: &Job,
    error: &str,
    permanent: bool,
) -> ApiResult<()> {
    let give_up = permanent || job.attempts >= job.max_attempts;
    sqlx::query!(
        "UPDATE jobs
         SET status = CASE WHEN $2 THEN 'failed' ELSE 'queued' END,
             run_at = CASE WHEN $2 THEN run_at ELSE now() + make_interval(secs => $3) END,
             finished_at = CASE WHEN $2 THEN now() ELSE NULL END,
             last_error = $4, locked_at = NULL, locked_by = NULL, updated_at = now()
         WHERE id = $1",
        job.id,
        give_up,
        backoff_secs(job.attempts),
        error.chars().take(2000).collect::<String>()
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Puts back jobs whose worker stopped heartbeating (crash, kill, deploy).
pub async fn recover_stale(db: impl PgExecutor<'_>, lease_secs: f64) -> ApiResult<u64> {
    let done = sqlx::query!(
        "UPDATE jobs
         SET status = CASE WHEN attempts >= max_attempts THEN 'failed' ELSE 'queued' END,
             finished_at = CASE WHEN attempts >= max_attempts THEN now() ELSE NULL END,
             last_error = COALESCE(last_error, 'worker lock expired'),
             locked_at = NULL, locked_by = NULL, run_at = now(), updated_at = now()
         WHERE status = 'running' AND locked_at < now() - make_interval(secs => $1)",
        lease_secs
    )
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}
