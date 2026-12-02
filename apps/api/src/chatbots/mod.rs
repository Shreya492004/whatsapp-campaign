//! Chatbots (services/chatbotService.ts): the flow graphs, with validation
//! from the shared engine (rules/chatbot.rs). Live runs happen in the inbound
//! pipeline (automation::pipeline).

mod routes;
pub mod service;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::rules::chatbot::{Block, Connection};

pub use routes::routes;

/// types/chatbot.ts `ChatbotTrigger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Trigger {
    Keyword { keywords: Vec<String> },
    Manual,
}

/// types/chatbot.ts `Chatbot`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chatbot {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub trigger: Trigger,
    pub blocks: Vec<Block>,
    pub connections: Vec<Connection>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: String,
    pub runs: i32,
    pub completed: i32,
}

impl Chatbot {
    /// The engine's view of this bot.
    pub fn engine(&self) -> crate::rules::chatbot::Bot {
        crate::rules::chatbot::Bot {
            name: self.name.clone(),
            trigger: serde_json::to_value(&self.trigger).unwrap_or_default(),
            blocks: self.blocks.clone(),
            connections: self.connections.clone(),
        }
    }
}

/// chatbotService.ts `ChatbotDraft`.
#[derive(Debug, Clone, Deserialize)]
pub struct ChatbotDraft {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub trigger: Trigger,
    pub blocks: Vec<Block>,
    pub connections: Vec<Connection>,
}
