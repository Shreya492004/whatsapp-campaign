//! services/templateRules.ts — structural rules for WhatsApp message
//! templates, mirroring what Meta checks on submission — plus `clean` from
//! services/templatesService.ts. Lengths count UTF-16 units, like JS `.length`.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

pub const NAME_LIMIT: usize = 512;
pub const HEADER_LIMIT: usize = 60;
pub const BODY_LIMIT: usize = 1024;
pub const FOOTER_LIMIT: usize = 60;
pub const BUTTON_TEXT_LIMIT: usize = 25;
pub const URL_LIMIT: usize = 2000;
pub const OFFER_CODE_LIMIT: usize = 15;
pub const MAX_BUTTONS: usize = 10;

fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonType {
    QuickReply,
    MarketingOptOut,
    Url,
    Phone,
    CopyCode,
    Otp,
}

impl ButtonType {
    pub const ALL: [ButtonType; 6] = [
        ButtonType::QuickReply,
        ButtonType::MarketingOptOut,
        ButtonType::Url,
        ButtonType::Phone,
        ButtonType::CopyCode,
        ButtonType::Otp,
    ];

    /// `BUTTON_LIMITS`.
    pub fn limit(self) -> usize {
        match self {
            ButtonType::QuickReply => MAX_BUTTONS,
            ButtonType::Url => 2,
            _ => 1,
        }
    }

    /// `BUTTON_LABELS`.
    pub fn label(self) -> &'static str {
        match self {
            ButtonType::QuickReply => "Custom quick reply",
            ButtonType::MarketingOptOut => "Marketing opt-out",
            ButtonType::Url => "Visit website",
            ButtonType::Phone => "Call phone number",
            ButtonType::CopyCode => "Copy offer code",
            ButtonType::Otp => "One-time passcode",
        }
    }

    fn is_quick_reply(self) -> bool {
        matches!(self, ButtonType::QuickReply | ButtonType::MarketingOptOut)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Button {
    #[serde(rename = "type")]
    pub kind: ButtonType,
    pub text: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variable {
    pub index: u32,
    pub label: String,
    pub source: String,
    pub sample: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthSettings {
    /// "copy_code" | "one_tap"
    pub delivery: String,
    pub add_security_recommendation: bool,
    pub expiry_minutes: Option<i64>,
    #[serde(default)]
    pub package_name: String,
    #[serde(default)]
    pub signature_hash: String,
}

/// types/templates.ts `TemplateInput`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateInput {
    pub name: String,
    pub language: String,
    /// "marketing" | "utility" | "authentication"
    pub category: String,
    pub account_id: String,
    /// "none" | "text" | "image" | "video" | "document" | "location"
    pub header_format: String,
    #[serde(default)]
    pub header: String,
    #[serde(default)]
    pub header_media_name: Option<String>,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub footer: String,
    #[serde(default)]
    pub buttons: Vec<Button>,
    #[serde(default)]
    pub variables: Vec<Variable>,
    #[serde(default)]
    pub auth: Option<AuthSettings>,
}

static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{(\d+)\}\}").expect("regex"));
static STARTS_WITH_VAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\{\{\d+\}\}").expect("regex"));
static ENDS_WITH_VAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{\d+\}\}$").expect("regex"));
static ADJACENT_VARS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{\d+\}\}\s*\{\{\d+\}\}").expect("regex"));
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9_]+$").expect("regex"));
static PACKAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-zA-Z][A-Za-z0-9_]*(\.[a-zA-Z][A-Za-z0-9_]*)+$").expect("regex")
});
static SIGNATURE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9+/]{11}$").expect("regex"));
static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https://\S+\.\S+").expect("regex"));
static PHONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\+[1-9]\d{7,14}$").expect("regex"));
static OFFER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!("^[A-Za-z0-9]{{1,{OFFER_CODE_LIMIT}}}$")).expect("regex"));

/// `placeholdersIn`: placeholder numbers in order of appearance.
pub fn placeholders_in(text: &str) -> Vec<u32> {
    PLACEHOLDER
        .captures_iter(text)
        .filter_map(|c| c[1].parse().ok())
        .collect()
}

