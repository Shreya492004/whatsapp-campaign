//! services/chatbotService.ts on the server, with the same messages.

use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit;
use crate::chatbots::{Chatbot, ChatbotDraft, Trigger};
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::rules::chatbot::{self as engine, Block};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

const MAX_BLOCKS: usize = 200;

fn not_found() -> ApiError {
    ApiError::not_found("Chatbot not found.")
}

struct Row {
    id: Uuid,
    name: String,
    description: String,
    enabled: bool,
    trigger: serde_json::Value,
    blocks: serde_json::Value,
    connections: serde_json::Value,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
    updated_by: String,
    runs: i32,
    completed: i32,
}

impl From<Row> for Chatbot {
    fn from(r: Row) -> Self {
        Chatbot {
            id: r.id,
            name: r.name,
            description: r.description,
            enabled: r.enabled,
            trigger: serde_json::from_value(r.trigger).unwrap_or(Trigger::Manual),
            blocks: serde_json::from_value(r.blocks).unwrap_or_default(),
            connections: serde_json::from_value(r.connections).unwrap_or_default(),
            created_at: r.created_at,
            updated_at: r.updated_at,
            updated_by: r.updated_by,
            runs: r.runs,
            completed: r.completed,
        }
    }
}

pub async fn all(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<Chatbot>> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT id, name, description, enabled, trigger, blocks, connections, created_at, updated_at, updated_by, runs, completed
         FROM chatbots WHERE organization_id = $1 ORDER BY created_at",
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(Into::into)
    .collect())
}

pub async fn get_one(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<Option<Chatbot>> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT id, name, description, enabled, trigger, blocks, connections, created_at, updated_at, updated_by, runs, completed
         FROM chatbots WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    .map(Into::into))
}

/// chatbotService.ts `BotContext` for the shared validator and engine.
#[derive(Debug, Serialize)]
pub struct BotContext {
    pub fields: Vec<crate::contacts::CustomField>,
    pub tags: Vec<crate::contacts::Tag>,
    pub teams: Vec<crate::routing::TeamDto>,
    pub members: Vec<crate::team::dto::Member>,
}

pub async fn bot_context(conn: &mut PgConnection, org: &OrgId) -> ApiResult<BotContext> {
    Ok(BotContext {
        fields: crate::contacts::repo::custom_fields(&mut *conn, org).await?,
        tags: crate::contacts::repo::tags(&mut *conn, org).await?,
        teams: crate::routing::service::teams(&mut *conn, org).await?,
        members: crate::inbox::service::inbox_members(&mut *conn, org).await?,
    })
}

pub fn engine_ctx(c: &BotContext) -> engine::Ctx {
    engine::Ctx {
        field_keys: c
            .fields
            .iter()
            .map(|f| (f.key.clone(), f.label.clone()))
            .collect(),
        tags: c
            .tags
            .iter()
            .map(|t| (t.id.to_string(), t.name.clone()))
            .collect(),
        teams: c
            .teams
            .iter()
            .map(|t| (t.id.to_string(), t.name.clone()))
            .collect(),
        members: c
            .members
            .iter()
            .map(|m| (m.id.to_string(), m.name.clone(), true))
            .collect(),
    }
}

pub async fn context(state: &AppState, ctx: &OrgCtx) -> ApiResult<BotContext> {
    let mut conn = state.db.acquire().await?;
    bot_context(&mut conn, ctx.org()).await
}

pub async fn list(state: &AppState, ctx: &OrgCtx) -> ApiResult<Vec<Chatbot>> {
    let mut conn = state.db.acquire().await?;
    all(&mut conn, ctx.org()).await
}

pub async fn get(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<Chatbot> {
    let mut conn = state.db.acquire().await?;
    get_one(&mut conn, ctx.org(), id)
        .await?
        .ok_or_else(not_found)
}

fn start_block() -> Block {
    Block {
        id: format!("b-{}", Uuid::new_v4().simple()),
        kind: "start".into(),
        x: 60.0,
        y: 160.0,
        data: serde_json::json!({}),
    }
}

#[allow(clippy::too_many_arguments)] // one column each
async fn insert(
    conn: &mut PgConnection,
    org: &OrgId,
    name: &str,
    description: &str,
    trigger: &Trigger,
    blocks: &[Block],
    connections: &[engine::Connection],
    by: &str,
) -> ApiResult<Chatbot> {
    let id = sqlx::query_scalar!(
        "INSERT INTO chatbots (organization_id, name, description, trigger, blocks, connections, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        org.as_uuid(),
        name,
        description,
        serde_json::to_value(trigger).unwrap_or_default(),
        serde_json::to_value(blocks).unwrap_or_default(),
        serde_json::to_value(connections).unwrap_or_default(),
        by
    )
    .fetch_one(&mut *conn)
    .await?;
    get_one(conn, org, id).await?.ok_or_else(not_found)
}

pub async fn create(state: &AppState, ctx: &OrgCtx, name: &str) -> ApiResult<Chatbot> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ApiError::validation("Give the chatbot a name."));
    }
    let mut tx = state.db.begin().await?;
    let bot = insert(
        &mut tx,
        ctx.org(),
        name,
        "",
        &Trigger::Keyword { keywords: vec![] },
        &[start_block()],
        &[],
        &ctx.actor.name,
    )
    .await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "automation",
        &format!("created chatbot \"{name}\""),
    )
    .await?;
    tx.commit().await?;
    Ok(bot)
}

