//! Meta WhatsApp webhooks.
//!
//! `GET /webhooks/meta` answers Meta's subscription handshake.
//! `POST /webhooks/meta` verifies `X-Hub-Signature-256` (HMAC-SHA256 of the
//! raw body with the app secret), splits the delivery into events, stores each
//! once (deduplicated by Meta's own ids) and queues one job per new event.
//! The response is fast; processing happens in the worker.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiQuery, ApiResult};
use crate::jobs::queue::{self, NewJob};
use crate::routes::{public, RouteDef};
use crate::state::AppState;
use crate::tenancy;
use crate::whatsapp::normalize_phone;

pub fn routes() -> Vec<RouteDef> {
    vec![
        public(Method::GET, "/webhooks/meta", verify),
        public(Method::POST, "/webhooks/meta", receive),
    ]
}

#[derive(Debug, Deserialize)]
pub struct VerifyQuery {
    #[serde(rename = "hub.mode")]
    mode: Option<String>,
    #[serde(rename = "hub.verify_token")]
    verify_token: Option<String>,
    #[serde(rename = "hub.challenge")]
    challenge: Option<String>,
}

async fn verify(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<VerifyQuery>,
) -> ApiResult<Response> {
    let ok = q.mode.as_deref() == Some("subscribe")
        && q.verify_token.as_deref() == Some(s.config.meta.verify_token.as_str());
    match (ok, q.challenge) {
        (true, Some(challenge)) => Ok((StatusCode::OK, challenge).into_response()),
        _ => Err(ApiError::forbidden("Webhook verification failed.")),
    }
}

pub fn sign(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

pub fn signature_valid(secret: &str, body: &[u8], header: Option<&str>) -> bool {
    let Some(hex_sig) = header.and_then(|h| h.strip_prefix("sha256=")) else {
        return false;
    };
    let Ok(expected) = hex::decode(hex_sig) else {
        return false;
    };
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(body);
    mac.verify_slice(&expected).is_ok()
}

/// One thing Meta told us, normalized.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MetaEvent {
    /// Delivery progress of a message we sent.
    Status {
        phone_number_id: String,
        wamid: String,
        /// sent | delivered | read | failed
        status: String,
        timestamp: i64,
        recipient: String,
        error_code: Option<String>,
        error_title: Option<String>,
    },
    /// A customer wrote to the business.
    Message {
        phone_number_id: String,
        wamid: String,
        from: String,
        profile_name: Option<String>,
        timestamp: i64,
        /// text | button | interactive | image | …
        message_type: String,
        text: Option<String>,
    },
    /// Meta changed a number's quality rating or messaging limit.
    Quality {
        waba_id: String,
        display_phone_number: String,
        event: String,
        current_limit: Option<String>,
    },
    /// Meta reviewed a template (approved, rejected, paused …).
    TemplateStatus {
        provider_template_id: String,
        event: String,
        reason: Option<String>,
    },
}

impl MetaEvent {
    /// Meta's own identity for the event, used to drop duplicates.
    pub fn provider_id(&self) -> String {
        match self {
            MetaEvent::Status { wamid, status, .. } => format!("status:{wamid}:{status}"),
            MetaEvent::Message { wamid, .. } => format!("message:{wamid}"),
            MetaEvent::Quality { .. } | MetaEvent::TemplateStatus { .. } => {
                let json = serde_json::to_vec(self).unwrap_or_default();
                format!("{}:{}", self.type_name(), hex::encode(Sha256::digest(json)))
            }
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            MetaEvent::Status { .. } => "status",
            MetaEvent::Message { .. } => "message",
            MetaEvent::Quality { .. } => "quality",
            MetaEvent::TemplateStatus { .. } => "template_status",
        }
    }
}

fn ts(v: &Value) -> i64 {
    v.as_str()
        .and_then(|s| s.parse().ok())
        .or_else(|| v.as_i64())
        .unwrap_or(0)
}

fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

