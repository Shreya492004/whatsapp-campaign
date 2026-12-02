//! The payment provider. Checkout pages and card details stay with the
//! provider; Zenvora only creates a checkout and learns the outcome from the
//! provider's signed webhook (`POST /webhooks/payments`).
//!
//! `PAYMENTS_MODE=fake` (default): checkouts are created in-process and the
//! outcome is delivered by the dev-only simulate endpoint, which signs a
//! webhook body with the same secret and sends it through the same
//! verification. `PAYMENTS_MODE=live`: see `payments_live.rs`.

use async_trait::async_trait;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha256;

/// What Zenvora asks the provider to charge.
#[derive(Debug, Clone)]
pub struct CheckoutRequest<'a> {
    /// Our checkout id, echoed back by the provider.
    pub reference: &'a str,
    pub amount: i64,
    pub currency: &'a str,
    pub description: &'a str,
    pub customer_email: &'a str,
    pub return_url: &'a str,
}

#[derive(Debug, Clone)]
pub struct CheckoutSession {
    /// The provider's id for the checkout (matches webhooks to it).
    pub provider_ref: String,
    /// Where to send the payer; `None` for the fake provider.
    pub redirect_url: Option<String>,
}

/// A verified payment outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentEvent {
    /// The provider's event id (deduplication).
    pub event_id: String,
    pub provider_ref: String,
    pub succeeded: bool,
    pub amount: Option<i64>,
    pub type_name: String,
}

#[async_trait]
pub trait PaymentProvider: Send + Sync {
    async fn create_checkout(&self, req: CheckoutRequest<'_>) -> anyhow::Result<CheckoutSession>;
    /// Checks the webhook signature over the raw body.
    fn verify(&self, body: &[u8], headers: &axum::http::HeaderMap) -> bool;
    /// Reads the outcome from a verified body; `None` for events we ignore.
    fn parse(&self, body: &Value) -> Option<PaymentEvent>;
    /// The fake provider's signing secret (simulate endpoint); `None` when live.
    fn fake_secret(&self) -> Option<&str>;
}

pub const SIGNATURE_HEADER: &str = "x-zenvora-signature";

pub fn sign(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

pub fn verify_hmac(secret: &str, body: &[u8], header: Option<&str>) -> bool {
    let Some(sig) = header
        .and_then(|h| h.strip_prefix("sha256="))
        .and_then(|h| hex::decode(h).ok())
    else {
        return false;
    };
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(body);
    mac.verify_slice(&sig).is_ok()
}

/// In-process provider for development and tests.
#[derive(Clone)]
pub struct FakePayments {
    secret: String,
}

impl FakePayments {
    pub fn new(secret: impl Into<String>) -> Self {
        Self {
            secret: secret.into(),
        }
    }

    /// The webhook body the fake provider sends.
    pub fn event_body(provider_ref: &str, succeeded: bool, amount: i64) -> Value {
        serde_json::json!({
            "id": format!("evt_{}", uuid::Uuid::new_v4().simple()),
            "type": if succeeded { "payment.succeeded" } else { "payment.failed" },
            "data": { "checkout": provider_ref, "amount": amount }
        })
    }
}

#[async_trait]
impl PaymentProvider for FakePayments {
    async fn create_checkout(&self, _req: CheckoutRequest<'_>) -> anyhow::Result<CheckoutSession> {
        Ok(CheckoutSession {
            provider_ref: format!("fake_cs_{}", uuid::Uuid::new_v4().simple()),
            redirect_url: None,
        })
    }

    fn verify(&self, body: &[u8], headers: &axum::http::HeaderMap) -> bool {
        verify_hmac(
            &self.secret,
            body,
            headers.get(SIGNATURE_HEADER).and_then(|v| v.to_str().ok()),
        )
    }

    fn parse(&self, body: &Value) -> Option<PaymentEvent> {
        let type_name = body["type"].as_str()?.to_owned();
        let succeeded = match type_name.as_str() {
            "payment.succeeded" => true,
            "payment.failed" => false,
            _ => return None,
        };
        Some(PaymentEvent {
            event_id: body["id"].as_str()?.to_owned(),
            provider_ref: body["data"]["checkout"].as_str()?.to_owned(),
            succeeded,
            amount: body["data"]["amount"].as_i64(),
            type_name,
        })
    }

    fn fake_secret(&self) -> Option<&str> {
        Some(&self.secret)
    }
}
