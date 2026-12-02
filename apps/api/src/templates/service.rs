//! services/templatesService.ts on the server, with the same messages.

use uuid::Uuid;

use crate::audit;
use crate::contacts::repo as contacts_repo;
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::integrations::meta::Ctx;
use crate::jobs::queue::{self, NewJob};
use crate::rules::templates::{clean, validate_template, TemplateInput};
use crate::state::AppState;
use crate::templates::jobs::SUBMIT_JOB;
use crate::templates::{repo, MessageTemplate};
use crate::tenancy::{OrgCtx, OrgId};
use crate::whatsapp::repo as accounts;

fn not_found() -> ApiError {
    ApiError::not_found("Template not found.")
}

pub async fn list(state: &AppState, ctx: &OrgCtx) -> ApiResult<Vec<MessageTemplate>> {
    repo::list(&state.db, ctx.org()).await
}

pub async fn get(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<MessageTemplate> {
    repo::get(&state.db, ctx.org(), id)
        .await?
        .ok_or_else(not_found)
}

/// `listApproved`: what campaigns and the inbox may send. Authentication
/// templates are excluded: the business's own systems send those.
pub async fn approved(state: &AppState, ctx: &OrgCtx) -> ApiResult<Vec<MessageTemplate>> {
    Ok(repo::list(&state.db, ctx.org())
        .await?
        .into_iter()
        .filter(|t| t.status == "approved" && t.category != "authentication")
        .collect())
}

/// The template's number, which must be one of this business's accounts.
async fn account_for(
    conn: &mut sqlx::PgConnection,
    org: &OrgId,
    account_id: &str,
) -> ApiResult<Option<Uuid>> {
    if account_id.is_empty() {
        return Ok(None);
    }
    let id = Uuid::parse_str(account_id).ok();
    match id {
        Some(id) if accounts::find_for_update(conn, org, id).await?.is_some() => Ok(Some(id)),
        _ => Err(ApiError::validation(
            "Choose the WhatsApp account this template belongs to.",
        )),
    }
}

/// `saveDraft`, inside the caller's transaction.
async fn save_draft_tx(
    tx: &mut sqlx::PgConnection,
    org: &OrgId,
    input: TemplateInput,
    id: Option<Uuid>,
) -> ApiResult<Uuid> {
    let data = clean(input);
    let name_ok = !data.name.is_empty()
        && data.name.len() <= 512
        && data
            .name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if !name_ok {
        return Err(ApiError::validation(
            "Name may use only lowercase letters, numbers and underscores.",
        ));
    }
    if repo::name_taken(&mut *tx, org, &data.name, &data.language, id).await? {
        return Err(ApiError::conflict(
            "A template with this name and language already exists.",
        ));
    }
    let account = account_for(tx, org, &data.account_id).await?;
    match id {
        Some(id) => {
            let existing = repo::get_row(&mut *tx, org, id)
                .await?
                .ok_or_else(not_found)?;
            if existing.status == "pending" || existing.status == "approved" {
                return Err(ApiError::conflict(
                    "Submitted templates can't be edited. Duplicate it to make changes.",
                ));
            }
            repo::update_draft(tx, org, id, &data, account).await?;
            Ok(id)
        }
        None => repo::insert_draft(tx, org, &data, account).await,
    }
}

pub async fn save_draft(
    state: &AppState,
    ctx: &OrgCtx,
    input: TemplateInput,
    id: Option<Uuid>,
) -> ApiResult<MessageTemplate> {
    let mut tx = state.db.begin().await?;
    let id = save_draft_tx(&mut tx, ctx.org(), input, id).await?;
    let saved = repo::get(&mut *tx, ctx.org(), id)
        .await?
        .ok_or_else(ApiError::internal)?;
    tx.commit().await?;
    Ok(saved)
}

/// `submit`: validates with the shared rules, saves, marks it pending and
/// queues the submission to Meta.
pub async fn submit(
    state: &AppState,
    ctx: &OrgCtx,
    input: TemplateInput,
    id: Option<Uuid>,
) -> ApiResult<MessageTemplate> {
    if let Some(first) = validate_template(&clean(input.clone())).into_iter().next() {
        return Err(ApiError::validation(first));
    }
    let mut tx = state.db.begin().await?;
    let id = save_draft_tx(&mut tx, ctx.org(), input, id).await?;
    let submitted_at = repo::mark_submitted(&mut tx, ctx.org(), id).await?;
    let job = NewJob::new(SUBMIT_JOB, &serde_json::json!({ "templateId": id }))?
        .org(ctx.org())
        .unique(format!(
            "template-submit:{id}:{}",
            submitted_at.timestamp_micros()
        ))
        .max_attempts(6);
    queue::enqueue(&mut *tx, job).await?;
    let saved = repo::get(&mut *tx, ctx.org(), id)
        .await?
        .ok_or_else(ApiError::internal)?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "templates",
        &format!("submitted template {} to Meta", saved.name),
    )
    .await?;
    tx.commit().await?;
    Ok(saved)
}

async fn free_name(
    conn: &mut sqlx::PgConnection,
    org: &OrgId,
    mut name: String,
    language: &str,
) -> ApiResult<String> {
    while repo::name_taken(&mut *conn, org, &name, language, None).await? {
        name.push_str("_1");
    }
    Ok(name)
}

