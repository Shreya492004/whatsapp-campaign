//! Settings (logo/photo through uploads), notifications by role, the
//! workspace summary and the dashboard.

mod support;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::json;
use sqlx::PgPool;
use support::*;
use tower::ServiceExt;

fn as_member(m: &Member, org: uuid::Uuid, method: Method, path: impl Into<String>) -> Req {
    Req::new(method, path).token(&m.token).org(org)
}

fn png(size: usize) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    v.resize(size, 0);
    v
}

async fn upload(
    app: &axum::Router,
    m: &Member,
    org: uuid::Uuid,
    purpose: &str,
    bytes: Vec<u8>,
) -> String {
    let res = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/uploads?purpose={purpose}"))
                .header("authorization", format!("Bearer {}", m.token))
                .header("x-org-id", org.to_string())
                .body(Body::from(bytes))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    v["id"].as_str().unwrap().to_owned()
}

async fn used(db: &PgPool, org: uuid::Uuid) -> i64 {
    sqlx::query_scalar("SELECT storage_used_bytes FROM organizations WHERE id = $1")
        .bind(org)
        .fetch_one(db)
        .await
        .unwrap()
}

#[sqlx::test]
async fn business_logo_and_profile(db: PgPool) {
    let app = app(db.clone());
    let b = register(&app, &db, "owner@acme.example", "Acme").await;
    let o = &b.owner;
    let r = call(
        &app,
        as_member(o, b.org_id, Method::GET, "/settings/business"),
    )
    .await;
    assert_eq!(r.body["name"], "Acme");
    assert!(r.body["logoDataUrl"].is_null());

    let logo = upload(&app, o, b.org_id, "logo", png(1500)).await;
    let body = json!({ "name": "Acme Ltd", "email": "hi@acme.example", "phone": "", "address": "1 Main St", "timezone": "Asia/Kolkata", "logoFileId": logo });
    let r = call(
        &app,
        as_member(o, b.org_id, Method::PUT, "/settings/business").json(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let r = call(
        &app,
        as_member(o, b.org_id, Method::GET, "/settings/business"),
    )
    .await;
    let url = r.body["logoDataUrl"].as_str().unwrap().to_owned();
    assert!(url.starts_with("/api/v1/files/"), "{url}");
    // The signed link works without signing in; a tampered one doesn't.
    let get = |u: String| {
        let app = app.clone();
        async move {
            app.oneshot(Request::get(u).body(Body::empty()).unwrap())
                .await
                .unwrap()
                .status()
        }
    };
    assert_eq!(get(url.clone()).await, StatusCode::OK);
    assert_eq!(
        get(url.replace("sig=", "sig=0")).await,
        StatusCode::NOT_FOUND
    );

    // Replacing the logo gives the old file's bytes back.
    let logo2 = upload(&app, o, b.org_id, "logo", png(700)).await;
    assert_eq!(used(&db, b.org_id).await, 2200);
    let body = json!({ "name": "Acme Ltd", "timezone": "Asia/Kolkata", "logoFileId": logo2 });
    call(
        &app,
        as_member(o, b.org_id, Method::PUT, "/settings/business").json(body),
    )
    .await;
    assert_eq!(used(&db, b.org_id).await, 700);
    // Absent field keeps it; a bad time zone is refused.
    let r = call(
        &app,
        as_member(o, b.org_id, Method::PUT, "/settings/business")
            .json(json!({ "name": "Acme", "timezone": "Mars/Base" })),
    )
    .await;
    assert_eq!(r.message(), "Choose a time zone.");

    // Another business can't use this business's file.
    let other = register(&app, &db, "owner@other.example", "Other").await;
    let r = call(
        &app,
        as_member(
            &other.owner,
            other.org_id,
            Method::PUT,
            "/settings/business",
        )
        .json(json!({ "name": "Other", "timezone": "UTC", "logoFileId": logo2 })),
    )
    .await;
    assert_eq!(r.message(), "Upload the image again.");

    // Profile: name and email, the email must be free.
    let r = call(
        &app,
        as_member(o, b.org_id, Method::PUT, "/settings/profile")
            .json(json!({ "name": "Olivia", "email": "owner@other.example" })),
    )
    .await;
    assert_eq!(
        r.message(),
        "That email is already used by another account."
    );
    let r = call(
        &app,
        as_member(o, b.org_id, Method::PUT, "/settings/profile")
            .json(json!({ "name": "Olivia", "email": "owner@acme.example" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(&app, as_member(o, b.org_id, Method::GET, "/workspace")).await;
    assert_eq!(r.body["members"][0]["name"], "Olivia");
    assert_eq!(r.body["businessName"], "Acme Ltd");

    // Agents can't edit the business profile.
    add_member(&db, b.org_id, "sofia@acme.example", "agent", "active").await;
    let agent = login_member(&app, &db, "sofia@acme.example").await;
    let r = call(
        &app,
        as_member(&agent, b.org_id, Method::GET, "/settings/business"),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = call(
        &app,
        as_member(&agent, b.org_id, Method::GET, "/settings/preferences"),
    )
    .await;
    assert_eq!(r.body["timeFormat"], "12h");
}

#[sqlx::test]
async fn notifications_follow_roles_and_settings(db: PgPool) {
    let (app, state, fakes) = harness(db.clone());
    let b = register(&app, &db, "owner@acme.example", "Acme").await;
    add_member(&db, b.org_id, "sofia@acme.example", "agent", "active").await;
    let agent = login_member(&app, &db, "sofia@acme.example").await;
    for (kind, title) in [
        ("billing", "Plan updated"),
        ("system", "Maintenance tonight"),
    ] {
        sqlx::query("INSERT INTO notifications (organization_id, kind, title, body) VALUES ($1, $2, $3, 'x')")
            .bind(b.org_id)
            .bind(kind)
            .bind(title)
            .execute(&db)
            .await
            .unwrap();
    }
    let r = call(
        &app,
        as_member(&agent, b.org_id, Method::GET, "/notifications"),
    )
    .await;
    let titles: Vec<&str> = r
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, vec!["Maintenance tonight"]);
    let id = r.body[0]["id"].as_str().unwrap().to_owned();
    call(
        &app,
        as_member(&agent, b.org_id, Method::POST, "/notifications/read")
            .json(json!({ "ids": [id] })),
    )
    .await;
    let r = call(
        &app,
        as_member(&agent, b.org_id, Method::GET, "/notifications"),
    )
    .await;
    assert_eq!(r.body[0]["readBy"], json!([agent.member_id]));
    // The owner turns system notifications off in the app.
    let r = call(
        &app,
        as_member(&b.owner, b.org_id, Method::GET, "/notifications"),
    )
    .await;
    assert_eq!(r.body.as_array().unwrap().len(), 2);
    let mut prefs = call(
        &app,
        as_member(&b.owner, b.org_id, Method::GET, "/settings/notifications"),
    )
    .await
    .body;
    prefs["system"]["inApp"] = json!(false);
    call(
        &app,
        as_member(&b.owner, b.org_id, Method::PUT, "/settings/notifications").json(prefs),
    )
    .await;
    let r = call(
        &app,
        as_member(&b.owner, b.org_id, Method::GET, "/notifications"),
    )
    .await;
    assert_eq!(r.body.as_array().unwrap().len(), 1);

    // A real billing notification emails the owner (billing email is on by default).
    let before = fakes.mailer.sent().len();
    let checkout = call(
        &app,
        as_member(&b.owner, b.org_id, Method::POST, "/billing/checkouts")
            .json(json!({ "planId": "pro", "cycle": "monthly" })),
    )
    .await;
    let id = checkout.body["id"].as_str().unwrap();
    call(
        &app,
        as_member(
            &b.owner,
            b.org_id,
            Method::POST,
            format!("/billing/checkouts/{id}/simulate"),
        )
        .json(json!({ "outcome": "success" })),
    )
    .await;
    drain(&state).await;
    let mails = fakes.mailer.sent();
    assert_eq!(mails.len(), before + 1);
    assert_eq!(mails.last().unwrap().subject, "Plan updated");
}

#[sqlx::test]
async fn dashboard_sections_follow_roles(db: PgPool) {
    let app = app(db.clone());
    let b = register(&app, &db, "owner@acme.example", "Acme").await;
    let r = call(
        &app,
        as_member(&b.owner, b.org_id, Method::GET, "/dashboard"),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["onboarding"].as_array().unwrap().len(), 7);
    assert_eq!(r.body["onboarding"][2]["done"], false);
    assert!(r.body["plan"]["usage"].is_array());
    assert!(r.body["myInbox"].is_null());
    add_member(&db, b.org_id, "sofia@acme.example", "agent", "active").await;
    let agent = login_member(&app, &db, "sofia@acme.example").await;
    let r = call(&app, as_member(&agent, b.org_id, Method::GET, "/dashboard")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.body["plan"].is_null());
    assert!(r.body["onboarding"].is_null());
    assert_eq!(r.body["myInbox"]["unassigned"], 0);
    let r = call(
        &app,
        as_member(&b.owner, b.org_id, Method::GET, "/dashboard/onboarding"),
    )
    .await;
    assert_eq!(r.body[2]["done"], true, "a teammate joined");
}
