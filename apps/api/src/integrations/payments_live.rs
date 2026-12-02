//! Live payment provider (`PAYMENTS_MODE=live`): Razorpay Payment Links,
//! chosen because plan prices are in INR. The payment provider is still an
//! open decision (plan §18); another provider only needs this trait.
//!
//! Not exercised by the test suite (which uses `FakePayments`); the request
//! and webhook shapes follow Razorpay's API reference:
//! * checkout: `POST /v1/payment_links` (amount in paise), basic auth;
//! * webhook: `X-Razorpay-Signature` = hex HMAC-SHA256 of the raw body with
//!   the webhook secret; events `payment_link.paid`, `payment_link.expired`,
//!   `payment_link.cancelled`.

use std::time::Duration;

use anyhow::Context;
use async_trait::async_trait;
use hmac::{Hmac, Mac};
use reqwest::Client;
use serde_json::{json, Value};
use sha2::Sha256;

use crate::integrations::payments::{
    CheckoutRequest, CheckoutSession, PaymentEvent, PaymentProvider,
};

pub struct RazorpaySettings {
    pub key_id: String,
    pub key_secret: String,
    pub webhook_secret: String,
}

pub struct LivePayments {
    http: Client,
    settings: RazorpaySettings,
}

impl LivePayments {
    pub fn new(settings: RazorpaySettings) -> anyhow::Result<Self> {
        anyhow::ensure!(
            !settings.key_id.is_empty() && !settings.key_secret.is_empty(),
            "RAZORPAY_KEY_ID and RAZORPAY_KEY_SECRET are required with PAYMENTS_MODE=live"
        );
        Ok(Self {
            http: Client::builder().timeout(Duration::from_secs(20)).build()?,
            settings,
        })
    }
}

#[async_trait]
impl PaymentProvider for LivePayments {
    async fn create_checkout(&self, req: CheckoutRequest<'_>) -> anyhow::Result<CheckoutSession> {
        let body = json!({
            // Our prices are whole rupees; Razorpay wants paise.
            "amount": req.amount * 100,
            "currency": req.currency,
            "description": req.description,
            "reference_id": req.reference,
            "customer": { "email": req.customer_email },
            "notify": { "email": false, "sms": false },
            "callback_url": req.return_url,
            "callback_method": "get",
            "notes": { "zenvora_checkout": req.reference }
        });
        let res = self
            .http
            .post("https://api.razorpay.com/v1/payment_links")
            .basic_auth(&self.settings.key_id, Some(&self.settings.key_secret))
            .json(&body)
            .send()
            .await
            .context("Razorpay request")?;
        let status = res.status();
        let value: Value = res.json().await.context("Razorpay response")?;
        anyhow::ensure!(
            status.is_success(),
            "Razorpay refused the payment link ({status}): {value}"
        );
        Ok(CheckoutSession {
            provider_ref: value["id"].as_str().context("payment link id")?.to_owned(),
            redirect_url: value["short_url"].as_str().map(str::to_owned),
        })
    }

    fn verify(&self, body: &[u8], headers: &axum::http::HeaderMap) -> bool {
        let Some(sig) = headers
            .get("x-razorpay-signature")
            .and_then(|v| v.to_str().ok())
            .and_then(|h| hex::decode(h).ok())
        else {
            return false;
        };
        let mut mac = Hmac::<Sha256>::new_from_slice(self.settings.webhook_secret.as_bytes())
            .expect("any key length");
        mac.update(body);
        mac.verify_slice(&sig).is_ok()
    }

    fn parse(&self, body: &Value) -> Option<PaymentEvent> {
        let type_name = body["event"].as_str()?.to_owned();
        let succeeded = match type_name.as_str() {
            "payment_link.paid" => true,
            "payment_link.expired" | "payment_link.cancelled" => false,
            _ => return None,
        };
        let link = &body["payload"]["payment_link"]["entity"];
        let provider_ref = link["id"].as_str()?.to_owned();
        Some(PaymentEvent {
            // One outcome per link: the link id and event name identify it.
            event_id: format!("{type_name}:{provider_ref}"),
            provider_ref,
            succeeded,
            amount: link["amount_paid"]
                .as_i64()
                .filter(|_| succeeded)
                .map(|paise| paise / 100),
            type_name,
        })
    }

    fn fake_secret(&self) -> Option<&str> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider() -> LivePayments {
        LivePayments::new(RazorpaySettings {
            key_id: "k".into(),
            key_secret: "s".into(),
            webhook_secret: "whsec".into(),
        })
        .unwrap()
    }

    #[test]
    fn verifies_and_parses_a_paid_link() {
        let p = provider();
        let body = json!({ "event": "payment_link.paid", "payload": { "payment_link": { "entity": { "id": "plink_1", "amount_paid": 399900 } } } });
        let raw = serde_json::to_vec(&body).unwrap();
        let mut mac = Hmac::<Sha256>::new_from_slice(b"whsec").unwrap();
        mac.update(&raw);
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            "x-razorpay-signature",
            hex::encode(mac.finalize().into_bytes()).parse().unwrap(),
        );
        assert!(p.verify(&raw, &headers));
        assert!(!p.verify(b"{}", &headers));
        let e = p.parse(&body).unwrap();
        assert_eq!(
            (e.provider_ref.as_str(), e.succeeded, e.amount),
            ("plink_1", true, Some(3999))
        );
    }
}
