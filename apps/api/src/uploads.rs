//! Uploads (`/storage` in the plan): logos, profile photos and template media,
//! counted against the plan's storage.
//!
//! The bytes are reserved first, in a transaction that locks the business
//! row (quota check, file row, counter), then written to storage; a failed
//! write gives the bytes back. The file type is read from the content, not
//! from the Content-Type header, and the storage key never contains the
//! uploader's file name. Files are served only to members of the business.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::entitlements;
use crate::error::{ApiError, ApiJson, ApiPath, ApiQuery, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

pub const MAX_IMAGE_BYTES: usize = 1024 * 1024;
pub const MAX_MEDIA_BYTES: usize = 16 * 1024 * 1024;
const GB: i64 = 1024 * 1024 * 1024;

pub fn routes() -> Vec<RouteDef> {
    let mut upload = org(Method::POST, "/uploads", None, create);
    upload.handler = upload
        .handler
        .layer(DefaultBodyLimit::max(MAX_MEDIA_BYTES + 1024));
    vec![
        upload,
        org(Method::GET, "/uploads/{id}", None, download),
        org(Method::DELETE, "/uploads/{id}", None, remove),
        // Signed, expiring links for <img> tags (no Authorization header).
        crate::routes::public(Method::GET, "/files/{id}", signed_download),
    ]
}

/// How long a signed file link works.
const LINK_SECS: i64 = 3600;

fn link_mac(state: &AppState, org: Uuid, id: Uuid, exp: i64) -> String {
    use hmac::{Hmac, Mac};
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(state.config.jwt_secret.as_bytes())
        .expect("any key length");
    mac.update(format!("file:{org}:{id}:{exp}").as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// A link to a stored file that works for an hour without signing in.
pub fn signed_url(state: &AppState, org: &OrgId, id: Uuid) -> String {
    // Rounded so the same link is reused (and cached) for a while.
    let exp = (chrono::Utc::now().timestamp() / 600 + 1) * 600 + LINK_SECS;
    format!(
        "/api/v1/files/{id}?exp={exp}&sig={}",
        link_mac(state, org.as_uuid(), id, exp)
    )
}

#[derive(Deserialize)]
struct LinkQuery {
    exp: i64,
    sig: String,
}

async fn signed_download(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(q): ApiQuery<LinkQuery>,
) -> ApiResult<Response> {
    let not_found = || ApiError::not_found("File not found.");
    if q.exp < chrono::Utc::now().timestamp() {
        return Err(not_found());
    }
    let row = sqlx::query!(
        "SELECT organization_id, storage_key, content_type FROM files WHERE id = $1 AND status = 'stored'",
        id
    )
    .fetch_optional(&s.db)
    .await?
    .ok_or_else(not_found)?;
    let expected = link_mac(&s, row.organization_id, id, q.exp);
    let ok = expected.len() == q.sig.len()
        && expected
            .bytes()
            .zip(q.sig.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    if !ok {
        return Err(not_found());
    }
    serve(&s, &row.storage_key, &row.content_type).await
}

async fn serve(s: &AppState, key: &str, content_type: &str) -> ApiResult<Response> {
    let bytes = s
        .storage
        .get(key)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::not_found("File not found."))?;
    let mut headers = HeaderMap::new();
    if let Ok(ct) = HeaderValue::from_str(content_type) {
        headers.insert(header::CONTENT_TYPE, ct);
    }
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("inline"),
    );
    Ok((headers, bytes).into_response())
}

/// The type of an upload, from its first bytes.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [b'%', b'P', b'D', b'F', b'-', ..] => Some("application/pdf"),
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => Some("video/mp4"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    Logo,
    Photo,
    Media,
}

impl Purpose {
    fn as_str(self) -> &'static str {
        match self {
            Purpose::Logo => "logo",
            Purpose::Photo => "photo",
            Purpose::Media => "media",
        }
    }
}

#[derive(Deserialize)]
struct UploadQuery {
    purpose: Purpose,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Uploaded {
    pub id: Uuid,
    pub url: String,
    pub content_type: String,
    pub bytes: i64,
}

fn check(purpose: Purpose, ctx: &OrgCtx, bytes: &[u8]) -> ApiResult<&'static str> {
    match purpose {
        Purpose::Logo => ctx.require(Permission::SettingsBusiness)?,
        Purpose::Media => ctx.require(Permission::TemplatesManage)?,
        Purpose::Photo => {}
    }
    if bytes.is_empty() {
        return Err(ApiError::validation("The file is empty."));
    }
    let kind = sniff(bytes);
    match purpose {
        Purpose::Logo | Purpose::Photo => {
            let kind = kind
                .filter(|k| k.starts_with("image/"))
                .ok_or_else(|| ApiError::validation("Upload a PNG, JPEG or WebP image."))?;
            if bytes.len() > MAX_IMAGE_BYTES {
                return Err(ApiError::validation("Images must be 1 MB or smaller."));
            }
            Ok(kind)
        }
        Purpose::Media => {
            let kind =
                kind.ok_or_else(|| ApiError::validation("Upload an image, MP4 video or PDF."))?;
            if bytes.len() > MAX_MEDIA_BYTES {
                return Err(ApiError::validation("Files must be 16 MB or smaller."));
            }
            Ok(kind)
        }
    }
}

/// Reserves `bytes` against the plan inside the org lock.
async fn reserve(
    state: &AppState,
    ctx: &OrgCtx,
    purpose: Purpose,
    kind: &str,
    bytes: i64,
) -> ApiResult<(Uuid, String)> {
    let mut tx = state.db.begin().await?;
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    if let Some(limit_gb) = ent.plan.limits.storage_gb {
        if ent.storage_used_bytes + bytes > limit_gb * GB {
            return Err(ApiError::forbidden("Not enough storage left on your plan.")
                .with_code("quota_exceeded"));
        }
    }
    let id = Uuid::new_v4();
    let key = format!("{}/{}", ctx.org().as_uuid(), id.simple());
    sqlx::query!(
        "INSERT INTO files (id, organization_id, purpose, storage_key, content_type, bytes, created_by_member_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        id,
        ctx.org().as_uuid(),
        purpose.as_str(),
        key,
        kind,
        bytes,
        ctx.actor.id
    )
    .execute(&mut *tx)
    .await?;
    adjust(&mut tx, ctx.org(), bytes).await?;
    tx.commit().await?;
    Ok((id, key))
}

async fn adjust(conn: &mut sqlx::PgConnection, org: &OrgId, delta: i64) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE organizations SET storage_used_bytes = GREATEST(storage_used_bytes + $2, 0) WHERE id = $1",
        org.as_uuid(),
        delta
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Removes a file row and gives its bytes back (in the caller's transaction).
pub async fn release(
    conn: &mut sqlx::PgConnection,
    org: &OrgId,
    id: Uuid,
) -> ApiResult<Option<String>> {
    let row = sqlx::query!(
        "DELETE FROM files WHERE organization_id = $1 AND id = $2 RETURNING storage_key, bytes",
        org.as_uuid(),
        id
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else { return Ok(None) };
    adjust(conn, org, -row.bytes).await?;
    Ok(Some(row.storage_key))
}

pub async fn upload(
    state: &AppState,
    ctx: &OrgCtx,
    purpose: Purpose,
    bytes: Vec<u8>,
) -> ApiResult<Uploaded> {
    let kind = check(purpose, ctx, &bytes)?;
    let size = bytes.len() as i64;
    let (id, key) = reserve(state, ctx, purpose, kind, size).await?;
    if let Err(e) = state.storage.put(&key, bytes, kind).await {
        tracing::error!(error = %e, "upload failed; releasing the reserved storage");
        let mut tx = state.db.begin().await?;
        entitlements::lock(&mut tx, ctx.org()).await?;
        release(&mut tx, ctx.org(), id).await?;
        tx.commit().await?;
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "storage_unavailable",
            "The file couldn't be saved. Try again in a minute.",
        ));
    }
    sqlx::query!(
        "UPDATE files SET status = 'stored' WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .execute(&state.db)
    .await?;
    Ok(Uploaded {
        id,
        url: format!("/api/v1/uploads/{id}"),
        content_type: kind.into(),
        bytes: size,
    })
}

async fn create(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<UploadQuery>,
    body: Bytes,
) -> ApiResult<(StatusCode, ApiJson<Uploaded>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(upload(&s, &ctx, q.purpose, body.to_vec()).await?),
    ))
}

async fn download(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<Response> {
    let row = sqlx::query!(
        "SELECT storage_key, content_type FROM files WHERE organization_id = $1 AND id = $2 AND status = 'stored'",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&s.db)
    .await?
    .ok_or_else(|| ApiError::not_found("File not found."))?;
    serve(&s, &row.storage_key, &row.content_type).await
}

async fn remove(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<StatusCode> {
    let mut tx = s.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    let owner = sqlx::query_scalar!(
        "SELECT created_by_member_id FROM files WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("File not found."))?;
    if owner != Some(ctx.actor.id) {
        ctx.require(Permission::SettingsBusiness)?;
    }
    let key = release(&mut tx, ctx.org(), id).await?;
    tx.commit().await?;
    if let Some(key) = key {
        if let Err(e) = s.storage.delete(&key).await {
            tracing::warn!(error = %e, key, "could not delete a stored file; it no longer counts against the plan");
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::sniff;

    #[test]
    fn sniffs_types_from_content() {
        assert_eq!(
            sniff(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]),
            Some("image/png")
        );
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"%PDF-1.7"), Some("application/pdf"));
        assert_eq!(sniff(b"<svg onload=alert(1)>"), None);
    }
}
