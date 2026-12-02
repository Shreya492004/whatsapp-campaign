//! Plans (from `shared/plans.json`), a business's effective limits, and the
//! quota and subscription-state checks (ported from services/serviceUtils.ts).
//!
//! Quota rule: count and insert inside one transaction that first calls
//! [`lock`], which takes `SELECT ... FOR UPDATE` on the organization row. Every
//! quota check for a business serializes on that same row, so concurrent
//! requests cannot both pass the check.

use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

use serde::{Deserialize, Deserializer, Serialize};
use sqlx::PgConnection;

use crate::error::{ApiError, ApiResult};
use crate::tenancy::OrgId;

/// types/billing.ts `PlanId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanId {
    Starter,
    Growth,
    Pro,
    Enterprise,
}

impl PlanId {
    pub fn as_str(self) -> &'static str {
        match self {
            PlanId::Starter => "starter",
            PlanId::Growth => "growth",
            PlanId::Pro => "pro",
            PlanId::Enterprise => "enterprise",
        }
    }
}

impl FromStr for PlanId {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [
            PlanId::Starter,
            PlanId::Growth,
            PlanId::Pro,
            PlanId::Enterprise,
        ]
        .into_iter()
        .find(|p| p.as_str() == s)
        .ok_or_else(|| anyhow::anyhow!("unknown plan {s:?}"))
    }
}

/// types/billing.ts `SubscriptionStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionStatus {
    Trial,
    Active,
    PastDue,
    Suspended,
    Cancelled,
    Expired,
}

impl SubscriptionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            SubscriptionStatus::Trial => "trial",
            SubscriptionStatus::Active => "active",
            SubscriptionStatus::PastDue => "past_due",
            SubscriptionStatus::Suspended => "suspended",
            SubscriptionStatus::Cancelled => "cancelled",
            SubscriptionStatus::Expired => "expired",
        }
    }
}

impl fmt::Display for SubscriptionStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SubscriptionStatus {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [
            SubscriptionStatus::Trial,
            SubscriptionStatus::Active,
            SubscriptionStatus::PastDue,
            SubscriptionStatus::Suspended,
            SubscriptionStatus::Cancelled,
            SubscriptionStatus::Expired,
        ]
        .into_iter()
        .find(|v| v.as_str() == s)
        .ok_or_else(|| anyhow::anyhow!("unknown subscription status {s:?}"))
    }
}

/// types/billing.ts `BillingCycle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BillingCycle {
    Monthly,
    Yearly,
}

impl BillingCycle {
    pub fn as_str(self) -> &'static str {
        match self {
            BillingCycle::Monthly => "monthly",
            BillingCycle::Yearly => "yearly",
        }
    }
}

/// types/billing.ts `PlanLimits`. `None` means Custom (unlimited).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanLimits {
    pub whatsapp_accounts: Option<i64>,
    pub team_members: Option<i64>,
    pub custom_fields: Option<i64>,
    pub tags: Option<i64>,
    pub segments: Option<i64>,
    pub storage_gb: Option<i64>,
    pub workflows: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CsvExport {
    Limited,
    Full,
}

/// types/billing.ts `PlanFeatures`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanFeatures {
    pub campaign_scheduling: bool,
    pub campaign_allowance: String,
    pub team_inbox: String,
    pub analytics: String,
    pub csv_export: CsvExport,
    pub api_access: String,
    pub support: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanPrice {
    pub monthly: i64,
    pub yearly: i64,
}

/// types/billing.ts `PlanDefinition`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanDefinition {
    pub id: PlanId,
    pub name: String,
    pub tagline: String,
    pub price: Option<PlanPrice>,
    pub limits: PlanLimits,
    pub features: PlanFeatures,
    pub trial_days: i64,
    pub archived: bool,
    pub display_order: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlansFile {
    currency: String,
    signup_trial_plan_id: PlanId,
    plans: Vec<PlanDefinition>,
}

pub const PLANS_JSON: &str = include_str!("../../../shared/plans.json");