pub async fn duplicate(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<Chatbot> {
    let mut tx = state.db.begin().await?;
    let source = get_one(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    let copy = insert(
        &mut tx,
        ctx.org(),
        &format!("{} (copy)", source.name),
        &source.description,
        &source.trigger,
        &source.blocks,
        &source.connections,
        &ctx.actor.name,
    )
    .await?;
    let line = format!("duplicated chatbot \"{}\"", source.name);
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "automation",
        &line,
    )
    .await?;
    tx.commit().await?;
    Ok(copy)
}

/// Another enabled bot already listening for one of these keywords.
async fn keyword_clash(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    trigger: &Trigger,
) -> ApiResult<Option<String>> {
    let Trigger::Keyword { keywords } = trigger else {
        return Ok(None);
    };
    let mine: Vec<String> = keywords.iter().map(|k| k.to_lowercase()).collect();
    for other in all(conn, org).await? {
        if other.id == id || !other.enabled {
            continue;
        }
        if let Trigger::Keyword { keywords } = &other.trigger {
            if let Some(hit) = keywords.iter().find(|k| mine.contains(&k.to_lowercase())) {
                return Ok(Some(format!(
                    "\"{hit}\" already starts \"{}\". Use different keywords or turn that bot off.",
                    other.name
                )));
            }
        }
    }
    Ok(None)
}

fn clean(draft: ChatbotDraft) -> ApiResult<ChatbotDraft> {
    let trigger = match draft.trigger {
        Trigger::Keyword { keywords } => {
            let mut out: Vec<String> = Vec::new();
            for k in keywords
                .iter()
                .map(|k| k.trim().to_lowercase())
                .filter(|k| !k.is_empty())
            {
                if !out.contains(&k) {
                    out.push(k);
                }
            }
            Trigger::Keyword { keywords: out }
        }
        Trigger::Manual => Trigger::Manual,
    };
    let name = draft.name.trim().to_owned();
    if name.is_empty() {
        return Err(ApiError::validation("Give the chatbot a name."));
    }
    if draft.blocks.len() > MAX_BLOCKS {
        return Err(ApiError::validation(format!(
            "A chatbot can have at most {MAX_BLOCKS} blocks."
        )));
    }
    if draft.blocks.iter().filter(|b| b.kind == "start").count() != 1 {
        return Err(ApiError::validation(
            "A chatbot needs exactly one start block.",
        ));
    }
    Ok(ChatbotDraft {
        name,
        trigger,
        ..draft
    })
}

/// Saves the graph. An enabled bot must stay valid; otherwise errors are allowed while drafting.
pub async fn save(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    draft: ChatbotDraft,
) -> ApiResult<Chatbot> {
    let draft = clean(draft)?;
    let mut tx = state.db.begin().await?;
    // Serializes enable/save so two bots can't claim the same keyword at once.
    entitlements::lock(&mut tx, ctx.org()).await?;
    let existing = get_one(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    if existing.enabled {
        let bc = bot_context(&mut tx, ctx.org()).await?;
        let bot = engine::Bot {
            name: draft.name.clone(),
            trigger: serde_json::to_value(&draft.trigger).unwrap_or_default(),
            blocks: draft.blocks.clone(),
            connections: draft.connections.clone(),
        };
        if let Some(e) = engine::validate_bot(&bot, &engine_ctx(&bc))
            .into_iter()
            .find(|i| i.level == "error")
        {
            return Err(ApiError::validation(format!(
                "This bot is live, so it can't be saved with problems: {} Fix it or turn the bot off first.",
                e.message
            )));
        }
        if let Some(clash) = keyword_clash(&mut tx, ctx.org(), id, &draft.trigger).await? {
            return Err(ApiError::conflict(clash));
        }
    }
    sqlx::query!(
        "UPDATE chatbots SET name = $3, description = $4, trigger = $5, blocks = $6, connections = $7,
           updated_at = now(), updated_by = $8
         WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        draft.name,
        draft.description,
        serde_json::to_value(&draft.trigger).unwrap_or_default(),
        serde_json::to_value(&draft.blocks).unwrap_or_default(),
        serde_json::to_value(&draft.connections).unwrap_or_default(),
        ctx.actor.name
    )
    .execute(&mut *tx)
    .await?;
    let line = format!("saved chatbot \"{}\"", draft.name);
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "automation",
        &line,
    )
    .await?;
    let saved = get_one(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(saved)
}

pub async fn set_enabled(state: &AppState, ctx: &OrgCtx, id: Uuid, enabled: bool) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    let bot = get_one(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    if enabled {
        let bc = bot_context(&mut tx, ctx.org()).await?;
        let errors: Vec<_> = engine::validate_bot(&bot.engine(), &engine_ctx(&bc))
            .into_iter()
            .filter(|i| i.level == "error")
            .collect();
        if let Some(first) = errors.first() {
            let s = if errors.len() > 1 { "s" } else { "" };
            return Err(ApiError::validation(format!(
                "Fix {} problem{s} before turning it on: {}",
                errors.len(),
                first.message
            )));
        }
        if let Some(clash) = keyword_clash(&mut tx, ctx.org(), id, &bot.trigger).await? {
            return Err(ApiError::conflict(clash));
        }
    }
    sqlx::query!(
        "UPDATE chatbots SET enabled = $3 WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        enabled
    )
    .execute(&mut *tx)
    .await?;
    let line = format!(
        "{} chatbot \"{}\"",
        if enabled { "turned on" } else { "turned off" },
        bot.name
    );
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "automation",
        &line,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn remove(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let bot = get_one(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    let usage = crate::automation::usage::chatbot_usage(&mut tx, ctx.org(), id).await?;
    if !usage.is_empty() {
        let those = if usage.len() > 1 { "those" } else { "that" };
        return Err(ApiError::conflict(format!(
            "It's started by {}. Change {those} first.",
            usage.join(" and ")
        )));
    }
    sqlx::query!(
        "DELETE FROM chatbots WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .execute(&mut *tx)
    .await?;
    let line = format!("deleted chatbot \"{}\"", bot.name);
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "automation",
        &line,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
