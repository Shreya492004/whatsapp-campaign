//! Settings (services/settingsService.ts): the business profile and logo,
//! each member's profile and photo, preferences and notification settings.
//! Sessions, password changes and the activity log live in `auth` and `audit`.

use axum::extract::State;
use axum::http::{Method, StatusCode};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::audit;
use crate::auth::service::{is_valid_email, normalize_email};
use crate::entitlements;
use crate::error::{ApiError, ApiJson, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};
use crate::uploads::{release, signed_url};

pub fn routes() -> Vec<RouteDef> {
    use Permission::SettingsBusiness as Business;
    vec![
        org(Method::GET, "/settings/business", Some(Business), business),
        org(
            Method::PUT,
            "/settings/business",
            Some(Business),
            save_business,
        ),
        org(Method::GET, "/settings/profile", None, profile),
        org(Method::PUT, "/settings/profile", None, save_profile),
        org(Method::GET, "/settings/preferences", None, preferences),
        org(Method::PUT, "/settings/preferences", None, save_preferences),
        org(
            Method::GET,
            "/settings/notifications",
            None,
            notification_prefs,
        ),
        org(
            Method::PUT,
            "/settings/notifications",
            None,
            save_notification_prefs,
        ),
    ]
}

type S = State<AppState>;
type NoContent = ApiResult<StatusCode>;

/// `Some(None)` when the field is sent as null, `None` when it is absent.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Ok(Some(Option::deserialize(d)?))
}

/// Checks a file chosen as a logo or photo belongs to this business and is an image.
async fn own_image(state: &AppState, org: &OrgId, id: Uuid) -> ApiResult<()> {
    let ok = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM files WHERE organization_id = $1 AND id = $2 AND status = 'stored'
             AND content_type LIKE 'image/%') AS "x!""#,
        org.as_uuid(),
        id
    )
    .fetch_one(&state.db)
    .await?;
    if ok {
        Ok(())
    } else {
        Err(ApiError::validation("Upload the image again."))
    }
}

/// Replaces a stored image reference; the old file's bytes are given back.
async fn swap_image(
    state: &AppState,
    org: &OrgId,
    old: Option<Uuid>,
    new: Option<Uuid>,
) -> ApiResult<()> {
    if old == new {
        return Ok(());
    }
    let Some(old) = old else { return Ok(()) };
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, org).await?;
    let key = release(&mut tx, org, old).await?;
    tx.commit().await?;
    if let Some(key) = key {
        let _ = state.storage.delete(&key).await;
    }
    Ok(())
}

/// types/settings.ts `BusinessProfile` (the logo as a link).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessProfile {
    pub name: String,
    pub logo_data_url: Option<String>,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub timezone: String,
}

async fn business(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<BusinessProfile>> {
    let r = sqlx::query!(
        "SELECT name, email, phone, address, timezone, logo_file_id FROM organizations WHERE id = $1",
        ctx.org().as_uuid()
    )
    .fetch_one(&s.db)
    .await?;
    Ok(ApiJson(BusinessProfile {
        name: r.name,
        logo_data_url: r.logo_file_id.map(|id| signed_url(&s, ctx.org(), id)),
        email: r.email,
        phone: r.phone,
        address: r.address,
        timezone: r.timezone,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BusinessInput {
    name: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    address: String,
    timezone: String,
    /// Absent: keep the logo; null: remove it.
    #[serde(default, deserialize_with = "present")]
    logo_file_id: Option<Option<Uuid>>,
}

fn valid_timezone(tz: &str) -> bool {
    !tz.is_empty()
        && tz.len() <= 64
        && tz
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c))
}

async fn save_business(ctx: OrgCtx, State(s): S, ApiJson(b): ApiJson<BusinessInput>) -> NoContent {
    let name = b.name.trim();
    if name.is_empty() {
        return Err(ApiError::validation("Organization name is required."));
    }
    if name.chars().count() > 120 {
        return Err(ApiError::validation("Keep the name under 120 characters."));
    }
    if !b.email.trim().is_empty() && !is_valid_email(b.email.trim()) {
        return Err(ApiError::validation("Enter a valid business email."));
    }
    if !valid_timezone(&b.timezone) {
        return Err(ApiError::validation("Choose a time zone."));
    }
    // The time zone must be one Postgres knows (business-hours rules use it).
    let known = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM pg_timezone_names WHERE name = $1) AS "x!""#,
        b.timezone
    )
    .fetch_one(&s.db)
    .await?;
    if !known {
        return Err(ApiError::validation("Choose a time zone."));
    }
    if let Some(Some(id)) = b.logo_file_id {
        own_image(&s, ctx.org(), id).await?;
    }
    let old = sqlx::query_scalar!(
        "SELECT logo_file_id FROM organizations WHERE id = $1",
        ctx.org().as_uuid()
    )
    .fetch_one(&s.db)
    .await?;
    let logo = b.logo_file_id.unwrap_or(old);
    let mut tx = s.db.begin().await?;
    sqlx::query!(
        "UPDATE organizations SET name = $2, email = $3, phone = $4, address = $5, timezone = $6, logo_file_id = $7 WHERE id = $1",
        ctx.org().as_uuid(),
        name,
        b.email.trim(),
        b.phone.trim(),
        b.address.trim(),
        b.timezone,
        logo
    )
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "settings",
        "updated the business profile",
    )
    .await?;
    tx.commit().await?;
    swap_image(&s, ctx.org(), old, logo).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// types/settings.ts `PersonalProfile`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalProfile {
    pub name: String,
    pub email: String,
    pub photo_data_url: Option<String>,
}

