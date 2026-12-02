use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use uuid::Uuid;

use crate::campaigns::service::{
    self, Action, CampaignWithRecipients, Eligibility, LaunchRequest, Overview, TestRequest,
};
use crate::campaigns::{Campaign, CampaignDraft};
use crate::error::{ApiJson, ApiPath, ApiQuery, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::rules::audience::Audience;
use crate::state::AppState;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    use Permission::{CampaignsManage as Manage, CampaignsView as View};
    vec![
        org(Method::GET, "/campaigns", Some(View), list),
        org(Method::GET, "/campaigns/overview", Some(View), overview),
        org(
            Method::POST,
            "/campaigns/eligibility",
            Some(View),
            eligibility,
        ),
        org(Method::GET, "/campaigns/{id}", Some(View), get),
        org(Method::POST, "/campaigns", Some(Manage), create_draft),
        org(Method::PUT, "/campaigns/{id}", Some(Manage), update_draft),
        org(Method::POST, "/campaigns/launch", Some(Manage), launch),
        org(Method::POST, "/campaigns/test", Some(Manage), send_test),
        org(
            Method::POST,
            "/campaigns/{id}/status",
            Some(Manage),
            set_status,
        ),
        org(Method::DELETE, "/campaigns/{id}", Some(Manage), remove),
    ]
}

type S = State<AppState>;

async fn list(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Vec<Campaign>>> {
    Ok(ApiJson(service::list(&s, &ctx).await?))
}

#[derive(Deserialize)]
struct Days {
    days: Option<i64>,
}

async fn overview(
    ctx: OrgCtx,
    State(s): S,
    ApiQuery(q): ApiQuery<Days>,
) -> ApiResult<ApiJson<Overview>> {
    Ok(ApiJson(
        service::overview(&s, &ctx, q.days.unwrap_or(7)).await?,
    ))
}

#[derive(Deserialize)]
struct AudienceBody {
    audience: Audience,
}

async fn eligibility(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(b): ApiJson<AudienceBody>,
) -> ApiResult<ApiJson<Eligibility>> {
    Ok(ApiJson(service::eligibility(&s, &ctx, &b.audience).await?))
}

async fn get(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<ApiJson<CampaignWithRecipients>> {
    Ok(ApiJson(service::get(&s, &ctx, id).await?))
}

async fn create_draft(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(d): ApiJson<CampaignDraft>,
) -> ApiResult<ApiJson<Campaign>> {
    Ok(ApiJson(service::save_draft(&s, &ctx, d, None).await?))
}

async fn update_draft(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(d): ApiJson<CampaignDraft>,
) -> ApiResult<ApiJson<Campaign>> {
    Ok(ApiJson(service::save_draft(&s, &ctx, d, Some(id)).await?))
}

async fn launch(
    ctx: OrgCtx,
    State(s): S,
    headers: HeaderMap,
    ApiJson(req): ApiJson<LaunchRequest>,
) -> ApiResult<Response> {
    let (status, body) = service::launch(&s, &ctx, &headers, req).await?;
    Ok((status, ApiJson(body)).into_response())
}

async fn send_test(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(req): ApiJson<TestRequest>,
) -> ApiResult<StatusCode> {
    service::send_test(&s, &ctx, req).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct StatusBody {
    action: Action,
}

async fn set_status(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(b): ApiJson<StatusBody>,
) -> ApiResult<StatusCode> {
    service::set_status(&s, &ctx, id, b.action).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(ctx: OrgCtx, State(s): S, ApiPath(id): ApiPath<Uuid>) -> ApiResult<StatusCode> {
    service::remove(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
