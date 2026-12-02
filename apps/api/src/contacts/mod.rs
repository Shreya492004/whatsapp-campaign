//! Contacts, tags, custom fields and saved lists (services/contactsService.ts),
//! plus CSV import/export jobs.

pub mod csv_jobs;
pub mod repo;
mod routes;
pub mod service;
pub mod usage;

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::rules::segments::{Groups, RuleContact};

pub use routes::routes;

/// types/contacts.ts `Contact`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    pub id: Uuid,
    pub name: String,
    pub phone: String,
    pub email: Option<String>,
    pub tag_ids: Vec<Uuid>,
    pub fields: HashMap<String, String>,
    pub consent: String,
    pub consent_source: Option<String>,
    pub consent_at: Option<DateTime<Utc>>,
    pub opted_out_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_message_at: Option<DateTime<Utc>>,
}

impl Contact {
    /// The view the shared rules (segments, audience) work on.
    pub fn rule_view(&self) -> RuleContact {
        RuleContact {
            name: self.name.clone(),
            phone: self.phone.clone(),
            email: self.email.clone(),
            tag_ids: self.tag_ids.iter().map(Uuid::to_string).collect(),
            fields: self.fields.clone(),
            consent: self.consent.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Tag {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CustomField {
    pub id: Uuid,
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub field_type: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub groups: Groups,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub tags: Option<i64>,
    pub custom_fields: Option<i64>,
    pub segments: Option<i64>,
}

/// contactsService.ts `ContactsSnapshot`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactsSnapshot {
    pub contacts: Vec<Contact>,
    pub tags: Vec<Tag>,
    pub custom_fields: Vec<CustomField>,
    pub segments: Vec<Segment>,
    pub limits: Limits,
    pub plan_name: String,
    pub csv_export: crate::entitlements::CsvExport,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationRef {
    pub id: Uuid,
    pub status: String,
    pub last_message_at: DateTime<Utc>,
    pub preview: String,
}

#[derive(Debug, Serialize)]
pub struct CampaignRef {
    pub id: Uuid,
    pub name: String,
    pub status: String,
    pub at: DateTime<Utc>,
}

/// contactsService.ts `ContactDetail`.
#[derive(Debug, Serialize)]
pub struct ContactDetail {
    pub contact: Contact,
    pub conversations: Vec<ConversationRef>,
    pub campaigns: Vec<CampaignRef>,
}

/// types/contacts.ts `ContactInput`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactInput {
    pub name: String,
    pub phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub tag_ids: Vec<Uuid>,
    #[serde(default)]
    pub fields: HashMap<String, String>,
    pub consent: Consent,
    #[serde(default)]
    pub consent_source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    OptedIn,
    OptedOut,
    Unknown,
}

impl Consent {
    pub fn as_str(self) -> &'static str {
        match self {
            Consent::OptedIn => "opted_in",
            Consent::OptedOut => "opted_out",
            Consent::Unknown => "unknown",
        }
    }
}

/// types/contacts.ts `ImportRow`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportRow {
    pub line: i64,
    pub name: String,
    pub phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub problem: Option<String>,
}

/// types/contacts.ts `ImportResult`.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ImportResult {
    pub created: i64,
    pub skipped: i64,
}
