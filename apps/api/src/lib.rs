//! Zenvora API: the multi-tenant WhatsApp Business backend for `apps/web`.

/// Hexagonal architecture: HTTP, SQL and external-service adapters.
pub mod adapters;
/// Hexagonal architecture: application use-cases (ports in, ports out).
pub mod application;
/// Hexagonal architecture: framework-independent business types and rules.
pub mod domain;
pub mod ports;

pub mod analytics;
pub mod app;
pub mod audit;
pub mod auth;
pub mod automation;
pub mod billing;
pub mod campaigns;
pub mod chatbots;
pub mod config;
pub mod contacts;
pub mod crypto;
pub mod dashboard;
pub mod delivery;
pub mod entitlements;
pub mod error;
pub mod idempotency;
pub mod inbox;
pub mod integrations;
pub mod jobs;
pub mod notifications;
pub mod permissions;
pub mod routes;
pub mod routing;
pub mod rules;
pub mod seed;
pub mod seed_data;
pub mod sequences;
pub mod settings;
pub mod state;
pub mod team;
pub mod telemetry;
pub mod templates;
pub mod tenancy;
pub mod uploads;
pub mod webhooks;
pub mod whatsapp;

pub use app::build_router;
pub use config::Config;
pub use error::{ApiError, ApiJson, ApiPath, ApiQuery, ApiResult};
pub use state::AppState;

/// Loads the shared rule files and the dummy password hash, so problems stop
/// startup instead of surfacing on a request.
pub fn init() {
    permissions::init();
    entitlements::init();
    auth::password::init();
}
