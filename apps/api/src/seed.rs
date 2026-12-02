//! `zenvora-api seed-demo`: creates (or refreshes) the sample business "Demo
//! Company" from the web app's seed data (data/mockTeam.ts, data/seedMisc.ts).
//! Re-runnable: fixed ids, inserts skip rows that already exist, and the demo
//! users' password is reset to the given one each time.
//!
//! This is privileged setup code, not request handling, so it writes with
//! fixed ids directly instead of through `OrgId`-taking repositories. Later
//! phases extend it with their own sample data.

use anyhow::Context;
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::password;

pub const DEMO_ORG_ID: Uuid = Uuid::from_u128(0x00000000_0000_4000_8000_000000000001);
/// Used by `npm run db:seed` when DEMO_PASSWORD is not set. Development only.
pub const DEFAULT_DEMO_PASSWORD: &str = "zenvora-demo-2026";

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

struct DemoMember {
    n: u128,
    name: &'static str,
    email: &'static str,
    role: &'static str,
    status: &'static str,
    joined_ago: i64,
    last_login_ago: i64,
}

/// data/mockTeam.ts seedMembers (m1..m5).
const MEMBERS: [DemoMember; 5] = [
    DemoMember {
        n: 1,
        name: "Taylor Morgan",
        email: "taylor@zenvora-demo.com",
        role: "owner",
        status: "active",
        joined_ago: 270 * DAY,
        last_login_ago: HOUR,
    },
    DemoMember {
        n: 2,
        name: "Priya Shah",
        email: "priya@zenvora-demo.com",
        role: "admin",
        status: "active",
        joined_ago: 190 * DAY,
        last_login_ago: 5 * HOUR,
    },
    DemoMember {
        n: 3,
        name: "Arjun Mehta",
        email: "arjun@zenvora-demo.com",
        role: "marketer",
        status: "active",
        joined_ago: 120 * DAY,
        last_login_ago: 2 * DAY,
    },
    DemoMember {
        n: 4,
        name: "Sofia Alvarez",
        email: "sofia@zenvora-demo.com",
        role: "agent",
        status: "active",
        joined_ago: 60 * DAY,
        last_login_ago: 30 * MINUTE,
    },
    DemoMember {
        n: 5,
        name: "Daniel Kim",
        email: "daniel@zenvora-demo.com",
        role: "viewer",
        status: "deactivated",
        joined_ago: 45 * DAY,
        last_login_ago: 21 * DAY,
    },
];

pub fn demo_user_id(n: u128) -> Uuid {
    Uuid::from_u128(0x00000000_0000_4000_8000_000000010000 + n)
}

pub fn demo_member_id(n: u128) -> Uuid {
    Uuid::from_u128(0x00000000_0000_4000_8000_000000020000 + n)
}

fn audit_id(n: u128) -> Uuid {
    Uuid::from_u128(0x00000000_0000_4000_8000_000000030000 + n)
}

/// data/seedMisc.ts seedAudit: (id, actor member n or None for System, resource, action, age).
const AUDIT: [(u128, Option<u128>, &str, &str, i64); 6] = [
    (
        5,
        Some(3),
        "campaigns",
        "scheduled campaign \"Weekend offer reminder\"",
        DAY,
    ),
    (
        4,
        Some(3),
        "templates",
        "submitted template payment_reminder to Meta",
        5 * HOUR,
    ),
    (
        3,
        None,
        "whatsapp",
        "lost access to Demo Support (Meta error 190)",
        3 * DAY,
    ),
    (
        2,
        Some(2),
        "team",
        "invited meera@zenvora-demo.com as Agent",
        10 * DAY,
    ),
    (1, Some(1), "team", "deactivated Daniel Kim", 14 * DAY),
    (
        0,
        Some(2),
        "whatsapp",
        "connected Demo Support (+91 91234 56780)",
        90 * DAY,
    ),
];

