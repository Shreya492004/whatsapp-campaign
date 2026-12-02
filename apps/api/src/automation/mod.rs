//! Automation (services/automationService.ts): workflows, keyword actions and
//! the default action, plus the inbound message pipeline that runs them and
//! the jobs that send automatic replies.

pub mod jobs;
pub mod pipeline;
mod routes;
pub mod send;
pub mod service;
pub mod usage;

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use routes::routes;

pub const WORKFLOW_TYPES: [&str; 6] = [
    "welcome",
    "keyword",
    "business_hours",
    "assign",
    "follow_up",
    "agent_notify",
];

/// A workflow type's settings: (key, field label, required).
pub type WorkflowFields = &'static [(&'static str, &'static str, bool)];

/// config/automation.ts `WORKFLOW_TYPES`: (label, settings).
pub fn workflow_type(kind: &str) -> Option<(&'static str, WorkflowFields)> {
    Some(match kind {
        "welcome" => (
            "Welcome response",
            &[
                ("message", "Welcome message", true),
                ("chatbotId", "Then start a chatbot (optional)", false),
            ],
        ),
        "keyword" => (
            "Keyword reply",
            &[("keywords", "Keywords", true), ("reply", "Reply", true)],
        ),
        "business_hours" => (
            "Business-hours reply",
            &[
                ("days", "Open days", true),
                ("start", "Opens at", true),
                ("end", "Closes at", true),
                ("awayMessage", "Away message", true),
            ],
        ),
        "assign" => (
            "Assign conversation",
            &[
                ("strategy", "Assignment", true),
                ("agentId", "Agent", false),
            ],
        ),
        "follow_up" => (
            "Basic follow-up",
            &[
                ("afterHours", "Follow up after", true),
                ("message", "Follow-up message", true),
            ],
        ),
        "agent_notify" => (
            "Agent notification",
            &[("event", "When", true), ("channel", "Notify by", true)],
        ),
        _ => return None,
    })
}

/// types/automation.ts `Workflow`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workflow {
    pub id: Uuid,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub enabled: bool,
    pub config: BTreeMap<String, String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub runs: i32,
    pub last_run_at: Option<DateTime<Utc>>,
}

/// types/automation.ts `WorkflowRun`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRun {
    pub id: Uuid,
    pub workflow_id: String,
    pub workflow_name: String,
    pub at: DateTime<Utc>,
    pub contact_name: String,
    pub result: String,
    pub detail: String,
}

/// types/automation.ts `KeywordAction`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeywordAction {
    pub id: Uuid,
    pub keywords: Vec<String>,
    #[serde(rename = "match")]
    pub match_kind: String,
    pub reply: String,
    pub saved_reply_id: Option<Uuid>,
    pub chatbot_id: Option<Uuid>,
    pub opt_out: bool,
    pub enabled: bool,
    pub triggered: i32,
    pub updated_at: DateTime<Utc>,
}

/// types/automation.ts `DefaultAction`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DefaultAction {
    pub enabled: bool,
    pub message: String,
    pub wait_minutes: i64,
    pub once_per_day: bool,
}

impl Default for DefaultAction {
    fn default() -> Self {
        Self {
            enabled: false,
            message: String::new(),
            wait_minutes: 15,
            once_per_day: true,
        }
    }
}

/// automationService.ts `AutomationSnapshot`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationSnapshot {
    pub workflows: Vec<Workflow>,
    pub runs: Vec<WorkflowRun>,
    pub limit: Option<i64>,
    pub plan_name: String,
    pub keyword_actions: Vec<KeywordAction>,
    pub default_action: DefaultAction,
    pub saved_replies: Vec<crate::inbox::replies::SavedReply>,
}