/// Splits a webhook body into events. Unknown fields are ignored.
pub fn parse(body: &Value) -> Vec<MetaEvent> {
    let mut out = Vec::new();
    for entry in body["entry"].as_array().into_iter().flatten() {
        let waba_id = entry["id"].as_str().unwrap_or_default();
        for change in entry["changes"].as_array().into_iter().flatten() {
            let value = &change["value"];
            match change["field"].as_str() {
                Some("messages") => {
                    let pnid = value["metadata"]["phone_number_id"]
                        .as_str()
                        .unwrap_or_default();
                    for st in value["statuses"].as_array().into_iter().flatten() {
                        let err = &st["errors"][0];
                        out.push(MetaEvent::Status {
                            phone_number_id: pnid.into(),
                            wamid: s(&st["id"]).unwrap_or_default(),
                            status: s(&st["status"]).unwrap_or_default(),
                            timestamp: ts(&st["timestamp"]),
                            recipient: s(&st["recipient_id"]).unwrap_or_default(),
                            error_code: err["code"].as_i64().map(|c| c.to_string()),
                            error_title: s(&err["title"]).or_else(|| s(&err["message"])),
                        });
                    }
                    let names: Vec<(String, String)> = value["contacts"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|c| Some((s(&c["wa_id"])?, s(&c["profile"]["name"])?)))
                        .collect();
                    for m in value["messages"].as_array().into_iter().flatten() {
                        let from = s(&m["from"]).unwrap_or_default();
                        let message_type = s(&m["type"]).unwrap_or_else(|| "unknown".into());
                        let text = match message_type.as_str() {
                            "text" => s(&m["text"]["body"]),
                            "button" => s(&m["button"]["text"]),
                            "interactive" => s(&m["interactive"]["button_reply"]["title"])
                                .or_else(|| s(&m["interactive"]["list_reply"]["title"])),
                            _ => s(&m[message_type.as_str()]["caption"]),
                        };
                        out.push(MetaEvent::Message {
                            phone_number_id: pnid.into(),
                            wamid: s(&m["id"]).unwrap_or_default(),
                            profile_name: names
                                .iter()
                                .find(|(id, _)| *id == from)
                                .map(|(_, n)| n.clone()),
                            from,
                            timestamp: ts(&m["timestamp"]),
                            message_type,
                            text,
                        });
                    }
                }
                Some("phone_number_quality_update") => out.push(MetaEvent::Quality {
                    waba_id: waba_id.into(),
                    display_phone_number: s(&value["display_phone_number"]).unwrap_or_default(),
                    event: s(&value["event"]).unwrap_or_default(),
                    current_limit: s(&value["current_limit"]),
                }),
                Some("message_template_status_update") => out.push(MetaEvent::TemplateStatus {
                    provider_template_id: value["message_template_id"]
                        .as_i64()
                        .map(|n| n.to_string())
                        .or_else(|| s(&value["message_template_id"]))
                        .unwrap_or_default(),
                    event: s(&value["event"]).unwrap_or_default(),
                    reason: s(&value["reason"]).filter(|r| !r.is_empty() && r != "NONE"),
                }),
                _ => {}
            }
        }
    }
    out.retain(|e| match e {
        MetaEvent::Status { wamid, .. } | MetaEvent::Message { wamid, .. } => !wamid.is_empty(),
        MetaEvent::Quality { .. } => true,
        MetaEvent::TemplateStatus {
            provider_template_id,
            ..
        } => !provider_template_id.is_empty(),
    });
    out
}

