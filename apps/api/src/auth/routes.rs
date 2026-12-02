use axum::extract::State;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum_extra::extract::CookieJar;

use crate::audit;
use crate::auth::dto::{
    ChangePasswordRequest, ChooseOrgRequest, LoginRequest, LoginResponse, MeResponse,
    OrgSessionResponse, RegisterRequest, TokenResponse, UserDto, UserSession,
};
use crate::auth::extract::{AuthUser, ClientInfo};
use crate::auth::service::{self, RefreshOutcome};
use crate::auth::{repo, tokens};
use crate::error::{ApiError, ApiJson, ApiPath, ApiResult};
use crate::routes::{org, public, user, RouteDef};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    vec![
        public(Method::POST, "/auth/register", register),
        public(Method::POST, "/auth/login", login),
        public(Method::POST, "/auth/refresh", refresh),
        public(Method::POST, "/auth/logout", logout),
        user(Method::GET, "/auth/me", me),
        user(Method::POST, "/auth/choose-org", choose_org),
        user(Method::POST, "/auth/change-password", change_password),
        // settingsService.sessions / revokeSession. Sessions belong to the
        // user, but the sign-out is recorded in the active business's log.
        org(Method::GET, "/sessions", None, list_sessions),
        org(Method::DELETE, "/sessions/{id}", None, revoke_session),
    ]
}

fn with_refresh_cookie(state: &AppState, jar: CookieJar, token: String) -> CookieJar {
    jar.add(tokens::refresh_cookie(token, state.config.cookie_secure))
}

fn without_refresh_cookie(state: &AppState, jar: CookieJar) -> CookieJar {
    jar.add(tokens::clear_refresh_cookie(state.config.cookie_secure))
}

async fn register(
    State(state): State<AppState>,
    client: ClientInfo,
    jar: CookieJar,
    ApiJson(input): ApiJson<RegisterRequest>,
) -> ApiResult<Response> {
    let done = service::register(&state, input, &client).await?;
    let jar = with_refresh_cookie(&state, jar, done.session.refresh_token);
    let body = OrgSessionResponse {
        access_token: Some(done.session.access_token),
        expires_in: Some(done.session.expires_in),
        org_id: done.org_id,
        actor: done.actor,
    };
    Ok((StatusCode::CREATED, jar, ApiJson(body)).into_response())
}

async fn login(
    State(state): State<AppState>,
    client: ClientInfo,
    jar: CookieJar,
    ApiJson(input): ApiJson<LoginRequest>,
) -> ApiResult<Response> {
    let (session, result) = service::login(&state, &input.email, input.password, &client).await?;
    let jar = with_refresh_cookie(&state, jar, session.refresh_token);
    let body = LoginResponse {
        access_token: session.access_token,
        expires_in: session.expires_in,
        result,
    };
    Ok((jar, ApiJson(body)).into_response())
}

async fn refresh(State(state): State<AppState>, jar: CookieJar) -> ApiResult<Response> {
    let Some(presented) = jar
        .get(tokens::REFRESH_COOKIE)
        .map(|c| c.value().to_owned())
    else {
        return Err(tokens::session_ended());
    };
    match service::refresh(&state, &presented).await? {
        RefreshOutcome::Rotated {
            refresh_token,
            access_token,
            expires_in,
        } => {
            let jar = with_refresh_cookie(&state, jar, refresh_token);
            Ok((
                jar,
                ApiJson(TokenResponse {
                    access_token,
                    expires_in,
                }),
            )
                .into_response())
        }
        RefreshOutcome::Race => {
            Err(ApiError::unauthorized("Please try again.").with_code("refresh_retry"))
        }
        RefreshOutcome::Ended => {
            let jar = without_refresh_cookie(&state, jar);
            Ok((jar, tokens::session_ended()).into_response())
        }
    }
}

async fn logout(State(state): State<AppState>, jar: CookieJar) -> ApiResult<Response> {
    let presented = jar
        .get(tokens::REFRESH_COOKIE)
        .map(|c| c.value().to_owned());
    service::logout(&state, presented.as_deref()).await?;
    let jar = without_refresh_cookie(&state, jar);
    Ok((StatusCode::NO_CONTENT, jar).into_response())
}

async fn me(State(state): State<AppState>, auth: AuthUser) -> ApiResult<ApiJson<MeResponse>> {
    let user = repo::find_user(&state.db, auth.user_id).await?;
    let memberships = repo::memberships(&state.db, auth.user_id)
        .await?
        .into_iter()
        .filter(|m| m.active)
        .collect();
    Ok(ApiJson(MeResponse {
        user: UserDto {
            id: user.id,
            name: user.name,
            email: user.email,
        },
        memberships,
    }))
}

async fn choose_org(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiJson(input): ApiJson<ChooseOrgRequest>,
) -> ApiResult<ApiJson<OrgSessionResponse>> {
    let m = service::choose_org(&state, auth.user_id, input.org_id).await?;
    Ok(ApiJson(OrgSessionResponse {
        access_token: None,
        expires_in: None,
        org_id: m.org_id,
        actor: m.actor,
    }))
}

async fn change_password(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiJson(input): ApiJson<ChangePasswordRequest>,
) -> ApiResult<StatusCode> {
    service::change_password(&state, auth.user_id, input.current, input.next).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_sessions(
    ctx: OrgCtx,
    State(state): State<AppState>,
) -> ApiResult<ApiJson<Vec<UserSession>>> {
    Ok(ApiJson(
        repo::list_sessions(&state.db, ctx.user_id, ctx.session_id).await?,
    ))
}

/// `id` is a session id, or `others` for every session except this one.
async fn revoke_session(
    ctx: OrgCtx,
    State(state): State<AppState>,
    ApiPath(id): ApiPath<String>,
) -> ApiResult<StatusCode> {
    let action = if id == "others" {
        repo::revoke_all_other_sessions(&state.db, ctx.user_id, ctx.session_id).await?;
        "signed out all other sessions"
    } else {
        let target = uuid::Uuid::parse_str(&id)
            .map_err(|_| ApiError::not_found("That session was not found."))?;
        repo::revoke_other_session(&state.db, ctx.user_id, ctx.session_id, target).await?;
        "signed out a session"
    };
    audit::record(
        &state.db,
        ctx.org(),
        audit::By::from(&ctx.actor),
        "settings",
        action,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
