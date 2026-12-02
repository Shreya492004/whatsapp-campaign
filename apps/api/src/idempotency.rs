//! `Idempotency-Key` support for requests that must not run twice (campaign
//! launch). A key belongs to one business, one scope (the operation) and one
//! request body. The first request claims it; a retry with the same body gets
//! the stored response; a different body under the same key is refused.
//!
//! Usage: `claim` → do the work and `complete` in the same transaction, so the
//! stored response and the work commit together. If the work fails, call
//! `release` so the client can retry with the same key.

use axum::http::{HeaderMap, StatusCode};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{PgExecutor, PgPool};

use crate::app::IDEMPOTENCY_KEY_HEADER;
use crate::error::{ApiError, ApiResult};
use crate::tenancy::OrgId;

const MAX_KEY_LEN: usize = 200;

#[derive(Debug, PartialEq)]
pub enum Claim {
    /// First time this key is seen: do the work.
    Fresh,
    /// Already done: return this response again.
    Replay {
        status: StatusCode,
        body: serde_json::Value,
    },
}

/// Reads and checks the `Idempotency-Key` header.
pub fn key_from_headers(headers: &HeaderMap) -> ApiResult<String> {
    let key = headers
        .get(&IDEMPOTENCY_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if key.is_empty() {
        return Err(ApiError::bad_request(
            "This request needs an Idempotency-Key header. Please refresh the page and try again.",
        )
        .with_code("idempotency_key_required"));
    }
    if key.len() > MAX_KEY_LEN || key.chars().any(|c| c.is_control()) {
        return Err(
            ApiError::bad_request("The Idempotency-Key header is invalid.")
                .with_code("idempotency_key_invalid"),
        );
    }
    Ok(key.to_owned())
}

/// SHA-256 of the request's canonical JSON.
pub fn hash_request(body: &impl Serialize) -> ApiResult<Vec<u8>> {
    let bytes = serde_json::to_vec(body).map_err(|e| ApiError::from(anyhow::anyhow!(e)))?;
    Ok(Sha256::digest(&bytes).to_vec())
}

pub async fn claim(
    db: &PgPool,
    org: &OrgId,
    scope: &str,
    key: &str,
    request_hash: &[u8],
) -> ApiResult<Claim> {
    // Expired keys may be reused.
    sqlx::query!(
        "DELETE FROM idempotency_keys
         WHERE organization_id = $1 AND scope = $2 AND key = $3 AND expires_at <= now()",
        org.as_uuid(),
        scope,
        key
    )
    .execute(db)
    .await?;

    let inserted = sqlx::query_scalar!(
        "INSERT INTO idempotency_keys (organization_id, scope, key, request_hash)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT DO NOTHING
         RETURNING 1 AS one",
        org.as_uuid(),
        scope,
        key,
        request_hash
    )
    .fetch_optional(db)
    .await?;
    if inserted.is_some() {
        return Ok(Claim::Fresh);
    }

    let existing = sqlx::query!(
        "SELECT request_hash, response_status, response_body FROM idempotency_keys
         WHERE organization_id = $1 AND scope = $2 AND key = $3",
        org.as_uuid(),
        scope,
        key
    )
    .fetch_optional(db)
    .await?
    // Released between our insert and select: treat as still in progress.
    .ok_or_else(in_progress)?;

    if existing.request_hash != request_hash {
        return Err(ApiError::validation(
            "This Idempotency-Key was already used for a different request.",
        )
        .with_code("idempotency_key_reused"));
    }
    match (existing.response_status, existing.response_body) {
        (Some(status), Some(body)) => Ok(Claim::Replay {
            status: StatusCode::from_u16(status as u16).unwrap_or(StatusCode::OK),
            body,
        }),
        _ => Err(in_progress()),
    }
}

/// Claims the key inside the caller's transaction, together with the work it
/// guards. A concurrent request with the same key waits on the key's row
/// until this transaction ends, then replays the stored response; if this
/// transaction rolls back (or the process dies), the claim disappears with it.
pub async fn claim_in(
    tx: &mut sqlx::PgConnection,
    org: &OrgId,
    scope: &str,
    key: &str,
    request_hash: &[u8],
) -> ApiResult<Claim> {
    sqlx::query!(
        "DELETE FROM idempotency_keys
         WHERE organization_id = $1 AND scope = $2 AND key = $3 AND expires_at <= now()",
        org.as_uuid(),
        scope,
        key
    )
    .execute(&mut *tx)
    .await?;
    let inserted = sqlx::query_scalar!(
        "INSERT INTO idempotency_keys (organization_id, scope, key, request_hash)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT DO NOTHING
         RETURNING 1 AS one",
        org.as_uuid(),
        scope,
        key,
        request_hash
    )
    .fetch_optional(&mut *tx)
    .await?;
    if inserted.is_some() {
        return Ok(Claim::Fresh);
    }
    let existing = sqlx::query!(
        "SELECT request_hash, response_status, response_body FROM idempotency_keys
         WHERE organization_id = $1 AND scope = $2 AND key = $3",
        org.as_uuid(),
        scope,
        key
    )
    .fetch_one(&mut *tx)
    .await?;
    if existing.request_hash != request_hash {
        return Err(ApiError::validation(
            "This Idempotency-Key was already used for a different request.",
        )
        .with_code("idempotency_key_reused"));
    }
    match (existing.response_status, existing.response_body) {
        (Some(status), Some(body)) => Ok(Claim::Replay {
            status: StatusCode::from_u16(status as u16).unwrap_or(StatusCode::OK),
            body,
        }),
        _ => Err(in_progress()),
    }
}

fn in_progress() -> ApiError {
    ApiError::conflict("This request is already being processed. Please wait a moment.")
        .with_code("idempotency_in_progress")
}

/// Stores the response for replays. Run it in the transaction that did the work.
pub async fn complete(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    scope: &str,
    key: &str,
    status: StatusCode,
    body: &impl Serialize,
) -> ApiResult<()> {
    let body = serde_json::to_value(body).map_err(|e| ApiError::from(anyhow::anyhow!(e)))?;
    sqlx::query!(
        "UPDATE idempotency_keys
         SET response_status = $4, response_body = $5, completed_at = now()
         WHERE organization_id = $1 AND scope = $2 AND key = $3",
        org.as_uuid(),
        scope,
        key,
        status.as_u16() as i16,
        body
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Forgets an unfinished claim after the work failed, so a retry can run.
pub async fn release(db: &PgPool, org: &OrgId, scope: &str, key: &str) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM idempotency_keys
         WHERE organization_id = $1 AND scope = $2 AND key = $3 AND completed_at IS NULL",
        org.as_uuid(),
        scope,
        key
    )
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    async fn org(db: &PgPool) -> OrgId {
        let id: Uuid =
            sqlx::query_scalar("INSERT INTO organizations (name) VALUES ('T') RETURNING id")
                .fetch_one(db)
                .await
                .unwrap();
        OrgId::for_tests(id)
    }

    #[sqlx::test]
    async fn claim_replay_and_mismatch(db: PgPool) {
        let org = org(&db).await;
        let h1 = hash_request(&json!({"campaign": 1})).unwrap();
        let h2 = hash_request(&json!({"campaign": 2})).unwrap();

        assert_eq!(
            claim(&db, &org, "launch", "k1", &h1).await.unwrap(),
            Claim::Fresh
        );
        // Second attempt while the first is still running.
        assert_eq!(
            claim(&db, &org, "launch", "k1", &h1)
                .await
                .unwrap_err()
                .code(),
            "idempotency_in_progress"
        );
        complete(
            &db,
            &org,
            "launch",
            "k1",
            StatusCode::CREATED,
            &json!({"ok": true}),
        )
        .await
        .unwrap();
        assert_eq!(
            claim(&db, &org, "launch", "k1", &h1).await.unwrap(),
            Claim::Replay {
                status: StatusCode::CREATED,
                body: json!({"ok": true})
            }
        );
        assert_eq!(
            claim(&db, &org, "launch", "k1", &h2)
                .await
                .unwrap_err()
                .code(),
            "idempotency_key_reused"
        );
        // Same key, other scope: independent.
        assert_eq!(
            claim(&db, &org, "other", "k1", &h2).await.unwrap(),
            Claim::Fresh
        );
    }

    #[sqlx::test]
    async fn keys_are_per_business_and_release_allows_retry(db: PgPool) {
        let (a, b) = (org(&db).await, org(&db).await);
        let h = hash_request(&json!({})).unwrap();
        assert_eq!(
            claim(&db, &a, "launch", "same", &h).await.unwrap(),
            Claim::Fresh
        );
        assert_eq!(
            claim(&db, &b, "launch", "same", &h).await.unwrap(),
            Claim::Fresh
        );

        release(&db, &a, "launch", "same").await.unwrap();
        assert_eq!(
            claim(&db, &a, "launch", "same", &h).await.unwrap(),
            Claim::Fresh
        );
    }

    #[sqlx::test]
    async fn concurrent_claims_only_one_wins(db: PgPool) {
        let org = org(&db).await;
        let h = hash_request(&json!({"x": 1})).unwrap();
        let mut tasks = Vec::new();
        for _ in 0..8 {
            let (db, h) = (db.clone(), h.clone());
            tasks.push(tokio::spawn(async move {
                claim(&db, &org, "launch", "race", &h).await
            }));
        }
        let mut fresh = 0;
        for t in tasks {
            if matches!(t.await.unwrap(), Ok(Claim::Fresh)) {
                fresh += 1;
            }
        }
        assert_eq!(fresh, 1);
    }

    #[test]
    fn header_rules() {
        let mut h = HeaderMap::new();
        assert_eq!(
            key_from_headers(&h).unwrap_err().code(),
            "idempotency_key_required"
        );
        h.insert(IDEMPOTENCY_KEY_HEADER, "abc-123".parse().unwrap());
        assert_eq!(key_from_headers(&h).unwrap(), "abc-123");
        h.insert(IDEMPOTENCY_KEY_HEADER, "x".repeat(201).parse().unwrap());
        assert!(key_from_headers(&h).is_err());
    }
}
