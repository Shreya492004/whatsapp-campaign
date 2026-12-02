//! services/contactsService.ts on the server, with the same messages.

use chrono::Utc;
use uuid::Uuid;

use crate::audit;
use crate::contacts::repo::{self, Counted, NewContact};
use crate::contacts::usage::{field_usage, require_unused, segment_usage, tag_usage};
use crate::contacts::{
    Consent, Contact, ContactDetail, ContactInput, ContactsSnapshot, CustomField, ImportRow,
    Limits, Tag,
};
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::permissions::Role;
use crate::rules::csv;
use crate::rules::phone::{
    is_valid_email, is_valid_phone, mask_phone, normalize_email, normalize_phone,
};
use crate::rules::segments::{validate_groups, FieldDef, Groups};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

/// Keys that already mean a built-in contact detail in templates, replies and chatbots.
const RESERVED_FIELD_KEYS: [&str; 4] = ["name", "first_name", "phone", "email"];

fn not_found() -> ApiError {
    ApiError::not_found("Contact not found.")
}

/// `phoneHidden`: agents see masked numbers when the business turns masking on.
pub async fn phone_hidden(state: &AppState, ctx: &OrgCtx) -> ApiResult<bool> {
    Ok(ctx.actor.role == Role::Agent && repo::masks_phones(&state.db, ctx.org()).await?)
}

pub fn masked(mut c: Contact) -> Contact {
    c.phone = mask_phone(&c.phone);
    c
}

pub async fn snapshot(state: &AppState, ctx: &OrgCtx) -> ApiResult<ContactsSnapshot> {
    let mut conn = state.db.acquire().await?;
    let ent = entitlements::load(&mut conn, ctx.org()).await?;
    let hide = phone_hidden(state, ctx).await?;
    let contacts = repo::list(&mut *conn, ctx.org()).await?;
    Ok(ContactsSnapshot {
        contacts: if hide {
            contacts.into_iter().map(masked).collect()
        } else {
            contacts
        },
        tags: repo::tags(&mut *conn, ctx.org()).await?,
        custom_fields: repo::custom_fields(&mut *conn, ctx.org()).await?,
        segments: repo::segments(&mut *conn, ctx.org()).await?,
        limits: Limits {
            tags: ent.plan.limits.tags,
            custom_fields: ent.plan.limits.custom_fields,
            segments: ent.plan.limits.segments,
        },
        plan_name: ent.plan.name.clone(),
        csv_export: ent.plan.features.csv_export,
    })
}

