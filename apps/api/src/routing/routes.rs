use axum::extract::State;
use axum::http::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiJson, ApiPath, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::routing::service;
use crate::routing::{RoutingSnapshot, RuleInput};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    use Permission::{AutomationManage as Manage, AutomationView as View};
    vec![
        org(Method::GET, "/routing", Some(View), snapshot),
        org(Method::POST, "/routing/teams", Some(Manage), create_team),
        org(
            Method::PUT,
            "/routing/teams/{id}",
            Some(Manage),
            update_team,
        ),
        org(
            Method::DELETE,
            "/routing/teams/{id}",
            Some(Manage),
            remove_team,
        ),
        org(Method::POST, "/routing/rules", Some(Manage), create_rule),
        org(
            Method::PUT,
            "/routing/rules/{id}",
            Some(Manage),
            update_rule,
        ),
        org(
            Method::POST,
            "/routing/rules/{id}/enabled",
            Some(Manage),
            toggle_rule,
        ),
        org(
            Method::POST,
            "/routing/rules/{id}/move",
            Some(Manage),
            move_rule,
        ),
        org(
            Method::DELETE,
            "/routing/rules/{id}",
            Some(Manage),
            remove_rule,
        ),
        org(
            Method::PUT,
            "/routing/settings",
            Some(Manage),
            save_settings,
        ),
        org(
            Method::POST,
            "/routing/route-unassigned",
            Some(Manage),
            route_unassigned,
        ),
    ]
}

type S = State<AppState>;
type Id = ApiPath<Uuid>;
type NoContent = ApiResult<StatusCode>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TeamInput {
    name: String,
    member_ids: Vec<Uuid>,
}

#[derive(Deserialize)]
struct Enabled {
    enabled: bool,
}

#[derive(Deserialize)]
struct Direction {
    direction: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsInput {
    max_open_per_agent: Option<i32>,
    fallback_team_id: Option<Uuid>,
}

#[derive(Serialize)]
struct Routed {
    assigned: i64,
    left: i64,
}

async fn snapshot(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<RoutingSnapshot>> {
    Ok(ApiJson(service::snapshot(&s, &ctx).await?))
}

async fn create_team(ctx: OrgCtx, State(s): S, ApiJson(b): ApiJson<TeamInput>) -> NoContent {
    service::save_team(&s, &ctx, &b.name, b.member_ids, None).await?;
    Ok(StatusCode::CREATED)
}

async fn update_team(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<TeamInput>,
) -> NoContent {
    service::save_team(&s, &ctx, &b.name, b.member_ids, Some(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_team(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> NoContent {
    service::remove_team(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn create_rule(ctx: OrgCtx, State(s): S, ApiJson(b): ApiJson<RuleInput>) -> NoContent {
    service::save_rule(&s, &ctx, b, None).await?;
    Ok(StatusCode::CREATED)
}

async fn update_rule(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<RuleInput>,
) -> NoContent {
    service::save_rule(&s, &ctx, b, Some(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn toggle_rule(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Enabled>,
) -> NoContent {
    service::toggle_rule(&s, &ctx, id, b.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn move_rule(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Direction>,
) -> NoContent {
    service::move_rule(&s, &ctx, id, b.direction).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_rule(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> NoContent {
    service::remove_rule(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn save_settings(ctx: OrgCtx, State(s): S, ApiJson(b): ApiJson<SettingsInput>) -> NoContent {
    service::save_settings(&s, &ctx, b.max_open_per_agent, b.fallback_team_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn route_unassigned(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Routed>> {
    let (assigned, left) = service::route_unassigned(&s, &ctx).await?;
    Ok(ApiJson(Routed { assigned, left }))
}
