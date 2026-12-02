//! Sign-up, login, refresh rotation, logout, choose-org and password change.

mod support;

use axum::http::{Method, StatusCode};
use serde_json::json;
use sqlx::PgPool;
use support::*;

fn signup(email: &str) -> serde_json::Value {
    json!({
        "businessName": "Acme Foods",
        "ownerName": "Asha Rao",
        "email": email,
        "phone": "+91 98765 43210",
        "timezone": "Asia/Kolkata",
        "password": PASSWORD,
    })
}

#[sqlx::test]
async fn register_creates_a_trial_business_and_session(db: PgPool) {
    let app = app(db.clone());
    let r = call(
        &app,
        Req::new(Method::POST, "/auth/register").json(signup("  Asha@Acme.example ")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    assert_eq!(r.body["actor"]["role"], "owner");
    assert_eq!(r.body["actor"]["name"], "Asha Rao");
    assert_eq!(r.body["expiresIn"], 900);
    assert!(r.body["accessToken"].as_str().unwrap().len() > 20);

    let cookie = r.set_cookie_header();
    for part in [
        "zenvora_refresh=",
        "HttpOnly",
        "SameSite=Strict",
        "Path=/api/v1/auth",
        "Max-Age=2592000",
    ] {
        assert!(cookie.contains(part), "cookie missing {part}: {cookie}");
    }

    let org_id: uuid::Uuid = r.body["orgId"].as_str().unwrap().parse().unwrap();
    let (plan, status, trial_days): (String, String, f64) = sqlx::query_as(
        "SELECT plan_id, status, (extract(epoch FROM trial_ends_at - now()) / 86400)::float8
         FROM subscriptions WHERE organization_id = $1",
    )
    .bind(org_id)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!((plan.as_str(), status.as_str()), ("growth", "trial"));
    assert!((13.9..=14.0).contains(&trial_days), "{trial_days}");

    let email: String = sqlx::query_scalar("SELECT email FROM users")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(email, "asha@acme.example", "stored normalized");

    // /auth/me works with the issued token.
    let me = call(
        &app,
        Req::new(Method::GET, "/auth/me").token(r.body["accessToken"].as_str().unwrap()),
    )
    .await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["memberships"][0]["orgName"], "Acme Foods");
    assert_eq!(me.body["memberships"][0]["active"], true);
}

#[sqlx::test]
async fn register_validates_like_the_signup_form(db: PgPool) {
    let app = app(db.clone());
    let cases = [
        ("businessName", json!("  "), "Enter your business name."),
        ("ownerName", json!(""), "Enter your name."),
        ("email", json!("not-an-email"), "Enter a valid work email."),
        (
            "phone",
            json!("98765 43210"),
            "Include the country code, like +91 98765 43210.",
        ),
        ("password", json!("short"), "Use at least 10 characters."),
    ];
    for (field, value, message) in cases {
        let mut body = signup("ok@acme.example");
        body[field] = value;
        let r = call(&app, Req::new(Method::POST, "/auth/register").json(body)).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{field}");
        assert_eq!(r.message(), message, "{field}");
    }

    let first = call(
        &app,
        Req::new(Method::POST, "/auth/register").json(signup("dup@acme.example")),
    )
    .await;
    assert_eq!(first.status, StatusCode::CREATED);
    let again = call(
        &app,
        Req::new(Method::POST, "/auth/register").json(signup("DUP@acme.example")),
    )
    .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(
        again.message(),
        "An account with this email already exists. Log in instead."
    );

    sqlx::query("UPDATE platform_flags SET enabled = false WHERE key = 'new_signups'")
        .execute(&db)
        .await
        .unwrap();
    let paused = call(
        &app,
        Req::new(Method::POST, "/auth/register").json(signup("late@acme.example")),
    )
    .await;
    assert_eq!(paused.status, StatusCode::FORBIDDEN);
    assert_eq!(
        paused.message(),
        "New sign-ups are paused right now. Please try again later or contact sales."
    );
}

#[sqlx::test]
async fn login_messages_do_not_leak_accounts(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    add_member(&db, a.org_id, "gone@acme.example", "agent", "deactivated").await;

    let empty = login(&app, "", "").await;
    assert_eq!(empty.message(), "Enter your email and password.");

    let unknown = login(&app, "nobody@acme.example", PASSWORD).await;
    let wrong = login(&app, "owner@acme.example", "wrong-password!").await;
    for r in [&unknown, &wrong] {
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
        assert_eq!(r.message(), "Email or password is incorrect.");
        assert!(r.refresh_cookie().is_none());
    }

    // A deactivated member learns that only with the right password.
    let gone_wrong = login(&app, "gone@acme.example", "wrong-password!").await;
    assert_eq!(gone_wrong.message(), "Email or password is incorrect.");
    let gone = login(&app, "gone@acme.example", PASSWORD).await;
    assert_eq!(gone.status, StatusCode::FORBIDDEN);
    assert_eq!(
        gone.message(),
        "Your access to this organization was deactivated. Contact your admin."
    );

    let ok = login(&app, " OWNER@acme.example ", PASSWORD).await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.body["kind"], "org");
    assert_eq!(ok.body["orgId"], a.org_id.to_string());
}

