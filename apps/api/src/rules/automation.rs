//! services/automationRules.ts — keyword matching and routing decisions.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Edit distance, capped: returns max + 1 as soon as it exceeds `max`.
fn distance(a: &[char], b: &[char], max: usize) -> usize {
    if a.len().abs_diff(b.len()) > max {
        return max + 1;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i; b.len() + 1];
        let mut best = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            row[j] = (prev[j] + 1).min(row[j - 1] + 1).min(prev[j - 1] + cost);
            best = best.min(row[j]);
        }
        if best > max {
            return max + 1;
        }
        prev = row;
    }
    prev[b.len()]
}

/// Lower-cased words: runs of letters and digits.
fn words(text: &str) -> Vec<Vec<char>> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.chars().collect())
        .collect()
}

/// `keywordMatches`: exact (ignoring trailing punctuation), contains, or
/// fuzzy (every keyword word appears, allowing typos: 1 for 4–7 letters, 2
/// for longer words). `len` counts UTF-16 units like JS.
pub fn keyword_matches(message: &str, keyword: &str, kind: &str) -> bool {
    let text = message.trim().to_lowercase();
    let kw = keyword.trim().to_lowercase();
    if text.is_empty() || kw.is_empty() {
        return false;
    }
    match kind {
        "exact" => {
            text.trim_end_matches(|c: char| matches!(c, '.' | '!' | '?') || c.is_whitespace()) == kw
        }
        "contains" => text.contains(&kw),
        _ => {
            let msg = words(&text);
            words(&kw).iter().all(|k| {
                let len: usize = k.iter().map(|c| c.len_utf16()).sum();
                let allowed = if len >= 8 {
                    2
                } else if len >= 4 {
                    1
                } else {
                    0
                };
                msg.iter().any(|w| distance(w, k, allowed) <= allowed)
            })
        }
    }
}

/// types/routing.ts `Team`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: String,
    pub name: String,
    pub member_ids: Vec<String>,
}

/// types/routing.ts `RoutingCondition`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Condition {
    Any,
    Keyword {
        keywords: Vec<String>,
    },
    Tag {
        #[serde(rename = "tagId")]
        tag_id: String,
    },
    Field {
        key: String,
        value: String,
    },
}

/// types/routing.ts `RoutingTarget`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    Team {
        #[serde(rename = "teamId")]
        team_id: String,
        strategy: String,
    },
    Agent {
        #[serde(rename = "memberId")]
        member_id: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub condition: Condition,
    pub target: Target,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub max_open_per_agent: Option<i64>,
    pub fallback_team_id: Option<String>,
    #[serde(default)]
    pub last_assigned: HashMap<String, String>,
}

pub struct RouteContact<'a> {
    pub tag_ids: &'a [String],
    pub fields: &'a HashMap<String, String>,
}

pub struct Candidate {
    pub id: String,
    pub name: String,
    pub open: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Load {
    pub member_id: String,
    pub name: String,
    pub open: i64,
    pub full: bool,
}

/// types/routing.ts `RoutingDecision`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub rule_id: Option<String>,
    pub rule_name: Option<String>,
    pub member_id: Option<String>,
    pub reason: String,
    pub loads: Vec<Load>,
}

pub fn condition_matches(c: &Condition, contact: &RouteContact<'_>, message: &str) -> bool {
    match c {
        Condition::Any => true,
        Condition::Keyword { keywords } => {
            let text = message.to_lowercase();
            keywords
                .iter()
                .any(|k| !k.is_empty() && text.contains(&k.to_lowercase()))
        }
        Condition::Tag { tag_id } => contact.tag_ids.contains(tag_id),
        Condition::Field { key, value } => {
            contact
                .fields
                .get(key)
                .map(|v| v.trim().to_lowercase())
                .unwrap_or_default()
                == value.trim().to_lowercase()
        }
    }
}

