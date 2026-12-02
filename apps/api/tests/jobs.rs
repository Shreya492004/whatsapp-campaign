//! The Postgres job queue: idempotent enqueue, SKIP LOCKED claims, retries
//! with backoff, permanent failures and stale-lock recovery.

mod support;

use serde_json::json;
use sqlx::PgPool;
use zenvora_api::jobs::queue::{self, NewJob};
use zenvora_api::jobs::worker;

#[sqlx::test]
async fn unique_keys_make_enqueue_idempotent(db: PgPool) {
    let job = || {
        NewJob::new(
            "mail.send",
            &json!({"to": "a@b.co", "subject": "s", "text": "t"}),
        )
        .unwrap()
        .unique("k1")
    };
    assert!(queue::enqueue(&db, job()).await.unwrap().is_some());
    assert!(queue::enqueue(&db, job()).await.unwrap().is_none());
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test]
async fn concurrent_claims_never_share_a_job(db: PgPool) {
    for i in 0..40 {
        queue::enqueue(&db, NewJob::new("x", &json!({ "i": i })).unwrap())
            .await
            .unwrap();
    }
    let mut tasks = Vec::new();
    for w in 0..8 {
        let db = db.clone();
        tasks.push(tokio::spawn(async move {
            let mut ids = Vec::new();
            loop {
                let jobs = queue::claim(&db, &format!("w{w}"), 3).await.unwrap();
                if jobs.is_empty() {
                    break;
                }
                ids.extend(jobs.into_iter().map(|j| j.id));
            }
            ids
        }));
    }
    let mut all = Vec::new();
    for t in tasks {
        all.extend(t.await.unwrap());
    }
    let total = all.len();
    all.sort();
    all.dedup();
    assert_eq!((total, all.len()), (40, 40));
}

#[sqlx::test]
async fn failures_retry_with_backoff_then_give_up(db: PgPool) {
    let (_app, state, _f) = support::harness(db.clone());
    // An unknown kind fails permanently on the first run.
    queue::enqueue(&db, NewJob::new("no.such.kind", &json!({})).unwrap())
        .await
        .unwrap();
    assert_eq!(worker::run_due(&state, "t", 10).await, 1);
    let (status, attempts): (String, i32) = sqlx::query_as("SELECT status, attempts FROM jobs")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!((status.as_str(), attempts), ("failed", 1));

    // Retryable failures back off and stop at max_attempts.
    sqlx::query("DELETE FROM jobs").execute(&db).await.unwrap();
    queue::enqueue(&db, NewJob::new("x", &json!({})).unwrap().max_attempts(2))
        .await
        .unwrap();
    let job = queue::claim(&db, "t", 1).await.unwrap().remove(0);
    queue::fail(&db, &job, "boom", false).await.unwrap();
    let (status, delay): (String, f64) =
        sqlx::query_as("SELECT status, extract(epoch FROM run_at - now())::float8 FROM jobs")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(status, "queued");
    assert!(
        (1.0..=2.5).contains(&delay),
        "first retry after ~2s, got {delay}"
    );
    assert!(
        queue::claim(&db, "t", 1).await.unwrap().is_empty(),
        "not due yet"
    );

    sqlx::query("UPDATE jobs SET run_at = now()")
        .execute(&db)
        .await
        .unwrap();
    let job = queue::claim(&db, "t", 1).await.unwrap().remove(0);
    assert_eq!(job.attempts, 2);
    queue::fail(&db, &job, "boom again", false).await.unwrap();
    let (status, err): (String, String) = sqlx::query_as("SELECT status, last_error FROM jobs")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!((status.as_str(), err.as_str()), ("failed", "boom again"));
    assert_eq!(queue::backoff_secs(20), 3600.0);
}

#[sqlx::test]
async fn stale_locks_are_recovered(db: PgPool) {
    queue::enqueue(&db, NewJob::new("x", &json!({})).unwrap())
        .await
        .unwrap();
    let claimed = queue::claim(&db, "crashed-worker", 1).await.unwrap();
    assert_eq!(claimed.len(), 1);
    assert_eq!(
        queue::recover_stale(&db, 300.0).await.unwrap(),
        0,
        "lease not over"
    );
    sqlx::query("UPDATE jobs SET locked_at = now() - interval '10 minutes'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(queue::recover_stale(&db, 300.0).await.unwrap(), 1);
    let again = queue::claim(&db, "healthy-worker", 1).await.unwrap();
    assert_eq!(again[0].attempts, 2);
}