/// `authContent`: the fixed text of authentication templates.
pub fn auth_content(input: &mut TemplateInput, auth: &AuthSettings) {
    input.header_format = "none".into();
    input.header = String::new();
    input.header_media_name = None;
    input.body = format!(
        "{{{{1}}}} is your verification code.{}",
        if auth.add_security_recommendation {
            " For your security, do not share this code."
        } else {
            ""
        }
    );
    input.footer = match auth.expiry_minutes {
        Some(m) if m != 0 => format!("This code expires in {m} minutes."),
        _ => String::new(),
    };
    input.buttons = vec![Button {
        kind: ButtonType::Otp,
        text: if auth.delivery == "one_tap" {
            "Autofill"
        } else {
            "Copy code"
        }
        .into(),
        value: String::new(),
    }];
    input.variables = vec![Variable {
        index: 1,
        label: "Verification code".into(),
        source: "otp.code".into(),
        sample: "482913".into(),
    }];
}

/// `groupButtons`: quick replies first, then call-to-action buttons.
pub fn group_buttons(buttons: &[Button]) -> Vec<Button> {
    let (quick, cta): (Vec<_>, Vec<_>) = buttons
        .iter()
        .cloned()
        .partition(|b| b.kind.is_quick_reply());
    quick.into_iter().chain(cta).collect()
}

/// `clean` (templatesService.ts): fixed text for authentication, grouped
/// buttons, only the variables the body uses.
pub fn clean(mut input: TemplateInput) -> TemplateInput {
    if input.category == "authentication" {
        if let Some(auth) = input.auth.clone() {
            auth_content(&mut input, &auth);
            return input;
        }
    }
    let used: BTreeSet<u32> = placeholders_in(&input.body).into_iter().collect();
    input.auth = None;
    if input.header_format != "text" {
        input.header = String::new();
    }
    if !matches!(input.header_format.as_str(), "image" | "video" | "document") {
        input.header_media_name = None;
    }
    input.buttons = group_buttons(&input.buttons);
    input.variables.retain(|v| used.contains(&v.index));
    input.variables.sort_by_key(|v| v.index);
    input
}

fn words_without_variables(text: &str) -> usize {
    PLACEHOLDER
        .replace_all(text, " ")
        .split_whitespace()
        .count()
}

