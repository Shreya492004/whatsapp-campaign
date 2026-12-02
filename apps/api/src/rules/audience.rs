//! services/audience.ts — who a campaign or list reaches.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::rules::segments::{matches_groups, Groups, RuleContact};

/// types/campaigns.ts `CampaignAudience`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Audience {
    /// "all" | "tags" | "segment"
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    #[serde(default)]
    pub segment_id: Option<String>,
}

/// types/campaigns.ts `EligibilitySummary`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EligibilitySummary {
    pub matched: i64,
    pub opted_out: i64,
    pub no_consent: i64,
    pub eligible: i64,
}

/// `resolveAudience`: indexes of the contacts the audience reaches, in order.
pub fn resolve_audience(
    audience: &Audience,
    contacts: &[RuleContact],
    segments: &HashMap<String, Groups>,
) -> Vec<usize> {
    let all = 0..contacts.len();
    match audience.kind.as_str() {
        "all" => all.collect(),
        "tags" => all
            .filter(|&i| {
                audience
                    .tag_ids
                    .iter()
                    .any(|t| contacts[i].tag_ids.contains(t))
            })
            .collect(),
        "segment" => match audience.segment_id.as_ref().and_then(|id| segments.get(id)) {
            Some(groups) => all
                .filter(|&i| matches_groups(&contacts[i], groups))
                .collect(),
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// `isEligible`: only contacts with recorded opt-in may receive campaign messages.
pub fn is_eligible(contact: &RuleContact) -> bool {
    contact.consent == "opted_in"
}

/// `summarizeEligibility`.
pub fn summarize<'a>(matched: impl IntoIterator<Item = &'a RuleContact>) -> EligibilitySummary {
    let mut s = EligibilitySummary::default();
    for c in matched {
        s.matched += 1;
        match c.consent.as_str() {
            "opted_out" => s.opted_out += 1,
            "unknown" => s.no_consent += 1,
            _ => {}
        }
        if is_eligible(c) {
            s.eligible += 1;
        }
    }
    s
}

/// `resolveSource`: a variable's data source for one contact, e.g. "field.city".
pub fn resolve_source(contact: &RuleContact, source: &str, fallback: &str) -> String {
    match source {
        "contact.name" => contact.name.split(' ').next().unwrap_or("").to_owned(),
        "contact.full_name" => contact.name.clone(),
        "contact.phone" => contact.phone.clone(),
        "contact.email" => contact.email.clone().unwrap_or_else(|| fallback.to_owned()),
        s if s.starts_with("field.") => match contact.fields.get(&s[6..]) {
            Some(v) if !v.is_empty() => v.clone(),
            _ => fallback.to_owned(),
        },
        _ => fallback.to_owned(),
    }
}

/// `fillPlaceholders`: replaces {{n}} with values; unknown ones stay as written.
pub fn fill_placeholders(text: &str, values: &HashMap<u32, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() && after[digits.len()..].starts_with("}}") {
            match digits.parse::<u32>().ok().and_then(|n| values.get(&n)) {
                Some(v) => out.push_str(v),
                None => out.push_str(&format!("{{{{{digits}}}}}")),
            }
            rest = &after[digits.len() + 2..];
        } else {
            // Not a placeholder here: move on one character, like the regex scan.
            out.push('{');
            rest = &rest[start + 1..];
        }
    }
    out.push_str(rest);
    out
}
