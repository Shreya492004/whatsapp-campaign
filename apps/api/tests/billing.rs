//! Billing (verified payment webhooks only), uploads with storage quota, and
//! analytics.

mod support;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::json;
use sqlx::PgPool;
use support::*;
use tower::ServiceExt;
use uuid::Uuid;
use zenvora_api::integrations::payments::{sign, FakePayments, SIGNATURE_HEADER};
use zenvora_api::{build_router, AppState, Config};

fn owner(b: &Business, method: Method, path: impl Into<String>) -> Req {
    Req::new(method, path).token(&b.owner.token).org(b.org_id)
}

async fn plan_of(db: &PgPool, org: Uuid) -> (String, String) {
    sqlx::query_as("SELECT plan_id, status FROM subscriptions WHERE organization_id = $1")
        .bind(org)
        .fetch_one(db)
        .await
        .unwrap()
}

async fn post_payment_webhook(
    app: &axum::Router,
    body: &serde_json::Value,
    secret: &str,
) -> StatusCode {
    let raw = serde_json::to_vec(body).unwrap();
    app.clone()
        .oneshot(
            Request::post("/api/v1/webhooks/payments")
                .header(SIGNATURE_HEADER, sign(secret, &raw))
                .body(Body::from(raw))
                .unwrap(),
        )
        .await
        .unwrap()
        .status()
}