/// Stores new events and queues their processing. Returns how many were new.
pub async fn ingest(state: &AppState, events: Vec<MetaEvent>) -> ApiResult<usize> {
    let mut tx = state.db.begin().await?;
    let mut new = 0;
    for event in events {
        let org = match &event {
            MetaEvent::Status {
                phone_number_id, ..
            }
            | MetaEvent::Message {
                phone_number_id, ..
            } => tenancy::resolve_phone_number_id(&mut *tx, phone_number_id).await?,
            MetaEvent::Quality {
                waba_id,
                display_phone_number,
                ..
            } => {
                let e164 = normalize_phone(&format!(
                    "+{}",
                    display_phone_number.trim_start_matches('+')
                ));
                tenancy::resolve_waba_phone(&mut *tx, waba_id, &e164).await?
            }
            MetaEvent::TemplateStatus {
                provider_template_id,
                ..
            } => tenancy::resolve_template(&mut *tx, provider_template_id).await?,
        };
        let payload =
            serde_json::to_value(&event).map_err(|e| ApiError::from(anyhow::anyhow!(e)))?;
        let id = sqlx::query_scalar!(
            "INSERT INTO webhook_events (provider, provider_event_id, organization_id, event_type, payload)
             VALUES ('meta', $1, $2, $3, $4)
             ON CONFLICT (provider, provider_event_id) DO NOTHING
             RETURNING id",
            event.provider_id(),
            org.as_ref().map(tenancy::OrgId::as_uuid),
            event.type_name(),
            payload
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(id) = id else { continue };
        new += 1;
        match &org {
            Some(org) => {
                let job = NewJob::new("meta.event", &serde_json::json!({ "eventId": id }))?
                    .org(org)
                    .unique(format!("meta-event:{id}"));
                queue::enqueue(&mut *tx, job).await?;
            }
            // A number no business has connected (any more): keep the record only.
            None => tracing::info!(
                event = id,
                "webhook for an unknown number; stored without processing"
            ),
        }
    }
    tx.commit().await?;
    Ok(new)
}

async fn receive(
    State(s): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<StatusCode> {
    let header = headers
        .get("x-hub-signature-256")
        .and_then(|v| v.to_str().ok());
    if !signature_valid(&s.config.meta.app_secret, &body, header) {
        tracing::warn!("rejected a Meta webhook with a bad signature");
        return Err(ApiError::unauthorized("Invalid webhook signature.").with_code("bad_signature"));
    }
    let json: Value = serde_json::from_slice(&body)
        .map_err(|_| ApiError::bad_request("The webhook body is not valid JSON."))?;
    ingest(&s, parse(&json)).await?;
    Ok(StatusCode::OK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signatures() {
        let body = br#"{"a":1}"#;
        let sig = sign("secret", body);
        assert!(signature_valid("secret", body, Some(&sig)));
        assert!(!signature_valid("other", body, Some(&sig)));
        assert!(!signature_valid("secret", br#"{"a":2}"#, Some(&sig)));
        assert!(!signature_valid("secret", body, None));
        assert!(!signature_valid("secret", body, Some("sha256=zz")));
    }

    #[test]
    fn parses_statuses_messages_and_quality() {
        let body = json!({
          "object": "whatsapp_business_account",
          "entry": [{ "id": "WABA1", "changes": [
            { "field": "messages", "value": {
                "metadata": { "phone_number_id": "PN1" },
                "contacts": [{ "wa_id": "919800000001", "profile": { "name": "Aarav" } }],
                "statuses": [
                  { "id": "wamid.A", "status": "delivered", "timestamp": "1700000000", "recipient_id": "919800000002" },
                  { "id": "wamid.B", "status": "failed", "timestamp": "1700000001", "recipient_id": "919800000003",
                    "errors": [{ "code": 131026, "title": "Message undeliverable" }] }
                ],
                "messages": [{ "id": "wamid.C", "from": "919800000001", "timestamp": "1700000002",
                               "type": "text", "text": { "body": "STOP" } }]
            }},
            { "field": "phone_number_quality_update", "value": {
                "display_phone_number": "919876543210", "event": "DOWNGRADE", "current_limit": "TIER_1K" } }
          ]}]
        });
        let events = parse(&body);
        assert_eq!(events.len(), 4);
        assert_eq!(events[0].provider_id(), "status:wamid.A:delivered");
        match &events[1] {
            MetaEvent::Status {
                error_code,
                error_title,
                ..
            } => {
                assert_eq!(error_code.as_deref(), Some("131026"));
                assert_eq!(error_title.as_deref(), Some("Message undeliverable"));
            }
            other => panic!("{other:?}"),
        }
        match &events[2] {
            MetaEvent::Message {
                text, profile_name, ..
            } => {
                assert_eq!(text.as_deref(), Some("STOP"));
                assert_eq!(profile_name.as_deref(), Some("Aarav"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(events[3].type_name(), "quality");
        assert_eq!(parse(&json!({"object": "page"})).len(), 0);
    }
}
