//! Login throttling: failed attempts are counted per email and per client IP
//! over a sliding 15-minute window. Over the limit, login answers 429 without
//! checking the password. Nothing locks an account permanently, so a stranger
//! cannot lock a real user out for longer than the window.

use sqlx::PgPool;

use crate::error::{ApiError, ApiResult};

const WINDOW_SECS: f64 = 15.0 * 60.0;
pub const MAX_FAILURES_PER_EMAIL: i64 = 10;
pub const MAX_FAILURES_PER_IP: i64 = 50;

pub fn too_many_attempts() -> ApiError {
    ApiError::rate_limited("Too many sign-in attempts. Please wait a few minutes and try again.")
}

pub async fn check(db: &PgPool, email: &str, ip: &str) -> ApiResult<()> {
    let row = sqlx::query!(
        r#"SELECT
             count(*) FILTER (WHERE email = $1) AS "by_email!",
             count(*) FILTER (WHERE ip = $2)    AS "by_ip!"
           FROM login_attempts
           WHERE (email = $1 OR ip = $2)
             AND attempted_at > now() - make_interval(secs => $3)"#,
        email,
        ip,
        WINDOW_SECS
    )
    .fetch_one(db)
    .await?;
    if row.by_email >= MAX_FAILURES_PER_EMAIL || row.by_ip >= MAX_FAILURES_PER_IP {
        return Err(too_many_attempts());
    }
    Ok(())
}

pub async fn record_failure(db: &PgPool, email: &str, ip: &str) -> ApiResult<()> {
    sqlx::query!(
        "INSERT INTO login_attempts (email, ip) VALUES ($1, $2)",
        email,
        ip
    )
    .execute(db)
    .await?;
    // Keep the table small: drop rows that have left the window.
    sqlx::query!(
        "DELETE FROM login_attempts WHERE attempted_at < now() - make_interval(secs => $1)",
        WINDOW_SECS * 2.0
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn clear(db: &PgPool, email: &str) -> ApiResult<()> {
    sqlx::query!("DELETE FROM login_attempts WHERE email = $1", email)
        .execute(db)
        .await?;
    Ok(())
}