#[sqlx::test]
async fn plans_change_only_after_a_verified_payment(db: PgPool) {
    let app = app(db.clone());
    let b = register(&app, &db, "owner@acme.example", "Acme").await;
    assert_eq!(
        plan_of(&db, b.org_id).await,
        ("growth".into(), "trial".into())
    );

    let snap = call(&app, owner(&b, Method::GET, "/billing")).await;
    assert_eq!(snap.status, StatusCode::OK);
    assert_eq!(snap.body["plan"]["id"], "growth");
    assert_eq!(snap.body["usage"][0]["key"], "teamMembers");

    let r = call(
        &app,
        owner(&b, Method::POST, "/billing/checkouts")
            .json(json!({ "planId": "enterprise", "cycle": "monthly" })),
    )
    .await;
    assert_eq!(r.message(), "Enterprise is arranged with our sales team.");

    // A checkout alone changes nothing.
    let r = call(
        &app,
        owner(&b, Method::POST, "/billing/checkouts")
            .json(json!({ "planId": "pro", "cycle": "yearly" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let checkout = r.body["id"].as_str().unwrap().to_owned();
    assert_eq!(plan_of(&db, b.org_id).await.0, "growth");

    // A forged webhook (wrong secret) is rejected.
    let provider_ref: String = sqlx::query_scalar("SELECT provider_ref FROM payment_checkouts")
        .fetch_one(&db)
        .await
        .unwrap();
    let body = FakePayments::event_body(&provider_ref, true, 89990);
    assert_eq!(
        post_payment_webhook(&app, &body, "wrong-secret").await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(plan_of(&db, b.org_id).await.0, "growth");

    // A paid amount that differs from the checkout is not accepted.
    let cheap = FakePayments::event_body(&provider_ref, true, 1);
    assert_eq!(
        post_payment_webhook(&app, &cheap, "dev-payment-webhook-secret").await,
        StatusCode::OK
    );
    assert_eq!(plan_of(&db, b.org_id).await.0, "growth");

    // A real one, delivered twice: one invoice, plan applied.
    let r = call(
        &app,
        owner(&b, Method::POST, "/billing/checkouts")
            .json(json!({ "planId": "pro", "cycle": "yearly" })),
    )
    .await;
    let checkout2 = r.body["id"].as_str().unwrap().to_owned();
    let provider_ref: String =
        sqlx::query_scalar("SELECT provider_ref FROM payment_checkouts WHERE id = $1::uuid")
            .bind(&checkout2)
            .fetch_one(&db)
            .await
            .unwrap();
    let paid = FakePayments::event_body(&provider_ref, true, 89990);
    for _ in 0..2 {
        assert_eq!(
            post_payment_webhook(&app, &paid, "dev-payment-webhook-secret").await,
            StatusCode::OK
        );
    }
    assert_eq!(
        plan_of(&db, b.org_id).await,
        ("pro".into(), "active".into())
    );
    let snap = call(&app, owner(&b, Method::GET, "/billing")).await.body;
    let invoices = snap["invoices"].as_array().unwrap();
    let paid_count = invoices.iter().filter(|i| i["status"] == "paid").count();
    assert_eq!(paid_count, 1);
    assert_eq!(snap["subscription"]["cycle"], "yearly");
    assert_eq!(snap["invoices"][0]["description"], "Pro plan · yearly");
    let _ = checkout;
}

#[sqlx::test]
async fn simulated_failure_keeps_the_plan_and_retry_goes_through_a_payment(db: PgPool) {
    let app = app(db.clone());
    let b = register(&app, &db, "owner@acme.example", "Acme").await;
    let r = call(
        &app,
        owner(&b, Method::POST, "/billing/checkouts")
            .json(json!({ "planId": "starter", "cycle": "monthly" })),
    )
    .await;
    let id = r.body["id"].as_str().unwrap().to_owned();
    let r = call(
        &app,
        owner(
            &b,
            Method::POST,
            format!("/billing/checkouts/{id}/simulate"),
        )
        .json(json!({ "outcome": "failure" })),
    )
    .await;
    assert_eq!(r.body["status"], "failed");
    assert_eq!(plan_of(&db, b.org_id).await.0, "growth");
    let notes: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notifications WHERE title = 'Payment failed'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(notes, 1);

    // Retrying doesn't mark the invoice paid by itself.
    let r = call(&app, owner(&b, Method::POST, "/billing/retry")).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let failed: i64 = sqlx::query_scalar("SELECT count(*) FROM invoices WHERE status = 'failed'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(failed, 1);
    let retry = r.body["id"].as_str().unwrap().to_owned();
    let r = call(
        &app,
        owner(
            &b,
            Method::POST,
            format!("/billing/checkouts/{retry}/simulate"),
        )
        .json(json!({ "outcome": "success" })),
    )
    .await;
    assert_eq!(r.body["status"], "succeeded");
    let failed: i64 = sqlx::query_scalar("SELECT count(*) FROM invoices WHERE status = 'failed'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(failed, 0);
    let r = call(&app, owner(&b, Method::POST, "/billing/retry")).await;
    assert_eq!(r.message(), "There's no failed payment to retry.");

    // Admins can view billing but not pay.
    add_member(&db, b.org_id, "admin@acme.example", "admin", "active").await;
    let admin = login_member(&app, &db, "admin@acme.example").await;
    let r = call(
        &app,
        Req::new(Method::POST, "/billing/checkouts")
            .token(&admin.token)
            .org(b.org_id)
            .json(json!({ "planId": "pro", "cycle": "monthly" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn simulate_is_not_available_in_production(db: PgPool) {
    let app = app(db.clone());
    let b = register(&app, &db, "owner@acme.example", "Acme").await;
    let r = call(
        &app,
        owner(&b, Method::POST, "/billing/checkouts")
            .json(json!({ "planId": "pro", "cycle": "monthly" })),
    )
    .await;
    let id = r.body["id"].as_str().unwrap().to_owned();
    let mut config = Config::for_tests("unused");
    config.app_env = zenvora_api::config::AppEnv::Production;
    let (state, _) = AppState::with_fakes(db.clone(), config);
    let prod = build_router(state);
    let r = call(
        &prod,
        owner(
            &b,
            Method::POST,
            format!("/billing/checkouts/{id}/simulate"),
        )
        .json(json!({ "outcome": "success" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(plan_of(&db, b.org_id).await.0, "growth");
}

fn png(size: usize) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    v.resize(size, 0);
    v
}

async fn upload(
    app: &axum::Router,
    b: &Business,
    purpose: &str,
    bytes: Vec<u8>,
) -> (StatusCode, serde_json::Value) {
    let res = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/uploads?purpose={purpose}"))
                .header("authorization", format!("Bearer {}", b.owner.token))
                .header("x-org-id", b.org_id.to_string())
                .header("content-type", "image/png")
                .body(Body::from(bytes))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let body = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(json!(null)))
}

async fn get_raw(
    app: &axum::Router,
    b: &Business,
    id: &str,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let res = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/uploads/{id}"))
                .header("authorization", format!("Bearer {}", b.owner.token))
                .header("x-org-id", b.org_id.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let body = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    (status, headers, body.to_vec())
}

#[sqlx::test]
async fn uploads_respect_the_storage_quota_and_tenancy(db: PgPool) {
    let (app, _state, fakes) = harness(db.clone());
    let b = register(&app, &db, "owner@acme.example", "Acme").await;
    let other = register(&app, &db, "owner@other.example", "Other").await;

    let (s, body) = upload(&app, &b, "logo", b"<svg onload=alert(1)>".to_vec()).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body["error"]["message"],
        "Upload a PNG, JPEG or WebP image."
    );
    let (s, body) = upload(&app, &b, "logo", png(1024 * 1024 + 1)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["message"], "Images must be 1 MB or smaller.");

    let (s, body) = upload(&app, &b, "logo", png(2000)).await;
    assert_eq!(s, StatusCode::CREATED, "{body}");
    let id = body["id"].as_str().unwrap().to_owned();
    let used: i64 =
        sqlx::query_scalar("SELECT storage_used_bytes FROM organizations WHERE id = $1")
            .bind(b.org_id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(used, 2000);
    let (s, headers, bytes) = get_raw(&app, &b, &id).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(headers["content-type"], "image/png");
    assert_eq!(bytes, png(2000));
    // Another business can't read it.
    assert_eq!(get_raw(&app, &other, &id).await.0, StatusCode::NOT_FOUND);

    // A storage outage gives the bytes back.
    fakes.storage.fail_next_put();
    let (s, _) = upload(&app, &b, "photo", png(3000)).await;
    assert_eq!(s, StatusCode::BAD_GATEWAY);
    let used: i64 =
        sqlx::query_scalar("SELECT storage_used_bytes FROM organizations WHERE id = $1")
            .bind(b.org_id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(used, 2000);

    // Near the limit (Starter: 1 GB), two uploads at once: exactly one fits.
    set_plan(&db, b.org_id, "starter").await;
    sqlx::query("UPDATE organizations SET storage_used_bytes = 1073741824 - 1500 WHERE id = $1")
        .bind(b.org_id)
        .execute(&db)
        .await
        .unwrap();
    let (a, c) = tokio::join!(
        upload(&app, &b, "photo", png(1000)),
        upload(&app, &b, "photo", png(1000))
    );
    let mut codes = [a.0, c.0];
    codes.sort();
    assert_eq!(codes, [StatusCode::CREATED, StatusCode::FORBIDDEN]);
    let denied = if a.0 == StatusCode::FORBIDDEN {
        a.1
    } else {
        c.1
    };
    assert_eq!(
        denied["error"]["message"],
        "Not enough storage left on your plan."
    );

    // Deleting gives the bytes back.
    let before: i64 =
        sqlx::query_scalar("SELECT storage_used_bytes FROM organizations WHERE id = $1")
            .bind(b.org_id)
            .fetch_one(&db)
            .await
            .unwrap();
    let r = call(&app, owner(&b, Method::DELETE, format!("/uploads/{id}"))).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let after: i64 =
        sqlx::query_scalar("SELECT storage_used_bytes FROM organizations WHERE id = $1")
            .bind(b.org_id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(before - after, 2000);
}

#[sqlx::test]
async fn analytics_report_and_agent_section(db: PgPool) {
    let app = app(db.clone());
    let b = register(&app, &db, "owner@acme.example", "Acme").await;
    let r = call(&app, owner(&b, Method::GET, "/analytics?days=30")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["daily"].as_array().unwrap().len(), 30);
    assert_eq!(r.body["contactGrowth"].as_array().unwrap().len(), 5);
    assert!(r.body["agents"].is_array());
    let r = call(&app, owner(&b, Method::GET, "/analytics?days=12")).await;
    assert_eq!(r.message(), "Choose 7, 30 or 90 days.");

    add_member(&db, b.org_id, "mo@acme.example", "marketer", "active").await;
    let m = login_member(&app, &db, "mo@acme.example").await;
    let r = call(
        &app,
        Req::new(Method::GET, "/analytics?days=7")
            .token(&m.token)
            .org(b.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(r.body["agents"].is_null());
}
