//! services/segmentRules.ts — saved-list conditions. Conditions inside a
//! group are joined by AND; groups are joined by OR. Anything incomplete
//! matches nobody, so a broken list can never silently grow to "everyone".

use std::collections::HashMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// The parts of a contact the rules read (types/contacts.ts `Contact`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleContact {
    pub name: String,
    pub phone: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    #[serde(default)]
    pub fields: HashMap<String, String>,
    pub consent: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleOperator {
    Equals,
    NotEquals,
    Exists,
    NotExists,
    Lt,
    Gt,
    Lte,
    Gte,
    Contains,
    NotContains,
}

impl RuleOperator {
    /// `OPERATOR_LABELS`.
    pub fn label(self) -> &'static str {
        match self {
            RuleOperator::Equals => "Equal",
            RuleOperator::NotEquals => "Does not equal",
            RuleOperator::Exists => "Exist",
            RuleOperator::NotExists => "Does not exist",
            RuleOperator::Lt => "Less than",
            RuleOperator::Gt => "Greater than",
            RuleOperator::Lte => "Less than or equal to",
            RuleOperator::Gte => "Greater than or equal to",
            RuleOperator::Contains => "Contains",
            RuleOperator::NotContains => "Does not contain",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegmentCondition {
    /// "tag", "consent", "contact.name|phone|email" or "field.<key>".
    pub attribute: String,
    pub operator: RuleOperator,
    /// Tag id for tag conditions; unused for exists / not_exists.
    #[serde(default)]
    pub value: String,
}

pub type Groups = Vec<Vec<SegmentCondition>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeType {
    Text,
    Number,
    Date,
    Tag,
    Consent,
}

/// A custom field as the rules see it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDef {
    pub key: String,
    pub label: String,
    /// "text" | "number" | "date"
    #[serde(rename = "type")]
    pub field_type: String,
}

pub struct Attribute {
    pub id: String,
    pub label: String,
    pub kind: AttributeType,
}

/// `segmentAttributes`.
pub fn segment_attributes(fields: &[FieldDef]) -> Vec<Attribute> {
    let mut out = vec![
        Attribute {
            id: "tag".into(),
            label: "Tag".into(),
            kind: AttributeType::Tag,
        },
        Attribute {
            id: "consent".into(),
            label: "Consent".into(),
            kind: AttributeType::Consent,
        },
        Attribute {
            id: "contact.name".into(),
            label: "Name".into(),
            kind: AttributeType::Text,
        },
        Attribute {
            id: "contact.phone".into(),
            label: "Phone".into(),
            kind: AttributeType::Text,
        },
        Attribute {
            id: "contact.email".into(),
            label: "Email".into(),
            kind: AttributeType::Text,
        },
    ];
    out.extend(fields.iter().map(|f| Attribute {
        id: format!("field.{}", f.key),
        label: f.label.clone(),
        kind: match f.field_type.as_str() {
            "number" => AttributeType::Number,
            "date" => AttributeType::Date,
            _ => AttributeType::Text,
        },
    }));
    out
}

/// `operatorsFor`.
pub fn operators_for(kind: AttributeType) -> &'static [RuleOperator] {
    use RuleOperator::*;
    match kind {
        AttributeType::Text => &[Equals, NotEquals, Exists, NotExists, Contains, NotContains],
        AttributeType::Number | AttributeType::Date => {
            &[Equals, NotEquals, Exists, NotExists, Lt, Gt, Lte, Gte]
        }
        AttributeType::Tag => &[Equals, NotEquals, Exists, NotExists],
        AttributeType::Consent => &[Equals, NotEquals],
    }
}

/// `needsValue`.
pub fn needs_value(op: RuleOperator) -> bool {
    !matches!(op, RuleOperator::Exists | RuleOperator::NotExists)
}

