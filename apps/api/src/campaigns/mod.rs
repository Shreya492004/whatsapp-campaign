//! Campaigns (services/campaignsService.ts): drafts, eligibility, launch with
//! an Idempotency-Key, the paced send job, pause/resume/cancel, and delivery
//! statuses from Meta webhooks.

pub mod engine;
pub mod jobs;
pub mod refs;
pub mod repo;
mod routes;
pub mod service;
pub mod usage;

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::rules::audience::Audience;

pub use routes::routes;

/// types/campaigns.ts `CampaignStats`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct CampaignStats {
    pub total: i64,
    pub queued: i64,
    pub sent: i64,
    pub delivered: i64,
    pub read: i64,
    pub failed: i64,
    pub replied: i64,
    pub excluded: i64,
}

/// types/campaigns.ts `Campaign`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Campaign {
    pub id: Uuid,
    pub name: String,
    pub account_id: String,
    pub template_id: String,
    pub audience: Audience,
    pub variable_map: BTreeMap<String, String>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub timezone: String,
    pub status: String,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub stats: CampaignStats,
}

/// types/campaigns.ts `CampaignRecipient`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignRecipient {
    pub campaign_id: Uuid,
    pub contact_id: String,
    pub name: String,
    pub phone: String,
    pub status: String,
    pub error: Option<String>,
    pub updated_at: DateTime<Utc>,
}

/// types/campaigns.ts `CampaignDraft`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignDraft {
    pub name: String,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub template_id: String,
    pub audience: Audience,
    #[serde(default)]
    pub variable_map: BTreeMap<String, String>,
}
