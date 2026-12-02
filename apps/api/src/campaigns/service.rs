//! services/campaignsService.ts on the server, with the same messages.

use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::audit;
use crate::campaigns::engine::{self, START_JOB};
use crate::campaigns::{repo, Campaign, CampaignDraft, CampaignRecipient};
use crate::contacts::Contact;
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::idempotency::{self, Claim};
use crate::integrations::meta::{Ctx, OutboundMessage};
use crate::jobs::queue::{self, NewJob};
use crate::rules::audience::{summarize, Audience, EligibilitySummary};
use crate::state::AppState;
use crate::templates::MessageTemplate;
use crate::tenancy::{OrgCtx, OrgId};
use crate::whatsapp::{repo as accounts, WhatsAppAccount};

fn not_found() -> ApiError {
    ApiError::not_found("Campaign not found.")
}

pub async fn list(state: &AppState, ctx: &OrgCtx) -> ApiResult<Vec<Campaign>> {
    let mut stats = repo::stats(&state.db, ctx.org(), None).await?;
    Ok(repo::rows(&state.db, ctx.org())
        .await?
        .into_iter()
        .map(|r| {
            let s = stats.remove(&r.id).unwrap_or_default();
            r.into_campaign(s)
        })
        .collect())
}

#[derive(Serialize)]
pub struct CampaignWithRecipients {
    pub campaign: Campaign,
    pub recipients: Vec<CampaignRecipient>,
}

