//! Teams and routing rules (services/routingService.ts). The decision itself
//! is the shared rule `rules::automation::decide_route`.

mod routes;
pub mod service;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::rules::automation::{Condition, Decision, Target};

pub use routes::routes;

/// types/routing.ts `Team`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamDto {
    pub id: Uuid,
    pub name: String,
    pub member_ids: Vec<Uuid>,
}

/// types/routing.ts `RoutingRule`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingRule {
    pub id: Uuid,
    pub name: String,
    pub enabled: bool,
    pub condition: Condition,
    pub target: Target,
    pub matched: i32,
}

/// types/routing.ts `RoutingSettings`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingSettings {
    pub max_open_per_agent: Option<i32>,
    pub fallback_team_id: Option<Uuid>,
    pub last_assigned: HashMap<String, String>,
}

/// routingService.ts `RoutingSnapshot`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingSnapshot {
    pub teams: Vec<TeamDto>,
    pub rules: Vec<RoutingRule>,
    pub settings: RoutingSettings,
    pub agents: Vec<crate::team::dto::Member>,
    pub loads: BTreeMap<Uuid, i64>,
    pub unassigned_open: i64,
}

/// routingService.ts `RuleInput`.
#[derive(Debug, Deserialize)]
pub struct RuleInput {
    pub name: String,
    pub condition: Condition,
    pub target: Target,
}

/// types/routing.ts `RoutingDecision`.
pub type RoutingDecision = Decision;
