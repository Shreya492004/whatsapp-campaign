//! Team Inbox (services/inboxService.ts, repliesService.ts): conversations,
//! replies inside Meta's 24-hour window, templates outside it, notes with
//! mentions, favorites, blocking, assignment, ratings, settings, masking and
//! saved replies.

pub mod delivery;
pub mod refs;
pub mod replies;
pub mod repo;
mod routes;
pub mod service;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use routes::routes;

/// The labels a conversation can carry (`INBOX_LABELS`).
pub const INBOX_LABELS: [&str; 6] = [
    "Order",
    "Lead",
    "Payment",
    "Complaint",
    "Appointment",
    "Follow-up",
];
pub const DEFAULT_RATING_QUESTION: &str =
    "Thanks for chatting with us. How would you rate our help, from 1 (poor) to 5 (great)?";

/// types/inbox.ts `Message`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub direction: String,
    pub text: String,
    pub at: DateTime<Utc>,
    pub status: Option<String>,
    pub author: Option<String>,
    pub template_name: Option<String>,
}

/// types/inbox.ts `ConversationNote`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationNote {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub author_id: String,
    pub author: String,
    pub text: String,
    pub at: DateTime<Utc>,
    pub mentions: Vec<Uuid>,
}

/// types/inbox.ts `Rating`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rating {
    pub id: Uuid,
    pub asked_at: DateTime<Utc>,
    pub agent_id: String,
    pub score: Option<i16>,
    pub rated_at: Option<DateTime<Utc>>,
}

/// types/inbox.ts `Conversation`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: Uuid,
    pub contact_id: Uuid,
    pub account_id: String,
    pub status: String,
    pub assignee_id: Option<Uuid>,
    pub labels: Vec<String>,
    pub unread: i32,
    pub last_message_at: DateTime<Utc>,
    pub last_message_preview: String,
    pub last_customer_message_at: Option<DateTime<Utc>>,
    pub first_response_ms: Option<i64>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub favorite_by: Vec<Uuid>,
    pub blocked: bool,
    pub ratings: Vec<Rating>,
}

/// types/inbox.ts `InboxSettings` with defaults filled in.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InboxSettings {
    pub mask_phones_for_agents: bool,
    pub reply_target_minutes: Option<i64>,
    pub rating_enabled: bool,
    pub rating_question: String,
}

/// inboxService.ts `InboxRow`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InboxRow {
    #[serde(flatten)]
    pub conversation: Conversation,
    pub contact_name: String,
    pub contact_phone: String,
    pub last_direction: Option<String>,
    pub favorite: bool,
    pub mentions_me: bool,
    pub window_open: bool,
    pub waiting_since: Option<DateTime<Utc>>,
    pub overdue: bool,
}

/// inboxService.ts `InboxSnapshot`.
#[derive(Debug, Serialize)]
pub struct InboxSnapshot {
    pub conversations: Vec<InboxRow>,
    pub members: Vec<crate::team::dto::Member>,
    pub labels: Vec<&'static str>,
    pub settings: InboxSettings,
}

/// inboxService.ts `ThreadSnapshot`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadSnapshot {
    pub conversation: Conversation,
    pub contact: crate::contacts::Contact,
    pub messages: Vec<Message>,
    pub notes: Vec<ConversationNote>,
    pub window_open: bool,
    pub window_closes_at: Option<DateTime<Utc>>,
    pub waiting_since: Option<DateTime<Utc>>,
    pub overdue: bool,
    /// Conversations with this contact, ever.
    pub contact_conversations: i64,
    /// Campaign messages this contact received.
    pub contact_campaign_messages: i64,
}

/// inboxService.ts `RatingOutcome` (null when ratings are off).
#[derive(Debug, Serialize)]
pub struct RatingOutcome {
    pub sent: bool,
    pub reason: Option<String>,
}
