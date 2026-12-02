//! Contacts, tags, custom fields and segments of one business.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::contacts::{Contact, CustomField, Segment, Tag};
use crate::error::{ApiError, ApiResult};
use crate::rules::segments::Groups;
use crate::tenancy::OrgId;

struct ContactRow {
    id: Uuid,
    name: String,
    phone: String,
    email: Option<String>,
    tag_ids: Vec<Uuid>,
    fields: serde_json::Value,
    consent: String,
    consent_source: Option<String>,
    consent_at: Option<DateTime<Utc>>,
    opted_out_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    last_message_at: Option<DateTime<Utc>>,
}

impl From<ContactRow> for Contact {
    fn from(r: ContactRow) -> Self {
        Contact {
            id: r.id,
            name: r.name,
            phone: r.phone,
            email: r.email,
            tag_ids: r.tag_ids,
            fields: serde_json::from_value::<HashMap<String, String>>(r.fields).unwrap_or_default(),
            consent: r.consent,
            consent_source: r.consent_source,
            consent_at: r.consent_at,
            opted_out_at: r.opted_out_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
            last_message_at: r.last_message_at,
        }
    }
}

/// Every contact, newest first (the web store keeps new contacts on top).
pub async fn list(db: impl PgExecutor<'_>, org: &OrgId) -> ApiResult<Vec<Contact>> {
    Ok(sqlx::query_as!(
        ContactRow,
        r#"SELECT c.id, c.name, c.phone, c.email,
                  COALESCE(array_agg(ct.tag_id ORDER BY ct.added_at, ct.tag_id)
                           FILTER (WHERE ct.tag_id IS NOT NULL), '{}') AS "tag_ids!",
                  c.fields, c.consent, c.consent_source, c.consent_at, c.opted_out_at,
                  c.created_at, c.updated_at, c.last_message_at
           FROM contacts c
           LEFT JOIN contact_tags ct ON ct.organization_id = c.organization_id AND ct.contact_id = c.id
           WHERE c.organization_id = $1
           GROUP BY c.id
           ORDER BY c.created_at DESC, c.id"#,
        org.as_uuid()
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(Into::into)
    .collect())
}

pub async fn get(db: impl PgExecutor<'_>, org: &OrgId, id: Uuid) -> ApiResult<Option<Contact>> {
    Ok(sqlx::query_as!(
        ContactRow,
        r#"SELECT c.id, c.name, c.phone, c.email,
                  COALESCE(array_agg(ct.tag_id ORDER BY ct.added_at, ct.tag_id)
                           FILTER (WHERE ct.tag_id IS NOT NULL), '{}') AS "tag_ids!",
                  c.fields, c.consent, c.consent_source, c.consent_at, c.opted_out_at,
                  c.created_at, c.updated_at, c.last_message_at
           FROM contacts c
           LEFT JOIN contact_tags ct ON ct.organization_id = c.organization_id AND ct.contact_id = c.id
           WHERE c.organization_id = $1 AND c.id = $2
           GROUP BY c.id"#,
        org.as_uuid(),
        id
    )
    .fetch_optional(db)
    .await?
    .map(Into::into))
}

/// Contacts by id, in the order given (exports keep the page's order).
pub async fn by_ids(db: impl PgExecutor<'_>, org: &OrgId, ids: &[Uuid]) -> ApiResult<Vec<Contact>> {
    let rows: Vec<Contact> = sqlx::query_as!(
        ContactRow,
        r#"SELECT c.id, c.name, c.phone, c.email,
                  COALESCE(array_agg(ct.tag_id ORDER BY ct.added_at, ct.tag_id)
                           FILTER (WHERE ct.tag_id IS NOT NULL), '{}') AS "tag_ids!",
                  c.fields, c.consent, c.consent_source, c.consent_at, c.opted_out_at,
                  c.created_at, c.updated_at, c.last_message_at
           FROM contacts c
           LEFT JOIN contact_tags ct ON ct.organization_id = c.organization_id AND ct.contact_id = c.id
           WHERE c.organization_id = $1 AND c.id = ANY($2)
           GROUP BY c.id"#,
        org.as_uuid(),
        ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(Into::into)
    .collect();
    let mut by_id: HashMap<Uuid, Contact> = rows.into_iter().map(|c| (c.id, c)).collect();
    Ok(ids.iter().filter_map(|id| by_id.remove(id)).collect())
}

/// The contact already using this phone number (other than `except`).
pub async fn find_by_phone(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    phone: &str,
    except: Option<Uuid>,
) -> ApiResult<Option<(Uuid, String)>> {
    Ok(sqlx::query!(
        "SELECT id, name FROM contacts
         WHERE organization_id = $1 AND phone = $2 AND ($3::uuid IS NULL OR id <> $3)",
        org.as_uuid(),
        phone,
        except
    )
    .fetch_optional(db)
    .await?
    .map(|r| (r.id, r.name)))
}

pub struct NewContact<'a> {
    pub name: &'a str,
    pub phone: &'a str,
    pub email: Option<&'a str>,
    pub fields: &'a HashMap<String, String>,
    pub consent: &'a str,
    pub consent_source: Option<&'a str>,
    pub consent_at: Option<DateTime<Utc>>,
    pub opted_out_at: Option<DateTime<Utc>>,
}

/// Inserts a contact; a phone number already in use becomes `Ok(None)`.
pub async fn insert(
    conn: &mut PgConnection,
    org: &OrgId,
    c: NewContact<'_>,
) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO contacts
           (organization_id, name, phone, email, fields, consent, consent_source, consent_at, opted_out_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (organization_id, phone) DO NOTHING
         RETURNING id",
        org.as_uuid(),
        c.name,
        c.phone,
        c.email,
        serde_json::to_value(c.fields).unwrap_or_default(),
        c.consent,
        c.consent_source,
        c.consent_at,
        c.opted_out_at
    )
    .fetch_optional(&mut *conn)
    .await?)
}

