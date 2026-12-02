//! `POST /webhooks/payments`: the payment provider's signed outcome.
//!
//! Verify the signature over the raw body, store the event once (by the
//! provider's event id), find the business from our own checkout row and
//! apply it. Processing is synchronous: payment events are rare, and the web
//! app expects the plan to be updated when the checkout completes.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde_json::Value;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Verifies, deduplicates and applies one webhook delivery.
pub async fn handle(state: &AppState, headers: &HeaderMap, body: &[u8]) -> ApiResult<()> {
    if !state.payments.verify(body, headers) {
        tracing::warn!("rejected a payment webhook with a bad signature");
        return Err(ApiError::unauthorized("Invalid webhook signature.").with_code("bad_signature"));
    }
    let json: Value = serde_json::from_slice(body)
        .map_err(|_| ApiError::bad_request("The webhook body is not valid JSON."))?;
    let Some(event) = state.payments.parse(&json) else {
        return Ok(());
    };
    let Some(org) = crate::tenancy::resolve_checkout(&state.db, &event.provider_ref).await? else {
        tracing::warn!(checkout = %event.provider_ref, "payment webhook for an unknown checkout");
        return Ok(());
    };
    let fresh = sqlx::query_scalar!(
        "INSERT INTO payment_events (provider_event_id, organization_id, type, amount, outcome, payload)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (provider_event_id) DO NOTHING RETURNING id",
        event.event_id,
        org.as_uuid(),
        event.type_name,
        event.amount,
        if event.succeeded { "succeeded" } else { "failed" },
        json
    )
    .fetch_optional(&state.db)
    .await?;
    if fresh.is_none() {
        return Ok(());
    }
    if let Err(e) = crate::billing::service::apply_event(state, &org, &event).await {
        // Let the provider's retry apply it.
        sqlx::query!(
            "DELETE FROM payment_events WHERE provider_event_id = $1",
            event.event_id
        )
        .execute(&state.db)
        .await?;
        return Err(e);
    }
    Ok(())
}

pub async fn receive(
    State(s): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<StatusCode> {
    handle(&s, &headers, &body).await?;
    Ok(StatusCode::OK)
}
