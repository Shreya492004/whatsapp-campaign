//! WhatsApp accounts (fake Meta) and Meta webhooks.

mod support;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use support::*;
use tower::ServiceExt;
use zenvora_api::integrations::meta::{FakeCall, MetaError};
use zenvora_api::webhooks::meta::sign;

fn connect_body(phone: &str) -> Value {
    json!({ "businessName": "Acme Foods Pvt Ltd", "displayName": "Acme", "phoneNumber": phone })
}

async fn connect(app: &axum::Router, m: &Member, org: uuid::Uuid, phone: &str) -> Res {
    call(
        app,
        Req::new(Method::POST, "/whatsapp-accounts/connect")
            .token(&m.token)
            .org(org)
            .json(connect_body(phone)),
    )
    .await
}

#[sqlx::test]
async fn connect_list_default_and_disconnect(db: PgPool) {
    let (app, _state, fakes) = harness(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;

    let first = connect(&app, &a.owner, a.org_id, "+91 98000 00001").await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    assert_eq!(first.body["isDefault"], true);
    assert_eq!(first.body["status"], "connected");
    assert_eq!(first.body["connectedBy"], "Acme Owner");
    assert!(first.body.get("accessToken").is_none());
    let second = connect(&app, &a.owner, a.org_id, "+91 98000 00002").await;
    assert_eq!(second.body["isDefault"], false);

    // Tokens are stored encrypted, never in plain text.
    let tokens: Vec<Vec<u8>> = sqlx::query_scalar("SELECT access_token_enc FROM whatsapp_accounts")
        .fetch_all(&db)
        .await
        .unwrap();
    for t in tokens {
        assert!(!String::from_utf8_lossy(&t).contains("fake-token"));
    }

    // Quota is checked first (as in the web mock); give room to test the rest.
    set_plan(&db, a.org_id, "pro").await;
    let dup = connect(&app, &a.owner, a.org_id, "+919800000001").await;
    assert_eq!(
        dup.message(),
        "This phone number is already connected to this organization."
    );
    let bad = connect(&app, &a.owner, a.org_id, "12345").await;
    assert_eq!(bad.message(), "Meta returned an invalid phone number.");

    let snap = call(
        &app,
        Req::new(Method::GET, "/whatsapp-accounts")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(snap.body["accounts"].as_array().unwrap().len(), 2);
    assert_eq!(snap.body["accountLimit"], 5);
    assert_eq!(snap.body["planName"], "Pro");
    assert_eq!(
        snap.body["audit"][0]["action"],
        "connected Acme (+91 98000 00002)"
    );

    let id1 = first.body["id"].as_str().unwrap();
    let id2 = second.body["id"].as_str().unwrap();
    let r = call(
        &app,
        Req::new(Method::POST, format!("/whatsapp-accounts/{id2}/default"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    // Disconnecting the default makes the other one the default.
    let r = call(
        &app,
        Req::new(Method::DELETE, format!("/whatsapp-accounts/{id2}"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let sending = call(
        &app,
        Req::new(Method::GET, "/whatsapp-accounts/sending")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(sending.body[0]["id"], id1);
    assert_eq!(sending.body[0]["isDefault"], true);
    assert!(fakes
        .meta
        .calls()
        .iter()
        .any(|c| matches!(c, FakeCall::Disconnect { .. })));

    let gone = call(
        &app,
        Req::new(Method::POST, format!("/whatsapp-accounts/{id2}/default"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(
        (gone.status, gone.message()),
        (
            StatusCode::NOT_FOUND,
            "This account is no longer connected."
        )
    );
}

#[sqlx::test]
async fn account_quota_holds_under_concurrent_connects(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    set_plan(&db, a.org_id, "starter").await; // 1 number
    let mut tasks = Vec::new();
    for i in 0..6 {
        let (app, owner, org) = (app.clone(), a.owner.clone(), a.org_id);
        tasks.push(tokio::spawn(async move {
            connect(&app, &owner, org, &format!("+91 98000 1000{i}")).await
        }));
    }
    let mut ok = 0;
    for t in tasks {
        let r = t.await.unwrap();
        if r.status == StatusCode::CREATED {
            ok += 1;
        } else {
            assert_eq!(
                r.message(),
                "Your Starter plan allows 1 WhatsApp accounts. Remove one or upgrade to add more."
            );
        }
    }
    assert_eq!(ok, 1);
}

#[sqlx::test]
async fn meta_failures_and_states(db: PgPool) {
    let (app, _state, fakes) = harness(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    fakes.meta.fail_next(MetaError {
        code: "100".into(),
        message: "Invalid code".into(),
        retryable: false,
    });
    let r = connect(&app, &a.owner, a.org_id, "+91 98000 00001").await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY);
    assert_eq!(r.message(), "Meta rejected the request: Invalid code");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM whatsapp_accounts")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, 0, "nothing saved when Meta fails");

    let ok = connect(&app, &a.owner, a.org_id, "+91 98000 00001").await;
    let id = ok.body["id"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE whatsapp_accounts SET status = 'error', error = '{\"code\":\"190\",\"message\":\"m\",\"hint\":\"h\"}'")
        .execute(&db)
        .await
        .unwrap();
    let r = call(
        &app,
        Req::new(Method::POST, format!("/whatsapp-accounts/{id}/default"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(
        r.message(),
        "Only a working connected account can be the default sender."
    );
    let r = call(
        &app,
        Req::new(Method::POST, format!("/whatsapp-accounts/{id}/reconnect"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["status"], "connected");
    assert!(r.body["error"].is_null());
}

async fn post_webhook(app: &axum::Router, body: &Value, signature: Option<String>) -> StatusCode {
    let bytes = serde_json::to_vec(body).unwrap();
    let mut req = Request::post("/api/v1/webhooks/meta").header("content-type", "application/json");
    if let Some(sig) = signature {
        req = req.header("x-hub-signature-256", sig);
    }
    app.clone()
        .oneshot(req.body(Body::from(bytes)).unwrap())
        .await
        .unwrap()
        .status()
}

fn delivery(pnid: &str, wamid: &str) -> Value {
    json!({ "object": "whatsapp_business_account", "entry": [{ "id": "WABA", "changes": [{
        "field": "messages",
        "value": { "metadata": { "phone_number_id": pnid },
                   "statuses": [{ "id": wamid, "status": "delivered", "timestamp": "1700000000", "recipient_id": "919800000002" }] }
    }]}]})
}

#[sqlx::test]
async fn webhooks_verify_signature_dedupe_and_process(db: PgPool) {
    let (app, state, _fakes) = harness(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let acct = connect(&app, &a.owner, a.org_id, "+91 98000 00001").await;
    let pnid = acct.body["phoneNumberId"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE whatsapp_accounts SET last_webhook_at = NULL")
        .execute(&db)
        .await
        .unwrap();

    // Handshake.
    let verify = call(
        &app,
        Req::new(
            Method::GET,
            "/webhooks/meta?hub.mode=subscribe&hub.verify_token=wrong&hub.challenge=123",
        ),
    )
    .await;
    assert_eq!(verify.status, StatusCode::FORBIDDEN);
    let res = app
        .clone()
        .oneshot(Request::get("/api/v1/webhooks/meta?hub.mode=subscribe&hub.verify_token=dev-verify-token&hub.challenge=123").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        &res.into_body().collect().await.unwrap().to_bytes()[..],
        b"123"
    );

    let body = delivery(&pnid, "wamid.ONE");
    let raw = serde_json::to_vec(&body).unwrap();
    assert_eq!(
        post_webhook(&app, &body, None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        post_webhook(&app, &body, Some(sign("wrong-secret", &raw))).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        post_webhook(&app, &body, Some(sign("dev-meta-app-secret", &raw))).await,
        StatusCode::OK
    );
    // Meta retries the same delivery: stored once.
    assert_eq!(
        post_webhook(&app, &body, Some(sign("dev-meta-app-secret", &raw))).await,
        StatusCode::OK
    );
    let events: i64 = sqlx::query_scalar("SELECT count(*) FROM webhook_events")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(events, 1);

    assert_eq!(drain(&state).await, 1);
    let processed: bool = sqlx::query_scalar("SELECT processed_at IS NOT NULL FROM webhook_events")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(processed);
    let touched: bool =
        sqlx::query_scalar("SELECT last_webhook_at IS NOT NULL FROM whatsapp_accounts")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(touched);

    // A number nobody connected: stored, not queued.
    let stray = delivery("999", "wamid.STRAY");
    let raw = serde_json::to_vec(&stray).unwrap();
    assert_eq!(
        post_webhook(&app, &stray, Some(sign("dev-meta-app-secret", &raw))).await,
        StatusCode::OK
    );
    assert_eq!(drain(&state).await, 0);

    // Quality downgrade.
    let quality = json!({ "object": "whatsapp_business_account", "entry": [{ "id": acct.body["wabaId"], "changes": [{
        "field": "phone_number_quality_update",
        "value": { "display_phone_number": "919800000001", "event": "DOWNGRADE", "current_limit": "TIER_1K" } }]}]});
    let raw = serde_json::to_vec(&quality).unwrap();
    assert_eq!(
        post_webhook(&app, &quality, Some(sign("dev-meta-app-secret", &raw))).await,
        StatusCode::OK
    );
    drain(&state).await;
    let snap = call(
        &app,
        Req::new(Method::GET, "/whatsapp-accounts")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(snap.body["accounts"][0]["quality"], "low");
    assert_eq!(
        snap.body["accounts"][0]["messagingLimit"],
        "1K business-initiated / 24h"
    );
}
