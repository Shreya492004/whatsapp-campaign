//! Inbound webhooks from integrations. Each verifies its signature, stores
//! events once (deduplicated by the provider's id) and hands processing to
//! the job queue.

pub mod meta;
pub mod process;

use crate::routes::RouteDef;

pub fn routes() -> Vec<RouteDef> {
    meta::routes()
}
