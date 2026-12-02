//! services/billingService.ts on the server, with the same messages.

use chrono::{Duration, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit::{self, By};
use crate::billing::{BillingSnapshot, Checkout, Invoice, Subscription, UsageItem};
use crate::entitlements::{self, PlanId};
use crate::error::{ApiError, ApiResult};
use crate::integrations::payments::{CheckoutRequest, PaymentEvent};
use crate::notifications::{self, Kind};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

pub const GB: f64 = 1024.0 * 1024.0 * 1024.0;

async fn subscription(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Subscription> {
    Ok(sqlx::query_as!(
        Subscription,
        "SELECT plan_id, status, cycle, current_period_end, cancel_at_period_end, trial_ends_at
         FROM subscriptions WHERE organization_id = $1",
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?)
}

async fn invoices(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<Invoice>> {
    Ok(sqlx::query_as!(
        Invoice,
        r#"SELECT id, number, issued_at AS date, description, amount, status
           FROM invoices WHERE organization_id = $1 ORDER BY issued_at DESC, number DESC"#,
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// `usage()`: what the business uses against its plan's limits.
pub async fn usage(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<UsageItem>> {
    use crate::contacts::repo::{count, Counted};
    let ent = entitlements::load(conn, org).await?;
    let l = &ent.plan.limits;
    let o = org.as_uuid();
    let accounts = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM whatsapp_accounts WHERE organization_id = $1"#,
        o
    )
    .fetch_one(&mut *conn)
    .await?;
    let workflows = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM workflows WHERE organization_id = $1"#,
        o
    )
    .fetch_one(&mut *conn)
    .await?;
    let item = |key, label, used: i64, limit| UsageItem {
        key,
        label,
        used: used as f64,
        limit,
        unit: None,
    };
    Ok(vec![
        item(
            "teamMembers",
            "Team member seats",
            crate::team::repo::seats_used(conn, org).await?,
            l.team_members,
        ),
        item(
            "whatsappAccounts",
            "WhatsApp accounts",
            accounts,
            l.whatsapp_accounts,
        ),
        UsageItem {
            key: "storageGb",
            label: "File storage",
            used: ent.storage_used_bytes as f64 / GB,
            limit: l.storage_gb,
            unit: Some("gb"),
        },
        item("workflows", "Automation workflows", workflows, l.workflows),
        item(
            "tags",
            "Tags",
            count(conn, org, Counted::Tags).await?,
            l.tags,
        ),
        item(
            "customFields",
            "Custom fields",
            count(conn, org, Counted::Fields).await?,
            l.custom_fields,
        ),
        item(
            "segments",
            "Saved segments",
            count(conn, org, Counted::Segments).await?,
            l.segments,
        ),
    ])
}

pub async fn snapshot(state: &AppState, ctx: &OrgCtx) -> ApiResult<BillingSnapshot> {
    let mut conn = state.db.acquire().await?;
    let ent = entitlements::load(&mut conn, ctx.org()).await?;
    let mut plans: Vec<_> = entitlements::plans()
        .iter()
        .filter(|p| !p.archived)
        .cloned()
        .collect();
    plans.sort_by_key(|p| p.display_order);
    Ok(BillingSnapshot {
        subscription: subscription(&mut conn, ctx.org()).await?,
        plan: ent.plan.clone(),
        plans,
        invoices: invoices(&mut conn, ctx.org()).await?,
        usage: usage(&mut conn, ctx.org()).await?,
    })
}

fn cycle_ok(cycle: &str) -> ApiResult<()> {
    if matches!(cycle, "monthly" | "yearly") {
        Ok(())
    } else {
        Err(ApiError::validation("Choose monthly or yearly billing."))
    }
}

async fn owner_email(conn: &mut PgConnection, org: &OrgId) -> ApiResult<String> {
    Ok(sqlx::query_scalar!(
        "SELECT email FROM organizations WHERE id = $1",
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// Starts a payment for a plan change. Nothing changes until the provider's
/// verified webhook says it was paid.
pub async fn start_plan_change(
    state: &AppState,
    ctx: &OrgCtx,
    plan_id: &str,
    cycle: &str,
) -> ApiResult<Checkout> {
    cycle_ok(cycle)?;
    let target = plan_id
        .parse::<PlanId>()
        .ok()
        .map(entitlements::plan)
        .filter(|p| !p.archived)
        .ok_or_else(|| ApiError::validation("That plan isn't available."))?;
    let Some(price) = target.price else {
        return Err(ApiError::validation(
            "Enterprise is arranged with our sales team.",
        ));
    };
    let amount = if cycle == "yearly" {
        price.yearly
    } else {
        price.monthly
    };
    let description = format!("{} plan · {cycle}", target.name);
    create_checkout(
        state,
        ctx,
        "plan_change",
        target.id.as_str(),
        cycle,
        amount,
        None,
        &description,
    )
    .await
}

/// `retryPayment`: pays the latest failed invoice through a new checkout.
pub async fn retry_payment(state: &AppState, ctx: &OrgCtx) -> ApiResult<Checkout> {
    let mut conn = state.db.acquire().await?;
    let failed = sqlx::query!(
        "SELECT id, amount, description FROM invoices WHERE organization_id = $1 AND status = 'failed'
         ORDER BY issued_at DESC LIMIT 1",
        ctx.org().as_uuid()
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| ApiError::conflict("There's no failed payment to retry."))?;
    let sub = subscription(&mut conn, ctx.org()).await?;
    drop(conn);
    create_checkout(
        state,
        ctx,
        "invoice_retry",
        &sub.plan_id,
        &sub.cycle,
        failed.amount,
        Some(failed.id),
        &failed.description,
    )
    .await
}

#[allow(clippy::too_many_arguments)] // one column each
async fn create_checkout(
    state: &AppState,
    ctx: &OrgCtx,
    purpose: &str,
    plan_id: &str,
    cycle: &str,
    amount: i64,
    invoice: Option<Uuid>,
    description: &str,
) -> ApiResult<Checkout> {
    let mut conn = state.db.acquire().await?;
    let email = owner_email(&mut conn, ctx.org()).await?;
    let id = Uuid::new_v4();
    let return_url = format!("{}/app/billing?checkout={id}", state.config.app_base_url);
    let session = state
        .payments
        .create_checkout(CheckoutRequest {
            reference: &id.to_string(),
            amount,
            currency: entitlements::currency(),
            description,
            customer_email: &email,
            return_url: &return_url,
        })
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "payment provider refused the checkout");
            ApiError::new(
                axum::http::StatusCode::BAD_GATEWAY,
                "payment_provider_error",
                "The payment provider isn't responding. Try again in a minute.",
            )
        })?;
    sqlx::query!(
        "INSERT INTO payment_checkouts (id, organization_id, purpose, plan_id, cycle, amount, invoice_id, provider_ref,
                                        created_by_member_id, created_by_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        id,
        ctx.org().as_uuid(),
        purpose,
        plan_id,
        cycle,
        amount,
        invoice,
        session.provider_ref,
        ctx.actor.id,
        ctx.actor.name
    )
    .execute(&mut *conn)
    .await?;
    Ok(Checkout {
        id,
        status: "pending".into(),
        redirect_url: session.redirect_url,
    })
}

pub async fn checkout(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<Checkout> {
    let status = sqlx::query_scalar!(
        "SELECT status FROM payment_checkouts WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("Checkout not found."))?;
    Ok(Checkout {
        id,
        status,
        redirect_url: None,
    })
}

pub async fn set_cancel_at_period_end(
    state: &AppState,
    ctx: &OrgCtx,
    cancel: bool,
) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "UPDATE subscriptions SET cancel_at_period_end = $2 WHERE organization_id = $1",
        ctx.org().as_uuid(),
        cancel
    )
    .execute(&mut *tx)
    .await?;
    let line = if cancel {
        "turned off auto-renewal"
    } else {
        "turned auto-renewal back on"
    };
    audit::record(&mut *tx, ctx.org(), (&ctx.actor).into(), "billing", line).await?;
    tx.commit().await?;
    Ok(())
}

/// The next invoice number, inside the org-locked transaction.
async fn next_number(conn: &mut PgConnection, org: &OrgId) -> ApiResult<String> {
    let n = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM invoices WHERE organization_id = $1"#,
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(format!("ZEN-{}-{:04}", Utc::now().format("%Y"), 1100 + n))
}

/// Applies a verified payment outcome. The only code that changes the plan
/// or the subscription status after sign-up.
pub async fn apply_event(state: &AppState, org: &OrgId, event: &PaymentEvent) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, org).await?;
    let Some(c) = sqlx::query!(
        "SELECT id, purpose, plan_id, cycle, amount, invoice_id, status, created_by_member_id, created_by_name
         FROM payment_checkouts WHERE organization_id = $1 AND provider_ref = $2 FOR UPDATE",
        org.as_uuid(),
        event.provider_ref
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(());
    };
    if c.status != "pending" {
        return Ok(());
    }
    // The amount comes from our checkout; a different paid amount is not accepted.
    let paid = event.succeeded && event.amount.is_none_or(|a| a == c.amount);
    let target = c
        .plan_id
        .parse::<PlanId>()
        .map(entitlements::plan)
        .map_err(ApiError::from)?;
    let by = match c.created_by_member_id {
        Some(id) => By::Member {
            id,
            name: &c.created_by_name,
        },
        None => By::System,
    };
    let description = format!("{} plan · {}", target.name, c.cycle);
    match (c.purpose.as_str(), paid) {
        ("plan_change", true) => {
            let previous: String = sqlx::query_scalar!(
                "SELECT plan_id FROM subscriptions WHERE organization_id = $1",
                org.as_uuid()
            )
            .fetch_one(&mut *tx)
            .await?;
            let number = next_number(&mut tx, org).await?;
            sqlx::query!(
                "INSERT INTO invoices (organization_id, number, description, amount, status, checkout_id)
                 VALUES ($1, $2, $3, $4, 'paid', $5)",
                org.as_uuid(),
                number,
                description,
                c.amount,
                c.id
            )
            .execute(&mut *tx)
            .await?;
            let days = if c.cycle == "yearly" { 365 } else { 30 };
            sqlx::query!(
                "UPDATE subscriptions SET plan_id = $2, cycle = $3, status = 'active', trial_ends_at = NULL,
                   cancel_at_period_end = false, current_period_end = $4
                 WHERE organization_id = $1",
                org.as_uuid(),
                c.plan_id,
                c.cycle,
                Utc::now() + Duration::days(days)
            )
            .execute(&mut *tx)
            .await?;
            let prev_name = previous
                .parse::<PlanId>()
                .map(|p| entitlements::plan(p).name.clone())
                .unwrap_or(previous);
            notifications::notify(
                &mut tx,
                org,
                Kind::Billing,
                "Plan updated",
                &format!("You're now on the {} plan ({}).", target.name, c.cycle),
                Some("/app/billing"),
            )
            .await?;
            let line = format!(
                "changed plan from {prev_name} to {} ({}) after verified payment",
                target.name, c.cycle
            );
            audit::record(&mut *tx, org, by, "billing", &line).await?;
        }
        ("plan_change", false) => {
            let number = next_number(&mut tx, org).await?;
            sqlx::query!(
                "INSERT INTO invoices (organization_id, number, description, amount, status, checkout_id)
                 VALUES ($1, $2, $3, $4, 'failed', $5)",
                org.as_uuid(),
                number,
                description,
                c.amount,
                c.id
            )
            .execute(&mut *tx)
            .await?;
            notifications::notify(
                &mut tx,
                org,
                Kind::Billing,
                "Payment failed",
                &format!(
                    "Your payment for the {} plan didn't go through. Your plan hasn't changed.",
                    target.name
                ),
                Some("/app/billing"),
            )
            .await?;
            let line = format!(
                "attempted to change plan to {}; payment failed",
                target.name
            );
            audit::record(&mut *tx, org, by, "billing", &line).await?;
        }
        (_, true) => {
            let number = sqlx::query_scalar!(
                "UPDATE invoices SET status = 'paid' WHERE organization_id = $1 AND id = $2 AND status = 'failed' RETURNING number",
                org.as_uuid(),
                c.invoice_id
            )
            .fetch_optional(&mut *tx)
            .await?;
            sqlx::query!(
                "UPDATE subscriptions SET status = 'active' WHERE organization_id = $1 AND status = 'past_due'",
                org.as_uuid()
            )
            .execute(&mut *tx)
            .await?;
            if let Some(n) = number {
                audit::record(&mut *tx, org, by, "billing", &format!("paid invoice {n}")).await?;
            }
        }
        (_, false) => {
            notifications::notify(
                &mut tx,
                org,
                Kind::Billing,
                "Payment failed",
                "Retrying the payment didn't work. Try another payment method.",
                Some("/app/billing"),
            )
            .await?;
        }
    }
    sqlx::query!(
        "UPDATE payment_checkouts SET status = $2, completed_at = now() WHERE id = $1",
        c.id,
        if paid { "succeeded" } else { "failed" }
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
