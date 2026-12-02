use uuid::Uuid;

use crate::audit;
use crate::auth::service::is_valid_phone;
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::integrations::meta::{ConnectRequest, Ctx, MetaError};
use crate::state::AppState;
use crate::tenancy::OrgCtx;
use crate::whatsapp::{normalize_phone, repo, WhatsAppAccount, WhatsAppSnapshot};

fn gone() -> ApiError {
    ApiError::not_found("This account is no longer connected.")
}

/// A Meta failure shown to the user (Meta's own message is often technical).
pub fn meta_error(err: MetaError) -> ApiError {
    tracing::warn!(code = %err.code, message = %err.message, "Meta call failed");
    if err.retryable {
        ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "meta_unavailable",
            "Meta didn't respond. Please try again in a moment.",
        )
    } else {
        ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "meta_rejected",
            format!("Meta rejected the request: {}", err.message),
        )
    }
}

pub async fn snapshot(state: &AppState, ctx: &OrgCtx) -> ApiResult<WhatsAppSnapshot> {
    let mut conn = state.db.acquire().await?;
    let ent = entitlements::load(&mut conn, ctx.org()).await?;
    Ok(WhatsAppSnapshot {
        accounts: repo::list(&mut *conn, ctx.org()).await?,
        audit: audit::list(&mut *conn, ctx.org(), Some("whatsapp")).await?,
        account_limit: ent.plan.limits.whatsapp_accounts,
        plan_name: ent.plan.name,
    })
}

pub async fn sending_accounts(state: &AppState, ctx: &OrgCtx) -> ApiResult<Vec<WhatsAppAccount>> {
    repo::list(&state.db, ctx.org()).await
}

pub async fn connect(
    state: &AppState,
    ctx: &OrgCtx,
    req: ConnectRequest,
) -> ApiResult<WhatsAppAccount> {
    let mut tx = state.db.begin().await?;
    // Holding the org lock across the Meta call keeps the account quota exact.
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    ent.require_quota(
        repo::count(&mut tx, ctx.org()).await?,
        ent.plan.limits.whatsapp_accounts,
        "WhatsApp accounts",
    )?;
    if !is_valid_phone(&req.phone_number) {
        return Err(ApiError::validation(
            "Meta returned an invalid phone number.",
        ));
    }
    let e164 = normalize_phone(&req.phone_number);
    if repo::phone_taken(&mut tx, ctx.org(), &e164).await? {
        return Err(ApiError::conflict(
            "This phone number is already connected to this organization.",
        ));
    }

    let connected = state.meta.connect(&req).await.map_err(meta_error)?;
    let token = state
        .secrets
        .encrypt(connected.access_token.as_bytes())
        .map_err(ApiError::from)?;
    let is_default = !repo::has_default(&mut tx, ctx.org()).await?;
    let account = repo::insert(
        &mut tx,
        ctx.org(),
        repo::NewAccount {
            business_name: req.business_name.trim(),
            display_name: req.display_name.trim(),
            phone_number: req.phone_number.trim(),
            phone_e164: &e164,
            waba_id: &connected.waba_id,
            phone_number_id: &connected.phone_number_id,
            verification: &connected.verification,
            quality: &connected.quality,
            messaging_limit: &connected.messaging_limit,
            send_rate_per_sec: connected.send_rate_per_sec,
            is_default,
            connected_by: &ctx.actor.name,
            access_token_enc: &token,
        },
    )
    .await?
    .ok_or_else(|| {
        ApiError::conflict("This phone number is already connected to another Zenvora account.")
    })?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "whatsapp",
        &format!(
            "connected {} ({})",
            account.display_name, account.phone_number
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(account)
}

/// Body of POST /whatsapp-accounts/{id}/reconnect. With live Meta the
/// frontend runs Embedded Signup again and sends the new code.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconnectRequest {
    pub code: Option<String>,
}

pub async fn reconnect(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    req: ReconnectRequest,
) -> ApiResult<WhatsAppAccount> {
    let mut tx = state.db.begin().await?;
    let account = repo::find_for_update(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(gone)?;
    let new_token = match (req.code, state.config.meta.live) {
        (Some(code), _) => {
            let connected = state
                .meta
                .connect(&ConnectRequest {
                    code: Some(code),
                    waba_id: Some(account.waba_id.clone()),
                    phone_number_id: Some(account.phone_number_id.clone()),
                    business_name: account.business_name.clone(),
                    display_name: account.display_name.clone(),
                    phone_number: account.phone_number.clone(),
                })
                .await
                .map_err(meta_error)?;
            Some(
                state
                    .secrets
                    .encrypt(connected.access_token.as_bytes())
                    .map_err(ApiError::from)?,
            )
        }
        (None, true) => {
            return Err(ApiError::validation(
                "Run Meta's signup again to reconnect this number.",
            ))
        }
        (None, false) => None,
    };
    repo::mark_connected(&mut tx, ctx.org(), id, new_token.as_deref()).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "whatsapp",
        &format!("reconnected {}", account.display_name),
    )
    .await?;
    let updated = repo::find_for_update(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(gone)?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn set_default(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let account = repo::find_for_update(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(gone)?;
    if account.status != "connected" {
        return Err(ApiError::conflict(
            "Only a working connected account can be the default sender.",
        ));
    }
    repo::set_default(&mut tx, ctx.org(), id).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "whatsapp",
        &format!("made {} the default sending account", account.display_name),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn disconnect(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let account = repo::find_for_update(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(gone)?;
    // Tell Meta we no longer use the number. Best effort: the customer may
    // already have removed our access, and the number must still go away here.
    if let Some(sending) = repo::sending_account(&mut *tx, ctx.org(), id).await? {
        let token = sending
            .access_token_enc
            .as_deref()
            .and_then(|t| state.secrets.decrypt_string(t).ok())
            .unwrap_or_default();
        let result = state
            .meta
            .disconnect(&Ctx {
                waba_id: &sending.waba_id,
                phone_number_id: &sending.phone_number_id,
                access_token: &token,
            })
            .await;
        if let Err(e) = result {
            tracing::warn!(error = %e, account = %id, "Meta deregistration failed; disconnecting anyway");
        }
    }
    repo::delete(&mut tx, ctx.org(), id).await?;
    if account.is_default {
        if let Some(next) = repo::first_connected(&mut tx, ctx.org()).await? {
            repo::set_default(&mut tx, ctx.org(), next).await?;
        }
    }
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "whatsapp",
        &format!(
            "disconnected {} ({})",
            account.display_name, account.phone_number
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
