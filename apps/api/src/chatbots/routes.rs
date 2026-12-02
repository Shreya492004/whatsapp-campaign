use axum::extract::State;
use axum::http::{Method, StatusCode};
use serde::Deserialize;
use uuid::Uuid;

use crate::chatbots::service::{self, BotContext};
use crate::chatbots::{Chatbot, ChatbotDraft};
use crate::error::{ApiJson, ApiPath, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    use Permission::{AutomationManage as Manage, AutomationView as View};
    vec![
        org(Method::GET, "/chatbots", Some(View), list),
        org(Method::GET, "/chatbots/context", Some(View), context),
        org(Method::POST, "/chatbots", Some(Manage), create),
        org(Method::GET, "/chatbots/{id}", Some(View), get),
        org(Method::PUT, "/chatbots/{id}", Some(Manage), save),
        org(
            Method::POST,
            "/chatbots/{id}/duplicate",
            Some(Manage),
            duplicate,
        ),
        org(
            Method::POST,
            "/chatbots/{id}/enabled",
            Some(Manage),
            set_enabled,
        ),
        org(Method::DELETE, "/chatbots/{id}", Some(Manage), remove),
    ]
}

type S = State<AppState>;
type Id = ApiPath<Uuid>;

#[derive(Deserialize)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
struct Enabled {
    enabled: bool,
}

async fn list(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Vec<Chatbot>>> {
    Ok(ApiJson(service::list(&s, &ctx).await?))
}

async fn context(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<BotContext>> {
    Ok(ApiJson(service::context(&s, &ctx).await?))
}

async fn get(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> ApiResult<ApiJson<Chatbot>> {
    Ok(ApiJson(service::get(&s, &ctx, id).await?))
}

async fn create(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(b): ApiJson<Name>,
) -> ApiResult<(StatusCode, ApiJson<Chatbot>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(service::create(&s, &ctx, &b.name).await?),
    ))
}

async fn duplicate(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
) -> ApiResult<(StatusCode, ApiJson<Chatbot>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(service::duplicate(&s, &ctx, id).await?),
    ))
}

async fn save(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<ChatbotDraft>,
) -> ApiResult<ApiJson<Chatbot>> {
    Ok(ApiJson(service::save(&s, &ctx, id, b).await?))
}

async fn set_enabled(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Enabled>,
) -> ApiResult<StatusCode> {
    service::set_enabled(&s, &ctx, id, b.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> ApiResult<StatusCode> {
    service::remove(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
