//! Campaigns: eligibility, idempotent launch, once-per-recipient sending,
//! per-number pacing, Meta webhooks, pause/resume/cancel, scheduling, tenancy.

mod support;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{json, Value};
use sqlx::PgPool;
use support::*;
use tower::ServiceExt;
use uuid::Uuid;
use zenvora_api::integrations::meta::MetaError;
use zenvora_api::state::{AppState, Fakes};
use zenvora_api::webhooks::meta::sign;

struct World {
    app: axum::Router,
    state: AppState,
    fakes: Fakes,
    biz: Business,
    account: String,
    template: String,
}

async fn world(db: &PgPool) -> World {
    let (app, state, fakes) = harness(db.clone());
    let biz = register(&app, db, "owner@acme.example", "Acme").await;
    let account = call(
        &app,
        Req::new(Method::POST, "/whatsapp-accounts/connect").token(&biz.owner.token).org(biz.org_id).json(json!({
            "businessName": "Acme", "displayName": "Acme Sales", "phoneNumber": "+91 98000 00001"
        })),
    )
    .await
    .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let template: Uuid = sqlx::query_scalar(
        "INSERT INTO message_templates (organization_id, name, language, category, account_id, header_format, body, variables, status)
         VALUES ($1, 'offer', 'en', 'marketing', $2::uuid, 'none', 'Hi {{1}}, our {{2}} store has a new offer for you.',
                 '[{\"index\":1,\"label\":\"Name\",\"source\":\"contact.name\",\"sample\":\"Asha\"},{\"index\":2,\"label\":\"City\",\"source\":\"field.city\",\"sample\":\"Pune\"}]',
                 'approved') RETURNING id",
    )
    .bind(biz.org_id)
    .bind(&account)
    .fetch_one(db)
    .await
    .unwrap();
    for (i, consent) in ["opted_in", "opted_in", "opted_in", "opted_out", "unknown"]
        .iter()
        .enumerate()
    {
        sqlx::query("INSERT INTO contacts (organization_id, name, phone, consent, fields) VALUES ($1, $2, $3, $4, $5)")
            .bind(biz.org_id)
            .bind(format!("Person {i}"))
            .bind(format!("+9198000100{i:02}"))
            .bind(consent)
            .bind(json!({ "city": "Pune" }))
            .execute(db)
            .await
            .unwrap();
    }
    World {
        app,
        state,
        fakes,
        biz,
        account,
        template: template.to_string(),
    }
}

fn draft(w: &World) -> Value {
    json!({
        "name": "Diwali offer", "accountId": w.account, "templateId": w.template,
        "audience": { "type": "all", "tagIds": [], "segmentId": null },
        "variableMap": { "1": "contact.name", "2": "field.city" }
    })
}