/// `validateTemplate`: problems that block submission, in the web app's order.
pub fn validate_template(input: &TemplateInput) -> Vec<String> {
    let mut errors = Vec::new();
    if input.name.is_empty() {
        errors.push("Give the template a name.".to_owned());
    } else if !NAME.is_match(&input.name) {
        errors
            .push("Template names may use only lowercase letters, numbers and underscores.".into());
    } else if js_len(&input.name) > NAME_LIMIT {
        errors.push(format!(
            "Template names must be {NAME_LIMIT} characters or fewer."
        ));
    }
    if input.account_id.is_empty() {
        errors.push("Choose the WhatsApp account this template belongs to.".into());
    }

    if input.category == "authentication" {
        let Some(auth) = &input.auth else {
            errors.push("Set up the passcode options.".into());
            return errors;
        };
        if auth.expiry_minutes.is_some_and(|m| !(1..=90).contains(&m)) {
            errors.push("Code expiry must be between 1 and 90 minutes.".into());
        }
        if auth.delivery == "one_tap" {
            if !PACKAGE.is_match(&auth.package_name) {
                errors.push("Enter your Android app's package name, like com.example.app.".into());
            }
            if !SIGNATURE.is_match(&auth.signature_hash) {
                errors.push("Enter your app's 11-character signature hash.".into());
            }
        }
        return errors;
    }

    // Header
    if input.header_format == "text" {
        if input.header.trim().is_empty() {
            errors.push("Add header text, or set the header to None.".into());
        }
        if js_len(&input.header) > HEADER_LIMIT {
            errors.push(format!(
                "Header text must be {HEADER_LIMIT} characters or fewer."
            ));
        }
        if PLACEHOLDER.is_match(&input.header) {
            errors.push("Variables aren't supported in the header in this version.".into());
        }
    }
    if matches!(input.header_format.as_str(), "image" | "video" | "document")
        && input.header_media_name.as_deref().is_none_or(str::is_empty)
    {
        errors.push(format!(
            "Add a sample {} for the header. Meta uses it to review the template.",
            input.header_format
        ));
    }

    // Body
    let body = input.body.trim();
    if body.is_empty() {
        errors.push("Body text is required.".into());
    }
    if js_len(&input.body) > BODY_LIMIT {
        errors.push(format!(
            "Body text must be {BODY_LIMIT} characters or fewer."
        ));
    }
    let used: Vec<u32> = placeholders_in(&input.body)
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if used.iter().enumerate().any(|(i, &n)| n as usize != i + 1) {
        errors.push("Variables must be numbered in order: {{1}}, {{2}}, {{3}}…".into());
    }
    if STARTS_WITH_VAR.is_match(body) || ENDS_WITH_VAR.is_match(body) {
        errors.push("The body can't start or end with a variable.".into());
    }
    if ADJACENT_VARS.is_match(body) {
        errors.push("Put some text between variables; two variables can't be side by side.".into());
    }
    if !used.is_empty() && words_without_variables(body) < used.len() * 3 {
        errors.push(
            "This body has too many variables for its length. Add more text or remove a variable."
                .into(),
        );
    }
    for n in &used {
        let ok = input
            .variables
            .iter()
            .find(|v| v.index == *n)
            .is_some_and(|v| !v.sample.trim().is_empty());
        if !ok {
            errors.push(format!(
                "Add a sample for {{{{{n}}}}}. Meta requires samples to review variables."
            ));
        }
    }

    // Footer
    if js_len(&input.footer) > FOOTER_LIMIT {
        errors.push(format!(
            "Footer text must be {FOOTER_LIMIT} characters or fewer."
        ));
    }
    if PLACEHOLDER.is_match(&input.footer) {
        errors.push("The footer can't contain variables.".into());
    }

    // Buttons
    if input.buttons.len() > MAX_BUTTONS {
        errors.push(format!("Templates can have up to {MAX_BUTTONS} buttons."));
    }
    for kind in ButtonType::ALL {
        let count = input.buttons.iter().filter(|b| b.kind == kind).count();
        if count > kind.limit() {
            errors.push(format!(
                "Only {} \"{}\" button{} allowed.",
                kind.limit(),
                kind.label(),
                if kind.limit() > 1 { "s are" } else { " is" }
            ));
        }
    }
    for (i, b) in input.buttons.iter().enumerate() {
        let label = format!("Button {}", i + 1);
        if b.text.trim().is_empty() {
            errors.push(format!("{label} needs text."));
        }
        if js_len(&b.text) > BUTTON_TEXT_LIMIT {
            errors.push(format!(
                "{label} text must be {BUTTON_TEXT_LIMIT} characters or fewer."
            ));
        }
        if b.kind == ButtonType::Url && (!URL.is_match(&b.value) || js_len(&b.value) > URL_LIMIT) {
            errors.push(format!("{label} needs a valid https:// website link."));
        }
        if b.kind == ButtonType::Phone {
            let compact: String = b
                .value
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '-')
                .collect();
            if !PHONE.is_match(&compact) {
                errors.push(format!("{label} needs a phone number with country code."));
            }
        }
        if b.kind == ButtonType::CopyCode && !OFFER.is_match(&b.value) {
            errors.push(format!(
                "{label} needs an offer code of up to {OFFER_CODE_LIMIT} letters or numbers."
            ));
        }
        if matches!(b.kind, ButtonType::CopyCode | ButtonType::MarketingOptOut)
            && input.category != "marketing"
        {
            errors.push(format!(
                "\"{}\" buttons are only for Marketing templates.",
                b.kind.label()
            ));
        }
    }
    let texts: Vec<String> = input
        .buttons
        .iter()
        .map(|b| b.text.trim().to_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    if texts.iter().collect::<BTreeSet<_>>().len() != texts.len() {
        errors.push("Each button needs different text.".into());
    }
    errors
}
