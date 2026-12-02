//! Saved replies (services/repliesService.ts). Everyone who uses the inbox
//! can read them; owners and admins manage them.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::audit;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

/// types/replies.ts `SavedReply`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReply {
    pub id: Uuid,
    pub shortcut: String,
    pub title: String,
    pub text: String,
    pub created_by: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct SavedReplyInput {
    pub shortcut: String,
    pub title: String,
    pub text: String,
}

fn not_found() -> ApiError {
    ApiError::not_found("Saved reply not found.")
}

pub async fn list(state: &AppState, ctx: &OrgCtx) -> ApiResult<Vec<SavedReply>> {
    Ok(sqlx::query_as!(
        SavedReply,
        "SELECT id, shortcut, title, text, created_by, updated_at FROM saved_replies
         WHERE organization_id = $1 ORDER BY shortcut",
        ctx.org().as_uuid()
    )
    .fetch_all(&state.db)
    .await?)
}

fn valid_shortcut(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 24
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

pub async fn save(
    state: &AppState,
    ctx: &OrgCtx,
    input: SavedReplyInput,
    id: Option<Uuid>,
) -> ApiResult<()> {
    let shortcut = input.shortcut.trim().trim_start_matches('/').to_lowercase();
    if !valid_shortcut(&shortcut) {
        return Err(ApiError::validation(
            "Shortcuts use lowercase letters, numbers and dashes (up to 24).",
        ));
    }
    if input.title.trim().is_empty() {
        return Err(ApiError::validation("Give the reply a title."));
    }
    if input.text.trim().is_empty() {
        return Err(ApiError::validation("Write the reply text."));
    }
    if input.text.encode_utf16().count() > 4096 {
        return Err(ApiError::validation(
            "WhatsApp messages can be at most 4,096 characters.",
        ));
    }
    let mut tx = state.db.begin().await?;
    let taken = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM saved_replies WHERE organization_id = $1 AND shortcut = $2
             AND ($3::uuid IS NULL OR id <> $3)) AS "x!""#,
        ctx.org().as_uuid(),
        shortcut,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(ApiError::conflict(format!(
            "\"/{shortcut}\" is already used by another reply."
        )));
    }
    match id {
        Some(id) => {
            let n = sqlx::query!(
                "UPDATE saved_replies SET shortcut = $3, title = $4, text = $5, updated_at = now()
                 WHERE organization_id = $1 AND id = $2",
                ctx.org().as_uuid(),
                id,
                shortcut,
                input.title.trim(),
                input.text.trim()
            )
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if n == 0 {
                return Err(not_found());
            }
        }
        None => {
            sqlx::query!(
                "INSERT INTO saved_replies (organization_id, shortcut, title, text, created_by) VALUES ($1, $2, $3, $4, $5)",
                ctx.org().as_uuid(),
                shortcut,
                input.title.trim(),
                input.text.trim(),
                ctx.actor.name
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "inbox",
        &format!(
            "{} saved reply \"/{shortcut}\"",
            if id.is_some() { "updated" } else { "created" }
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn remove(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let shortcut = sqlx::query_scalar!(
        "SELECT shortcut FROM saved_replies WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(not_found)?;
    let used_by = crate::automation::usage::saved_reply_usage(&mut tx, ctx.org(), id).await?;
    if used_by > 0 {
        let (s, them) = if used_by > 1 {
            ("s", "them")
        } else {
            ("", "it")
        };
        return Err(ApiError::conflict(format!(
            "This reply is used by {used_by} keyword action{s}. Change {them} first."
        )));
    }
    sqlx::query!(
        "DELETE FROM saved_replies WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "inbox",
        &format!("deleted saved reply \"/{shortcut}\""),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
