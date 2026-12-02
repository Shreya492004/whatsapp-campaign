//! Billing (services/billingService.ts): the subscription, plans, invoices
//! and usage, and plan changes paid through the payment provider.
//!
//! Entitlements change only in `service::apply_event`, reached only from a
//! payment webhook whose signature was verified (`webhook::receive`). The dev
//! simulate endpoint signs a body with the fake provider's secret and goes
//! through the same verification.

mod routes;
pub mod service;
pub mod webhook;

use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::entitlements::PlanDefinition;

pub use routes::routes;

/// types/billing.ts `Subscription`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    pub plan_id: String,
    pub status: String,
    pub cycle: String,
    pub current_period_end: DateTime<Utc>,
    pub cancel_at_period_end: bool,
    pub trial_ends_at: Option<DateTime<Utc>>,
}

/// types/billing.ts `Invoice`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invoice {
    pub id: Uuid,
    pub number: String,
    pub date: DateTime<Utc>,
    pub description: String,
    pub amount: i64,
    pub status: String,
}

/// types/billing.ts `UsageItem`.
#[derive(Debug, Clone, Serialize)]
pub struct UsageItem {
    pub key: &'static str,
    pub label: &'static str,
    pub used: f64,
    pub limit: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<&'static str>,
}

/// types/billing.ts `BillingSnapshot`.
#[derive(Debug, Serialize)]
pub struct BillingSnapshot {
    pub subscription: Subscription,
    pub plan: PlanDefinition,
    pub plans: Vec<PlanDefinition>,
    pub invoices: Vec<Invoice>,
    pub usage: Vec<UsageItem>,
}

/// A checkout as the web app sees it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checkout {
    pub id: Uuid,
    pub status: String,
    pub redirect_url: Option<String>,
}