fn read_value(contact: &RuleContact, attribute: &str) -> String {
    match attribute {
        "consent" => contact.consent.clone(),
        "contact.name" => contact.name.clone(),
        "contact.phone" => contact.phone.clone(),
        "contact.email" => contact.email.clone().unwrap_or_default(),
        a if a.starts_with("field.") => contact
            .fields
            .get(&a["field.".len()..])
            .cloned()
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// `/^-?\d+(\.\d+)?$/` then Number().
pub fn to_number(v: &str) -> Option<f64> {
    let body = v.strip_prefix('-').unwrap_or(v);
    let (int, frac) = match body.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (body, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(int) || frac.is_some_and(|f| !digits(f)) {
        return None;
    }
    v.parse().ok()
}

/// A real calendar date written as YYYY-MM-DD, as days since the epoch.
pub fn to_date(v: &str) -> Option<f64> {
    let b = v.as_bytes();
    let shape = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !shape {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(
        v[0..4].parse().ok()?,
        v[5..7].parse().ok()?,
        v[8..10].parse().ok()?,
    )?;
    Some(
        date.signed_duration_since(NaiveDate::from_ymd_opt(1970, 1, 1)?)
            .num_days() as f64,
    )
}

/// -1, 0 or 1 for two numbers or two dates; None when they can't be compared.
fn compare(a: &str, b: &str) -> Option<i32> {
    let left = to_number(&a.replace(',', "")).or_else(|| to_date(a))?;
    let right = to_number(&b.replace(',', "")).or_else(|| to_date(b))?;
    if to_date(a).is_none() != to_date(b).is_none() {
        return None;
    }
    Some(if left < right {
        -1
    } else if left > right {
        1
    } else {
        0
    })
}

fn clean(attribute: &str, v: &str) -> String {
    if attribute == "contact.phone" {
        v.chars()
            .filter(|c| !c.is_whitespace() && *c != '(' && *c != ')' && *c != '-')
            .collect::<String>()
            .to_lowercase()
    } else {
        v.trim().to_lowercase()
    }
}

/// `matchesCondition`. Text ignores case. An empty value counts as "Does not
/// exist", so "Does not equal" and "Does not contain" match it, while the
/// greater/less than operators never do.
pub fn matches_condition(contact: &RuleContact, condition: &SegmentCondition) -> bool {
    let op = condition.operator;
    let want = condition.value.trim();
    if needs_value(op) && want.is_empty() {
        return false;
    }
    if condition.attribute == "tag" {
        let has = contact.tag_ids.iter().any(|t| t == want);
        return match op {
            RuleOperator::Exists => !contact.tag_ids.is_empty(),
            RuleOperator::NotExists => contact.tag_ids.is_empty(),
            RuleOperator::Equals => has,
            RuleOperator::NotEquals => !has,
            _ => false,
        };
    }
    let have = clean(
        &condition.attribute,
        &read_value(contact, &condition.attribute),
    );
    let target = clean(&condition.attribute, want);
    match op {
        RuleOperator::Exists => !have.is_empty(),
        RuleOperator::NotExists => have.is_empty(),
        RuleOperator::Equals => have == target,
        RuleOperator::NotEquals => have != target,
        RuleOperator::Contains => have.contains(&target),
        RuleOperator::NotContains => !have.contains(&target),
        RuleOperator::Lt | RuleOperator::Gt | RuleOperator::Lte | RuleOperator::Gte => {
            match compare(&have, &target) {
                None => false,
                Some(o) => match op {
                    RuleOperator::Lt => o < 0,
                    RuleOperator::Gt => o > 0,
                    RuleOperator::Lte => o <= 0,
                    _ => o >= 0,
                },
            }
        }
    }
}

/// `matchesGroups`.
pub fn matches_groups(contact: &RuleContact, groups: &Groups) -> bool {
    groups
        .iter()
        .any(|g| !g.is_empty() && g.iter().all(|c| matches_condition(contact, c)))
}

/// `validateGroups`: the readable error for the first condition that can't be saved.
pub fn validate_groups(
    groups: &Groups,
    fields: &[FieldDef],
    tag_ids: &[String],
) -> Result<(), String> {
    if groups.is_empty() || groups.iter().any(Vec::is_empty) {
        return Err("Add at least one condition.".into());
    }
    let attributes = segment_attributes(fields);
    for condition in groups.iter().flatten() {
        let Some(attribute) = attributes.iter().find(|a| a.id == condition.attribute) else {
            return Err("A condition uses a field that no longer exists. Choose another.".into());
        };
        if !operators_for(attribute.kind).contains(&condition.operator) {
            return Err(format!(
                "\"{}\" can't be used with {}.",
                condition.operator.label(),
                attribute.label
            ));
        }
        if !needs_value(condition.operator) {
            continue;
        }
        let value = condition.value.trim();
        match attribute.kind {
            AttributeType::Tag => {
                if !tag_ids.iter().any(|t| t == value) {
                    return Err(
                        "Choose a tag for every tag condition. Create tags under Tags & fields."
                            .into(),
                    );
                }
            }
            _ if value.is_empty() => return Err(format!("Enter a value for {}.", attribute.label)),
            AttributeType::Number if to_number(value).is_none() => {
                return Err(format!("{} needs a number.", attribute.label))
            }
            AttributeType::Date if to_date(value).is_none() => {
                return Err(format!("{} needs a date.", attribute.label))
            }
            _ => {}
        }
    }
    Ok(())
}
