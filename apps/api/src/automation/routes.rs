use axum::extract::State;
use axum::http::{Method, StatusCode};
use serde::Deserialize;
use uuid::Uuid;

use crate::automation::service::{self, KeywordActionInput, WorkflowInput};
use crate::automation::AutomationSnapshot;
use crate::error::{ApiJson, ApiPath, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    use Permission::{AutomationManage as Manage, AutomationView as View};
    vec![
        org(Method::GET, "/automation", Some(View), list),
        org(Method::POST, "/automation/workflows", Some(Manage), create),
        org(
            Method::PUT,
            "/automation/workflows/order",
            Some(Manage),
            reorder,
        ),
        org(
            Method::PUT,
            "/automation/workflows/{id}",
            Some(Manage),
            update,
        ),
        org(
            Method::POST,
            "/automation/workflows/{id}/enabled",
            Some(Manage),
            toggle,
        ),
        org(
            Method::DELETE,
            "/automation/workflows/{id}",
            Some(Manage),
            remove,
        ),
        org(
            Method::POST,
            "/automation/keyword-actions",
            Some(Manage),
            create_keyword,
        ),
        org(
            Method::PUT,
            "/automation/keyword-actions/{id}",
            Some(Manage),
            update_keyword,
        ),
        org(
            Method::POST,
            "/automation/keyword-actions/{id}/enabled",
            Some(Manage),
            toggle_keyword,
        ),
        org(
            Method::DELETE,
            "/automation/keyword-actions/{id}",
            Some(Manage),
            remove_keyword,
        ),
        org(
            Method::PUT,
            "/automation/default-action",
            Some(Manage),
            save_default,
        ),
    ]
}

type S = State<AppState>;
type Id = ApiPath<Uuid>;
type NoContent = ApiResult<StatusCode>;

#[derive(Deserialize)]
struct Enabled {
    enabled: bool,
}

#[derive(Deserialize)]
struct Ids {
    ids: Vec<Uuid>,
}

async fn list(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<AutomationSnapshot>> {
    Ok(ApiJson(service::list(&s, &ctx).await?))
}

async fn create(ctx: OrgCtx, State(s): S, ApiJson(b): ApiJson<WorkflowInput>) -> NoContent {
    service::save(&s, &ctx, b, None).await?;
    Ok(StatusCode::CREATED)
}

async fn update(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<WorkflowInput>,
) -> NoContent {
    service::save(&s, &ctx, b, Some(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn toggle(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Enabled>,
) -> NoContent {
    service::toggle(&s, &ctx, id, b.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> NoContent {
    service::remove(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reorder(ctx: OrgCtx, State(s): S, ApiJson(b): ApiJson<Ids>) -> NoContent {
    service::reorder(&s, &ctx, b.ids).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn create_keyword(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(b): ApiJson<KeywordActionInput>,
) -> NoContent {
    service::save_keyword_action(&s, &ctx, b, None).await?;
    Ok(StatusCode::CREATED)
}

async fn update_keyword(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<KeywordActionInput>,
) -> NoContent {
    service::save_keyword_action(&s, &ctx, b, Some(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn toggle_keyword(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Enabled>,
) -> NoContent {
    service::toggle_keyword_action(&s, &ctx, id, b.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_keyword(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> NoContent {
    service::remove_keyword_action(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn save_default(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(b): ApiJson<service::DefaultActionInput>,
) -> NoContent {
    service::save_default_action(&s, &ctx, b).await?;
    Ok(StatusCode::NO_CONTENT)
}
