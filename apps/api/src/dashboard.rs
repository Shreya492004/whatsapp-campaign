//! The dashboard (services/dashboardService.ts) and the workspace summary the
//! web app keeps for labels and banners (business name, subscription, names
//! of tags, lists, numbers, templates and members).

use axum::extract::State;
use axum::http::Method;
use chrono::{DateTime, Datelike, Duration, TimeZone, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::audit::AuditEntry;
use crate::billing::UsageItem;
use crate::campaigns::Campaign;
use crate::contacts::{CustomField, Segment, Tag};
use crate::entitlements::{self, PlanDefinition};
use crate::error::{ApiJson, ApiResult};
use crate::permissions::{Permission, Role};
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

pub fn routes() -> Vec<RouteDef> {
    vec![
        org(Method::GET, "/workspace", None, workspace),
        org(
            Method::GET,
            "/dashboard",
            Some(Permission::DashboardView),
            overview,
        ),
        org(Method::GET, "/dashboard/onboarding", None, onboarding_route),
    ]
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSubscription {
    pub plan_id: String,
    pub status: String,
    pub trial_ends_at: Option<DateTime<Utc>>,
    pub current_period_end: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountName {
    pub id: Uuid,
    pub display_name: String,
    pub status: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateName {
    pub id: Uuid,
    pub name: String,
    pub status: String,
}

/// What every member's screens need for labels and banners.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub business_name: String,
    pub subscription: WorkspaceSubscription,
    /// The plan with this business's overrides applied.
    pub plan: PlanDefinition,
    pub tags: Vec<Tag>,
    pub custom_fields: Vec<CustomField>,
    pub segments: Vec<Segment>,
    pub accounts: Vec<AccountName>,
    pub templates: Vec<TemplateName>,
    pub members: Vec<MemberName>,
}

#[derive(Debug, Serialize)]
pub struct MemberName {
    pub id: Uuid,
    pub name: String,
    pub role: String,
    pub status: String,
}

async fn workspace(ctx: OrgCtx, State(s): State<AppState>) -> ApiResult<ApiJson<Workspace>> {
    let mut conn = s.db.acquire().await?;
    let org = ctx.org();
    let o = org.as_uuid();
    let ent = entitlements::load(&mut conn, org).await?;
    let subscription = sqlx::query_as!(
        WorkspaceSubscription,
        "SELECT plan_id, status, trial_ends_at, current_period_end FROM subscriptions WHERE organization_id = $1",
        o
    )
    .fetch_one(&mut *conn)
    .await?;
    let business_name = sqlx::query_scalar!("SELECT name FROM organizations WHERE id = $1", o)
        .fetch_one(&mut *conn)
        .await?;
    let accounts = sqlx::query_as!(
        AccountName,
        "SELECT id, display_name, status FROM whatsapp_accounts WHERE organization_id = $1 ORDER BY connected_at",
        o
    )
    .fetch_all(&mut *conn)
    .await?;
    let templates = sqlx::query_as!(
        TemplateName,
        "SELECT id, name, status FROM message_templates WHERE organization_id = $1 ORDER BY name",
        o
    )
    .fetch_all(&mut *conn)
    .await?;
    let members = sqlx::query_as!(
        MemberName,
        "SELECT m.id, u.name, m.role, m.status FROM organization_members m JOIN users u ON u.id = m.user_id
         WHERE m.organization_id = $1 ORDER BY m.joined_at",
        o
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(ApiJson(Workspace {
        business_name,
        subscription,
        plan: ent.plan,
        tags: crate::contacts::repo::tags(&mut *conn, org).await?,
        custom_fields: crate::contacts::repo::custom_fields(&mut *conn, org).await?,
        segments: crate::contacts::repo::segments(&mut *conn, org).await?,
        accounts,
        templates,
        members,
    }))
}

/// dashboardService.ts `OnboardingStep`.
#[derive(Debug, Serialize)]
pub struct OnboardingStep {
    pub id: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    pub action: &'static str,
    pub link: &'static str,
    pub done: bool,
}

/// `onboardingSteps`: setup steps, computed from the business's own data.
pub async fn onboarding(state: &AppState, org: &OrgId) -> ApiResult<Vec<OnboardingStep>> {
    let r = sqlx::query!(
        r#"SELECT
             EXISTS (SELECT 1 FROM whatsapp_accounts WHERE organization_id = $1 AND status = 'connected') AS "whatsapp!",
             EXISTS (SELECT 1 FROM contacts WHERE organization_id = $1) AS "contacts!",
             (SELECT count(*) FROM organization_members WHERE organization_id = $1) > 1
               OR EXISTS (SELECT 1 FROM invitations WHERE organization_id = $1 AND status IN ('pending', 'accepted')) AS "team!",
             EXISTS (SELECT 1 FROM message_templates WHERE organization_id = $1 AND status <> 'draft') AS "template!",
             EXISTS (SELECT 1 FROM campaigns WHERE organization_id = $1 AND status <> 'draft') AS "campaign!",
             EXISTS (SELECT 1 FROM saved_replies WHERE organization_id = $1) AS "replies!",
             EXISTS (SELECT 1 FROM workflows WHERE organization_id = $1 AND enabled)
               OR EXISTS (SELECT 1 FROM keyword_actions WHERE organization_id = $1 AND enabled)
               OR (SELECT (default_action ->> 'enabled')::boolean FROM organizations WHERE id = $1) AS "automation!""#,
        org.as_uuid()
    )
    .fetch_one(&state.db)
    .await?;
    let step = |id, title, detail, action, link, done| OnboardingStep {
        id,
        title,
        detail,
        action,
        link,
        done,
    };
    Ok(vec![
        step(
            "whatsapp",
            "Connect your WhatsApp Business number",
            "Authorize your number through Meta. You never share your Meta password.",
            "Connect",
            "/app/whatsapp",
            r.whatsapp,
        ),
        step(
            "contacts",
            "Add your contacts",
            "Import a CSV or add people who agreed to hear from you.",
            "Add contacts",
            "/app/contacts",
            r.contacts,
        ),
        step(
            "team",
            "Invite a teammate",
            "Each person gets their own login and role.",
            "Invite",
            "/app/team",
            r.team,
        ),
        step(
            "template",
            "Submit your first template",
            "Start from the template library or write your own.",
            "Open templates",
            "/app/templates",
            r.template,
        ),
        step(
            "campaign",
            "Send your first campaign",
            "Message an opted-in audience with an approved template.",
            "New campaign",
            "/app/campaigns/new",
            r.campaign,
        ),
        step(
            "replies",
            "Save a reply for your team",
            "Ready-made answers agents insert by typing \"/\" in the inbox.",
            "Add saved reply",
            "/app/inbox/replies",
            r.replies,
        ),
        step(
            "automation",
            "Turn on an automatic reply",
            "A welcome message, keyword action or default action so no one waits unanswered.",
            "Set up automation",
            "/app/automation",
            r.automation,
        ),
    ])
}

async fn onboarding_route(
    ctx: OrgCtx,
    State(s): State<AppState>,
) -> ApiResult<ApiJson<Option<Vec<OnboardingStep>>>> {
    if !(ctx.can(Permission::TeamInvite) && ctx.can(Permission::WhatsappConnect)) {
        return Ok(ApiJson(None));
    }
    Ok(ApiJson(Some(onboarding(&s, ctx.org()).await?)))
}

#[derive(Debug, Serialize)]
pub struct Alert {
    pub tone: &'static str,
    pub text: String,
    pub link: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Counts2 {
    pub connected: i64,
    pub total: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactCounts {
    pub total: i64,
    pub opted_in: i64,
}

#[derive(Debug, Serialize)]
pub struct MessageCounts {
    pub sent: i64,
    pub delivered: i64,
    pub read: i64,
    pub failed: i64,
}

#[derive(Debug, Serialize)]
pub struct RecentConversation {
    pub id: Uuid,
    pub name: String,
    pub preview: String,
    pub at: DateTime<Utc>,
    pub status: String,
    pub unread: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyInbox {
    pub open: i64,
    pub pending: i64,
    pub resolved_today: i64,
    pub unassigned: i64,
    pub avg_first_response_ms: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct TemplateCounts {
    pub approved: i64,
    pub pending: i64,
    pub rejected: i64,
}

#[derive(Debug, Serialize)]
pub struct AutomationCounts {
    pub active: i64,
    pub total: i64,
}

#[derive(Debug, Serialize)]
pub struct PlanSummary {
    pub name: String,
    pub status: String,
    pub renews: DateTime<Utc>,
    pub usage: Vec<UsageItem>,
}

/// dashboardService.ts `DashboardData`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardData {
    pub onboarding: Option<Vec<OnboardingStep>>,
    pub accounts: Option<Counts2>,
    pub contacts: Option<ContactCounts>,
    pub campaigns_this_month: Option<i64>,
    pub messages: Option<MessageCounts>,
    pub recent_campaigns: Option<Vec<Campaign>>,
    pub recent_conversations: Option<Vec<RecentConversation>>,
    pub my_inbox: Option<MyInbox>,
    pub templates: Option<TemplateCounts>,
    pub team_activity: Option<Vec<AuditEntry>>,
    pub automation: Option<AutomationCounts>,
    pub plan: Option<PlanSummary>,
    pub alerts: Vec<Alert>,
}

pub async fn build(state: &AppState, ctx: &OrgCtx) -> ApiResult<DashboardData> {
    let can = |p| ctx.can(p);
    let org = ctx.org();
    let o = org.as_uuid();
    let now = Utc::now();
    let month_start = Utc
        .with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0)
        .single()
        .unwrap_or(now);
    let mut alerts = Vec::new();
    let mut conn = state.db.acquire().await?;

    let accounts = if can(Permission::WhatsappView) {
        let rows = sqlx::query!(
            "SELECT display_name, status FROM whatsapp_accounts WHERE organization_id = $1",
            o
        )
        .fetch_all(&mut *conn)
        .await?;
        for a in rows.iter().filter(|a| a.status == "error") {
            alerts.push(Alert {
                tone: "danger",
                text: format!("{} lost its connection to Meta.", a.display_name),
                link: "/app/whatsapp",
            });
        }
        Some(Counts2 {
            connected: rows.iter().filter(|a| a.status == "connected").count() as i64,
            total: rows.len() as i64,
        })
    } else {
        None
    };
    let templates = if can(Permission::TemplatesView) {
        let r = sqlx::query!(
            r#"SELECT count(*) FILTER (WHERE status = 'approved') AS "approved!",
                      count(*) FILTER (WHERE status = 'pending') AS "pending!",
                      count(*) FILTER (WHERE status IN ('rejected', 'paused')) AS "rejected!"
               FROM message_templates WHERE organization_id = $1"#,
            o
        )
        .fetch_one(&mut *conn)
        .await?;
        if r.rejected > 0 {
            let (s, were) = if r.rejected > 1 {
                ("s", "were")
            } else {
                ("", "was")
            };
            alerts.push(Alert {
                tone: "warning",
                text: format!(
                    "{} template{s} {were} rejected or paused by Meta.",
                    r.rejected
                ),
                link: "/app/templates",
            });
        }
        Some(TemplateCounts {
            approved: r.approved,
            pending: r.pending,
            rejected: r.rejected,
        })
    } else {
        None
    };
    let plan = if can(Permission::BillingView) {
        let sub = sqlx::query!(
            "SELECT status, current_period_end FROM subscriptions WHERE organization_id = $1",
            o
        )
        .fetch_one(&mut *conn)
        .await?;
        let usage = crate::billing::service::usage(&mut conn, org).await?;
        if sub.status == "past_due" {
            alerts.push(Alert {
                tone: "danger",
                text: "Your last payment failed.".into(),
                link: "/app/billing",
            });
        }
        if let Some(st) = usage.iter().find(|u| u.key == "storageGb") {
            if st.limit.is_some_and(|l| l > 0 && st.used / l as f64 > 0.8) {
                alerts.push(Alert {
                    tone: "warning",
                    text: "Storage is over 80% used.".into(),
                    link: "/app/billing",
                });
            }
        }
        let ent = entitlements::load(&mut conn, org).await?;
        Some(PlanSummary {
            name: ent.plan.name.clone(),
            status: sub.status,
            renews: sub.current_period_end,
            usage,
        })
    } else {
        None
    };
    let contacts = if can(Permission::ContactsView) {
        let r = sqlx::query!(
            r#"SELECT count(*) AS "total!", count(*) FILTER (WHERE consent = 'opted_in') AS "opted_in!"
               FROM contacts WHERE organization_id = $1"#,
            o
        )
        .fetch_one(&mut *conn)
        .await?;
        Some(ContactCounts {
            total: r.total,
            opted_in: r.opted_in,
        })
    } else {
        None
    };
    let (campaigns_this_month, recent_campaigns) = if can(Permission::CampaignsView) {
        drop(conn);
        let mut list = crate::campaigns::service::list(state, ctx).await?;
        conn = state.db.acquire().await?;
        let started = list
            .iter()
            .filter(|c| c.started_at.is_some_and(|s| s >= month_start))
            .count() as i64;
        list.sort_by_key(|c| std::cmp::Reverse(c.created_at));
        list.truncate(5);
        (Some(started), Some(list))
    } else {
        (None, None)
    };
    let messages = if can(Permission::AnalyticsView) {
        let r = sqlx::query!(
            r#"SELECT count(*) FILTER (WHERE status NOT IN ('queued', 'failed', 'sending', 'excluded')) AS "sent!",
                      count(*) FILTER (WHERE status IN ('delivered', 'read')) AS "delivered!",
                      count(*) FILTER (WHERE status = 'read') AS "read!",
                      count(*) FILTER (WHERE status = 'failed') AS "failed!"
               FROM campaign_recipients WHERE organization_id = $1 AND updated_at >= $2"#,
            o,
            now - Duration::days(30)
        )
        .fetch_one(&mut *conn)
        .await?;
        Some(MessageCounts {
            sent: r.sent,
            delivered: r.delivered,
            read: r.read,
            failed: r.failed,
        })
    } else {
        None
    };
    let recent_conversations = if can(Permission::InboxView) {
        let all = can(Permission::InboxAll);
        Some(
            sqlx::query!(
                "SELECT c.id, k.name, c.last_message_preview, c.last_message_at, c.status, c.unread
                 FROM conversations c JOIN contacts k ON k.organization_id = c.organization_id AND k.id = c.contact_id
                 WHERE c.organization_id = $1 AND c.status <> 'resolved'
                   AND ($2 OR c.assignee_member_id = $3 OR c.assignee_member_id IS NULL)
                 ORDER BY c.last_message_at DESC LIMIT 5",
                o,
                all,
                ctx.actor.id
            )
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .map(|r| RecentConversation {
                id: r.id,
                name: r.name,
                preview: r.last_message_preview,
                at: r.last_message_at,
                status: r.status,
                unread: r.unread,
            })
            .collect(),
        )
    } else {
        None
    };
    let my_inbox = if ctx.actor.role == Role::Agent {
        let r = sqlx::query!(
            r#"SELECT count(*) FILTER (WHERE assignee_member_id = $2 AND status = 'open') AS "open!",
                      count(*) FILTER (WHERE assignee_member_id = $2 AND status = 'pending') AS "pending!",
                      count(*) FILTER (WHERE assignee_member_id = $2 AND resolved_at >= date_trunc('day', now())) AS "resolved_today!",
                      count(*) FILTER (WHERE assignee_member_id IS NULL AND status <> 'resolved') AS "unassigned!"
               FROM conversations WHERE organization_id = $1"#,
            o,
            ctx.actor.id
        )
        .fetch_one(&mut *conn)
        .await?;
        drop(conn);
        let mine = crate::inbox::service::workload(state, ctx, Some(vec![ctx.actor.id])).await?;
        conn = state.db.acquire().await?;
        Some(MyInbox {
            open: r.open,
            pending: r.pending,
            resolved_today: r.resolved_today,
            unassigned: r.unassigned,
            avg_first_response_ms: mine.first().and_then(|w| w.avg_first_response_ms),
        })
    } else {
        None
    };
    let team_activity = if can(Permission::TeamAudit) {
        let mut list = crate::audit::list(&mut *conn, org, None).await?;
        list.truncate(6);
        Some(list)
    } else {
        None
    };
    let automation = if can(Permission::AutomationView) {
        let r = sqlx::query!(
            r#"SELECT count(*) FILTER (WHERE enabled) AS "active!", count(*) AS "total!" FROM workflows WHERE organization_id = $1"#,
            o
        )
        .fetch_one(&mut *conn)
        .await?;
        Some(AutomationCounts {
            active: r.active,
            total: r.total,
        })
    } else {
        None
    };
    let onboarding = if can(Permission::TeamInvite) && can(Permission::WhatsappConnect) {
        Some(onboarding(state, org).await?)
    } else {
        None
    };
    Ok(DashboardData {
        onboarding,
        accounts,
        contacts,
        campaigns_this_month,
        messages,
        recent_campaigns,
        recent_conversations,
        my_inbox,
        templates,
        team_activity,
        automation,
        plan,
        alerts,
    })
}

async fn overview(ctx: OrgCtx, State(s): State<AppState>) -> ApiResult<ApiJson<DashboardData>> {
    Ok(ApiJson(build(&s, &ctx).await?))
}
