//! Analytics (services/analyticsService.ts): recorded recipient statuses and
//! contact changes only, for 7, 30 or 90 days.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::http::Method;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiError, ApiJson, ApiQuery, ApiResult};
use crate::inbox::service::Workload;
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    vec![org(
        Method::GET,
        "/analytics",
        Some(Permission::AnalyticsView),
        report,
    )]
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filters {
    pub days: i64,
    pub account_id: Option<String>,
    pub campaign_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct DailyPoint {
    pub date: String,
    pub sent: i64,
    pub delivered: i64,
    pub read: i64,
    pub failed: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct Totals {
    pub sent: i64,
    pub delivered: i64,
    pub read: i64,
    pub failed: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignRow {
    pub id: Uuid,
    pub name: String,
    pub status: String,
    pub started_at: Option<DateTime<Utc>>,
    pub recipients: i64,
    pub delivered: i64,
    pub read: i64,
    pub failed: i64,
    pub excluded: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Growth {
    pub date: String,
    pub added: i64,
    pub opted_out: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsReport {
    pub totals: Totals,
    pub daily: Vec<DailyPoint>,
    pub campaigns: Vec<CampaignRow>,
    pub contact_growth: Vec<Growth>,
    pub new_contacts: i64,
    pub opt_outs: i64,
    pub agents: Option<Vec<Workload>>,
    /// Choices for the account and campaign filters.
    pub options: FilterOptions,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterOptions {
    pub accounts: Vec<Named>,
    pub campaigns: Vec<Named>,
}

#[derive(Debug, Serialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

fn day_key(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d").to_string()
}

pub async fn build(state: &AppState, ctx: &OrgCtx, f: Filters) -> ApiResult<AnalyticsReport> {
    if ![7, 30, 90].contains(&f.days) {
        return Err(ApiError::validation("Choose 7, 30 or 90 days."));
    }
    let now = Utc::now();
    let since = now - Duration::days(f.days);
    let all = |v: &Option<String>| v.as_deref().is_none_or(|x| x == "all" || x.is_empty());
    let every = crate::campaigns::service::list(state, ctx).await?;
    let options = FilterOptions {
        accounts: sqlx::query!(
            "SELECT id, display_name FROM whatsapp_accounts WHERE organization_id = $1 ORDER BY connected_at",
            ctx.org().as_uuid()
        )
        .fetch_all(&state.db)
        .await?
        .into_iter()
        .map(|a| Named { id: a.id.to_string(), name: a.display_name })
        .collect(),
        campaigns: every
            .iter()
            .filter(|c| c.started_at.is_some())
            .map(|c| Named { id: c.id.to_string(), name: c.name.clone() })
            .collect(),
    };
    let campaigns: Vec<_> = every
        .into_iter()
        .filter(|c| all(&f.account_id) || Some(&c.account_id) == f.account_id.as_ref())
        .filter(|c| all(&f.campaign_id) || Some(c.id.to_string()) == f.campaign_id)
        .collect();
    let ids: Vec<Uuid> = campaigns.iter().map(|c| c.id).collect();

    let mut days: BTreeMap<String, DailyPoint> = (0..f.days)
        .map(|i| {
            let d = day_key(now - Duration::days(f.days - 1 - i));
            (
                d.clone(),
                DailyPoint {
                    date: d,
                    ..Default::default()
                },
            )
        })
        .collect();
    let recipients = sqlx::query!(
        "SELECT status, updated_at FROM campaign_recipients
         WHERE organization_id = $1 AND campaign_id = ANY($2) AND updated_at >= $3",
        ctx.org().as_uuid(),
        &ids,
        since
    )
    .fetch_all(&state.db)
    .await?;
    for r in recipients {
        let Some(d) = days.get_mut(&day_key(r.updated_at)) else {
            continue;
        };
        match r.status.as_str() {
            "failed" => d.failed += 1,
            "sent" => d.sent += 1,
            "delivered" => {
                d.sent += 1;
                d.delivered += 1;
            }
            "read" => {
                d.sent += 1;
                d.delivered += 1;
                d.read += 1;
            }
            _ => {}
        }
    }
    let daily: Vec<DailyPoint> = days.into_values().collect();
    let totals = daily.iter().fold(Totals::default(), |t, d| Totals {
        sent: t.sent + d.sent,
        delivered: t.delivered + d.delivered,
        read: t.read + d.read,
        failed: t.failed + d.failed,
    });

    let contacts = sqlx::query!(
        "SELECT created_at, opted_out_at FROM contacts WHERE organization_id = $1",
        ctx.org().as_uuid()
    )
    .fetch_all(&state.db)
    .await?;
    let weeks = (f.days + 6) / 7;
    let contact_growth: Vec<Growth> = (0..weeks)
        .map(|i| {
            let end = now - Duration::days(7 * (weeks - 1 - i));
            let start = end - Duration::days(7);
            let in_range = |t: Option<DateTime<Utc>>| t.is_some_and(|t| t > start && t <= end);
            Growth {
                date: day_key(end),
                added: contacts
                    .iter()
                    .filter(|c| in_range(Some(c.created_at)))
                    .count() as i64,
                opted_out: contacts.iter().filter(|c| in_range(c.opted_out_at)).count() as i64,
            }
        })
        .collect();

    let campaign_rows = campaigns
        .into_iter()
        .filter(|c| c.started_at.is_some_and(|s| s >= since))
        .map(|c| CampaignRow {
            id: c.id,
            name: c.name,
            status: c.status,
            started_at: c.started_at,
            recipients: c.stats.total,
            delivered: c.stats.delivered,
            read: c.stats.read,
            failed: c.stats.failed,
            excluded: c.stats.excluded,
        })
        .collect();
    let agents = if ctx.can(Permission::TeamView) {
        Some(crate::inbox::service::workload(state, ctx, None).await?)
    } else {
        None
    };
    Ok(AnalyticsReport {
        new_contacts: contact_growth.iter().map(|g| g.added).sum(),
        opt_outs: contact_growth.iter().map(|g| g.opted_out).sum(),
        totals,
        daily,
        campaigns: campaign_rows,
        contact_growth,
        agents,
        options,
    })
}

async fn report(
    ctx: OrgCtx,
    State(s): State<AppState>,
    ApiQuery(f): ApiQuery<Filters>,
) -> ApiResult<ApiJson<AnalyticsReport>> {
    Ok(ApiJson(build(&s, &ctx, f).await?))
}