pub async fn get(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<CampaignWithRecipients> {
    let campaign = repo::get(&state.db, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    Ok(CampaignWithRecipients {
        recipients: repo::recipients(&state.db, ctx.org(), id).await?,
        campaign,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Eligibility {
    #[serde(flatten)]
    pub summary: EligibilitySummary,
    /// The first few eligible contacts, for message previews.
    pub sample: Vec<Contact>,
}

/// `eligibility` + `sampleRecipients`.
pub async fn eligibility(
    state: &AppState,
    ctx: &OrgCtx,
    audience: &Audience,
) -> ApiResult<Eligibility> {
    let mut conn = state.db.acquire().await?;
    let all = crate::contacts::repo::list(&mut *conn, ctx.org()).await?;
    let views: Vec<_> = all.iter().map(Contact::rule_view).collect();
    let segments = crate::contacts::repo::segments(&mut *conn, ctx.org())
        .await?
        .into_iter()
        .map(|s| (s.id.to_string(), s.groups))
        .collect();
    let idx = crate::rules::audience::resolve_audience(audience, &views, &segments);
    let summary = summarize(idx.iter().map(|&i| &views[i]));
    let sample = idx
        .iter()
        .filter(|&&i| crate::rules::audience::is_eligible(&views[i]))
        .take(3)
        .map(|&i| all[i].clone())
        .collect();
    Ok(Eligibility { summary, sample })
}

/// An id from the web app that must name a record of this business (or "").
fn parse_id(raw: &str) -> Option<Uuid> {
    Uuid::parse_str(raw).ok()
}

async fn owned_account(
    conn: &mut sqlx::PgConnection,
    org: &OrgId,
    raw: &str,
) -> ApiResult<Option<WhatsAppAccount>> {
    match parse_id(raw) {
        Some(id) => accounts::find_for_update(conn, org, id).await,
        None => Ok(None),
    }
}

async fn owned_template(
    conn: &mut sqlx::PgConnection,
    org: &OrgId,
    raw: &str,
) -> ApiResult<Option<MessageTemplate>> {
    match parse_id(raw) {
        Some(id) => crate::templates::repo::get(&mut *conn, org, id).await,
        None => Ok(None),
    }
}

/// `validateDraft`.
async fn validate_draft(
    conn: &mut sqlx::PgConnection,
    org: &OrgId,
    draft: &CampaignDraft,
) -> ApiResult<(WhatsAppAccount, MessageTemplate)> {
    if draft.name.trim().is_empty() {
        return Err(ApiError::validation("Give the campaign a name."));
    }
    let account = owned_account(conn, org, &draft.account_id)
        .await?
        .ok_or_else(|| ApiError::validation("Choose a WhatsApp account."))?;
    let template = owned_template(conn, org, &draft.template_id)
        .await?
        .ok_or_else(|| ApiError::validation("Choose a template."))?;
    if template.status != "approved" {
        return Err(ApiError::validation("Only approved templates can be sent."));
    }
    Ok((account, template))
}

async fn save_draft_tx(
    tx: &mut sqlx::PgConnection,
    ctx: &OrgCtx,
    draft: &CampaignDraft,
    id: Option<Uuid>,
) -> ApiResult<Uuid> {
    if draft.name.trim().is_empty() {
        return Err(ApiError::validation("Give the campaign a name."));
    }
    let account = owned_account(tx, ctx.org(), &draft.account_id)
        .await?
        .map(|a| a.id);
    let template = owned_template(tx, ctx.org(), &draft.template_id)
        .await?
        .map(|t| t.id);
    match id {
        Some(id) => {
            let existing = repo::row_for_update(tx, ctx.org(), id)
                .await?
                .ok_or_else(not_found)?;
            if existing.status != "draft" {
                return Err(ApiError::conflict("Only drafts can be edited."));
            }
            repo::update_draft(tx, ctx.org(), id, draft, account, template).await?;
            Ok(id)
        }
        None => {
            let tz = sqlx::query_scalar!(
                "SELECT timezone FROM organizations WHERE id = $1",
                ctx.org().as_uuid()
            )
            .fetch_one(&mut *tx)
            .await?;
            repo::insert_draft(
                tx,
                ctx.org(),
                draft,
                account,
                template,
                &ctx.actor.name,
                &tz,
            )
            .await
        }
    }
}

async fn campaign_in_tx(tx: &mut sqlx::PgConnection, org: &OrgId, id: Uuid) -> ApiResult<Campaign> {
    let r = repo::row(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    let s = repo::stats(&mut *tx, org, Some(id))
        .await?
        .remove(&id)
        .unwrap_or_default();
    Ok(r.into_campaign(s))
}

pub async fn save_draft(
    state: &AppState,
    ctx: &OrgCtx,
    draft: CampaignDraft,
    id: Option<Uuid>,
) -> ApiResult<Campaign> {
    let mut tx = state.db.begin().await?;
    let id = save_draft_tx(&mut tx, ctx, &draft, id).await?;
    let c = campaign_in_tx(&mut tx, ctx.org(), id).await?;
    tx.commit().await?;
    Ok(c)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub draft: CampaignDraft,
    #[serde(default)]
    pub scheduled_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub id: Option<Uuid>,
}

pub const LAUNCH_SCOPE: &str = "campaign.launch";

/// `launch`: sends now or schedules. The `Idempotency-Key` (one per wizard
/// session) makes a double click or a retried request return the first
/// result instead of sending twice.
pub async fn launch(
    state: &AppState,
    ctx: &OrgCtx,
    headers: &HeaderMap,
    req: LaunchRequest,
) -> ApiResult<(StatusCode, serde_json::Value)> {
    let key = idempotency::key_from_headers(headers)?;
    let hash = idempotency::hash_request(&req)?;
    let mut tx = state.db.begin().await?;
    if let Claim::Replay { status, body } =
        idempotency::claim_in(&mut tx, ctx.org(), LAUNCH_SCOPE, &key, &hash).await?
    {
        return Ok((status, body));
    }

    let (account, _template) = validate_draft(&mut tx, ctx.org(), &req.draft).await?;
    if account.status != "connected" {
        return Err(ApiError::validation(format!(
            "{} isn't connected. Reconnect it before sending.",
            account.display_name
        )));
    }
    let ent = entitlements::load(&mut tx, ctx.org()).await?;
    ent.require_active_subscription()?;
    if let Some(at) = req.scheduled_at {
        if !ent.plan.features.campaign_scheduling {
            return Err(ApiError::forbidden(format!(
                "Scheduling isn't included in the {} plan.",
                ent.plan.name
            ))
            .with_code("plan_feature"));
        }
        if at < Utc::now() + Duration::seconds(60) {
            return Err(ApiError::validation(
                "Schedule at least a minute in the future.",
            ));
        }
    }
    if engine::resolve(&mut tx, ctx.org(), &req.draft.audience)
        .await?
        .eligible
        .is_empty()
    {
        return Err(ApiError::validation(
            "No eligible recipients in this audience.",
        ));
    }

    let id = save_draft_tx(&mut tx, ctx, &req.draft, req.id).await?;
    sqlx::query!(
        "UPDATE campaigns SET scheduled_at = $3 WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        req.scheduled_at
    )
    .execute(&mut *tx)
    .await?;
    match req.scheduled_at {
        Some(at) => {
            repo::set_status(&mut tx, ctx.org(), id, "scheduled").await?;
            let job = NewJob::new(START_JOB, &serde_json::json!({ "campaignId": id }))?
                .org(ctx.org())
                .unique(format!("campaign-start:{id}"))
                .at(at);
            queue::enqueue(&mut *tx, job).await?;
        }
        None => engine::start(&mut tx, ctx.org(), id).await?,
    }
    let campaign = campaign_in_tx(&mut tx, ctx.org(), id).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "campaigns",
        &format!(
            "{} campaign \"{}\"",
            if req.scheduled_at.is_some() {
                "scheduled"
            } else {
                "started sending"
            },
            campaign.name
        ),
    )
    .await?;
    let body = serde_json::to_value(&campaign).map_err(|e| ApiError::from(anyhow::anyhow!(e)))?;
    idempotency::complete(
        &mut *tx,
        ctx.org(),
        LAUNCH_SCOPE,
        &key,
        StatusCode::OK,
        &body,
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::OK, body))
}

#[derive(Debug, Deserialize)]
pub struct TestRequest {
    pub draft: CampaignDraft,
    pub phone: String,
}

/// `sendTest`: sends the template, with its sample values, to one number.
pub async fn send_test(state: &AppState, ctx: &OrgCtx, req: TestRequest) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let (account, template) = validate_draft(&mut tx, ctx.org(), &req.draft).await?;
    let phone: String = req
        .phone
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if !crate::rules::phone::is_valid_phone(&phone)
        || phone.chars().filter(char::is_ascii_digit).count() != phone.len() - 1
    {
        return Err(ApiError::validation(
            "Enter the test number with country code.",
        ));
    }
    let sending = accounts::sending_account(&mut *tx, ctx.org(), account.id)
        .await?
        .ok_or_else(ApiError::internal)?;
    let token = sending
        .access_token_enc
        .as_deref()
        .and_then(|t| state.secrets.decrypt_string(t).ok())
        .unwrap_or_default();
    let params = template
        .variables
        .iter()
        .map(|v| v.sample.clone())
        .collect();
    state
        .meta
        .send_message(
            &Ctx {
                waba_id: &sending.waba_id,
                phone_number_id: &sending.phone_number_id,
                access_token: &token,
            },
            &phone,
            &OutboundMessage::Template {
                name: template.name.clone(),
                language: template.language.clone(),
                params,
            },
        )
        .await
        .map_err(crate::whatsapp::service::meta_error)?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "campaigns",
        &format!("sent a test of \"{}\" to {}", req.draft.name, req.phone),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Pause,
    Resume,
    Cancel,
}

/// `setStatus`: pause, resume or cancel.
pub async fn set_status(state: &AppState, ctx: &OrgCtx, id: Uuid, action: Action) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let c = repo::row_for_update(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    let status = c.status.as_str();
    let next = match (action, status) {
        (Action::Cancel, "scheduled" | "paused" | "processing") => "cancelled",
        (Action::Pause, "processing") => "paused",
        (Action::Resume, "paused") => {
            entitlements::load(&mut tx, ctx.org())
                .await?
                .require_active_subscription()?;
            "processing"
        }
        _ => {
            let verb = match action {
                Action::Pause => "pause",
                Action::Resume => "resume",
                Action::Cancel => "cancel",
            };
            return Err(ApiError::conflict(format!(
                "Can't {verb} a {status} campaign."
            )));
        }
    };
    if next == "cancelled" {
        // Not-yet-sent recipients are dropped; sent ones keep their history.
        sqlx::query!(
            "DELETE FROM campaign_recipients WHERE organization_id = $1 AND campaign_id = $2 AND status = 'queued'",
            ctx.org().as_uuid(),
            id
        )
        .execute(&mut *tx)
        .await?;
    }
    repo::set_status(&mut tx, ctx.org(), id, next).await?;
    if next == "processing" {
        engine::enqueue_send(&mut *tx, ctx.org(), id, None).await?;
    }
    let verb = match action {
        Action::Cancel => "cancelled",
        Action::Pause => "paused",
        Action::Resume => "resumed",
    };
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "campaigns",
        &format!("{verb} campaign \"{}\"", c.name),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn remove(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let c = repo::row_for_update(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(not_found)?;
    if c.status != "draft" {
        return Err(ApiError::conflict(
            "Only drafts can be deleted. Cancel the campaign instead.",
        ));
    }
    repo::delete(&mut tx, ctx.org(), id).await?;
    tx.commit().await?;
    Ok(())
}

/// "1K business-initiated / 24h" → 1000; "Unlimited" → None (`parseMessagingLimit`).
pub fn parse_messaging_limit(label: &str) -> Option<i64> {
    if label.to_lowercase().contains("unlimited") {
        return None;
    }
    let start = label.find(|c: char| c.is_ascii_digit() || c == '.')?;
    let rest = &label[start..];
    let num_len = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    let n: f64 = rest[..num_len].parse().ok()?;
    let unit = rest[num_len..]
        .trim_start()
        .chars()
        .next()
        .map(|c| c.to_ascii_lowercase());
    let factor = match unit {
        Some('k') => 1_000.0,
        Some('m') => 1_000_000.0,
        _ => 1.0,
    };
    let v = n * factor;
    v.is_finite().then_some(v as i64)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Funnel {
    pub sent: i64,
    pub delivered: i64,
    pub read: i64,
    pub replied: i64,
    pub failed: i64,
    pub queued: i64,
    pub sending: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitInfo {
    pub used: i64,
    pub cap: Option<i64>,
    pub label: String,
    pub account_name: String,
}

/// campaignsService.ts `CampaignOverview`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub empty: bool,
    pub funnel: Funnel,
    pub limit: Option<LimitInfo>,
    pub quality: Option<String>,
    pub consecutive_days: i64,
}

pub async fn overview(state: &AppState, ctx: &OrgCtx, days: i64) -> ApiResult<Overview> {
    let org = ctx.org().as_uuid();
    let since = Utc::now() - Duration::days(days.clamp(1, 365));
    let f = sqlx::query!(
        r#"SELECT count(*) AS "total!",
                  count(*) FILTER (WHERE r.status IN ('queued', 'sending')) AS "queued!",
                  count(*) FILTER (WHERE r.status IN ('sent', 'delivered', 'read')) AS "sent!",
                  count(*) FILTER (WHERE r.status IN ('delivered', 'read')) AS "delivered!",
                  count(*) FILTER (WHERE r.status = 'read') AS "read!",
                  count(*) FILTER (WHERE r.status = 'failed') AS "failed!",
                  count(*) FILTER (WHERE r.replied_at IS NOT NULL) AS "replied!"
           FROM campaign_recipients r JOIN campaigns c ON c.organization_id = r.organization_id AND c.id = r.campaign_id
           WHERE r.organization_id = $1 AND c.started_at >= $2"#,
        org,
        since
    )
    .fetch_one(&state.db)
    .await?;
    let sending = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM campaigns WHERE organization_id = $1 AND status = 'processing'"#,
        org
    )
    .fetch_one(&state.db)
    .await?;
    let all = accounts::list(&state.db, ctx.org()).await?;
    let account = all
        .iter()
        .find(|a| a.is_default && a.status == "connected")
        .or_else(|| all.iter().find(|a| a.status == "connected"));
    let limit = match account {
        Some(a) => {
            let used = sqlx::query_scalar!(
                r#"SELECT count(DISTINCT r.contact_id) AS "n!"
                   FROM campaign_recipients r JOIN campaigns c ON c.organization_id = r.organization_id AND c.id = r.campaign_id
                   WHERE r.organization_id = $1 AND c.account_id = $2
                     AND r.status NOT IN ('queued', 'sending') AND r.updated_at >= now() - interval '1 day'"#,
                org,
                a.id
            )
            .fetch_one(&state.db)
            .await?;
            Some(LimitInfo {
                used,
                cap: parse_messaging_limit(&a.messaging_limit),
                label: a.messaging_limit.clone(),
                account_name: a.display_name.clone(),
            })
        }
        None => None,
    };
    // Consecutive days (ending today or yesterday, in the business's time zone)
    // on which at least one campaign started.
    let days_rows = sqlx::query!(
        r#"SELECT DISTINCT (c.started_at AT TIME ZONE o.timezone)::date AS "day!",
                  (now() AT TIME ZONE o.timezone)::date AS "today!"
           FROM campaigns c JOIN organizations o ON o.id = c.organization_id
           WHERE c.organization_id = $1 AND c.started_at IS NOT NULL"#,
        org
    )
    .fetch_all(&state.db)
    .await?;
    let active: std::collections::HashSet<NaiveDate> = days_rows.iter().map(|r| r.day).collect();
    let mut consecutive_days = 0;
    if let Some(today) = days_rows.first().map(|r| r.today) {
        let mut cursor = today;
        if !active.contains(&cursor) {
            cursor -= Duration::days(1);
        }
        while active.contains(&cursor) {
            consecutive_days += 1;
            cursor -= Duration::days(1);
        }
    }
    Ok(Overview {
        empty: f.total == 0,
        funnel: Funnel {
            sent: f.sent,
            delivered: f.delivered,
            read: f.read,
            replied: f.replied,
            failed: f.failed,
            queued: f.queued,
            sending,
        },
        quality: account.map(|a| a.quality.clone()),
        limit,
        consecutive_days,
    })
}

#[cfg(test)]
mod tests {
    use super::parse_messaging_limit;

    #[test]
    fn messaging_limits() {
        assert_eq!(
            parse_messaging_limit("1K business-initiated / 24h"),
            Some(1000)
        );
        assert_eq!(
            parse_messaging_limit("250 business-initiated / 24h"),
            Some(250)
        );
        assert_eq!(
            parse_messaging_limit("100K business-initiated / 24h"),
            Some(100_000)
        );
        assert_eq!(
            parse_messaging_limit("Unlimited business-initiated / 24h"),
            None
        );
        assert_eq!(parse_messaging_limit("no digits"), None);
    }
}
