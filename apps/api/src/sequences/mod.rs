//! Drip sequences (services/sequencesService.ts). Timing is the shared rule
//! `rules::sequences`; `engine::tick` enrols and advances contacts and queues
//! one `sequence.send` job per due message.

pub mod engine;
mod routes;
pub mod service;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use routes::routes;

pub const MAX_STEPS: usize = 10;

/// types/sequences.ts `SequenceStep`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub delay: i64,
    pub unit: String,
    pub template_id: String,
}

/// types/sequences.ts `SequenceEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    Tag {
        #[serde(rename = "tagId")]
        tag_id: String,
    },
    Segment {
        #[serde(rename = "segmentId")]
        segment_id: String,
    },
}

/// types/sequences.ts `Sequence`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sequence {
    pub id: Uuid,
    pub name: String,
    pub enabled: bool,
    pub entry: Entry,
    pub steps: Vec<Step>,
    pub exit_on_reply: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Sequence {
    pub fn timings(&self) -> Vec<crate::rules::sequences::StepTiming> {
        self.steps
            .iter()
            .map(|s| crate::rules::sequences::StepTiming {
                delay: s.delay,
                unit: s.unit.clone(),
            })
            .collect()
    }
}

/// sequencesService.ts `SequenceStats`.
#[derive(Debug, Clone, Serialize)]
pub struct SequenceStats {
    pub enrolled: i64,
    pub active: i64,
    pub completed: i64,
    pub exited: i64,
    pub steps: Vec<StepStats>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StepStats {
    pub sent: i64,
    pub waiting: i64,
}

/// sequencesService.ts `SequenceRow`.
#[derive(Debug, Serialize)]
pub struct SequenceRow {
    #[serde(flatten)]
    pub sequence: Sequence,
    pub stats: SequenceStats,
}

/// types/sequences.ts `Enrollment`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Enrollment {
    pub sequence_id: Uuid,
    pub contact_id: Uuid,
    pub enrolled_at: DateTime<Utc>,
    pub sent: i32,
    pub shift_ms: i64,
    pub status: String,
    pub exit_reason: Option<String>,
    pub updated_at: DateTime<Utc>,
}

/// sequencesService.ts `EnrollmentRow`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrollmentRow {
    #[serde(flatten)]
    pub enrollment: Enrollment,
    pub contact_name: String,
    pub next_step_at: Option<DateTime<Utc>>,
}

/// sequencesService.ts `SequenceDraft`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceDraft {
    pub name: String,
    pub entry: Entry,
    pub steps: Vec<Step>,
    pub exit_on_reply: bool,
}
