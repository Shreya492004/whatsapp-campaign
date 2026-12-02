//! Live Meta Graph API client (`META_MODE=live`). Not exercised by the test
//! suite, which uses `FakeMeta`; its request shapes follow the WhatsApp Cloud
//! API reference.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::{Client, Method, StatusCode};
use serde_json::{json, Value};

use crate::config::MetaSettings;
use crate::integrations::meta::{
    ConnectRequest, ConnectedNumber, Ctx, MetaClient, MetaError, OutboundMessage, SentMessage,
    TemplateReview, TemplateSubmission,
};

pub struct LiveMeta {
    http: Client,
    base: String,
    app_id: String,
    app_secret: String,
}

impl LiveMeta {
    pub fn new(settings: &MetaSettings) -> anyhow::Result<Self> {
        anyhow::ensure!(
            !settings.app_id.is_empty(),
            "META_APP_ID is required with META_MODE=live"
        );
        Ok(Self {
            http: Client::builder().timeout(Duration::from_secs(20)).build()?,
            base: format!("https://graph.facebook.com/{}", settings.graph_version),
            app_id: settings.app_id.clone(),
            app_secret: settings.app_secret.clone(),
        })
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Result<Value, MetaError> {
        let mut req = self.http.request(method, format!("{}/{}", self.base, path));
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let res = req.send().await.map_err(|e| MetaError {
            code: "network".into(),
            message: format!("Could not reach Meta: {e}"),
            retryable: true,
        })?;
        let status = res.status();
        let value: Value = res.json().await.unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(value);
        }
        let err = &value["error"];
        Err(MetaError {
            code: err["code"]
                .as_i64()
                .map(|c| c.to_string())
                .unwrap_or_else(|| status.as_u16().to_string()),
            message: err["message"]
                .as_str()
                .unwrap_or("Meta rejected the request.")
                .to_owned(),
            // 429, 5xx and Meta's throttling codes are worth retrying.
            retryable: status == StatusCode::TOO_MANY_REQUESTS
                || status.is_server_error()
                || matches!(
                    err["code"].as_i64(),
                    Some(4 | 80007 | 130429 | 131048 | 131056)
                ),
        })
    }
}

fn quality(raw: Option<&str>) -> String {
    match raw.unwrap_or("").to_ascii_uppercase().as_str() {
        "GREEN" => "high",
        "YELLOW" => "medium",
        "RED" => "low",
        _ => "unknown",
    }
    .into()
}

fn limit(raw: Option<&str>) -> (String, i32) {
    match raw.unwrap_or("") {
        "TIER_1K" => ("1K business-initiated / 24h".into(), 20),
        "TIER_10K" => ("10K business-initiated / 24h".into(), 40),
        "TIER_100K" => ("100K business-initiated / 24h".into(), 80),
        "TIER_UNLIMITED" => ("Unlimited business-initiated / 24h".into(), 80),
        _ => ("250 business-initiated / 24h".into(), 10),
    }
}

#[async_trait]
impl MetaClient for LiveMeta {
    async fn connect(&self, req: &ConnectRequest) -> Result<ConnectedNumber, MetaError> {
        let missing = |what: &str| MetaError {
            code: "signup_incomplete".into(),
            message: format!("Meta did not return the {what}. Please run the signup again."),
            retryable: false,
        };
        let code = req
            .code
            .as_deref()
            .ok_or_else(|| missing("authorization code"))?;
        let waba_id = req
            .waba_id
            .clone()
            .ok_or_else(|| missing("WhatsApp Business Account id"))?;
        let phone_number_id = req
            .phone_number_id
            .clone()
            .ok_or_else(|| missing("phone number id"))?;

        let token = self
            .call(
                Method::GET,
                &format!(
                    "oauth/access_token?client_id={}&client_secret={}&code={}",
                    self.app_id, self.app_secret, code
                ),
                None,
                None,
            )
            .await?["access_token"]
            .as_str()
            .ok_or_else(|| missing("access token"))?
            .to_owned();
        self.call(
            Method::POST,
            &format!("{waba_id}/subscribed_apps"),
            Some(&token),
            None,
        )
        .await?;
        let pin: String = {
            use rand::Rng;
            let mut rng = rand::rng();
            (0..6)
                .map(|_| char::from(b'0' + rng.random_range(0..10u8)))
                .collect()
        };
        self.call(
            Method::POST,
            &format!("{phone_number_id}/register"),
            Some(&token),
            Some(json!({ "messaging_product": "whatsapp", "pin": pin })),
        )
        .await?;
        let info = self
            .call(
                Method::GET,
                &format!("{phone_number_id}?fields=quality_rating,messaging_limit_tier,code_verification_status"),
                Some(&token),
                None,
            )
            .await?;
        let (messaging_limit, rate) = limit(info["messaging_limit_tier"].as_str());
        Ok(ConnectedNumber {
            waba_id,
            phone_number_id,
            access_token: token,
            verification: if info["code_verification_status"] == "VERIFIED" {
                "verified".into()
            } else {
                "pending".into()
            },
            quality: quality(info["quality_rating"].as_str()),
            messaging_limit,
            send_rate_per_sec: rate,
        })
    }