async fn profile(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<PersonalProfile>> {
    let r = sqlx::query!(
        "SELECT u.name, u.email, m.photo_file_id FROM organization_members m JOIN users u ON u.id = m.user_id
         WHERE m.organization_id = $1 AND m.id = $2",
        ctx.org().as_uuid(),
        ctx.actor.id
    )
    .fetch_one(&s.db)
    .await?;
    Ok(ApiJson(PersonalProfile {
        name: r.name,
        email: r.email,
        photo_data_url: r.photo_file_id.map(|id| signed_url(&s, ctx.org(), id)),
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileInput {
    name: String,
    email: String,
    #[serde(default, deserialize_with = "present")]
    photo_file_id: Option<Option<Uuid>>,
}

async fn save_profile(ctx: OrgCtx, State(s): S, ApiJson(b): ApiJson<ProfileInput>) -> NoContent {
    let name = b.name.trim();
    if name.is_empty() {
        return Err(ApiError::validation("Name is required."));
    }
    if name.chars().count() > 120 {
        return Err(ApiError::validation("Keep the name under 120 characters."));
    }
    let email = normalize_email(&b.email);
    if !is_valid_email(&email) {
        return Err(ApiError::validation("Enter a valid email address."));
    }
    if let Some(Some(id)) = b.photo_file_id {
        own_image(&s, ctx.org(), id).await?;
    }
    let old = sqlx::query_scalar!(
        "SELECT photo_file_id FROM organization_members WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        ctx.actor.id
    )
    .fetch_one(&s.db)
    .await?;
    let photo = b.photo_file_id.unwrap_or(old);
    let mut tx = s.db.begin().await?;
    let taken = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM users WHERE email = $1 AND id <> $2) AS "x!""#,
        email,
        ctx.user_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(ApiError::conflict(
            "That email is already used by another account.",
        ));
    }
    sqlx::query!(
        "UPDATE users SET name = $2, email = $3 WHERE id = $1",
        ctx.user_id,
        name,
        email
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE organization_members SET photo_file_id = $3 WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        ctx.actor.id,
        photo
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    swap_image(&s, ctx.org(), old, photo).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// types/settings.ts `Preferences`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub timezone: String,
    pub date_format: String,
    pub time_format: String,
    pub language: String,
}

async fn preferences(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Preferences>> {
    let r = sqlx::query!(
        "SELECT m.preferences, o.timezone FROM organization_members m JOIN organizations o ON o.id = m.organization_id
         WHERE m.organization_id = $1 AND m.id = $2",
        ctx.org().as_uuid(),
        ctx.actor.id
    )
    .fetch_one(&s.db)
    .await?;
    let defaults = Preferences {
        timezone: r.timezone,
        date_format: "DD/MM/YYYY".into(),
        time_format: "12h".into(),
        language: "en".into(),
    };
    Ok(ApiJson(
        serde_json::from_value(r.preferences).unwrap_or(defaults),
    ))
}

async fn save_preferences(ctx: OrgCtx, State(s): S, ApiJson(p): ApiJson<Preferences>) -> NoContent {
    if !matches!(
        p.date_format.as_str(),
        "DD/MM/YYYY" | "MM/DD/YYYY" | "YYYY-MM-DD"
    ) || !matches!(p.time_format.as_str(), "12h" | "24h")
        || p.language != "en"
        || !valid_timezone(&p.timezone)
    {
        return Err(ApiError::validation("Choose from the options shown."));
    }
    sqlx::query!(
        "UPDATE organization_members SET preferences = $3 WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        ctx.actor.id,
        json!(p)
    )
    .execute(&s.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub const NOTIFICATION_KINDS: [&str; 5] = [
    "campaign",
    "failed_messages",
    "invitation",
    "billing",
    "system",
];

/// `defaultNotificationPrefs` from the web seed data.
pub fn default_notification_prefs() -> Value {
    json!({
        "campaign": { "inApp": true, "email": true },
        "failed_messages": { "inApp": true, "email": true },
        "invitation": { "inApp": true, "email": false },
        "billing": { "inApp": true, "email": true },
        "system": { "inApp": true, "email": false }
    })
}

/// A member's settings with defaults for anything not set.
pub fn effective_prefs(stored: &Value) -> Value {
    let mut out = default_notification_prefs();
    for kind in NOTIFICATION_KINDS {
        for channel in ["inApp", "email"] {
            if let Some(b) = stored[kind][channel].as_bool() {
                out[kind][channel] = Value::Bool(b);
            }
        }
    }
    out
}

async fn notification_prefs(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Value>> {
    let stored = sqlx::query_scalar!(
        "SELECT notification_prefs FROM organization_members WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        ctx.actor.id
    )
    .fetch_one(&s.db)
    .await?;
    Ok(ApiJson(effective_prefs(&stored)))
}

async fn save_notification_prefs(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(p): ApiJson<Value>,
) -> NoContent {
    let clean = effective_prefs(&p);
    sqlx::query!(
        "UPDATE organization_members SET notification_prefs = $3 WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        ctx.actor.id,
        clean
    )
    .execute(&s.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
