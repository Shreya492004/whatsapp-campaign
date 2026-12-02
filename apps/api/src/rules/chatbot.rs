//! services/chatbotEngine.ts — chatbot validation and execution. The web
//! editor's test chat and the server's live runs use the same logic: the
//! server persists `waiting_at` and the contact, sends "bot" lines as
//! WhatsApp messages and applies "system" effects (tags, fields, hand-off).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const BUTTON_LIMIT: usize = 3;
pub const BUTTON_LABEL_MAX: usize = 20;
pub const LIST_LIMIT: usize = 10;
pub const LIST_LABEL_MAX: usize = 24;
const MAX_STEPS: usize = 40;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub data: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub from: String,
    pub port: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bot {
    pub name: String,
    pub trigger: Value,
    pub blocks: Vec<Block>,
    pub connections: Vec<Connection>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SimContact {
    pub name: String,
    pub email: String,
    pub tag_ids: Vec<String>,
    pub fields: HashMap<String, String>,
}

pub struct Ctx {
    pub field_keys: Vec<(String, String)>,
    pub tags: Vec<(String, String)>,
    pub teams: Vec<(String, String)>,
    /// (id, name, active)
    pub members: Vec<(String, String, bool)>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Line {
    pub from: &'static str,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<(String, String)>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
}

/// What a live run must do besides sending "bot" lines.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    AddTag(String),
    RemoveTag(String),
    SetField(String, String),
    HandOffTeam(String),
    HandOffAgent(String),
    Wait(i64),
}

#[derive(Debug, Clone)]
pub struct SimState {
    pub waiting_at: Option<String>,
    pub done: bool,
    pub contact: SimContact,
    pub lines: Vec<Line>,
    pub path: Vec<String>,
    pub effects: Vec<Effect>,
}

fn label(kind: &str) -> &'static str {
    match kind {
        "start" => "Start",
        "message" => "Send message",
        "buttons" => "Reply buttons",
        "list" => "List menu",
        "question" => "Ask a question",
        "condition" => "Condition",
        "wait" => "Wait",
        "tag" => "Add / remove tag",
        "set_field" => "Update field",
        "assign" => "Hand off to team",
        "end" => "End",
        _ => "Block",
    }
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

fn options(b: &Block) -> Vec<(String, String)> {
    b.data["options"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| (s(o, "id").to_owned(), s(o, "label").to_owned()))
        .collect()
}

/// `outputsOf`.
pub fn outputs_of(b: &Block) -> Vec<(String, String)> {
    match b.kind.as_str() {
        "buttons" | "list" => options(b)
            .into_iter()
            .map(|(id, l)| (id, if l.is_empty() { "(no label)".into() } else { l }))
            .collect(),
        "condition" => vec![("yes".into(), "Yes".into()), ("no".into(), "No".into())],
        "assign" | "end" => vec![],
        "question" => vec![("next".into(), "After answer".into())],
        _ => vec![("next".into(), "Then".into())],
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub level: &'static str,
    pub block_id: Option<String>,
    pub message: String,
}

fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `validateBot`: errors block turning the bot on; warnings are allowed.
pub fn validate_bot(bot: &Bot, ctx: &Ctx) -> Vec<Issue> {
    let mut issues = Vec::new();
    let err = |issues: &mut Vec<Issue>, b: Option<&str>, m: String| {
        issues.push(Issue {
            level: "error",
            block_id: b.map(str::to_owned),
            message: m,
        })
    };
    let warn = |issues: &mut Vec<Issue>, b: Option<&str>, m: String| {
        issues.push(Issue {
            level: "warning",
            block_id: b.map(str::to_owned),
            message: m,
        })
    };
    if bot.name.trim().is_empty() {
        err(&mut issues, None, "Give the chatbot a name.".into());
    }
    if bot.trigger["kind"] == "keyword"
        && bot.trigger["keywords"].as_array().is_none_or(Vec::is_empty)
    {
        err(
            &mut issues,
            None,
            "Add at least one trigger keyword, or start it only from rules.".into(),
        );
    }
    let start = bot.blocks.iter().find(|b| b.kind == "start");
    if start.is_none() {
        err(&mut issues, None, "The chatbot has no start block.".into());
    }
    let mut field_keys: Vec<&str> = vec!["name", "email"];
    field_keys.extend(ctx.field_keys.iter().map(|(k, _)| k.as_str()));

    for b in &bot.blocks {
        let name = label(&b.kind);
        let id = Some(b.id.as_str());
        let d = &b.data;
        match b.kind.as_str() {
            "message" if s(d, "text").trim().is_empty() => {
                err(&mut issues, id, format!("{name}: write the message."))
            }
            "question" => {
                if s(d, "text").trim().is_empty() {
                    err(&mut issues, id, format!("{name}: write the question."));
                }
                if !field_keys.contains(&s(d, "saveTo")) {
                    err(
                        &mut issues,
                        id,
                        format!("{name}: choose where to save the answer."),
                    );
                }
            }
            "buttons" | "list" => {
                let (limit, max) = if b.kind == "buttons" {
                    (BUTTON_LIMIT, BUTTON_LABEL_MAX)
                } else {
                    (LIST_LIMIT, LIST_LABEL_MAX)
                };
                let opts = options(b);
                if s(d, "text").trim().is_empty() {
                    err(
                        &mut issues,
                        id,
                        format!("{name}: write the message shown with the options."),
                    );
                }
                if opts.is_empty() {
                    err(&mut issues, id, format!("{name}: add at least one option."));
                }
                if opts.len() > limit {
                    err(
                        &mut issues,
                        id,
                        format!("{name}: WhatsApp allows at most {limit} options."),
                    );
                }
                let labels: Vec<String> =
                    opts.iter().map(|(_, l)| l.trim().to_lowercase()).collect();
                if labels.iter().any(String::is_empty) {
                    err(
                        &mut issues,
                        id,
                        format!("{name}: every option needs a label."),
                    );
                }
                if opts.iter().any(|(_, l)| js_len(l) > max) {
                    err(
                        &mut issues,
                        id,
                        format!("{name}: option labels can be at most {max} characters."),
                    );
                }
                if labels.iter().collect::<HashSet<_>>().len() != labels.len() {
                    err(
                        &mut issues,
                        id,
                        format!("{name}: option labels must be different."),
                    );
                }
                if b.kind == "list" && s(d, "buttonLabel").trim().is_empty() {
                    err(
                        &mut issues,
                        id,
                        format!("{name}: add the menu button label."),
                    );
                }
            }
            "condition" => {
                let subject = s(d, "subject");
                if subject == "tag" && !ctx.tags.iter().any(|(t, _)| t == s(d, "tagId")) {
                    err(&mut issues, id, format!("{name}: choose a tag."));
                }
                if subject == "field" && !field_keys.contains(&s(d, "fieldKey")) {
                    err(&mut issues, id, format!("{name}: choose a field."));
                }
                if subject == "field"
                    && s(d, "operator") != "is_set"
                    && s(d, "value").trim().is_empty()
                {
                    err(
                        &mut issues,
                        id,
                        format!("{name}: enter the value to compare."),
                    );
                }
            }
            "tag" if !ctx.tags.iter().any(|(t, _)| t == s(d, "tagId")) => {
                err(&mut issues, id, format!("{name}: choose a tag."))
            }
            "set_field" if !field_keys.contains(&s(d, "fieldKey")) => {
                err(&mut issues, id, format!("{name}: choose a field."))
            }
            "assign" => {
                if s(d, "target") == "team" && !ctx.teams.iter().any(|(t, _)| t == s(d, "teamId")) {
                    err(&mut issues, id, format!("{name}: choose a team."));
                }
                if s(d, "target") == "agent"
                    && !ctx
                        .members
                        .iter()
                        .any(|(m, _, active)| m == s(d, "memberId") && *active)
                {
                    err(&mut issues, id, format!("{name}: choose an active agent."));
                }
            }
            "wait" => {
                let ok = d["minutes"]
                    .as_f64()
                    .is_some_and(|m| m.fract() == 0.0 && (1.0..=1380.0).contains(&m));
                if !ok {
                    err(
                        &mut issues,
                        id,
                        format!(
                            "{name}: wait 1 minute to 23 hours (the reply window is 24 hours)."
                        ),
                    );
                }
            }
            _ => {}
        }
        for (port, out_label) in outputs_of(b) {
            if !bot
                .connections
                .iter()
                .any(|c| c.from == b.id && c.port == port)
            {
                warn(
                    &mut issues,
                    id,
                    format!("{name}: \"{out_label}\" isn't connected, so the bot stops there."),
                );
            }
        }
    }
    if let Some(start) = start {
        let mut seen: HashSet<&str> = HashSet::from([start.id.as_str()]);
        let mut queue = VecDeque::from([start.id.as_str()]);
        while let Some(id) = queue.pop_front() {
            for c in bot.connections.iter().filter(|c| c.from == id) {
                if seen.insert(c.to.as_str()) {
                    queue.push_back(c.to.as_str());
                }
            }
        }
        for b in bot.blocks.iter().filter(|b| !seen.contains(b.id.as_str())) {
            warn(
                &mut issues,
                Some(&b.id),
                format!("{}: no path leads here, so it never runs.", label(&b.kind)),
            );
        }
    }
    issues
}

static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{([A-Za-z0-9_]+)\}").expect("regex"));
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?\d+(\.\d+)?$").expect("regex"));
static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").expect("regex"));
static SHORT_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{1,2}[/-]\d{1,2}[/-]\d{2,4}$").expect("regex"));

/// `fillText`: {first_name}, {name}, {email} and {field_key}; unknown keys stay.
/// Keys are matched case-insensitively by the regex but compared as written.
pub fn fill_text(text: &str, c: &SimContact) -> String {
    let first = c.name.split_whitespace().next().unwrap_or("");
    let first = if first.is_empty() { "there" } else { first };
    PLACEHOLDER
        .replace_all(text, |caps: &regex::Captures<'_>| {
            let whole = caps[0].to_owned();
            match &caps[1] {
                "first_name" => first.to_owned(),
                "name" => {
                    if c.name.is_empty() {
                        "there".into()
                    } else {
                        c.name.clone()
                    }
                }
                "email" => {
                    if c.email.is_empty() {
                        whole
                    } else {
                        c.email.clone()
                    }
                }
                key => c.fields.get(key).cloned().unwrap_or(whole),
            }
        })
        .into_owned()
}

/// A date the web app's `Date.parse` would accept, for the common formats.
fn looks_like_date(v: &str) -> bool {
    use chrono::{DateTime, NaiveDate};
    SHORT_DATE.is_match(v)
        || NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok()
        || DateTime::parse_from_rfc3339(v).is_ok()
        || DateTime::parse_from_rfc2822(v).is_ok()
        || ["%B %d, %Y", "%b %d, %Y", "%d %B %Y", "%d %b %Y", "%Y/%m/%d"]
            .iter()
            .any(|f| NaiveDate::parse_from_str(v, f).is_ok())
}

/// `checkAnswer`.
pub fn check_answer(value: &str, validation: &str) -> bool {
    let v = value.trim();
    if v.is_empty() {
        return false;
    }
    match validation {
        "number" => NUMBER.is_match(&v.replace(',', "")),
        "email" => EMAIL.is_match(v),
        "date" => looks_like_date(v),
        _ => true,
    }
}

fn read_field(c: &SimContact, key: &str) -> String {
    match key {
        "name" => c.name.clone(),
        "email" => c.email.clone(),
        k => c.fields.get(k).cloned().unwrap_or_default(),
    }
}

fn write_field(c: &mut SimContact, key: &str, value: String) {
    match key {
        "name" => c.name = value,
        "email" => c.email = value,
        k => {
            c.fields.insert(k.to_owned(), value);
        }
    }
}

fn next<'a>(bot: &'a Bot, block_id: &str, port: &str) -> Option<&'a Block> {
    let c = bot
        .connections
        .iter()
        .find(|c| c.from == block_id && c.port == port)?;
    bot.blocks.iter().find(|b| b.id == c.to)
}

