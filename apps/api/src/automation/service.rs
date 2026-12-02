//! services/automationService.ts on the server, with the same messages.

use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit;
use crate::automation::{
    workflow_type, AutomationSnapshot, DefaultAction, KeywordAction, Workflow, WorkflowRun,
    WORKFLOW_TYPES,
};
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

fn not_found() -> ApiError {
    ApiError::not_found("Workflow not found.")
}

pub async fn workflows(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<Workflow>> {
    let rows = sqlx::query!(
        "SELECT id, name, type, enabled, config, created_at, updated_at, runs, last_run_at
         FROM workflows WHERE organization_id = $1 ORDER BY position, created_at",
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Workflow {
            id: r.id,
            name: r.name,
            kind: r.r#type,
            enabled: r.enabled,
            config: serde_json::from_value(r.config).unwrap_or_default(),
            created_at: r.created_at,
            updated_at: r.updated_at,
            runs: r.runs,
            last_run_at: r.last_run_at,
        })
        .collect())
}

pub async fn keyword_actions(
    conn: &mut PgConnection,
    org: &OrgId,
) -> ApiResult<Vec<KeywordAction>> {
    Ok(sqlx::query_as!(
        KeywordAction,
        r#"SELECT id, keywords, match AS match_kind, reply, saved_reply_id, chatbot_id, opt_out, enabled, triggered, updated_at
           FROM keyword_actions WHERE organization_id = $1 ORDER BY position, updated_at"#,
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn default_action(conn: &mut PgConnection, org: &OrgId) -> ApiResult<DefaultAction> {
    let v = sqlx::query_scalar!(
        "SELECT default_action FROM organizations WHERE id = $1",
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

pub async fn list(state: &AppState, ctx: &OrgCtx) -> ApiResult<AutomationSnapshot> {
    let mut conn = state.db.acquire().await?;
    let ent = entitlements::load(&mut conn, ctx.org()).await?;
    let runs = sqlx::query_as!(
        WorkflowRun,
        r#"SELECT id, COALESCE(workflow_id::text, '') AS "workflow_id!", workflow_name, at, contact_name, result, detail
           FROM workflow_runs WHERE organization_id = $1 ORDER BY at DESC LIMIT 200"#,
        ctx.org().as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(AutomationSnapshot {
        workflows: workflows(&mut conn, ctx.org()).await?,
        runs,
        limit: ent.plan.limits.workflows,
        plan_name: ent.plan.name.clone(),
        keyword_actions: keyword_actions(&mut conn, ctx.org()).await?,
        default_action: default_action(&mut conn, ctx.org()).await?,
        saved_replies: crate::inbox::replies::list(state, ctx).await?,
    })
}

#[derive(Debug, Deserialize)]
pub struct WorkflowInput {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub config: BTreeMap<String, String>,
}

async fn chatbot_exists(conn: &mut PgConnection, org: &OrgId, raw: &str) -> ApiResult<bool> {
    let Ok(id) = Uuid::parse_str(raw) else {
        return Ok(false);
    };
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM chatbots WHERE organization_id = $1 AND id = $2) AS "x!""#,
        org.as_uuid(),
        id
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// Active owners, admins and agents: who can take conversations.
pub async fn routable_ids(conn: &mut PgConnection, org: &OrgId) -> ApiResult<HashSet<Uuid>> {
    Ok(crate::inbox::service::inbox_members(conn, org)
        .await?
        .into_iter()
        .map(|m| m.id)
        .collect())
}

/// `validate`. Keeps only the type's own settings.
async fn validate(
    conn: &mut PgConnection,
    org: &OrgId,
    input: &WorkflowInput,
) -> ApiResult<BTreeMap<String, String>> {
    if input.name.trim().is_empty() {
        return Err(ApiError::validation("Give the workflow a name."));
    }
    let Some((_, fields)) = workflow_type(&input.kind) else {
        return Err(ApiError::validation("Choose a workflow type."));
    };
    let mut config = BTreeMap::new();
    for (key, label, required) in fields {
        let value = input
            .config
            .get(*key)
            .map(|v| v.trim().to_owned())
            .unwrap_or_default();
        if *required && value.is_empty() {
            return Err(ApiError::validation(format!("{label} is required.")));
        }
        if value.encode_utf16().count() > 4096 {
            return Err(ApiError::validation(format!("{label} is too long.")));
        }
        if !value.is_empty() {
            config.insert((*key).to_owned(), value);
        }
    }
    let get = |k: &str| config.get(k).map(String::as_str).unwrap_or("");
    if input.kind == "assign" && get("strategy") == "specific" {
        let agent = Uuid::parse_str(get("agentId")).ok();
        let ok = match agent {
            Some(a) => routable_ids(conn, org).await?.contains(&a),
            None => false,
        };
        if !ok {
            return Err(ApiError::validation("Choose the agent."));
        }
    }
    if !get("chatbotId").is_empty() && !chatbot_exists(conn, org, get("chatbotId")).await? {
        return Err(ApiError::validation(
            "That chatbot was deleted. Choose another.",
        ));
    }
    if input.kind == "business_hours" && get("start") >= get("end") {
        return Err(ApiError::validation(
            "Closing time must be after opening time.",
        ));
    }
    Ok(config)
}

pub async fn save(
    state: &AppState,
    ctx: &OrgCtx,
    input: WorkflowInput,
    id: Option<Uuid>,
) -> ApiResult<()> {
    if !WORKFLOW_TYPES.contains(&input.kind.as_str()) {
        return Err(ApiError::validation("Choose a workflow type."));
    }
    let mut tx = state.db.begin().await?;
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    let config = validate(&mut tx, ctx.org(), &input).await?;
    let name = input.name.trim();
    let config_json = serde_json::to_value(&config).unwrap_or_default();
    match id {
        Some(id) => {
            let n = sqlx::query!(
                "UPDATE workflows SET name = $3, type = $4, config = $5, updated_at = now()
                 WHERE organization_id = $1 AND id = $2",
                ctx.org().as_uuid(),
                id,
                name,
                input.kind,
                config_json
            )
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if n == 0 {
                return Err(not_found());
            }
        }
        None => {
            let used = sqlx::query_scalar!(
                r#"SELECT count(*) AS "n!" FROM workflows WHERE organization_id = $1"#,
                ctx.org().as_uuid()
            )
            .fetch_one(&mut *tx)
            .await?;
            ent.require_quota(used, ent.plan.limits.workflows, "automation workflows")?;
            sqlx::query!(
                "INSERT INTO workflows (organization_id, name, type, config, position)
                 VALUES ($1, $2, $3, $4,
                   (SELECT COALESCE(max(position) + 1, 0) FROM workflows WHERE organization_id = $1))",
                ctx.org().as_uuid(),
                name,
                input.kind,
                config_json
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    let line = format!(
        "{} workflow \"{name}\"",
        if id.is_some() { "updated" } else { "created" }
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

pub async fn toggle(state: &AppState, ctx: &OrgCtx, id: Uuid, enabled: bool) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    // Serializes toggles so two "only one active" checks can't both pass.
    entitlements::lock(&mut tx, ctx.org()).await?;
    let wf = sqlx::query!(
        "SELECT name, type FROM workflows WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(not_found)?;
    if enabled && (wf.r#type == "welcome" || wf.r#type == "business_hours") {
        let clash = sqlx::query_scalar!(
            "SELECT name FROM workflows WHERE organization_id = $1 AND id <> $2 AND enabled AND type = $3 LIMIT 1",
            ctx.org().as_uuid(),
            id,
            wf.r#type
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(clash) = clash {
            let label = workflow_type(&wf.r#type)
                .map(|t| t.0)
                .unwrap_or("rule")
                .to_lowercase();
            return Err(ApiError::conflict(format!(
                "Turn off \"{clash}\" first. Only one {label} can be active."
            )));
        }
    }
    sqlx::query!(
        "UPDATE workflows SET enabled = $3, updated_at = now() WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        enabled
    )
    .execute(&mut *tx)
    .await?;
    let line = format!(
        "{} workflow \"{}\"",
        if enabled { "turned on" } else { "turned off" },
        wf.name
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
    let name = sqlx::query_scalar!(
        "DELETE FROM workflows WHERE organization_id = $1 AND id = $2 RETURNING name",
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
        "automation",
        &format!("deleted workflow \"{name}\""),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Saves a new rule order; rules are checked top to bottom and the first match wins.
pub async fn reorder(state: &AppState, ctx: &OrgCtx, ids: Vec<Uuid>) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    let current: HashSet<Uuid> = sqlx::query_scalar!(
        "SELECT id FROM workflows WHERE organization_id = $1",
        ctx.org().as_uuid()
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let given: HashSet<Uuid> = ids.iter().copied().collect();
    if ids.len() != current.len() || given != current {
        return Err(ApiError::conflict(
            "The rule list changed while you were reordering. Reload and try again.",
        ));
    }
    let positions: Vec<i32> = (0..ids.len() as i32).collect();
    sqlx::query!(
        "UPDATE workflows w SET position = o.pos
         FROM unnest($2::uuid[], $3::int[]) AS o(id, pos)
         WHERE w.organization_id = $1 AND w.id = o.id",
        ctx.org().as_uuid(),
        &ids,
        &positions
    )
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "automation",
        "reordered automation rules",
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeywordActionInput {
    pub keywords: Vec<String>,
    #[serde(rename = "match")]
    pub match_kind: String,
    #[serde(default)]
    pub reply: String,
    pub saved_reply_id: Option<Uuid>,
    #[serde(default)]
    pub chatbot_id: Option<Uuid>,
    #[serde(default)]
    pub opt_out: bool,
}

pub async fn save_keyword_action(
    state: &AppState,
    ctx: &OrgCtx,
    input: KeywordActionInput,
    id: Option<Uuid>,
) -> ApiResult<()> {
    let mut keywords: Vec<String> = Vec::new();
    for k in input
        .keywords
        .iter()
        .map(|k| k.trim().to_lowercase())
        .filter(|k| !k.is_empty())
    {
        if !keywords.contains(&k) {
            keywords.push(k);
        }
    }
    if keywords.is_empty() {
        return Err(ApiError::validation("Add at least one keyword."));
    }
    if keywords.iter().any(|k| k.encode_utf16().count() > 60) {
        return Err(ApiError::validation(
            "Keywords can be at most 60 characters.",
        ));
    }
    if !matches!(input.match_kind.as_str(), "exact" | "contains" | "fuzzy") {
        return Err(ApiError::validation("Choose how keywords match."));
    }
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    let org = ctx.org().as_uuid();
    if let Some(bot) = input.chatbot_id {
        if !chatbot_exists(&mut tx, ctx.org(), &bot.to_string()).await? {
            return Err(ApiError::validation("That chatbot was deleted."));
        }
    } else if let Some(reply) = input.saved_reply_id {
        let exists = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM saved_replies WHERE organization_id = $1 AND id = $2) AS "x!""#,
            org,
            reply
        )
        .fetch_one(&mut *tx)
        .await?;
        if !exists {
            return Err(ApiError::validation("That saved reply was deleted."));
        }
    } else if input.reply.trim().is_empty() {
        return Err(ApiError::validation(
            "Write a reply, choose a saved reply or a chatbot.",
        ));
    }
    if input.reply.encode_utf16().count() > 4096 {
        return Err(ApiError::validation(
            "WhatsApp messages can be at most 4,096 characters.",
        ));
    }
    if input.opt_out && input.match_kind != "exact" {
        return Err(ApiError::validation(
            "Opt-out keywords must use exact match, so ordinary messages don't unsubscribe anyone.",
        ));
    }
    let clash = sqlx::query_scalar!(
        "SELECT k FROM keyword_actions, unnest(keywords) AS k
         WHERE organization_id = $1 AND ($2::uuid IS NULL OR id <> $2) AND k = ANY($3) LIMIT 1",
        org,
        id,
        &keywords
    )
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    if let Some(k) = clash {
        return Err(ApiError::conflict(format!(
            "\"{k}\" is already used by another keyword action."
        )));
    }
    let chatbot_id = input.chatbot_id;
    let saved_reply_id = if chatbot_id.is_some() {
        None
    } else {
        input.saved_reply_id
    };
    let reply = if chatbot_id.is_some() || saved_reply_id.is_some() {
        String::new()
    } else {
        input.reply.trim().to_owned()
    };
    match id {
        Some(id) => {
            let n = sqlx::query!(
                "UPDATE keyword_actions SET keywords = $3, match = $4, reply = $5, saved_reply_id = $6, chatbot_id = $7,
                   opt_out = $8, updated_at = now()
                 WHERE organization_id = $1 AND id = $2",
                org,
                id,
                &keywords,
                input.match_kind,
                reply,
                saved_reply_id,
                chatbot_id,
                input.opt_out
            )
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if n == 0 {
                return Err(ApiError::not_found("Keyword action not found."));
            }
        }
        None => {
            sqlx::query!(
                "INSERT INTO keyword_actions (organization_id, keywords, match, reply, saved_reply_id, chatbot_id, opt_out, position)
                 VALUES ($1, $2, $3, $4, $5, $6, $7,
                   (SELECT COALESCE(max(position) + 1, 0) FROM keyword_actions WHERE organization_id = $1))",
                org,
                &keywords,
                input.match_kind,
                reply,
                saved_reply_id,
                chatbot_id,
                input.opt_out
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    let line = format!(
        "{} keyword action \"{}\"",
        if id.is_some() { "updated" } else { "created" },
        keywords.join(", ")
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

pub async fn toggle_keyword_action(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    enabled: bool,
) -> ApiResult<()> {
    let n = sqlx::query!(
        "UPDATE keyword_actions SET enabled = $3, updated_at = now() WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        enabled
    )
    .execute(&state.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::not_found("Keyword action not found."));
    }
    Ok(())
}

pub async fn remove_keyword_action(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let keywords = sqlx::query_scalar!(
        "DELETE FROM keyword_actions WHERE organization_id = $1 AND id = $2 RETURNING keywords",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Keyword action not found."))?;
    let line = format!("deleted keyword action \"{}\"", keywords.join(", "));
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

/// `DefaultAction` as the form sends it (the wait may be any number).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultActionInput {
    pub enabled: bool,
    pub message: String,
    pub wait_minutes: f64,
    pub once_per_day: bool,
}

pub async fn save_default_action(
    state: &AppState,
    ctx: &OrgCtx,
    input: DefaultActionInput,
) -> ApiResult<()> {
    if input.enabled && input.message.trim().is_empty() {
        return Err(ApiError::validation("Write the fallback message."));
    }
    let w = input.wait_minutes;
    if w.fract() != 0.0 || !(1.0..=1440.0).contains(&w) {
        return Err(ApiError::validation("Wait between 1 and 1,440 minutes."));
    }
    let input = DefaultAction {
        enabled: input.enabled,
        message: input.message,
        wait_minutes: w as i64,
        once_per_day: input.once_per_day,
    };
    if input.message.encode_utf16().count() > 4096 {
        return Err(ApiError::validation(
            "WhatsApp messages can be at most 4,096 characters.",
        ));
    }
    let value = DefaultAction {
        message: input.message.trim().to_owned(),
        ..input
    };
    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "UPDATE organizations SET default_action = $2 WHERE id = $1",
        ctx.org().as_uuid(),
        serde_json::to_value(&value).unwrap_or_default()
    )
    .execute(&mut *tx)
    .await?;
    let line = format!(
        "{} the default action",
        if value.enabled {
            "updated"
        } else {
            "turned off"
        }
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