fn parse_plans(json: &str) -> anyhow::Result<PlansFile> {
    let file: PlansFile = serde_json::from_str(json)?;
    for id in [
        PlanId::Starter,
        PlanId::Growth,
        PlanId::Pro,
        PlanId::Enterprise,
    ] {
        if file.plans.iter().filter(|p| p.id == id).count() != 1 {
            anyhow::bail!(
                "shared/plans.json must define plan {} exactly once",
                id.as_str()
            );
        }
    }
    Ok(file)
}

static PLANS: LazyLock<PlansFile> =
    LazyLock::new(|| parse_plans(PLANS_JSON).expect("shared/plans.json is valid"));

/// Parses the plans now so a bad file stops startup instead of a request.
pub fn init() {
    LazyLock::force(&PLANS);
}

pub fn plans() -> &'static [PlanDefinition] {
    &PLANS.plans
}

pub fn plan(id: PlanId) -> &'static PlanDefinition {
    PLANS
        .plans
        .iter()
        .find(|p| p.id == id)
        .expect("every PlanId is checked at load")
}

pub fn currency() -> &'static str {
    &PLANS.currency
}

/// The plan new businesses start their trial on (`createTenant` in the web store).
pub fn signup_trial_plan() -> &'static PlanDefinition {
    plan(PLANS.signup_trial_plan_id)
}

/// `Partial<PlanLimits>` set by Super Admin for one business. The outer
/// `Option` is "is there an override"; the inner one is the limit (null =
/// unlimited), matching how the web store spreads the overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitOverrides {
    #[serde(default, deserialize_with = "present")]
    pub whatsapp_accounts: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present")]
    pub team_members: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present")]
    pub custom_fields: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present")]
    pub tags: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present")]
    pub segments: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present")]
    pub storage_gb: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present")]
    pub workflows: Option<Option<i64>>,
}

/// A key that is present (even as null) becomes `Some(..)`; a missing key stays `None`.
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

impl LimitOverrides {
    pub fn apply(&self, base: &PlanLimits) -> PlanLimits {
        let pick = |o: Option<Option<i64>>, b: Option<i64>| o.unwrap_or(b);
        PlanLimits {
            whatsapp_accounts: pick(self.whatsapp_accounts, base.whatsapp_accounts),
            team_members: pick(self.team_members, base.team_members),
            custom_fields: pick(self.custom_fields, base.custom_fields),
            tags: pick(self.tags, base.tags),
            segments: pick(self.segments, base.segments),
            storage_gb: pick(self.storage_gb, base.storage_gb),
            workflows: pick(self.workflows, base.workflows),
        }
    }
}

/// What one business may do right now: its plan with overrides applied
/// (`planFor` in serviceUtils.ts) and its subscription state.
#[derive(Debug, Clone)]
pub struct Entitlements {
    pub plan: PlanDefinition,
    pub status: SubscriptionStatus,
    pub storage_used_bytes: i64,
    pub suspended_reason: Option<String>,
}

impl Entitlements {
    fn build(
        plan_id: &str,
        status: &str,
        overrides: serde_json::Value,
        storage_used_bytes: i64,
        suspended_reason: Option<String>,
    ) -> ApiResult<Self> {
        let plan_id: PlanId = plan_id.parse().map_err(internal)?;
        let status: SubscriptionStatus = status.parse().map_err(internal)?;
        let overrides: LimitOverrides = serde_json::from_value(overrides)
            .map_err(|e| internal(anyhow::anyhow!("bad limit_overrides: {e}")))?;
        let mut plan = plan(plan_id).clone();
        plan.limits = overrides.apply(&plan.limits);
        Ok(Self {
            plan,
            status,
            storage_used_bytes,
            suspended_reason,
        })
    }