fn bot_line(text: String, block: &Block, opts: Option<Vec<(String, String)>>) -> Line {
    Line {
        from: "bot",
        text,
        options: opts,
        block_id: Some(block.id.clone()),
    }
}

fn sys(text: String, block: Option<&Block>) -> Line {
    Line {
        from: "system",
        text,
        options: None,
        block_id: block.map(|b| b.id.clone()),
    }
}

/// Runs blocks until one needs customer input or the bot ends (`runFrom`).
fn run_from<'a>(
    bot: &'a Bot,
    mut current: Option<&'a Block>,
    mut st: SimState,
    ctx: &Ctx,
) -> SimState {
    let mut steps = 0;
    while let Some(b) = current {
        steps += 1;
        if steps > MAX_STEPS {
            st.lines.push(sys(
                "Stopped: the bot looped more than 40 steps. Check for a cycle without a question."
                    .into(),
                None,
            ));
            st.waiting_at = None;
            st.done = true;
            return st;
        }
        st.path.push(b.id.clone());
        let d = &b.data;
        match b.kind.as_str() {
            "start" => current = next(bot, &b.id, "next"),
            "message" => {
                st.lines
                    .push(bot_line(fill_text(s(d, "text"), &st.contact), b, None));
                current = next(bot, &b.id, "next");
            }
            "question" => {
                st.lines
                    .push(bot_line(fill_text(s(d, "text"), &st.contact), b, None));
                st.waiting_at = Some(b.id.clone());
                st.done = false;
                return st;
            }
            "buttons" | "list" => {
                st.lines.push(bot_line(
                    fill_text(s(d, "text"), &st.contact),
                    b,
                    Some(options(b)),
                ));
                st.waiting_at = Some(b.id.clone());
                st.done = false;
                return st;
            }
            "condition" => {
                let pass = if s(d, "subject") == "tag" {
                    st.contact.tag_ids.iter().any(|t| t == s(d, "tagId"))
                } else {
                    let value = read_field(&st.contact, s(d, "fieldKey"))
                        .trim()
                        .to_lowercase();
                    let want = s(d, "value").trim().to_lowercase();
                    match s(d, "operator") {
                        "is_set" => !value.is_empty(),
                        "contains" => value.contains(&want),
                        _ => value == want,
                    }
                };
                let text = if s(d, "subject") == "tag" {
                    let name = ctx
                        .tags
                        .iter()
                        .find(|(t, _)| t == s(d, "tagId"))
                        .map(|(_, n)| n.as_str())
                        .unwrap_or("?");
                    format!("tag \"{name}\"")
                } else {
                    let op = s(d, "operator").replacen('_', " ", 1);
                    let val = if s(d, "operator") == "is_set" {
                        String::new()
                    } else {
                        format!("\"{}\"", s(d, "value"))
                    };
                    format!("{} {op} {val}", s(d, "fieldKey"))
                };
                st.lines.push(sys(
                    format!(
                        "Condition {} → {}",
                        text.trim(),
                        if pass { "Yes" } else { "No" }
                    ),
                    Some(b),
                ));
                current = next(bot, &b.id, if pass { "yes" } else { "no" });
            }
            "tag" => {
                let tag = s(d, "tagId").to_owned();
                let add = s(d, "action") == "add";
                if add {
                    if !st.contact.tag_ids.contains(&tag) {
                        st.contact.tag_ids.push(tag.clone());
                    }
                    st.effects.push(Effect::AddTag(tag.clone()));
                } else {
                    st.contact.tag_ids.retain(|t| t != &tag);
                    st.effects.push(Effect::RemoveTag(tag.clone()));
                }
                let name = ctx
                    .tags
                    .iter()
                    .find(|(t, _)| *t == tag)
                    .map(|(_, n)| n.as_str())
                    .unwrap_or("?");
                st.lines.push(sys(
                    format!("{} tag \"{name}\"", if add { "Added" } else { "Removed" }),
                    Some(b),
                ));
                current = next(bot, &b.id, "next");
            }
            "set_field" => {
                let value = fill_text(s(d, "value"), &st.contact);
                let key = s(d, "fieldKey").to_owned();
                write_field(&mut st.contact, &key, value.clone());
                st.effects
                    .push(Effect::SetField(key.clone(), value.clone()));
                st.lines
                    .push(sys(format!("Set {key} = \"{value}\""), Some(b)));
                current = next(bot, &b.id, "next");
            }
            "wait" => {
                let minutes = d["minutes"].as_i64().unwrap_or(0);
                st.effects.push(Effect::Wait(minutes));
                st.lines.push(sys(
                    format!("Waits {minutes} min (skipped in the test chat)"),
                    Some(b),
                ));
                current = next(bot, &b.id, "next");
            }
            "assign" => {
                let who = if s(d, "target") == "team" {
                    st.effects
                        .push(Effect::HandOffTeam(s(d, "teamId").to_owned()));
                    format!(
                        "team {}",
                        ctx.teams
                            .iter()
                            .find(|(t, _)| t == s(d, "teamId"))
                            .map(|(_, n)| n.as_str())
                            .unwrap_or("?")
                    )
                } else {
                    st.effects
                        .push(Effect::HandOffAgent(s(d, "memberId").to_owned()));
                    ctx.members
                        .iter()
                        .find(|(m, _, _)| m == s(d, "memberId"))
                        .map(|(_, n, _)| n.clone())
                        .unwrap_or_else(|| "an agent".into())
                };
                st.lines.push(sys(
                    format!("Handed off to {who}. The bot stops and an agent continues."),
                    Some(b),
                ));
                st.waiting_at = None;
                st.done = true;
                return st;
            }
            "end" => {
                if !s(d, "text").trim().is_empty() {
                    st.lines
                        .push(bot_line(fill_text(s(d, "text"), &st.contact), b, None));
                }
                st.lines.push(sys("Conversation ended.".into(), Some(b)));
                st.waiting_at = None;
                st.done = true;
                return st;
            }
            _ => current = next(bot, &b.id, "next"),
        }
    }
    st.lines.push(sys(
        "The bot stopped: the last block has no next step connected.".into(),
        None,
    ));
    st.waiting_at = None;
    st.done = true;
    st
}