    async fn disconnect(&self, ctx: &Ctx<'_>) -> Result<(), MetaError> {
        self.call(
            Method::POST,
            &format!("{}/deregister", ctx.phone_number_id),
            Some(ctx.access_token),
            None,
        )
        .await?;
        Ok(())
    }

    async fn send_message(
        &self,
        ctx: &Ctx<'_>,
        to: &str,
        message: &OutboundMessage,
    ) -> Result<SentMessage, MetaError> {
        let to_digits: String = to.chars().filter(char::is_ascii_digit).collect();
        let body = match message {
            OutboundMessage::Template {
                name,
                language,
                params,
            } => json!({
                "messaging_product": "whatsapp",
                "to": to_digits,
                "type": "template",
                "template": {
                    "name": name,
                    "language": { "code": language },
                    "components": if params.is_empty() { json!([]) } else { json!([{
                        "type": "body",
                        "parameters": params.iter().map(|p| json!({"type": "text", "text": p})).collect::<Vec<_>>()
                    }]) }
                }
            }),
            OutboundMessage::Text { body } => json!({
                "messaging_product": "whatsapp",
                "to": to_digits,
                "type": "text",
                "text": { "body": body }
            }),
        };
        let res = self
            .call(
                Method::POST,
                &format!("{}/messages", ctx.phone_number_id),
                Some(ctx.access_token),
                Some(body),
            )
            .await?;
        let id = res["messages"][0]["id"].as_str().ok_or_else(|| MetaError {
            code: "no_message_id".into(),
            message: "Meta accepted the message but returned no id.".into(),
            retryable: false,
        })?;
        Ok(SentMessage {
            provider_message_id: id.to_owned(),
        })
    }

    async fn submit_template(
        &self,
        ctx: &Ctx<'_>,
        t: &TemplateSubmission,
    ) -> Result<TemplateReview, MetaError> {
        let mut components = Vec::new();
        if let Some(h) = &t.header {
            components.push(json!({"type": "HEADER", "format": "TEXT", "text": h}));
        }
        components.push(json!({"type": "BODY", "text": t.body}));
        if let Some(f) = &t.footer {
            components.push(json!({"type": "FOOTER", "text": f}));
        }
        if !t.buttons.is_empty() {
            components.push(json!({
                "type": "BUTTONS",
                "buttons": t.buttons.iter().map(|b| json!({"type": "QUICK_REPLY", "text": b})).collect::<Vec<_>>()
            }));
        }
        let res = self
            .call(
                Method::POST,
                &format!("{}/message_templates", ctx.waba_id),
                Some(ctx.access_token),
                Some(json!({
                    "name": t.name,
                    "language": t.language,
                    "category": t.category.to_ascii_uppercase(),
                    "components": components,
                })),
            )
            .await?;
        Ok(TemplateReview {
            provider_template_id: res["id"].as_str().unwrap_or_default().to_owned(),
            status: res["status"]
                .as_str()
                .unwrap_or("PENDING")
                .to_ascii_lowercase(),
            rejection_reason: None,
        })
    }

    async fn template_status(
        &self,
        ctx: &Ctx<'_>,
        provider_template_id: &str,
    ) -> Result<TemplateReview, MetaError> {
        let res = self
            .call(
                Method::GET,
                &format!("{provider_template_id}?fields=status,rejected_reason"),
                Some(ctx.access_token),
                None,
            )
            .await?;
        Ok(TemplateReview {
            provider_template_id: provider_template_id.to_owned(),
            status: res["status"]
                .as_str()
                .unwrap_or("PENDING")
                .to_ascii_lowercase(),
            rejection_reason: res["rejected_reason"]
                .as_str()
                .filter(|r| !r.is_empty() && *r != "NONE")
                .map(str::to_owned),
        })
    }
}