pub async fn update(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    c: NewContact<'_>,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE contacts SET name = $3, phone = $4, email = $5, fields = $6, consent = $7,
                consent_source = $8, consent_at = $9, opted_out_at = $10, updated_at = now()
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        c.name,
        c.phone,
        c.email,
        serde_json::to_value(c.fields).unwrap_or_default(),
        c.consent,
        c.consent_source,
        c.consent_at,
        c.opted_out_at
    )
    .execute(&mut *conn)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(d) if d.code().as_deref() == Some("23505") => {
            ApiError::conflict("A contact with this phone number already exists.")
        }
        _ => ApiError::from(e),
    })?;
    Ok(())
}

/// Replaces the contact's tags. Every id must be a tag of this business.
pub async fn set_tags(
    conn: &mut PgConnection,
    org: &OrgId,
    contact: Uuid,
    tag_ids: &[Uuid],
) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM contact_tags WHERE organization_id = $1 AND contact_id = $2 AND NOT (tag_id = ANY($3))",
        org.as_uuid(),
        contact,
        tag_ids
    )
    .execute(&mut *conn)
    .await?;
    add_tag_links(conn, org, &[contact], tag_ids).await
}

/// Adds tags to contacts (existing links are kept, with their order).
pub async fn add_tag_links(
    conn: &mut PgConnection,
    org: &OrgId,
    contacts: &[Uuid],
    tag_ids: &[Uuid],
) -> ApiResult<()> {
    for (i, tag) in tag_ids.iter().enumerate() {
        sqlx::query!(
            "INSERT INTO contact_tags (organization_id, contact_id, tag_id, added_at)
             SELECT $1, c.id, $3, now() + make_interval(secs => $4)
             FROM contacts c WHERE c.organization_id = $1 AND c.id = ANY($2)
             ON CONFLICT DO NOTHING",
            org.as_uuid(),
            contacts,
            tag,
            i as f64 / 1000.0
        )
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub async fn touch(conn: &mut PgConnection, org: &OrgId, ids: &[Uuid]) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE contacts SET updated_at = now() WHERE organization_id = $1 AND id = ANY($2)",
        org.as_uuid(),
        ids
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Deletes contacts; their chats, notes and sequence progress go with them
/// (foreign keys). Returns how many were deleted.
pub async fn delete(conn: &mut PgConnection, org: &OrgId, ids: &[Uuid]) -> ApiResult<u64> {
    Ok(sqlx::query!(
        "DELETE FROM contacts WHERE organization_id = $1 AND id = ANY($2)",
        org.as_uuid(),
        ids
    )
    .execute(&mut *conn)
    .await?
    .rows_affected())
}

/// `markOptedOut`: used by the manual button and by opt-out keywords.
pub async fn mark_opted_out(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    id: Uuid,
    source: &str,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE contacts
         SET consent = 'opted_out', opted_out_at = COALESCE(opted_out_at, now()),
             consent_source = $3, consent_at = now(), updated_at = now()
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        source
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn tags(db: impl PgExecutor<'_>, org: &OrgId) -> ApiResult<Vec<Tag>> {
    Ok(sqlx::query_as!(
        Tag,
        "SELECT id, name FROM tags WHERE organization_id = $1 ORDER BY created_at, id",
        org.as_uuid()
    )
    .fetch_all(db)
    .await?)
}

pub async fn custom_fields(db: impl PgExecutor<'_>, org: &OrgId) -> ApiResult<Vec<CustomField>> {
    Ok(sqlx::query_as!(
        CustomField,
        r#"SELECT id, key, label, type AS field_type FROM custom_fields
           WHERE organization_id = $1 ORDER BY created_at, id"#,
        org.as_uuid()
    )
    .fetch_all(db)
    .await?)
}

pub async fn segments(db: impl PgExecutor<'_>, org: &OrgId) -> ApiResult<Vec<Segment>> {
    let rows = sqlx::query!(
        "SELECT id, name, description, groups, created_at FROM segments
         WHERE organization_id = $1 ORDER BY created_at, id",
        org.as_uuid()
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Segment {
            id: r.id,
            name: r.name,
            description: r.description,
            groups: serde_json::from_value::<Groups>(r.groups).unwrap_or_default(),
            created_at: r.created_at,
        })
        .collect())
}

pub async fn count(conn: &mut PgConnection, org: &OrgId, table: Counted) -> ApiResult<i64> {
    let n = match table {
        Counted::Tags => {
            sqlx::query_scalar!(
                r#"SELECT count(*) AS "n!" FROM tags WHERE organization_id = $1"#,
                org.as_uuid()
            )
            .fetch_one(&mut *conn)
            .await?
        }
        Counted::Fields => {
            sqlx::query_scalar!(
                r#"SELECT count(*) AS "n!" FROM custom_fields WHERE organization_id = $1"#,
                org.as_uuid()
            )
            .fetch_one(&mut *conn)
            .await?
        }
        Counted::Segments => {
            sqlx::query_scalar!(
                r#"SELECT count(*) AS "n!" FROM segments WHERE organization_id = $1"#,
                org.as_uuid()
            )
            .fetch_one(&mut *conn)
            .await?
        }
    };
    Ok(n)
}

#[derive(Debug, Clone, Copy)]
pub enum Counted {
    Tags,
    Fields,
    Segments,
}

pub async fn insert_tag(conn: &mut PgConnection, org: &OrgId, name: &str) -> ApiResult<Tag> {
    Ok(sqlx::query_as!(
        Tag,
        "INSERT INTO tags (organization_id, name) VALUES ($1, $2) RETURNING id, name",
        org.as_uuid(),
        name
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn rename_tag(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    name: &str,
) -> ApiResult<bool> {
    Ok(sqlx::query!(
        "UPDATE tags SET name = $3 WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        name
    )
    .execute(&mut *conn)
    .await?
    .rows_affected()
        > 0)
}

pub async fn delete_tag(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM tags WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn insert_field(
    conn: &mut PgConnection,
    org: &OrgId,
    key: &str,
    label: &str,
    field_type: &str,
) -> ApiResult<CustomField> {
    Ok(sqlx::query_as!(
        CustomField,
        r#"INSERT INTO custom_fields (organization_id, key, label, type) VALUES ($1, $2, $3, $4)
           RETURNING id, key, label, type AS field_type"#,
        org.as_uuid(),
        key,
        label,
        field_type
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn delete_field(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM custom_fields WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn insert_segment(
    conn: &mut PgConnection,
    org: &OrgId,
    name: &str,
    description: &str,
    groups: &Groups,
) -> ApiResult<Uuid> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO segments (organization_id, name, description, groups) VALUES ($1, $2, $3, $4) RETURNING id",
        org.as_uuid(),
        name,
        description,
        serde_json::to_value(groups).unwrap_or_default()
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn update_segment(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    name: &str,
    description: &str,
    groups: &Groups,
) -> ApiResult<bool> {
    Ok(sqlx::query!(
        "UPDATE segments SET name = $3, description = $4, groups = $5 WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        name,
        description,
        serde_json::to_value(groups).unwrap_or_default()
    )
    .execute(&mut *conn)
    .await?
    .rows_affected()
        > 0)
}

pub async fn delete_segment(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM segments WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn phones(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT phone FROM contacts WHERE organization_id = $1",
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// Whether agents in this business see masked phone numbers.
pub async fn masks_phones(db: impl PgExecutor<'_>, org: &OrgId) -> ApiResult<bool> {
    Ok(sqlx::query_scalar!(
        "SELECT mask_phones_for_agents FROM organizations WHERE id = $1",
        org.as_uuid()
    )
    .fetch_one(db)
    .await?)
}