/// `startSim`.
pub fn start(bot: &Bot, contact: SimContact, ctx: &Ctx) -> SimState {
    let first = bot.blocks.iter().find(|b| b.kind == "start");
    let st = SimState {
        waiting_at: None,
        done: false,
        contact,
        lines: vec![],
        path: vec![],
        effects: vec![],
    };
    run_from(bot, first, st, ctx)
}

/// `answerSim`: feeds a typed message or a tapped option into the waiting block.
pub fn answer(
    bot: &Bot,
    mut st: SimState,
    text: &str,
    option_id: Option<&str>,
    ctx: &Ctx,
) -> SimState {
    let Some(block) = st
        .waiting_at
        .as_deref()
        .and_then(|w| bot.blocks.iter().find(|b| b.id == w))
    else {
        return st;
    };
    if st.done {
        return st;
    }
    st.lines.push(Line {
        from: "user",
        text: text.to_owned(),
        options: None,
        block_id: None,
    });
    let d = &block.data;
    match block.kind.as_str() {
        "question" => {
            let validation = s(d, "validation");
            if !check_answer(text, validation) {
                let retry = s(d, "retryText").trim();
                let retry = if retry.is_empty() {
                    format!(
                        "Please send a valid {}.",
                        if validation == "text" {
                            "answer"
                        } else {
                            validation
                        }
                    )
                } else {
                    retry.to_owned()
                };
                st.lines.push(bot_line(retry, block, None));
                return st;
            }
            let key = s(d, "saveTo").to_owned();
            write_field(&mut st.contact, &key, text.trim().to_owned());
            st.effects
                .push(Effect::SetField(key.clone(), text.trim().to_owned()));
            st.lines
                .push(sys(format!("Saved \"{}\" to {key}", text.trim()), None));
            let n = next(bot, &block.id, "next");
            run_from(bot, n, st, ctx)
        }
        "buttons" | "list" => {
            let opts = options(block);
            let chosen = opts
                .iter()
                .find(|(id, _)| Some(id.as_str()) == option_id)
                .or_else(|| {
                    opts.iter()
                        .find(|(_, l)| l.trim().to_lowercase() == text.trim().to_lowercase())
                });
            match chosen {
                None => {
                    st.lines.push(bot_line(
                        "Please choose one of the options.".into(),
                        block,
                        Some(opts),
                    ));
                    st
                }
                Some((id, _)) => {
                    let n = next(bot, &block.id, id);
                    run_from(bot, n, st, ctx)
                }
            }
        }
        _ => st,
    }
}