fn pick_from_team(
    teams: &[Team],
    team_id: &str,
    strategy: &str,
    settings: &Settings,
    loads: &[Load],
) -> Option<String> {
    let team = teams.iter().find(|t| t.id == team_id)?;
    let free: Vec<&String> = team
        .member_ids
        .iter()
        .filter(|id| loads.iter().any(|l| &l.member_id == *id && !l.full))
        .collect();
    if free.is_empty() {
        return None;
    }
    if strategy == "least_busy" {
        let open = |id: &str| {
            loads
                .iter()
                .find(|l| l.member_id == id)
                .map(|l| l.open)
                .unwrap_or(0)
        };
        let pos = |id: &str| team.member_ids.iter().position(|m| m == id).unwrap_or(0);
        return free
            .into_iter()
            .min_by_key(|id| (open(id), pos(id)))
            .cloned();
    }
    let n = team.member_ids.len() as i64;
    let last = settings
        .last_assigned
        .get(team_id)
        .and_then(|l| team.member_ids.iter().position(|m| m == l))
        .map_or(-1, |p| p as i64);
    (1..=n)
        .map(|step| &team.member_ids[((last + step).rem_euclid(n)) as usize])
        .find(|id| free.contains(id))
        .cloned()
}

/// `decideRoute`: who gets a new conversation, and the team whose
/// round-robin pointer should move (when a team rule picked someone).
pub fn decide_route(
    rules: &[Rule],
    settings: &Settings,
    teams: &[Team],
    members: &[Candidate],
    contact: &RouteContact<'_>,
    message: &str,
) -> (Decision, Option<String>) {
    let loads: Vec<Load> = members
        .iter()
        .map(|m| Load {
            member_id: m.id.clone(),
            name: m.name.clone(),
            open: m.open,
            full: settings.max_open_per_agent.is_some_and(|max| m.open >= max),
        })
        .collect();
    let done =
        |rule: Option<&Rule>, member: Option<String>, reason: String, team: Option<String>| {
            let team = if member.is_some() { team } else { None };
            (
                Decision {
                    rule_id: rule.map(|r| r.id.clone()),
                    rule_name: rule.map(|r| r.name.clone()),
                    member_id: member,
                    reason,
                    loads: loads.clone(),
                },
                team,
            )
        };

    let mut skipped = String::new();
    for rule in rules {
        if !rule.enabled || !condition_matches(&rule.condition, contact, message) {
            continue;
        }
        match &rule.target {
            Target::Agent { member_id } => {
                let load = loads.iter().find(|l| &l.member_id == member_id);
                if let Some(l) = load.filter(|l| !l.full) {
                    return done(
                        Some(rule),
                        Some(l.member_id.clone()),
                        format!("Matched \"{}\".", rule.name),
                        None,
                    );
                }
                skipped = format!(
                    "\"{}\" matched, but {}.",
                    rule.name,
                    match load {
                        Some(l) => format!("{} is at the limit", l.name),
                        None => "that agent is inactive".into(),
                    }
                );
                break;
            }
            Target::Team { team_id, strategy } => {
                if let Some(m) = pick_from_team(teams, team_id, strategy, settings, &loads) {
                    let how = if strategy == "round_robin" {
                        "next in turn"
                    } else {
                        "fewest open chats"
                    };
                    return done(
                        Some(rule),
                        Some(m),
                        format!("Matched \"{}\" ({how}).", rule.name),
                        Some(team_id.clone()),
                    );
                }
                skipped = format!(
                    "\"{}\" matched, but everyone in that team is inactive or at the limit.",
                    rule.name
                );
                break;
            }
        }
    }
    let lead = if skipped.is_empty() {
        "No rule matched.".to_owned()
    } else {
        skipped
    };
    match &settings.fallback_team_id {
        Some(fallback) => {
            let name = teams
                .iter()
                .find(|t| &t.id == fallback)
                .map(|t| t.name.clone())
                .unwrap_or_else(|| "fallback team".into());
            match pick_from_team(teams, fallback, "least_busy", settings, &loads) {
                Some(m) => done(
                    None,
                    Some(m),
                    format!("{lead} Sent to the {name} team (fewest open chats)."),
                    None,
                ),
                None => done(
                    None,
                    None,
                    format!("{lead} The {name} team is full too, so it stays unassigned."),
                    None,
                ),
            }
        }
        None => done(
            None,
            None,
            format!("{lead} No fallback team is set, so it stays unassigned."),
            None,
        ),
    }
}