async fn launch(w: &World, key: Option<&str>, body: Value) -> Res {
    let mut req = Request::post("/api/v1/campaigns/launch")
        .header("authorization", format!("Bearer {}", w.biz.owner.token))
        .header("x-org-id", w.biz.org_id.to_string())
        .header("content-type", "application/json");
    if let Some(k) = key {
        req = req.header("idempotency-key", k);
    }
    let res = w
        .app
        .clone()
        .oneshot(
            req.body(Body::from(serde_json::to_vec(&body).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    Res {
        status,
        headers,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

async fn get(w: &World, id: &str) -> Value {
    call(
        &w.app,
        Req::new(Method::GET, format!("/campaigns/{id}"))
            .token(&w.biz.owner.token)
            .org(w.biz.org_id),
    )
    .await
    .body
}

#[sqlx::test]
async fn launch_sends_once_per_recipient_and_replays(db: PgPool) {
    let w = world(&db).await;
    let elig = call(
        &w.app,
        Req::new(Method::POST, "/campaigns/eligibility")
            .token(&w.biz.owner.token)
            .org(w.biz.org_id)
            .json(json!({"audience": {"type": "all", "tagIds": [], "segmentId": null}})),
    )
    .await;
    assert_eq!(
        (
            elig.body["matched"].as_i64(),
            elig.body["eligible"].as_i64(),
            elig.body["optedOut"].as_i64(),
            elig.body["noConsent"].as_i64()
        ),
        (Some(5), Some(3), Some(1), Some(1))
    );
    assert_eq!(elig.body["sample"].as_array().unwrap().len(), 3);

    let body = json!({ "draft": draft(&w), "scheduledAt": null });
    assert_eq!(
        launch(&w, None, body.clone()).await.code(),
        "idempotency_key_required"
    );
    let first = launch(&w, Some("wizard-1"), body.clone()).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.body["status"], "processing");
    assert_eq!(first.body["stats"]["total"], 3);
    assert_eq!(first.body["stats"]["excluded"], 2);
    // Double click / retry: same answer, nothing new.
    let again = launch(&w, Some("wizard-1"), body.clone()).await;
    assert_eq!(again.body, first.body);
    let other = launch(
        &w,
        Some("wizard-1"),
        json!({ "draft": { "name": "Other" }, "scheduledAt": null }),
    )
    .await;
    assert_eq!(other.status, StatusCode::UNPROCESSABLE_ENTITY);

    drain(&w.state).await;
    let sends = w.fakes.meta.sends();
    assert_eq!(sends.len(), 3, "one message per eligible contact");
    let mut to: Vec<_> = sends.iter().map(|(t, _)| t.clone()).collect();
    to.sort();
    to.dedup();
    assert_eq!(to.len(), 3);
    match &sends[0].1 {
        zenvora_api::integrations::meta::OutboundMessage::Template { name, params, .. } => {
            assert_eq!(name, "offer");
            assert_eq!(params[1], "Pune");
        }
        other => panic!("{other:?}"),
    }
    let id = first.body["id"].as_str().unwrap();
    let c = get(&w, id).await;
    assert_eq!(c["campaign"]["status"], "completed");
    assert_eq!(c["campaign"]["stats"]["sent"], 3);
    let campaigns: i64 = sqlx::query_scalar("SELECT count(*) FROM campaigns")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(campaigns, 1);
    let note: String =
        sqlx::query_scalar("SELECT title FROM notifications WHERE kind = 'campaign'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(note, "Campaign completed");
}

#[sqlx::test]
async fn concurrent_launches_with_one_key_create_one_campaign(db: PgPool) {
    let w = std::sync::Arc::new(world(&db).await);
    let body = json!({ "draft": draft(&w), "scheduledAt": null });
    let mut tasks = Vec::new();
    for _ in 0..6 {
        let (w, body) = (w.clone(), body.clone());
        tasks.push(tokio::spawn(async move {
            launch(&w, Some("same-key"), body).await.status
        }));
    }
    for t in tasks {
        let s = t.await.unwrap();
        assert!(s == StatusCode::OK || s == StatusCode::CONFLICT, "{s}");
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM campaigns")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(n, 1);
    drain(&w.state).await;
    assert_eq!(w.fakes.meta.sends().len(), 3);
}

#[sqlx::test]
async fn sending_is_paced_per_number(db: PgPool) {
    let w = world(&db).await;
    sqlx::query("UPDATE whatsapp_accounts SET send_rate_per_sec = 2")
        .execute(&db)
        .await
        .unwrap();
    launch(
        &w,
        Some("k"),
        json!({ "draft": draft(&w), "scheduledAt": null }),
    )
    .await;
    // One worker pass: only the first batch of 2 goes out; the next waits a second.
    zenvora_api::jobs::worker::run_due(&w.state, "t", 10).await;
    assert_eq!(w.fakes.meta.sends().len(), 2);
    zenvora_api::jobs::worker::run_due(&w.state, "t", 10).await;
    assert_eq!(w.fakes.meta.sends().len(), 2, "next batch not due yet");
    sqlx::query("UPDATE jobs SET run_at = now() WHERE status = 'queued'")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE whatsapp_accounts SET next_send_at = now()")
        .execute(&db)
        .await
        .unwrap();
    drain(&w.state).await;
    assert_eq!(w.fakes.meta.sends().len(), 3);
}

async fn status_hook(w: &World, wamid: &str, status: &str, ts: i64) {
    let pnid: String = sqlx::query_scalar("SELECT phone_number_id FROM whatsapp_accounts")
        .fetch_one(&w.state.db)
        .await
        .unwrap();
    let body = json!({ "object": "whatsapp_business_account", "entry": [{ "id": "W", "changes": [{ "field": "messages", "value": {
        "metadata": { "phone_number_id": pnid },
        "statuses": [{ "id": wamid, "status": status, "timestamp": ts.to_string(), "recipient_id": "x",
                       "errors": if status == "failed" { json!([{ "code": 131026, "title": "Message undeliverable" }]) } else { json!(null) } }] } }]}]});
    let raw = serde_json::to_vec(&body).unwrap();
    let res = w
        .app
        .clone()
        .oneshot(
            Request::post("/api/v1/webhooks/meta")
                .header("x-hub-signature-256", sign("dev-meta-app-secret", &raw))
                .body(Body::from(raw))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    drain(&w.state).await;
}

#[sqlx::test]
async fn delivery_statuses_come_from_webhooks(db: PgPool) {
    let w = world(&db).await;
    let id = launch(
        &w,
        Some("k"),
        json!({ "draft": draft(&w), "scheduledAt": null }),
    )
    .await
    .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    drain(&w.state).await;
    let wamids: Vec<String> =
        sqlx::query_scalar("SELECT provider_message_id FROM campaign_recipients ORDER BY phone")
            .fetch_all(&db)
            .await
            .unwrap();
    status_hook(&w, &wamids[0], "read", 100).await;
    status_hook(&w, &wamids[0], "delivered", 90).await; // late, out of order: ignored
    status_hook(&w, &wamids[1], "delivered", 100).await;
    status_hook(&w, &wamids[1], "failed", 110).await; // after delivery: ignored
    status_hook(&w, &wamids[2], "failed", 100).await;
    let c = get(&w, &id).await;
    let s = &c["campaign"]["stats"];
    assert_eq!(
        (
            s["sent"].as_i64(),
            s["delivered"].as_i64(),
            s["read"].as_i64(),
            s["failed"].as_i64()
        ),
        (Some(2), Some(2), Some(1), Some(1))
    );
    let failed = c["recipients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["status"] == "failed")
        .unwrap();
    assert_eq!(failed["error"], "131026 · Message undeliverable");
}

#[sqlx::test]
async fn meta_errors_interruptions_and_controls(db: PgPool) {
    let w = world(&db).await;
    w.fakes.meta.fail_recipient(
        "+919800010000",
        MetaError {
            code: "131049".into(),
            message: "Meta limited marketing messages to this user".into(),
            retryable: false,
        },
    );
    let id = launch(
        &w,
        Some("k"),
        json!({ "draft": draft(&w), "scheduledAt": null }),
    )
    .await
    .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    // A recipient stuck mid-send by a crash is never resent.
    sqlx::query("UPDATE campaign_recipients SET status = 'sending', sending_at = now() - interval '10 minutes' WHERE phone = '+919800010002'").execute(&db).await.unwrap();
    drain(&w.state).await;
    let c = get(&w, &id).await;
    let by_phone = |p: &str| {
        c["recipients"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["phone"] == p)
            .unwrap()
            .clone()
    };
    assert_eq!(
        by_phone("+919800010000")["error"],
        "131049 · Meta limited marketing messages to this user"
    );
    assert_eq!(by_phone("+919800010002")["status"], "failed");
    assert!(by_phone("+919800010002")["error"]
        .as_str()
        .unwrap()
        .contains("not resent"));
    assert!(!w
        .fakes
        .meta
        .sends()
        .iter()
        .any(|(to, _)| to == "+919800010002"));
    assert_eq!(c["campaign"]["status"], "completed");

    let status = |id: &str, action: &str| {
        Req::new(Method::POST, format!("/campaigns/{id}/status"))
            .token(&w.biz.owner.token)
            .org(w.biz.org_id)
            .json(json!({ "action": action }))
    };
    let r = call(&w.app, status(&id, "pause")).await;
    assert_eq!(r.message(), "Can't pause a completed campaign.");

    // Pause stops sending; resume continues; cancel drops the unsent.
    let id2 = launch(&w, Some("k2"), json!({ "draft": { "name": "Second", "accountId": w.account, "templateId": w.template, "audience": { "type": "all", "tagIds": [], "segmentId": null }, "variableMap": {} }, "scheduledAt": null })).await.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        call(&w.app, status(&id2, "pause")).await.status,
        StatusCode::NO_CONTENT
    );
    let before = w.fakes.meta.sends().len();
    drain(&w.state).await;
    assert_eq!(
        w.fakes.meta.sends().len(),
        before,
        "paused campaigns send nothing"
    );
    assert_eq!(
        call(&w.app, status(&id2, "cancel")).await.status,
        StatusCode::NO_CONTENT
    );
    let c2 = get(&w, &id2).await;
    assert_eq!(c2["campaign"]["status"], "cancelled");
    assert_eq!(c2["campaign"]["stats"]["total"], 0);
    let audit = call(
        &w.app,
        Req::new(Method::GET, "/audit-logs?resource=campaigns")
            .token(&w.biz.owner.token)
            .org(w.biz.org_id),
    )
    .await
    .body;
    assert_eq!(audit[0]["action"], "cancelled campaign \"Second\"");
}

#[sqlx::test]
async fn launch_checks_and_scheduling(db: PgPool) {
    let w = world(&db).await;
    let mut d = draft(&w);
    sqlx::query("UPDATE message_templates SET status = 'pending'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        launch(&w, Some("a"), json!({ "draft": d, "scheduledAt": null }))
            .await
            .message(),
        "Only approved templates can be sent."
    );
    sqlx::query("UPDATE message_templates SET status = 'approved'")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE whatsapp_accounts SET status = 'error'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        launch(&w, Some("b"), json!({ "draft": d, "scheduledAt": null }))
            .await
            .message(),
        "Acme Sales isn't connected. Reconnect it before sending."
    );
    sqlx::query("UPDATE whatsapp_accounts SET status = 'connected'")
        .execute(&db)
        .await
        .unwrap();
    d["audience"] = json!({ "type": "tags", "tagIds": [Uuid::new_v4()], "segmentId": null });
    assert_eq!(
        launch(&w, Some("c"), json!({ "draft": d, "scheduledAt": null }))
            .await
            .message(),
        "No eligible recipients in this audience."
    );
    let d = draft(&w);
    let soon = chrono::Utc::now() + chrono::Duration::seconds(20);
    assert_eq!(
        launch(&w, Some("d"), json!({ "draft": d, "scheduledAt": soon }))
            .await
            .message(),
        "Schedule at least a minute in the future."
    );
    set_plan(&db, w.biz.org_id, "starter").await;
    let later = chrono::Utc::now() + chrono::Duration::hours(2);
    assert_eq!(
        launch(&w, Some("e"), json!({ "draft": d, "scheduledAt": later }))
            .await
            .message(),
        "Scheduling isn't included in the Starter plan."
    );
    set_plan(&db, w.biz.org_id, "growth").await;
    sqlx::query("UPDATE subscriptions SET status = 'suspended'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        launch(&w, Some("f"), json!({ "draft": d, "scheduledAt": null }))
            .await
            .message(),
        "Your subscription is suspended. Sending is paused until it's active again."
    );
    sqlx::query("UPDATE subscriptions SET status = 'active'")
        .execute(&db)
        .await
        .unwrap();

    // Scheduled: nothing goes out until the time comes.
    let c = launch(&w, Some("g"), json!({ "draft": d, "scheduledAt": later })).await;
    assert_eq!(c.body["status"], "scheduled");
    drain(&w.state).await;
    assert!(w.fakes.meta.sends().is_empty());
    sqlx::query("UPDATE jobs SET run_at = now() WHERE kind = 'campaign.start'")
        .execute(&db)
        .await
        .unwrap();
    drain(&w.state).await;
    assert_eq!(w.fakes.meta.sends().len(), 3);
    // Only drafts can be deleted.
    let id = c.body["id"].as_str().unwrap();
    let del = call(
        &w.app,
        Req::new(Method::DELETE, format!("/campaigns/{id}"))
            .token(&w.biz.owner.token)
            .org(w.biz.org_id),
    )
    .await;
    assert_eq!(
        del.message(),
        "Only drafts can be deleted. Cancel the campaign instead."
    );
}

#[sqlx::test]
async fn campaigns_are_per_business(db: PgPool) {
    let w = world(&db).await;
    let id = launch(
        &w,
        Some("k"),
        json!({ "draft": draft(&w), "scheduledAt": null }),
    )
    .await
    .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let b = register(&w.app, &db, "owner@beta.example", "Beta").await;
    let r = call(
        &w.app,
        Req::new(Method::GET, format!("/campaigns/{id}"))
            .token(&b.owner.token)
            .org(b.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = call(
        &w.app,
        Req::new(Method::POST, format!("/campaigns/{id}/status"))
            .token(&b.owner.token)
            .org(b.org_id)
            .json(json!({"action": "cancel"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // B can't send A's template from A's number.
    let r = call(
        &w.app,
        Req::new(Method::POST, "/campaigns/test")
            .token(&b.owner.token)
            .org(b.org_id)
            .json(json!({ "draft": draft(&w), "phone": "+919800000009" })),
    )
    .await;
    assert_eq!(r.message(), "Choose a WhatsApp account.");
    // B's tag-usage and lists are unaffected.
    assert_eq!(
        call(
            &w.app,
            Req::new(Method::GET, "/campaigns")
                .token(&b.owner.token)
                .org(b.org_id)
        )
        .await
        .body,
        json!([])
    );
}

#[sqlx::test]
async fn demo_campaigns_are_seeded(db: PgPool) {
    zenvora_api::seed::seed_demo(&db, "demo-password-1")
        .await
        .unwrap();
    let app = app(db.clone());
    let token = login(&app, "taylor@zenvora-demo.com", "demo-password-1")
        .await
        .body["accessToken"]
        .as_str()
        .unwrap()
        .to_owned();
    let list = call(
        &app,
        Req::new(Method::GET, "/campaigns")
            .token(&token)
            .org(zenvora_api::seed::DEMO_ORG_ID),
    )
    .await
    .body;
    assert_eq!(list.as_array().unwrap().len(), 7);
    let completed: Vec<&Value> = list
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["status"] == "completed")
        .collect();
    assert!(completed
        .iter()
        .all(|c| c["stats"]["total"].as_i64().unwrap() > 0));
    let o = call(
        &app,
        Req::new(Method::GET, "/campaigns/overview?days=30")
            .token(&token)
            .org(zenvora_api::seed::DEMO_ORG_ID),
    )
    .await;
    assert_eq!(o.status, StatusCode::OK, "{}", o.body);
    assert_eq!(o.body["limit"]["cap"], 1000);
}
