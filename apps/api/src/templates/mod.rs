//! WhatsApp message templates (services/templatesService.ts): drafts,
//! validation with the shared rules, submission to Meta through the job
//! queue, and status updates from Meta (webhook or manual sync).

pub mod jobs;
pub mod repo;
mod routes;
pub mod service;
pub mod usage;

use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::rules::templates::{AuthSettings, Button, Variable};

pub use routes::routes;

/// types/templates.ts `MessageTemplate`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageTemplate {
    pub id: Uuid,
    pub name: String,
    pub language: String,
    pub category: String,
    /// Empty when the number was disconnected.
    pub account_id: String,
    pub header_format: String,
    pub header: String,
    pub header_media_name: Option<String>,
    pub body: String,
    pub footer: String,
    pub buttons: Vec<Button>,
    pub variables: Vec<Variable>,
    pub auth: Option<AuthSettings>,
    pub status: String,
    pub rejection_reason: Option<String>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}
