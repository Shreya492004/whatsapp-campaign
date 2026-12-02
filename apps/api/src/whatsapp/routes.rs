use axum::extract::State;
use axum::http::{Method, StatusCode};
use uuid::Uuid;

use crate::error::{ApiJson, ApiPath, ApiResult};
use crate::integrations::meta::ConnectRequest;
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::OrgCtx;
use crate::whatsapp::service::{self, ReconnectRequest};
use crate::whatsapp::{WhatsAppAccount, WhatsAppSnapshot};

pub fn routes() -> Vec<RouteDef> {
    vec![
        org(
            Method::GET,
            "/whatsapp-accounts",
            Some(Permission::WhatsappView),
            snapshot,
        ),
        // listSendingAccounts: pickers in Templates and Campaigns (no secrets).
        org(Method::GET, "/whatsapp-accounts/sending", None, sending),
        org(
            Method::POST,
            "/whatsapp-accounts/connect",
            Some(Permission::WhatsappConnect),
            connect,
        ),
        org(
            Method::POST,
            "/whatsapp-accounts/{id}/reconnect",
            Some(Permission::WhatsappConnect),
            reconnect,
        ),
        org(
            Method::POST,
            "/whatsapp-accounts/{id}/default",
            Some(Permission::WhatsappConnect),
            set_default,
        ),
        org(
            Method::DELETE,
            "/whatsapp-accounts/{id}",
            Some(Permission::WhatsappDisconnect),
            disconnect,
        ),
    ]
}

async fn snapshot(ctx: OrgCtx, State(s): State<AppState>) -> ApiResult<ApiJson<WhatsAppSnapshot>> {
    Ok(ApiJson(service::snapshot(&s, &ctx).await?))
}

async fn sending(
    ctx: OrgCtx,
    State(s): State<AppState>,
) -> ApiResult<ApiJson<Vec<WhatsAppAccount>>> {
    Ok(ApiJson(service::sending_accounts(&s, &ctx).await?))
}

async fn connect(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiJson(req): ApiJson<ConnectRequest>,
) -> ApiResult<(StatusCode, ApiJson<WhatsAppAccount>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(service::connect(&s, &ctx, req).await?),
    ))
}

async fn reconnect(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(req): ApiJson<ReconnectRequest>,
) -> ApiResult<ApiJson<WhatsAppAccount>> {
    Ok(ApiJson(service::reconnect(&s, &ctx, id, req).await?))
}

async fn set_default(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<StatusCode> {
    service::set_default(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn disconnect(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<StatusCode> {
    service::disconnect(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