#[sqlx::test]
async fn login_is_throttled_per_email(db: PgPool) {
    let app = app(db.clone());
    register(&app, &db, "owner@acme.example", "Acme").await;
    for _ in 0..10 {
        let r = login(&app, "owner@acme.example", "wrong-password!").await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let blocked = login(&app, "owner@acme.example", PASSWORD).await;
    assert_eq!(blocked.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(blocked.code(), "rate_limited");

    // After the window passes, the right password works again.
    sqlx::query("UPDATE login_attempts SET attempted_at = now() - interval '16 minutes'")
        .execute(&db)
        .await
        .unwrap();
    let ok = login(&app, "owner@acme.example", PASSWORD).await;
    assert_eq!(ok.status, StatusCode::OK);
}

#[sqlx::test]
async fn several_businesses_need_a_choice(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner-a@example.com", "Alpha").await;
    let b = register(&app, &db, "owner-b@example.com", "Beta").await;
    let c = register(&app, &db, "owner-c@example.com", "Gamma").await;
    add_member(
        &db,
        a.org_id,
        "consultant@example.com",
        "marketer",
        "active",
    )
    .await;
    add_member(&db, b.org_id, "consultant@example.com", "viewer", "active").await;
    add_member(
        &db,
        c.org_id,
        "consultant@example.com",
        "agent",
        "deactivated",
    )
    .await;

    let r = login(&app, "consultant@example.com", PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["kind"], "choose");
    let orgs: Vec<_> = r.body["memberships"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["orgName"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(orgs, ["Alpha", "Beta"], "deactivated membership hidden");
    let token = r.body["accessToken"].as_str().unwrap();

    let chosen = call(
        &app,
        Req::new(Method::POST, "/auth/choose-org")
            .token(token)
            .json(json!({ "orgId": b.org_id })),
    )
    .await;
    assert_eq!(chosen.status, StatusCode::OK);
    assert_eq!(chosen.body["actor"]["role"], "viewer");
    assert!(chosen.body.get("accessToken").is_none());

    let not_mine = call(
        &app,
        Req::new(Method::POST, "/auth/choose-org")
            .token(token)
            .json(json!({ "orgId": uuid::Uuid::new_v4() })),
    )
    .await;
    assert_eq!(not_mine.status, StatusCode::FORBIDDEN);
    let deactivated = call(
        &app,
        Req::new(Method::POST, "/auth/choose-org")
            .token(token)
            .json(json!({ "orgId": c.org_id })),
    )
    .await;
    assert_eq!(deactivated.status, StatusCode::FORBIDDEN);
    assert_eq!(deactivated.code(), "member_deactivated");

    // One token works in both businesses; X-Org-Id picks the role.
    let in_a = call(
        &app,
        Req::new(Method::GET, "/sessions")
            .token(token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(in_a.status, StatusCode::OK);
    let audit_in_b = call(
        &app,
        Req::new(Method::GET, "/audit-logs")
            .token(token)
            .org(b.org_id),
    )
    .await;
    assert_eq!(
        audit_in_b.status,
        StatusCode::FORBIDDEN,
        "viewer lacks settings:audit"
    );
}

#[sqlx::test]
async fn refresh_rotates_and_detects_reuse(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;

    let first = call(
        &app,
        Req::new(Method::POST, "/auth/refresh").cookie(&a.owner.refresh),
    )
    .await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    let rotated = first.refresh_cookie().expect("new cookie");
    assert_ne!(rotated, a.owner.refresh);
    let token = first.body["accessToken"].as_str().unwrap().to_owned();
    let me = call(&app, Req::new(Method::GET, "/auth/me").token(&token)).await;
    assert_eq!(me.status, StatusCode::OK);

    // The old token again, right away: a two-tab race, not theft.
    let race = call(
        &app,
        Req::new(Method::POST, "/auth/refresh").cookie(&a.owner.refresh),
    )
    .await;
    assert_eq!(race.status, StatusCode::UNAUTHORIZED);
    assert_eq!(race.code(), "refresh_retry");
    let still = call(
        &app,
        Req::new(Method::POST, "/auth/refresh").cookie(&rotated),
    )
    .await;
    assert_eq!(still.status, StatusCode::OK, "session survives a race");
    let latest = still.refresh_cookie().unwrap();

    // An old token replayed later: theft. The whole session ends.
    let older = rotated.clone();
    sqlx::query("UPDATE user_sessions SET rotated_at = now() - interval '1 minute'")
        .execute(&db)
        .await
        .unwrap();
    let replay = call(&app, Req::new(Method::POST, "/auth/refresh").cookie(&older)).await;
    assert_eq!(replay.status, StatusCode::UNAUTHORIZED);
    assert_eq!(replay.code(), "session_ended");
    assert!(
        replay.set_cookie_header().contains("Max-Age=0"),
        "cookie cleared"
    );
    let after = call(
        &app,
        Req::new(Method::POST, "/auth/refresh").cookie(&latest),
    )
    .await;
    assert_eq!(
        after.code(),
        "session_ended",
        "legitimate holder is signed out too"
    );
    let me = call(&app, Req::new(Method::GET, "/auth/me").token(&token)).await;
    assert_eq!(
        me.status,
        StatusCode::UNAUTHORIZED,
        "access token dies with its session"
    );

    let missing = call(&app, Req::new(Method::POST, "/auth/refresh")).await;
    assert_eq!(missing.code(), "session_ended");
}

#[sqlx::test]
async fn concurrent_refreshes_rotate_once(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let mut tasks = Vec::new();
    for _ in 0..6 {
        let (app, cookie) = (app.clone(), a.owner.refresh.clone());
        tasks.push(tokio::spawn(async move {
            call(
                &app,
                Req::new(Method::POST, "/auth/refresh").cookie(&cookie),
            )
            .await
            .status
        }));
    }
    let mut ok = 0;
    for t in tasks {
        if t.await.unwrap() == StatusCode::OK {
            ok += 1;
        }
    }
    assert_eq!(ok, 1);
}

#[sqlx::test]
async fn logout_ends_the_session(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let out = call(
        &app,
        Req::new(Method::POST, "/auth/logout").cookie(&a.owner.refresh),
    )
    .await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    assert!(out.set_cookie_header().contains("Path=/api/v1/auth"));
    assert!(out.set_cookie_header().contains("Max-Age=0"));

    let me = call(
        &app,
        Req::new(Method::GET, "/auth/me").token(&a.owner.token),
    )
    .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    let refresh = call(
        &app,
        Req::new(Method::POST, "/auth/refresh").cookie(&a.owner.refresh),
    )
    .await;
    assert_eq!(refresh.status, StatusCode::UNAUTHORIZED);
    // Logging out twice is harmless.
    let again = call(&app, Req::new(Method::POST, "/auth/logout")).await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn change_password(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let t = a.owner.token.as_str();
    let cases = [
        (
            json!({"current": "", "next": "a-new-password"}),
            "Enter your current password.",
        ),
        (
            json!({"current": PASSWORD, "next": "short"}),
            "Use at least 10 characters for the new password.",
        ),
        (
            json!({"current": PASSWORD, "next": PASSWORD}),
            "The new password must be different.",
        ),
        (
            json!({"current": "not-my-password", "next": "a-new-password"}),
            "Your current password is incorrect.",
        ),
    ];
    for (body, message) in cases {
        let r = call(
            &app,
            Req::new(Method::POST, "/auth/change-password")
                .token(t)
                .json(body),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(r.message(), message);
    }
    let ok = call(
        &app,
        Req::new(Method::POST, "/auth/change-password")
            .token(t)
            .json(json!({"current": PASSWORD, "next": "a-new-password"})),
    )
    .await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT);
    assert_eq!(
        login(&app, "owner@acme.example", PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(&app, "owner@acme.example", "a-new-password")
            .await
            .status,
        StatusCode::OK
    );
}

#[sqlx::test]
async fn demo_seed_is_rerunnable(db: PgPool) {
    zenvora_api::seed::seed_demo(&db, "demo-password-1")
        .await
        .unwrap();
    zenvora_api::seed::seed_demo(&db, "demo-password-2")
        .await
        .unwrap();
    let app = app(db.clone());

    let owner = login(&app, "taylor@zenvora-demo.com", "demo-password-2").await;
    assert_eq!(owner.status, StatusCode::OK);
    assert_eq!(owner.body["actor"]["name"], "Taylor Morgan");
    assert_eq!(
        owner.body["orgId"],
        zenvora_api::seed::DEMO_ORG_ID.to_string()
    );
    let daniel = login(&app, "daniel@zenvora-demo.com", "demo-password-2").await;
    assert_eq!(
        daniel.status,
        StatusCode::FORBIDDEN,
        "Daniel Kim is deactivated"
    );

    let token = owner.body["accessToken"].as_str().unwrap();
    let audit = call(
        &app,
        Req::new(Method::GET, "/audit-logs")
            .token(token)
            .org(zenvora_api::seed::DEMO_ORG_ID),
    )
    .await;
    let entries = audit.body.as_array().unwrap();
    assert_eq!(entries.len(), 6);
    assert_eq!(entries[0]["actor"], "Arjun Mehta", "newest first");
    assert_eq!(
        entries[0]["action"],
        "submitted template payment_reminder to Meta"
    );
}
