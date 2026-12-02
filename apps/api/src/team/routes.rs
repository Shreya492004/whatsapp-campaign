use axum::extract::State;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum_extra::extract::CookieJar;
use uuid::Uuid;

use crate::auth::extract::ClientInfo;
use crate::auth::tokens;
use crate::error::{ApiJson, ApiPath, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, public, RouteDef};
use crate::state::AppState;
use crate::team::dto::{
    AcceptRequest, AcceptResponse, Invitation, InviteRequest, Member, PublicInvitation,
    RoleRequest, StatusRequest, TeamSnapshot,
};
use crate::team::service;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    vec![
        org(Method::GET, "/team", Some(Permission::TeamView), snapshot),
        // listActiveMembers: assignment pickers; any member.
        org(Method::GET, "/members/active", None, active_members),
        org(
            Method::POST,
            "/invitations",
            Some(Permission::TeamInvite),
            invite,
        ),
        org(
            Method::POST,
            "/invitations/{id}/resend",
            Some(Permission::TeamInvite),
            resend,
        ),
        org(
            Method::POST,
            "/invitations/{id}/revoke",
            Some(Permission::TeamInvite),
            revoke,
        ),
        org(
            Method::PATCH,
            "/members/{id}/role",
            Some(Permission::TeamManage),
            change_role,
        ),
        org(
            Method::PATCH,
            "/members/{id}/status",
            Some(Permission::TeamManage),
            set_status,
        ),
        org(
            Method::DELETE,
            "/members/{id}",
            Some(Permission::TeamManage),
            remove,
        ),
        public(Method::GET, "/public/invitations/{id}", get_public),
        public(Method::POST, "/public/invitations/{id}/accept", accept),
    ]
}

async fn snapshot(ctx: OrgCtx, State(s): State<AppState>) -> ApiResult<ApiJson<TeamSnapshot>> {
    Ok(ApiJson(service::snapshot(&s, &ctx).await?))
}

async fn active_members(ctx: OrgCtx, State(s): State<AppState>) -> ApiResult<ApiJson<Vec<Member>>> {
    Ok(ApiJson(service::active_members(&s, &ctx).await?))
}

async fn invite(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiJson(input): ApiJson<InviteRequest>,
) -> ApiResult<(StatusCode, ApiJson<Invitation>)> {
    let invite = service::invite(&s, &ctx, &input.email, input.role).await?;
    Ok((StatusCode::CREATED, ApiJson(invite)))
}

async fn resend(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<StatusCode> {
    service::resend(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn revoke(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<StatusCode> {
    service::revoke(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn change_role(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(input): ApiJson<RoleRequest>,
) -> ApiResult<StatusCode> {
    service::change_role(&s, &ctx, id, input.role).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_status(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(input): ApiJson<StatusRequest>,
) -> ApiResult<StatusCode> {
    service::set_status(&s, &ctx, id, input.status).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<StatusCode> {
    service::remove(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_public(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<ApiJson<PublicInvitation>> {
    Ok(ApiJson(service::get_public(&s, id).await?))
}

async fn accept(
    State(s): State<AppState>,
    client: ClientInfo,
    jar: CookieJar,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(input): ApiJson<AcceptRequest>,
) -> ApiResult<Response> {
    let done = service::accept(&s, id, &input.name, input.password, &client).await?;
    let jar = jar.add(tokens::refresh_cookie(
        done.session.refresh_token,
        s.config.cookie_secure,
    ));
    let body = AcceptResponse {
        access_token: done.session.access_token,
        expires_in: done.session.expires_in,
        org_id: done.org_id,
        actor: done.actor,
    };
    Ok((jar, ApiJson(body)).into_response())
}