fn as_input(t: &MessageTemplate) -> TemplateInput {
    TemplateInput {
        name: t.name.clone(),
        language: t.language.clone(),
        category: t.category.clone(),
        account_id: t.account_id.clone(),
        header_format: t.header_format.clone(),
        header: t.header.clone(),
        header_media_name: t.header_media_name.clone(),
        body: t.body.clone(),
        footer: t.footer.clone(),
        buttons: t.buttons.clone(),
        variables: t.variables.clone(),
        auth: t.auth.clone(),
    }
}

pub async fn duplicate(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<MessageTemplate> {
    let mut tx = state.db.begin().await?;
    let source = repo::get(&mut *tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    let mut input = as_input(&source);
    input.name = free_name(
        &mut tx,
        ctx.org(),
        format!("{}_copy", source.name),
        &source.language,
    )
    .await?;
    let account = account_for(&mut tx, ctx.org(), &input.account_id)
        .await
        .unwrap_or(None);
    let new_id = repo::insert_draft(&mut tx, ctx.org(), &input, account).await?;
    let copy = repo::get(&mut *tx, ctx.org(), new_id)
        .await?
        .ok_or_else(ApiError::internal)?;
    tx.commit().await?;
    Ok(copy)
}

/// A general library starter (config/templateLibrary.ts): a template without
/// language or account.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStarter {
    pub name: String,
    pub category: String,
    pub header_format: String,
    #[serde(default)]
    pub header: String,
    #[serde(default)]
    pub header_media_name: Option<String>,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub footer: String,
    #[serde(default)]
    pub buttons: Vec<crate::rules::templates::Button>,
    #[serde(default)]
    pub variables: Vec<crate::rules::templates::Variable>,
    #[serde(default)]
    pub auth: Option<crate::rules::templates::AuthSettings>,
}

/// `copyFromLibrary`: copies a starter as a draft, creating any custom field
/// its variables need so it works with real contact data.
pub async fn copy_from_library(
    state: &AppState,
    ctx: &OrgCtx,
    starter: LibraryStarter,
) -> ApiResult<MessageTemplate> {
    let mut tx = state.db.begin().await?;
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    let mut fields = contacts_repo::custom_fields(&mut *tx, ctx.org()).await?;
    for v in &starter.variables {
        let Some(key) = v.source.strip_prefix("field.") else {
            continue;
        };
        if fields.iter().any(|f| f.key == key) {
            continue;
        }
        ent.require_quota(
            fields.len() as i64,
            ent.plan.limits.custom_fields,
            "custom fields",
        )?;
        fields.push(contacts_repo::insert_field(&mut tx, ctx.org(), key, &v.label, "text").await?);
    }
    let all = accounts::list(&mut *tx, ctx.org()).await?;
    let account = all
        .iter()
        .find(|a| a.is_default)
        .or(all.first())
        .map(|a| a.id);
    let input = clean(TemplateInput {
        name: free_name(&mut tx, ctx.org(), starter.name.clone(), "en").await?,
        language: "en".into(),
        category: starter.category,
        account_id: account.map(|a| a.to_string()).unwrap_or_default(),
        header_format: starter.header_format,
        header: starter.header,
        header_media_name: starter.header_media_name,
        body: starter.body,
        footer: starter.footer,
        buttons: starter.buttons,
        variables: starter.variables,
        auth: starter.auth,
    });
    let id = repo::insert_draft(&mut tx, ctx.org(), &input, account).await?;
    let saved = repo::get(&mut *tx, ctx.org(), id)
        .await?
        .ok_or_else(ApiError::internal)?;
    tx.commit().await?;
    Ok(saved)
}

pub async fn remove(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    if crate::campaigns::usage::template_in_use(&mut tx, ctx.org(), id).await? {
        return Err(ApiError::conflict(
            "A scheduled or sending campaign uses this template.",
        ));
    }
    let t = repo::get(&mut *tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    repo::delete(&mut tx, ctx.org(), id).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "templates",
        &format!("deleted template {}", t.name),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Meta's review statuses mapped to ours.
pub fn status_from_meta(raw: &str) -> Option<&'static str> {
    match raw.to_ascii_lowercase().as_str() {
        "approved" => Some("approved"),
        "rejected" | "disabled" => Some("rejected"),
        "paused" | "flagged" => Some("paused"),
        "pending" | "in_appeal" | "pending_deletion" => Some("pending"),
        _ => None,
    }
}

/// `syncStatus`: asks Meta about every pending template. Returns how many changed.
pub async fn sync_status(state: &AppState, ctx: &OrgCtx) -> ApiResult<i64> {
    let mut changed = 0;
    for (id, account, provider) in repo::pending_with_provider(&state.db, ctx.org()).await? {
        let Some(account) = account else { continue };
        let Some(sending) = accounts::sending_account(&state.db, ctx.org(), account).await? else {
            continue;
        };
        let token = sending
            .access_token_enc
            .as_deref()
            .and_then(|t| state.secrets.decrypt_string(t).ok())
            .unwrap_or_default();
        let review = state
            .meta
            .template_status(
                &Ctx {
                    waba_id: &sending.waba_id,
                    phone_number_id: &sending.phone_number_id,
                    access_token: &token,
                },
                &provider,
            )
            .await
            .map_err(crate::whatsapp::service::meta_error)?;
        if let Some(status) = status_from_meta(&review.status) {
            if repo::set_review(
                &state.db,
                ctx.org(),
                id,
                status,
                review.rejection_reason.as_deref(),
                None,
            )
            .await?
            {
                changed += 1;
            }
        }
    }
    Ok(changed)
}