    /// `requireQuota`: blocks a new item once `used` reaches `limit`.
    /// Downgrades keep existing data; only new over-limit actions are blocked.
    pub fn require_quota(&self, used: i64, limit: Option<i64>, what: &str) -> ApiResult<()> {
        match limit {
            Some(limit) if used >= limit => Err(ApiError::forbidden(format!(
                "Your {} plan allows {limit} {what}. Remove one or upgrade to add more.",
                self.plan.name
            ))
            .with_code("quota_exceeded")),
            _ => Ok(()),
        }
    }

    /// `requireActiveSubscription`: sending is blocked unless the subscription
    /// is in good standing.
    pub fn require_active_subscription(&self) -> ApiResult<()> {
        match self.status {
            SubscriptionStatus::Suspended
            | SubscriptionStatus::Expired
            | SubscriptionStatus::Cancelled => Err(ApiError::forbidden(format!(
                "Your subscription is {}. Sending is paused until it's active again.",
                self.status
            ))
            .with_code("subscription_inactive")),
            _ => Ok(()),
        }
    }
}

fn internal(err: anyhow::Error) -> ApiError {
    ApiError::from(err)
}

/// Reads a business's entitlements without locking (for display and
/// non-quota checks).
pub async fn load(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Entitlements> {
    let row = sqlx::query!(
        r#"SELECT s.plan_id, s.status, o.limit_overrides, o.storage_used_bytes, o.suspended_reason
           FROM organizations o
           JOIN subscriptions s ON s.organization_id = o.id
           WHERE o.id = $1"#,
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?;
    Entitlements::build(
        &row.plan_id,
        &row.status,
        row.limit_overrides,
        row.storage_used_bytes,
        row.suspended_reason,
    )
}

/// Locks the organization row for the rest of the transaction and returns
/// its entitlements. Call this first in any transaction that checks a quota.
pub async fn lock(tx: &mut PgConnection, org: &OrgId) -> ApiResult<Entitlements> {
    let row = sqlx::query!(
        r#"SELECT s.plan_id, s.status, o.limit_overrides, o.storage_used_bytes, o.suspended_reason
           FROM organizations o
           JOIN subscriptions s ON s.organization_id = o.id
           WHERE o.id = $1
           FOR UPDATE OF o"#,
        org.as_uuid()
    )
    .fetch_one(&mut *tx)
    .await?;
    Entitlements::build(
        &row.plan_id,
        &row.status,
        row.limit_overrides,
        row.storage_used_bytes,
        row.suspended_reason,
    )
}

/// A new business's subscription: a trial on the sign-up plan, monthly, with
/// the period and the trial both ending after the plan's trial days
/// (`createTenant` in the web store).
pub async fn start_trial(tx: &mut PgConnection, org: &OrgId) -> ApiResult<()> {
    let plan = signup_trial_plan();
    sqlx::query!(
        "INSERT INTO subscriptions
           (organization_id, plan_id, status, cycle, current_period_end, trial_ends_at)
         VALUES ($1, $2, 'trial', 'monthly',
                 now() + make_interval(days => $3), now() + make_interval(days => $3))",
        org.as_uuid(),
        plan.id.as_str(),
        plan.trial_days as i32
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::PgPool;

    async fn starter_org(db: &PgPool) -> OrgId {
        let id: uuid::Uuid =
            sqlx::query_scalar("INSERT INTO organizations (name) VALUES ('Q') RETURNING id")
                .fetch_one(db)
                .await
                .unwrap();
        sqlx::query(
            "INSERT INTO subscriptions (organization_id, plan_id, status, cycle, current_period_end)
             VALUES ($1, 'starter', 'active', 'monthly', now() + interval '30 days')",
        )
        .bind(id)
        .execute(db)
        .await
        .unwrap();
        OrgId::for_tests(id)
    }

    /// The pattern every quota-checked insert follows: lock, count, check,
    /// insert, commit. 12 concurrent requests against a limit of 2 (Starter
    /// seats) must create exactly 2 rows.
    #[sqlx::test]
    async fn quota_holds_under_concurrent_requests(db: PgPool) {
        sqlx::query("CREATE TABLE quota_probe (organization_id uuid NOT NULL)")
            .execute(&db)
            .await
            .unwrap();
        let org = starter_org(&db).await;
        let barrier = std::sync::Arc::new(tokio::sync::Barrier::new(12));
        let mut tasks = Vec::new();
        for _ in 0..12 {
            let (db, barrier) = (db.clone(), barrier.clone());
            tasks.push(tokio::spawn(async move {
                barrier.wait().await;
                let mut tx = db.begin().await.unwrap();
                let ent = lock(&mut tx, &org).await.unwrap();
                let used: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM quota_probe WHERE organization_id = $1",
                )
                .bind(org.as_uuid())
                .fetch_one(&mut *tx)
                .await
                .unwrap();
                let allowed = ent
                    .require_quota(used, ent.plan.limits.team_members, "team member seats")
                    .is_ok();
                if allowed {
                    sqlx::query("INSERT INTO quota_probe VALUES ($1)")
                        .bind(org.as_uuid())
                        .execute(&mut *tx)
                        .await
                        .unwrap();
                }
                tx.commit().await.unwrap();
                allowed
            }));
        }
        let mut ok = 0;
        for t in tasks {
            ok += usize::from(t.await.unwrap());
        }
        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM quota_probe")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!((ok, rows), (2, 2));
    }

    #[sqlx::test]
    async fn load_applies_overrides(db: PgPool) {
        let org = starter_org(&db).await;
        sqlx::query(
            r#"UPDATE organizations SET limit_overrides = '{"teamMembers": 7}' WHERE id = $1"#,
        )
        .bind(org.as_uuid())
        .execute(&db)
        .await
        .unwrap();
        let mut conn = db.acquire().await.unwrap();
        let ent = load(&mut conn, &org).await.unwrap();
        assert_eq!(ent.plan.id, PlanId::Starter);
        assert_eq!(ent.plan.limits.team_members, Some(7));
        assert_eq!(ent.status, SubscriptionStatus::Active);
    }

    #[test]
    fn shared_plans_parse() {
        let file = parse_plans(PLANS_JSON).unwrap();
        assert_eq!(file.plans.len(), 4);
        assert_eq!(signup_trial_plan().id, PlanId::Growth);
        assert_eq!(plan(PlanId::Growth).limits.team_members, Some(5));
        assert_eq!(plan(PlanId::Enterprise).limits.team_members, None);
        assert_eq!(currency(), "INR");
    }

    #[test]
    fn overrides_distinguish_missing_from_null() {
        let o: LimitOverrides =
            serde_json::from_value(serde_json::json!({ "teamMembers": 8, "tags": null })).unwrap();
        let limits = o.apply(&plan(PlanId::Starter).limits);
        assert_eq!(limits.team_members, Some(8));
        assert_eq!(limits.tags, None, "explicit null means unlimited");
        assert_eq!(
            limits.segments,
            Some(2),
            "missing key keeps the plan's limit"
        );
    }

    #[test]
    fn quota_message_matches_the_web() {
        let e = Entitlements::build("starter", "active", serde_json::json!({}), 0, None).unwrap();
        assert!(e.require_quota(1, Some(2), "team member seats").is_ok());
        assert!(e.require_quota(5, None, "team member seats").is_ok());
        let err = e
            .require_quota(2, Some(2), "team member seats")
            .unwrap_err();
        assert_eq!(
            err.message(),
            "Your Starter plan allows 2 team member seats. Remove one or upgrade to add more."
        );
        assert_eq!(err.code(), "quota_exceeded");
    }

    #[test]
    fn inactive_subscriptions_block_sending() {
        for (status, ok) in [
            ("trial", true),
            ("active", true),
            ("past_due", true),
            ("suspended", false),
            ("expired", false),
            ("cancelled", false),
        ] {
            let e = Entitlements::build("growth", status, serde_json::json!({}), 0, None).unwrap();
            assert_eq!(e.require_active_subscription().is_ok(), ok, "{status}");
        }
    }
}
