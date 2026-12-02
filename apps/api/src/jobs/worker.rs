//! Tokio workers that drain the job queue.

use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::jobs::handlers;
use crate::jobs::queue::{self, Job};
use crate::state::AppState;

/// How long a claimed job may run before another worker may take it over.
pub const LEASE_SECS: f64 = 300.0;
const IDLE_POLL: Duration = Duration::from_millis(500);
const RECOVER_EVERY: Duration = Duration::from_secs(30);
const SCHEDULE_EVERY: Duration = Duration::from_secs(60);

/// Why a handler did not finish.
#[derive(Debug)]
pub enum JobError {
    /// Try again later (network error, provider hiccup, lock contention).
    Retry(anyhow::Error),
    /// Retrying cannot help (bad payload, record gone, rejected by provider).
    Permanent(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for JobError {
    fn from(e: E) -> Self {
        JobError::Retry(e.into())
    }
}

pub type JobResult = Result<(), JobError>;

async fn run_one(state: &AppState, job: Job) {
    let outcome = handlers::dispatch(state, &job).await;
    let recorded = match &outcome {
        Ok(()) => queue::complete(&state.db, job.id).await,
        Err(JobError::Retry(e)) => {
            tracing::warn!(job = job.id, kind = %job.kind, attempt = job.attempts, error = %e, "job failed; will retry");
            queue::fail(&state.db, &job, &format!("{e:#}"), false).await
        }
        Err(JobError::Permanent(e)) => {
            tracing::error!(job = job.id, kind = %job.kind, error = %e, "job failed permanently");
            queue::fail(&state.db, &job, &format!("{e:#}"), true).await
        }
    };
    if let Err(e) = recorded {
        // The lease expires and recover_stale retries it.
        tracing::error!(job = job.id, error = %e, "could not record the job result");
    }
}

/// Claims and runs up to `limit` due jobs; returns how many ran. Tests call
/// this directly to drain the queue deterministically.
pub async fn run_due(state: &AppState, worker: &str, limit: i64) -> usize {
    let jobs = match queue::claim(&state.db, worker, limit).await {
        Ok(jobs) => jobs,
        Err(e) => {
            tracing::error!(error = %e, "could not claim jobs");
            return 0;
        }
    };
    let n = jobs.len();
    for job in jobs {
        run_one(state, job).await;
    }
    n
}

/// Runs jobs until none are due (bounded, for tests and the dev seed).
pub async fn drain(state: &AppState) -> usize {
    let mut total = 0;
    for _ in 0..1000 {
        let n = run_due(state, "drain", 50).await;
        if n == 0 {
            break;
        }
        total += n;
    }
    total
}

/// Starts `count` workers that stop when `shutdown` turns true.
pub fn spawn(
    state: AppState,
    count: usize,
    shutdown: watch::Receiver<bool>,
) -> Vec<JoinHandle<()>> {
    (0..count)
        .map(|i| {
            let state = state.clone();
            let mut shutdown = shutdown.clone();
            let name = format!("worker-{}-{i}", std::process::id());
            tokio::spawn(async move {
                let mut last_recover = tokio::time::Instant::now() - RECOVER_EVERY;
                let mut last_schedule = tokio::time::Instant::now() - SCHEDULE_EVERY;
                loop {
                    if *shutdown.borrow() {
                        break;
                    }
                    if i == 0 && last_recover.elapsed() >= RECOVER_EVERY {
                        last_recover = tokio::time::Instant::now();
                        match queue::recover_stale(&state.db, LEASE_SECS).await {
                            Ok(n) if n > 0 => tracing::warn!(jobs = n, "recovered stale jobs"),
                            Ok(_) => {}
                            Err(e) => tracing::error!(error = %e, "stale job recovery failed"),
                        }
                    }
                    if i == 0 && last_schedule.elapsed() >= SCHEDULE_EVERY {
                        last_schedule = tokio::time::Instant::now();
                        if let Err(e) = crate::sequences::engine::schedule_ticks(&state).await {
                            tracing::error!(error = %e, "could not schedule sequence ticks");
                        }
                    }
                    let ran = run_due(&state, &name, 10).await;
                    if ran == 0 {
                        tokio::select! {
                            _ = tokio::time::sleep(IDLE_POLL) => {}
                            _ = shutdown.changed() => {}
                        }
                    }
                }
                tracing::info!(worker = %name, "worker stopped");
            })
        })
        .collect()
}