pub async fn detail(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<ContactDetail> {
    let contact = repo::get(&state.db, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    let hide = phone_hidden(state, ctx).await?;
    Ok(ContactDetail {
        conversations: crate::inbox::refs::for_contact(&state.db, ctx.org(), id).await?,
        campaigns: crate::campaigns::refs::for_contact(&state.db, ctx.org(), id).await?,
        contact: if hide { masked(contact) } else { contact },
    })
}

struct Valid {
    phone: String,
    email: Option<String>,
}

/// `validateInput`.
async fn validate_input(
    conn: &mut sqlx::PgConnection,
    org: &OrgId,
    input: &ContactInput,
    ignore: Option<Uuid>,
) -> ApiResult<Valid> {
    if input.name.trim().is_empty() {
        return Err(ApiError::validation("Name is required."));
    }
    if input.name.trim().chars().count() > 200 {
        return Err(ApiError::validation(
            "Use at most 200 characters for the name.",
        ));
    }
    if !is_valid_phone(&input.phone) {
        return Err(ApiError::validation(
            "Enter the phone number with country code, like +91 98765 43210.",
        ));
    }
    let phone = normalize_phone(&input.phone);
    if let Some((_, name)) = repo::find_by_phone(&mut *conn, org, &phone, ignore).await? {
        return Err(ApiError::conflict(format!(
            "A contact with this phone number already exists: {name}."
        )));
    }
    let email = if input.email.trim().is_empty() {
        None
    } else {
        Some(normalize_email(&input.email))
    };
    if email.as_deref().is_some_and(|e| !is_valid_email(e)) {
        return Err(ApiError::validation("Enter a valid email address."));
    }
    let known: Vec<Uuid> = repo::tags(&mut *conn, org)
        .await?
        .into_iter()
        .map(|t| t.id)
        .collect();
    if input.tag_ids.iter().any(|t| !known.contains(t)) {
        return Err(ApiError::validation(
            "One of the selected tags no longer exists. Refresh and try again.",
        ));
    }
    Ok(Valid { phone, email })
}

pub async fn create(state: &AppState, ctx: &OrgCtx, input: ContactInput) -> ApiResult<Contact> {
    let mut tx = state.db.begin().await?;
    let v = validate_input(&mut tx, ctx.org(), &input, None).await?;
    let now = Utc::now();
    let known = input.consent != Consent::Unknown;
    let source = input.consent_source.trim();
    let id = repo::insert(
        &mut tx,
        ctx.org(),
        NewContact {
            name: input.name.trim(),
            phone: &v.phone,
            email: v.email.as_deref(),
            fields: &input.fields,
            consent: input.consent.as_str(),
            consent_source: known.then_some(if source.is_empty() {
                "Added manually"
            } else {
                source
            }),
            consent_at: known.then_some(now),
            opted_out_at: (input.consent == Consent::OptedOut).then_some(now),
        },
    )
    .await?
    .ok_or_else(|| ApiError::conflict("A contact with this phone number already exists."))?;
    repo::set_tags(&mut tx, ctx.org(), id, &input.tag_ids).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "contacts",
        &format!("added contact {}", input.name.trim()),
    )
    .await?;
    let contact = repo::get(&mut *tx, ctx.org(), id)
        .await?
        .ok_or_else(ApiError::internal)?;
    tx.commit().await?;
    Ok(contact)
}

pub async fn update(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    input: ContactInput,
) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let existing = repo::get(&mut *tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    let v = validate_input(&mut tx, ctx.org(), &input, Some(id)).await?;
    let now = Utc::now();
    let changed = existing.consent != input.consent.as_str();
    let source = input.consent_source.trim();
    repo::update(
        &mut tx,
        ctx.org(),
        id,
        NewContact {
            name: input.name.trim(),
            phone: &v.phone,
            email: v.email.as_deref(),
            fields: &input.fields,
            consent: input.consent.as_str(),
            consent_source: if changed {
                Some(if source.is_empty() {
                    "Updated manually"
                } else {
                    source
                })
            } else {
                existing.consent_source.as_deref()
            },
            consent_at: if changed {
                Some(now)
            } else {
                existing.consent_at
            },
            opted_out_at: (input.consent == Consent::OptedOut)
                .then(|| existing.opted_out_at.unwrap_or(now)),
        },
    )
    .await?;
    repo::set_tags(&mut tx, ctx.org(), id, &input.tag_ids).await?;
    if changed {
        audit::record(
            &mut *tx,
            ctx.org(),
            (&ctx.actor).into(),
            "contacts",
            &format!(
                "changed consent for {} to {}",
                existing.name,
                input.consent.as_str().replacen('_', " ", 1)
            ),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn remove(state: &AppState, ctx: &OrgCtx, ids: &[Uuid]) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let n = repo::delete(&mut tx, ctx.org(), ids).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "contacts",
        &format!("deleted {n} contact{}", if n == 1 { "" } else { "s" }),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn add_tag(state: &AppState, ctx: &OrgCtx, ids: &[Uuid], tag_id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    if !repo::tags(&mut *tx, ctx.org())
        .await?
        .iter()
        .any(|t| t.id == tag_id)
    {
        return Err(ApiError::validation(
            "This tag no longer exists. Refresh and try again.",
        ));
    }
    repo::add_tag_links(&mut tx, ctx.org(), ids, &[tag_id]).await?;
    repo::touch(&mut tx, ctx.org(), ids).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn opt_out(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let contact = repo::get(&mut *tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    repo::mark_opted_out(&mut *tx, ctx.org(), id, "Opted out manually").await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "contacts",
        &format!("opted out {} from messages", contact.name),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// `previewImport`: validates a CSV (columns name, phone, email, tags) and
/// flags problems row by row. Nothing is saved.
pub async fn preview_import(
    state: &AppState,
    ctx: &OrgCtx,
    text: &str,
) -> ApiResult<Vec<ImportRow>> {
    let rows = csv::parse(text);
    let Some(header) = rows.first() else {
        return Err(ApiError::validation("The file is empty."));
    };
    let header: Vec<String> = header.iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |name: &str| header.iter().position(|h| h == name);
    if col("name").is_none() || col("phone").is_none() {
        return Err(ApiError::validation(
            "The first row must include \"name\" and \"phone\" columns.",
        ));
    }
    let mut conn = state.db.acquire().await?;
    let existing: std::collections::HashSet<String> = repo::phones(&mut conn, ctx.org())
        .await?
        .into_iter()
        .collect();
    let mut seen = std::collections::HashSet::new();
    Ok(rows[1..]
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let cell = |name: &str| {
                col(name)
                    .and_then(|c| r.get(c))
                    .map(|v| v.trim().to_owned())
                    .unwrap_or_default()
            };
            let name = cell("name");
            let phone_raw = cell("phone");
            let email = cell("email");
            let phone = normalize_phone(&phone_raw);
            let problem = if name.is_empty() {
                Some("Missing name")
            } else if !is_valid_phone(&phone_raw) {
                Some("Phone needs a country code (e.g. +91…)")
            } else if seen.contains(&phone) {
                Some("Duplicate phone in this file")
            } else if existing.contains(&phone) {
                Some("Already a contact (skipped)")
            } else if !email.is_empty() && !is_valid_email(&email) {
                Some("Invalid email")
            } else {
                None
            };
            seen.insert(phone.clone());
            ImportRow {
                line: i as i64 + 2,
                name,
                phone,
                email,
                tags: cell("tags")
                    .split([';', '|'])
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned)
                    .collect(),
                problem: problem.map(str::to_owned),
            }
        })
        .collect())
}

pub async fn save_tag(
    state: &AppState,
    ctx: &OrgCtx,
    name: &str,
    id: Option<Uuid>,
) -> ApiResult<Tag> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err(ApiError::validation("Enter a tag name."));
    }
    let mut tx = state.db.begin().await?;
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    let tags = repo::tags(&mut *tx, ctx.org()).await?;
    if tags
        .iter()
        .any(|t| t.name.to_lowercase() == clean.to_lowercase() && Some(t.id) != id)
    {
        return Err(ApiError::conflict("A tag with this name already exists."));
    }
    let tag = match id {
        Some(id) => {
            if !repo::rename_tag(&mut tx, ctx.org(), id, clean).await? {
                return Err(ApiError::not_found("This tag no longer exists."));
            }
            Tag {
                id,
                name: clean.to_owned(),
            }
        }
        None => {
            ent.require_quota(tags.len() as i64, ent.plan.limits.tags, "tags")?;
            repo::insert_tag(&mut tx, ctx.org(), clean).await?
        }
    };
    tx.commit().await?;
    Ok(tag)
}

pub async fn delete_tag(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let Some(tag) = repo::tags(&mut *tx, ctx.org())
        .await?
        .into_iter()
        .find(|t| t.id == id)
    else {
        return Ok(());
    };
    require_unused(
        &format!("The tag \"{}\"", tag.name),
        &tag_usage(&mut tx, ctx.org(), id).await?,
    )?;
    repo::delete_tag(&mut tx, ctx.org(), id).await?;
    tx.commit().await?;
    Ok(())
}

fn slugify(label: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in label.trim().to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !out.is_empty() {
                out.push('_');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

pub async fn create_field(
    state: &AppState,
    ctx: &OrgCtx,
    label: &str,
    field_type: &str,
) -> ApiResult<CustomField> {
    if !matches!(field_type, "text" | "number" | "date") {
        return Err(ApiError::validation("Choose text, number or date."));
    }
    let key = slugify(label);
    if key.is_empty() {
        return Err(ApiError::validation("Enter a field name."));
    }
    if RESERVED_FIELD_KEYS.contains(&key.as_str()) {
        return Err(ApiError::validation(format!(
            "\"{}\" is built in. Choose another attribute name.",
            label.trim()
        )));
    }
    let mut tx = state.db.begin().await?;
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    let fields = repo::custom_fields(&mut *tx, ctx.org()).await?;
    if fields.iter().any(|f| f.key == key) {
        return Err(ApiError::conflict("A field with this name already exists."));
    }
    ent.require_quota(
        fields.len() as i64,
        ent.plan.limits.custom_fields,
        "custom fields",
    )?;
    let field = repo::insert_field(&mut tx, ctx.org(), &key, label.trim(), field_type).await?;
    tx.commit().await?;
    Ok(field)
}

pub async fn delete_field(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let Some(field) = repo::custom_fields(&mut *tx, ctx.org())
        .await?
        .into_iter()
        .find(|f| f.id == id)
    else {
        return Ok(());
    };
    require_unused(
        &format!("The field \"{}\"", field.label),
        &field_usage(&mut tx, ctx.org(), &field.key).await?,
    )?;
    repo::delete_field(&mut tx, ctx.org(), id).await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
pub struct SegmentInput {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub groups: Groups,
}

pub async fn save_segment(
    state: &AppState,
    ctx: &OrgCtx,
    input: SegmentInput,
    id: Option<Uuid>,
) -> ApiResult<()> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(ApiError::validation("Enter a list name."));
    }
    let mut tx = state.db.begin().await?;
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    let fields: Vec<FieldDef> = repo::custom_fields(&mut *tx, ctx.org())
        .await?
        .into_iter()
        .map(|f| FieldDef {
            key: f.key,
            label: f.label,
            field_type: f.field_type,
        })
        .collect();
    let tag_ids: Vec<String> = repo::tags(&mut *tx, ctx.org())
        .await?
        .iter()
        .map(|t| t.id.to_string())
        .collect();
    validate_groups(&input.groups, &fields, &tag_ids).map_err(ApiError::validation)?;
    match id {
        Some(id) => {
            if !repo::update_segment(
                &mut tx,
                ctx.org(),
                id,
                name,
                &input.description,
                &input.groups,
            )
            .await?
            {
                return Err(ApiError::not_found("This list no longer exists."));
            }
        }
        None => {
            ent.require_quota(
                repo::count(&mut tx, ctx.org(), Counted::Segments).await?,
                ent.plan.limits.segments,
                "saved segments",
            )?;
            repo::insert_segment(&mut tx, ctx.org(), name, &input.description, &input.groups)
                .await?;
        }
    }
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "contacts",
        &format!(
            "{} saved list {name}",
            if id.is_some() { "updated" } else { "created" }
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn delete_segment(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let Some(segment) = repo::segments(&mut *tx, ctx.org())
        .await?
        .into_iter()
        .find(|s| s.id == id)
    else {
        return Ok(());
    };
    require_unused(
        &format!("The list \"{}\"", segment.name),
        &segment_usage(&mut tx, ctx.org(), id).await?,
    )?;
    repo::delete_segment(&mut tx, ctx.org(), id).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn slugify_like_the_web() {
        assert_eq!(super::slugify("  Date of Birth! "), "date_of_birth");
        assert_eq!(super::slugify("__City__"), "city");
        assert_eq!(super::slugify("Ünïcode"), "n_code");
        assert_eq!(super::slugify("!!!"), "");
    }
}
