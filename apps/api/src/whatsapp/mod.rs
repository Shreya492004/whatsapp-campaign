//! WhatsApp Business numbers (services/whatsappService.ts). Meta tokens are
//! stored encrypted and never returned by the API.

pub mod repo;
mod routes;
pub mod service;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::audit::AuditEntry;

pub use routes::routes;

/// types/whatsapp.ts `ConnectionError`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionError {
    pub code: String,
    pub message: String,
    pub hint: String,
}

/// types/whatsapp.ts `WhatsAppAccount`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsAppAccount {
    pub id: Uuid,
    pub business_name: String,
    pub display_name: String,
    pub phone_number: String,
    pub waba_id: String,
    pub phone_number_id: String,
    pub status: String,
    pub verification: String,
    pub quality: String,
    pub messaging_limit: String,
    pub is_default: bool,
    pub connected_at: DateTime<Utc>,
    pub connected_by: String,
    pub last_webhook_at: Option<DateTime<Utc>>,
    pub error: Option<ConnectionError>,
}

/// types/whatsapp.ts `WhatsAppSnapshot`. `accountLimit` is null for Custom.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsAppSnapshot {
    pub accounts: Vec<WhatsAppAccount>,
    pub audit: Vec<AuditEntry>,
    pub account_limit: Option<i64>,
    pub plan_name: String,
}

/// `normalizePhone`: digits with a leading + when the input had one.
pub fn normalize_phone(value: &str) -> String {
    let trimmed = value.trim();
    let digits: String = trimmed.chars().filter(char::is_ascii_digit).collect();
    if trimmed.starts_with('+') {
        format!("+{digits}")
    } else {
        digits
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn normalizes_like_the_web() {
        assert_eq!(super::normalize_phone(" +91 98765-43210 "), "+919876543210");
        assert_eq!(super::normalize_phone("(415) 555 0100"), "4155550100");
    }
}
