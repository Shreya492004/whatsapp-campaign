use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use serde::Deserialize;
use uuid::Uuid;

use crate::billing::service;
use crate::billing::{BillingSnapshot, Checkout};
use crate::config::AppEnv;
use crate::error::{ApiError, ApiJson, ApiPath, ApiResult};
use crate::integrations::payments::{sign, FakePayments, SIGNATURE_HEADER};
use crate::permissions::Permission;
use crate::routes::{org, public, RouteDef};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    use Permission::{BillingManage as Manage, BillingView as View};
    vec![
        org(Method::GET, "/billing", Some(View), snapshot),
        org(
            Method::POST,
            "/billing/checkouts",
            Some(Manage),
            start_checkout,
        ),
        org(
            Method::GET,
            "/billing/checkouts/{id}",
            Some(Manage),
            get_checkout,
        ),
        org(
            Method::POST,
            "/billing/checkouts/{id}/simulate",
            Some(Manage),
            simulate,
        ),
        org(Method::POST, "/billing/retry", Some(Manage), retry),
        org(Method::PUT, "/billing/auto-renew", Some(Manage), auto_renew),
        public(
            Method::POST,
            "/webhooks/payments",
            crate::billing::webhook::receive,
        ),
    ]
}

type S = State<AppState>;

async fn snapshot(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<BillingSnapshot>> {
    Ok(ApiJson(service::snapshot(&s, &ctx).await?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckoutBody {
    plan_id: String,
    cycle: String,
}

async fn start_checkout(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(b): ApiJson<CheckoutBody>,
) -> ApiResult<(StatusCode, ApiJson<Checkout>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(service::start_plan_change(&s, &ctx, &b.plan_id, &b.cycle).await?),
    ))
}

async fn get_checkout(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<ApiJson<Checkout>> {
    Ok(ApiJson(service::checkout(&s, &ctx, id).await?))
}

async fn retry(ctx: OrgCtx, State(s): S) -> ApiResult<(StatusCode, ApiJson<Checkout>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(service::retry_payment(&s, &ctx).await?),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AutoRenew {
    cancel_at_period_end: bool,
}

async fn auto_renew(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(b): ApiJson<AutoRenew>,
) -> ApiResult<StatusCode> {
    service::set_cancel_at_period_end(&s, &ctx, b.cancel_at_period_end).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Outcome {
    outcome: String,
}

/// Development only: plays the fake provider's webhook for a checkout. The
/// body is signed and goes through the same verification as a real delivery.
async fn simulate(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(b): ApiJson<Outcome>,
) -> ApiResult<ApiJson<Checkout>> {
    let secret = match (s.payments.fake_secret(), s.config.app_env) {
        (Some(secret), env) if env != AppEnv::Production => secret.to_owned(),
        _ => return Err(ApiError::not_found("Not found.")),
    };
    let row = sqlx::query!(
        "SELECT provider_ref, amount FROM payment_checkouts WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&s.db)
    .await?
    .ok_or_else(|| ApiError::not_found("Checkout not found."))?;
    let body = FakePayments::event_body(&row.provider_ref, b.outcome == "success", row.amount);
    let raw = serde_json::to_vec(&body).map_err(|e| ApiError::from(anyhow::anyhow!(e)))?;
    let mut headers = HeaderMap::new();
    headers.insert(
        SIGNATURE_HEADER,
        HeaderValue::from_str(&sign(&secret, &raw))
            .map_err(|e| ApiError::from(anyhow::anyhow!(e)))?,
    );
    crate::billing::webhook::handle(&s, &headers, &raw).await?;
    Ok(ApiJson(service::checkout(&s, &ctx, id).await?))
}
