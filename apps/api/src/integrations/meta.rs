//! Meta WhatsApp Cloud API. `META_MODE=fake` (default) simulates Meta
//! in-process; `META_MODE=live` calls the Graph API (`meta_live.rs`).

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use rand::Rng;
use serde::{Deserialize, Serialize};

/// A failure reported by Meta (or the network), with a user-readable message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaError {
    pub code: String,
    pub message: String,
    /// Transient: retrying later may succeed (rate limit, 5xx, timeout).
    pub retryable: bool,
}

impl std::fmt::Display for MetaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Meta error {}: {}", self.code, self.message)
    }
}

impl std::error::Error for MetaError {}

/// What the frontend sends after Embedded Signup: the authorization code and
/// the ids Meta returned, plus the names shown to the customer.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub waba_id: Option<String>,
    #[serde(default)]
    pub phone_number_id: Option<String>,
    pub business_name: String,
    pub display_name: String,
    pub phone_number: String,
}

#[derive(Debug, Clone)]
pub struct ConnectedNumber {
    pub waba_id: String,
    pub phone_number_id: String,
    pub access_token: String,
    pub verification: String,
    pub quality: String,
    pub messaging_limit: String,
    pub send_rate_per_sec: i32,
}

/// A message to send. Templates are used outside the 24-hour window.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OutboundMessage {
    Template {
        name: String,
        language: String,
        /// Body variables in order ({{1}}, {{2}} …).
        params: Vec<String>,
    },
    Text {
        body: String,
    },
}

#[derive(Debug, Clone)]
pub struct SentMessage {
    /// Meta's message id (wamid), used to match status webhooks.
    pub provider_message_id: String,
}

/// A template sent to Meta for review.
#[derive(Debug, Clone, Serialize)]
pub struct TemplateSubmission {
    pub name: String,
    pub language: String,
    pub category: String,
    pub body: String,
    pub header: Option<String>,
    pub footer: Option<String>,
    pub buttons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateReview {
    pub provider_template_id: String,
    /// "pending", "approved", "rejected" or "paused".
    pub status: String,
    pub rejection_reason: Option<String>,
}

pub struct Ctx<'a> {
    pub waba_id: &'a str,
    pub phone_number_id: &'a str,
    pub access_token: &'a str,
}

#[async_trait]
pub trait MetaClient: Send + Sync {
    /// Exchanges the Embedded Signup code, subscribes the app to the WABA's
    /// webhooks and registers the number.
    async fn connect(&self, req: &ConnectRequest) -> Result<ConnectedNumber, MetaError>;
    async fn disconnect(&self, ctx: &Ctx<'_>) -> Result<(), MetaError>;
    async fn send_message(
        &self,
        ctx: &Ctx<'_>,
        to: &str,
        message: &OutboundMessage,
    ) -> Result<SentMessage, MetaError>;
    async fn submit_template(
        &self,
        ctx: &Ctx<'_>,
        template: &TemplateSubmission,
    ) -> Result<TemplateReview, MetaError>;
    async fn template_status(
        &self,
        ctx: &Ctx<'_>,
        provider_template_id: &str,
    ) -> Result<TemplateReview, MetaError>;
}

/// One call made to the fake, for test assertions.
#[derive(Debug, Clone, PartialEq)]
pub enum FakeCall {
    Connect {
        phone_number: String,
    },
    Disconnect {
        phone_number_id: String,
    },
    Send {
        phone_number_id: String,
        to: String,
        message: OutboundMessage,
    },
    SubmitTemplate {
        name: String,
    },
    TemplateStatus {
        id: String,
    },
}

#[derive(Default)]
struct FakeState {
    calls: Vec<FakeCall>,
    /// Errors returned by the next calls, in order.
    fail_next: Vec<MetaError>,
    /// Per recipient: always fail sends to this number with this error.
    failing_recipients: Vec<(String, MetaError)>,
    /// What `template_status` reports for submitted templates.
    template_outcome: Option<TemplateReview>,
    /// Submissions by fake provider id, to review them like the web demo.
    submissions: std::collections::HashMap<String, TemplateSubmission>,
    sequence: u64,
}

/// Deterministic in-process Meta. On the first status check a template is
/// approved, unless its body reads as promotional while categorised as
/// Utility (the web demo's simulated rejection), or a test set an outcome.
#[derive(Clone, Default)]
pub struct FakeMeta {
    state: Arc<Mutex<FakeState>>,
}

fn digits(n: usize) -> String {
    let mut rng = rand::rng();
    (0..n)
        .map(|_| char::from(b'0' + rng.random_range(0..10u8)))
        .collect()
}

impl FakeMeta {
    pub fn calls(&self) -> Vec<FakeCall> {
        self.state.lock().expect("fake meta").calls.clone()
    }

