//! services/inboxRules.ts — mentions, the 24-hour service window, waiting
//! time, overdue, and saved-reply filling.

use std::sync::LazyLock;

use chrono::{DateTime, Duration, Utc};
use regex::Regex;

pub const AUTOMATIC_AUTHOR: &str = "Automatic message";
pub const SERVICE_WINDOW: Duration = Duration::hours(24);

pub struct MentionCandidate<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub active: bool,
}

static HANDLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"@(\p{L}[\p{L}.'-]*)").expect("regex"));

/// `mentionsIn`: active teammates named as "@FirstName" or "@Full Name".
pub fn mentions_in(text: &str, members: &[MentionCandidate<'_>]) -> Vec<String> {
    let lower = text.to_lowercase();
    let handles: Vec<String> = HANDLE
        .captures_iter(&lower)
        .map(|c| c[1].to_owned())
        .collect();
    members
        .iter()
        .filter(|m| m.active)
        .filter(|m| {
            let name = m.name.to_lowercase();
            let first = name.split_whitespace().next().unwrap_or("");
            lower.contains(&format!("@{name}")) || handles.iter().any(|h| h == first)
        })
        .map(|m| m.id.to_owned())
        .collect()
}

/// `isWindowOpen`.
pub fn is_window_open(last_customer_message_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    last_customer_message_at.is_some_and(|t| now - t < SERVICE_WINDOW)
}

pub struct WaitingMessage<'a> {
    pub inbound: bool,
    pub at: DateTime<Utc>,
    pub author: Option<&'a str>,
}

/// `waitingSinceIn`: the customer's first message after our last reply.
pub fn waiting_since(
    status: &str,
    blocked: bool,
    messages: &[WaitingMessage<'_>],
) -> Option<DateTime<Utc>> {
    if status == "resolved" || blocked {
        return None;
    }
    let mut ordered: Vec<&WaitingMessage<'_>> = messages
        .iter()
        .filter(|m| m.author != Some(AUTOMATIC_AUTHOR))
        .collect();
    ordered.sort_by_key(|m| m.at);
    let mut since = None;
    for m in ordered {
        if m.inbound {
            since = since.or(Some(m.at));
        } else {
            since = None;
        }
    }
    since
}

/// `isOverdueBy`.
pub fn is_overdue(
    since: Option<DateTime<Utc>>,
    target_minutes: Option<i64>,
    now: DateTime<Utc>,
) -> bool {
    match (since, target_minutes) {
        (Some(s), Some(t)) => now - s > Duration::minutes(t),
        _ => false,
    }
}

/// `fillReply`: {name} and {first_name} from the contact.
pub fn fill_reply(text: &str, name: Option<&str>) -> String {
    let name = name
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or("there");
    let first = name.split_whitespace().next().unwrap_or(name);
    text.replace("{name}", name).replace("{first_name}", first)
}
