use axum::extract::State;
use axum::http::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiJson, ApiPath, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::sequences::service;
use crate::sequences::{EnrollmentRow, Sequence, SequenceDraft, SequenceRow};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    use Permission::{CampaignsManage as Manage, CampaignsView as View};
    vec![
        org(Method::GET, "/sequences", Some(View), list),
        org(Method::POST, "/sequences", Some(Manage), create),
        org(Method::GET, "/sequences/{id}", Some(View), get),
        org(Method::PUT, "/sequences/{id}", Some(Manage), update),
        org(
            Method::POST,
            "/sequences/{id}/enabled",
            Some(Manage),
            set_enabled,
        ),
        org(Method::DELETE, "/sequences/{id}", Some(Manage), remove),
    ]
}

type S = State<AppState>;
type Id = ApiPath<Uuid>;

#[derive(Serialize)]
struct Detail {
    sequence: SequenceRow,
    enrollments: Vec<EnrollmentRow>,
}

#[derive(Deserialize)]
struct Enabled {
    enabled: bool,
}

#[derive(Serialize)]
struct Released {
    released: i64,
}

async fn list(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Vec<SequenceRow>>> {
    Ok(ApiJson(service::list(&s, &ctx).await?))
}

async fn get(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> ApiResult<ApiJson<Detail>> {
    let (sequence, enrollments) = service::get(&s, &ctx, id).await?;
    Ok(ApiJson(Detail {
        sequence,
        enrollments,
    }))
}

async fn create(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(b): ApiJson<SequenceDraft>,
) -> ApiResult<(StatusCode, ApiJson<Sequence>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(service::save(&s, &ctx, b, None).await?),
    ))
}

async fn update(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<SequenceDraft>,
) -> ApiResult<ApiJson<Sequence>> {
    Ok(ApiJson(service::save(&s, &ctx, b, Some(id)).await?))
}

async fn set_enabled(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Enabled>,
) -> ApiResult<ApiJson<Released>> {
    Ok(ApiJson(Released {
        released: service::set_enabled(&s, &ctx, id, b.enabled).await?,
    }))
}

async fn remove(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> ApiResult<StatusCode> {
    service::remove(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