    pub fn sends(&self) -> Vec<(String, OutboundMessage)> {
        self.calls()
            .into_iter()
            .filter_map(|c| match c {
                FakeCall::Send { to, message, .. } => Some((to, message)),
                _ => None,
            })
            .collect()
    }

    pub fn fail_next(&self, err: MetaError) {
        self.state.lock().expect("fake meta").fail_next.push(err);
    }

    pub fn fail_recipient(&self, to: &str, err: MetaError) {
        self.state
            .lock()
            .expect("fake meta")
            .failing_recipients
            .push((to.to_owned(), err));
    }

    pub fn set_template_outcome(&self, review: TemplateReview) {
        self.state.lock().expect("fake meta").template_outcome = Some(review);
    }

    fn record(&self, call: FakeCall) -> Result<u64, MetaError> {
        let mut s = self.state.lock().expect("fake meta");
        s.calls.push(call);
        if !s.fail_next.is_empty() {
            return Err(s.fail_next.remove(0));
        }
        s.sequence += 1;
        Ok(s.sequence)
    }
}

#[async_trait]
impl MetaClient for FakeMeta {
    async fn connect(&self, req: &ConnectRequest) -> Result<ConnectedNumber, MetaError> {
        self.record(FakeCall::Connect {
            phone_number: req.phone_number.clone(),
        })?;
        // New portfolios start unverified with Meta's entry-level limit.
        Ok(ConnectedNumber {
            waba_id: req
                .waba_id
                .clone()
                .unwrap_or_else(|| format!("1048{}", digits(11))),
            phone_number_id: req
                .phone_number_id
                .clone()
                .unwrap_or_else(|| format!("1092{}", digits(11))),
            access_token: format!("fake-token-{}", digits(16)),
            verification: "unverified".into(),
            quality: "unknown".into(),
            messaging_limit: "250 business-initiated / 24h".into(),
            send_rate_per_sec: 20,
        })
    }

    async fn disconnect(&self, ctx: &Ctx<'_>) -> Result<(), MetaError> {
        self.record(FakeCall::Disconnect {
            phone_number_id: ctx.phone_number_id.into(),
        })?;
        Ok(())
    }

    async fn send_message(
        &self,
        ctx: &Ctx<'_>,
        to: &str,
        message: &OutboundMessage,
    ) -> Result<SentMessage, MetaError> {
        let seq = self.record(FakeCall::Send {
            phone_number_id: ctx.phone_number_id.into(),
            to: to.into(),
            message: message.clone(),
        })?;
        let failing = self
            .state
            .lock()
            .expect("fake meta")
            .failing_recipients
            .iter()
            .find(|(n, _)| n == to)
            .map(|(_, e)| e.clone());
        if let Some(err) = failing {
            return Err(err);
        }
        Ok(SentMessage {
            provider_message_id: format!("wamid.FAKE{seq:012}{}", digits(6)),
        })
    }

    async fn submit_template(
        &self,
        _ctx: &Ctx<'_>,
        template: &TemplateSubmission,
    ) -> Result<TemplateReview, MetaError> {
        let seq = self.record(FakeCall::SubmitTemplate {
            name: template.name.clone(),
        })?;
        let id = format!("tmpl_{seq:08}");
        self.state
            .lock()
            .expect("fake meta")
            .submissions
            .insert(id.clone(), template.clone());
        Ok(TemplateReview {
            provider_template_id: id,
            status: "pending".into(),
            rejection_reason: None,
        })
    }

    async fn template_status(
        &self,
        _ctx: &Ctx<'_>,
        provider_template_id: &str,
    ) -> Result<TemplateReview, MetaError> {
        self.record(FakeCall::TemplateStatus {
            id: provider_template_id.into(),
        })?;
        let (outcome, submission) = {
            let s = self.state.lock().expect("fake meta");
            (
                s.template_outcome.clone(),
                s.submissions.get(provider_template_id).cloned(),
            )
        };
        if let Some(mut review) = outcome {
            review.provider_template_id = provider_template_id.into();
            return Ok(review);
        }
        let promotional = submission.is_some_and(|t| {
            let body = t.body.to_lowercase();
            t.category == "utility"
                && ["offer", "sale", "discount", "% off"]
                    .iter()
                    .any(|w| body.contains(w))
        });
        Ok(if promotional {
            TemplateReview {
                provider_template_id: provider_template_id.into(),
                status: "rejected".into(),
                rejection_reason: Some(
                    "Promotional content submitted as Utility. Resubmit under the Marketing category."
                        .into(),
                ),
            }
        } else {
            TemplateReview {
                provider_template_id: provider_template_id.into(),
                status: "approved".into(),
                rejection_reason: None,
            }
        })
    }
}
