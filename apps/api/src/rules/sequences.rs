//! services/sequenceRules.ts — drip sequence timing.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StepTiming {
    pub delay: i64,
    /// "minutes" | "hours" | "days"
    pub unit: String,
}

fn unit_ms(unit: &str) -> i64 {
    match unit {
        "hours" => 3_600_000,
        "days" => 86_400_000,
        _ => 60_000,
    }
}

/// `stepOffsetMs`.
pub fn step_offset_ms(steps: &[StepTiming], index: usize) -> i64 {
    steps
        .iter()
        .take(index + 1)
        .map(|s| s.delay * unit_ms(&s.unit))
        .sum()
}

/// `describeDelay`.
pub fn describe_delay(step: &StepTiming, index: usize) -> String {
    if step.delay == 0 {
        return if index == 0 {
            "Right after joining"
        } else {
            "Immediately after the previous step"
        }
        .into();
    }
    let unit = if step.delay == 1 {
        &step.unit[..step.unit.len() - 1]
    } else {
        &step.unit
    };
    format!(
        "{} {unit} after {}",
        step.delay,
        if index == 0 {
            "joining"
        } else {
            "the previous step"
        }
    )
}

/// `dueAtMs`.
pub fn due_at(
    enrolled_at: DateTime<Utc>,
    shift_ms: i64,
    steps: &[StepTiming],
    index: usize,
) -> DateTime<Utc> {
    enrolled_at + Duration::milliseconds(step_offset_ms(steps, index) + shift_ms)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advanced {
    pub sent: usize,
    /// "active" | "completed" | "exited"
    pub status: &'static str,
    pub exit_reason: Option<&'static str>,
}

/// `advance`: steps due before the contact's first reply were sent; nothing after.
pub fn advance(
    enrolled_at: DateTime<Utc>,
    shift_ms: i64,
    sent: usize,
    steps: &[StepTiming],
    now: DateTime<Utc>,
    reply_at: Option<DateTime<Utc>>,
) -> Advanced {
    let cutoff = reply_at.unwrap_or(now);
    let mut sent = sent;
    while sent < steps.len() && due_at(enrolled_at, shift_ms, steps, sent) <= cutoff {
        sent += 1;
    }
    if reply_at.is_some() && sent < steps.len() {
        return Advanced {
            sent,
            status: "exited",
            exit_reason: Some("replied"),
        };
    }
    Advanced {
        sent,
        status: if sent >= steps.len() {
            "completed"
        } else {
            "active"
        },
        exit_reason: None,
    }
}

/// `holdShiftMs`: push-back that makes an overdue next step due at `at`.
pub fn hold_shift_ms(
    enrolled_at: DateTime<Utc>,
    shift_ms: i64,
    sent: usize,
    steps: &[StepTiming],
    at: DateTime<Utc>,
) -> i64 {
    if sent >= steps.len() {
        return 0;
    }
    let late = (at - due_at(enrolled_at, shift_ms, steps, sent)).num_milliseconds();
    late.max(0)
}