pub async fn seed_demo(db: &PgPool, demo_password: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        demo_password.chars().count() >= password::MIN_PASSWORD_LEN,
        "DEMO_PASSWORD must be at least {} characters",
        password::MIN_PASSWORD_LEN
    );
    let hash = password::hash(demo_password.to_owned())
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?;

    let mut tx = db.begin().await?;
    // data/seedMisc.ts seedBusinessProfile.
    sqlx::query!(
        "INSERT INTO organizations (id, name, email, phone, address, timezone, storage_used_bytes, created_at)
         VALUES ($1, 'Demo Company', 'hello@demo-company.example', '+91 98765 43210',
                 '4th Floor, Example Tower, Bandra Kurla Complex, Mumbai 400051', 'Asia/Kolkata',
                 1975684956, now() - interval '270 days')
         ON CONFLICT (id) DO NOTHING",
        DEMO_ORG_ID
    )
    .execute(&mut *tx)
    .await?;
    // seedSubscription: Growth, active, monthly, renews in 12 days.
    sqlx::query!(
        "INSERT INTO subscriptions (organization_id, plan_id, status, cycle, current_period_end)
         VALUES ($1, 'growth', 'active', 'monthly', now() + interval '12 days')
         ON CONFLICT (organization_id) DO NOTHING",
        DEMO_ORG_ID
    )
    .execute(&mut *tx)
    .await?;

    for m in &MEMBERS {
        sqlx::query!(
            "INSERT INTO users (id, email, name, password_hash, created_at)
             VALUES ($1, $2, $3, $4, now() - make_interval(secs => $5))
             ON CONFLICT (id) DO UPDATE SET password_hash = EXCLUDED.password_hash",
            demo_user_id(m.n),
            m.email,
            m.name,
            hash,
            m.joined_ago as f64
        )
        .execute(&mut *tx)
        .await
        .with_context(|| format!("seeding user {}", m.email))?;
        sqlx::query!(
            "INSERT INTO organization_members
               (id, organization_id, user_id, role, status, joined_at, last_login_at)
             VALUES ($1, $2, $3, $4, $5,
                     now() - make_interval(secs => $6), now() - make_interval(secs => $7))
             ON CONFLICT (id) DO NOTHING",
            demo_member_id(m.n),
            DEMO_ORG_ID,
            demo_user_id(m.n),
            m.role,
            m.status,
            m.joined_ago as f64,
            m.last_login_ago as f64
        )
        .execute(&mut *tx)
        .await?;
    }

    for (n, actor, resource, action, ago) in AUDIT {
        let (member, name) = match actor {
            Some(a) => {
                let m = MEMBERS.iter().find(|m| m.n == a).expect("demo member");
                (Some(demo_member_id(a)), m.name)
            }
            None => (None, "System"),
        };
        sqlx::query!(
            "INSERT INTO audit_log (id, organization_id, actor_member_id, actor_name, resource, action, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, now() - make_interval(secs => $7))
             ON CONFLICT (id) DO NOTHING",
            audit_id(n),
            DEMO_ORG_ID,
            member,
            name,
            resource,
            action,
            ago as f64
        )
        .execute(&mut *tx)
        .await?;
    }
    // data/mockTeam.ts seedInvitations: Meera, invited by Priya 10 days ago,
    // already past its 7-day expiry (shows as expired).
    sqlx::query!(
        "INSERT INTO invitations
           (id, organization_id, email, role, invited_by_member_id, invited_by_name,
            sent_at, expires_at, status)
         VALUES ($1, $2, 'meera@zenvora-demo.com', 'agent', $3, 'Priya Shah',
                 now() - interval '10 days', now() - interval '3 days', 'pending')
         ON CONFLICT (id) DO NOTHING",
        Uuid::from_u128(0x00000000_0000_4000_8000_000000040001),
        DEMO_ORG_ID,
        demo_member_id(2)
    )
    .execute(&mut *tx)
    .await?;
    // data/mockWhatsApp.ts seedAccounts (no real Meta tokens).
    sqlx::query!(
        r#"INSERT INTO whatsapp_accounts
             (id, organization_id, business_name, display_name, phone_number, phone_e164, waba_id,
              phone_number_id, status, verification, quality, messaging_limit, is_default,
              connected_at, connected_by, last_webhook_at, error)
           VALUES
             ($1, $3, 'Demo Company Pvt Ltd', 'Demo Company', '+91 98765 43210', '+919876543210',
              '104857300112233', '109283746501234', 'connected', 'verified', 'high',
              '1K business-initiated / 24h', true, now() - interval '200 days', 'Taylor Morgan',
              now() - interval '4 minutes', NULL),
             ($2, $3, 'Demo Company Pvt Ltd', 'Demo Support', '+91 91234 56780', '+919123456780',
              '104857300112233', '109283746509876', 'error', 'verified', 'medium',
              '1K business-initiated / 24h', false, now() - interval '90 days', 'Priya Shah',
              now() - interval '3 days',
              '{"code": "190", "message": "Meta access was revoked or has expired.", "hint": "Someone may have removed Zenvora''s access in Meta Business Settings. Reconnect to authorize again; no messages can be sent from this number until then."}'::jsonb)
           ON CONFLICT (id) DO NOTHING"#,
        demo_account_id(1),
        demo_account_id(2),
        DEMO_ORG_ID
    )
    .execute(&mut *tx)
    .await?;
    crate::seed_data::seed_all(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

pub fn demo_account_id(n: u128) -> Uuid {
    Uuid::from_u128(0x00000000_0000_4000_8000_000000050000 + n)
}

/// The demo member's display name (`seedMembers`).
pub fn demo_member_name(n: u128) -> &'static str {
    MEMBERS
        .iter()
        .find(|m| m.n == n)
        .map(|m| m.name)
        .unwrap_or("")
}
