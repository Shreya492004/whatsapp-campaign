use axum::extract::State;
use axum::http::{Method, StatusCode};
use serde::Serialize;
use uuid::Uuid;

use crate::error::{ApiJson, ApiPath, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::rules::templates::TemplateInput;
use crate::state::AppState;
use crate::templates::service::{self, LibraryStarter};
use crate::templates::MessageTemplate;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    use Permission::{TemplatesManage as Manage, TemplatesView as View};
    vec![
        org(Method::GET, "/templates", Some(View), list),
        // listApproved: campaigns and the inbox (agents included) pick from these.
        org(Method::GET, "/templates/approved", None, approved),
        org(Method::GET, "/templates/{id}", Some(View), get),
        org(Method::POST, "/templates", Some(Manage), create_draft),
        org(Method::PUT, "/templates/{id}", Some(Manage), update_draft),
        org(Method::POST, "/templates/submit", Some(Manage), submit_new),
        org(
            Method::POST,
            "/templates/{id}/submit",
            Some(Manage),
            submit_existing,
        ),
        org(
            Method::POST,
            "/templates/{id}/duplicate",
            Some(Manage),
            duplicate,
        ),
        org(
            Method::POST,
            "/templates/from-library",
            Some(Manage),
            from_library,
        ),
        org(Method::DELETE, "/templates/{id}", Some(Manage), remove),
        org(Method::POST, "/templates/sync", Some(View), sync),
    ]
}

type S = State<AppState>;
type One = ApiResult<ApiJson<MessageTemplate>>;

async fn list(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Vec<MessageTemplate>>> {
    Ok(ApiJson(service::list(&s, &ctx).await?))
}

async fn approved(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Vec<MessageTemplate>>> {
    Ok(ApiJson(service::approved(&s, &ctx).await?))
}

async fn get(ctx: OrgCtx, State(s): S, ApiPath(id): ApiPath<Uuid>) -> One {
    Ok(ApiJson(service::get(&s, &ctx, id).await?))
}

async fn create_draft(ctx: OrgCtx, State(s): S, ApiJson(input): ApiJson<TemplateInput>) -> One {
    Ok(ApiJson(service::save_draft(&s, &ctx, input, None).await?))
}

async fn update_draft(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(input): ApiJson<TemplateInput>,
) -> One {
    Ok(ApiJson(
        service::save_draft(&s, &ctx, input, Some(id)).await?,
    ))
}

async fn submit_new(ctx: OrgCtx, State(s): S, ApiJson(input): ApiJson<TemplateInput>) -> One {
    Ok(ApiJson(service::submit(&s, &ctx, input, None).await?))
}

async fn submit_existing(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(input): ApiJson<TemplateInput>,
) -> One {
    Ok(ApiJson(service::submit(&s, &ctx, input, Some(id)).await?))
}

async fn duplicate(ctx: OrgCtx, State(s): S, ApiPath(id): ApiPath<Uuid>) -> One {
    Ok(ApiJson(service::duplicate(&s, &ctx, id).await?))
}

async fn from_library(ctx: OrgCtx, State(s): S, ApiJson(starter): ApiJson<LibraryStarter>) -> One {
    Ok(ApiJson(
        service::copy_from_library(&s, &ctx, starter).await?,
    ))
}

async fn remove(ctx: OrgCtx, State(s): S, ApiPath(id): ApiPath<Uuid>) -> ApiResult<StatusCode> {
    service::remove(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct Synced {
    changed: i64,
}

async fn sync(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Synced>> {
    Ok(ApiJson(Synced {
        changed: service::sync_status(&s, &ctx).await?,
    }))
}
