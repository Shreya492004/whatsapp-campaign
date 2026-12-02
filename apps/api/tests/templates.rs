//! Templates: drafts, shared validation, Meta submission job, status sync
//! and webhooks, duplicate, library copies, removal, tenancy.

mod support;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{json, Value};
use sqlx::PgPool;
use support::*;
use tower::ServiceExt;
use uuid::Uuid;
use zenvora_api::integrations::meta::FakeCall;
use zenvora_api::webhooks::meta::sign;

async fn setup(app: &axum::Router, db: &PgPool) -> (Business, String) {
    let a = register(app, db, "owner@acme.example", "Acme").await;
    let acct = call(
        app,
        Req::new(Method::POST, "/whatsapp-accounts/connect")
            .token(&a.owner.token)
            .org(a.org_id)
            .json(json!({
                "businessName": "Acme", "displayName": "Acme", "phoneNumber": "+91 98000 00001"
            })),
    )
    .await;
    let id = acct.body["id"].as_str().unwrap().to_owned();
    (a, id)
}

fn template(account: &str, name: &str, category: &str, body: &str) -> Value {
    json!({
        "name": name, "language": "en", "category": category, "accountId": account,
        "headerFormat": "none", "header": "", "headerMediaName": null,
        "body": body, "footer": "", "buttons": [],
        "variables": [{ "index": 1, "label": "Name", "source": "contact.name", "sample": "Asha" }],
        "auth": null
    })
}

async fn post(app: &axum::Router, b: &Business, path: &str, body: Value) -> Res {
    call(
        app,
        Req::new(Method::POST, path)
            .token(&b.owner.token)
            .org(b.org_id)
            .json(body),
    )
    .await
}

#[sqlx::test]
async fn drafts_and_name_rules(db: PgPool) {
    let app = app(db.clone());
    let (a, acct) = setup(&app, &db).await;
    let draft = post(
        &app,
        &a,
        "/templates",
        template(
            &acct,
            "order_update",
            "utility",
            "Hi {{1}}, your order shipped today.",
        ),
    )
    .await;
    assert_eq!(draft.status, StatusCode::OK, "{}", draft.body);
    assert_eq!(draft.body["status"], "draft");
    let id = draft.body["id"].as_str().unwrap().to_owned();

    let bad = post(
        &app,
        &a,
        "/templates",
        template(&acct, "Order Update", "utility", "x"),
    )
    .await;
    assert_eq!(
        bad.message(),
        "Name may use only lowercase letters, numbers and underscores."
    );
    let dup = post(
        &app,
        &a,
        "/templates",
        template(&acct, "order_update", "utility", "x"),
    )
    .await;
    assert_eq!(
        dup.message(),
        "A template with this name and language already exists."
    );
    let foreign = post(
        &app,
        &a,
        "/templates",
        template(&Uuid::new_v4().to_string(), "other", "utility", "x"),
    )
    .await;
    assert_eq!(
        foreign.message(),
        "Choose the WhatsApp account this template belongs to."
    );

    // Submitting validates with the shared rules (first error shown).
    let r = post(
        &app,
        &a,
        &format!("/templates/{id}/submit"),
        template(&acct, "order_update", "utility", "{{1}} shipped"),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.message(), "The body can't start or end with a variable.");

    let r = post(
        &app,
        &a,
        &format!("/templates/{id}/submit"),
        template(
            &acct,
            "order_update",
            "utility",
            "Hi {{1}}, your order shipped today.",
        ),
    )
    .await;
    assert_eq!(r.body["status"], "pending");
    let edit = call(
        &app,
        Req::new(Method::PUT, format!("/templates/{id}"))
            .token(&a.owner.token)
            .org(a.org_id)
            .json(template(
                &acct,
                "order_update",
                "utility",
                "Changed {{1}} text here ok",
            )),
    )
    .await;
    assert_eq!(
        edit.message(),
        "Submitted templates can't be edited. Duplicate it to make changes."
    );

    let copy = post(&app, &a, &format!("/templates/{id}/duplicate"), json!({})).await;
    assert_eq!(copy.body["name"], "order_update_copy");
    let copy2 = post(&app, &a, &format!("/templates/{id}/duplicate"), json!({})).await;
    assert_eq!(copy2.body["name"], "order_update_copy_1");
}

#[sqlx::test]
async fn submission_job_sync_and_webhook(db: PgPool) {
    let (app, state, fakes) = harness(db.clone());
    let (a, acct) = setup(&app, &db).await;

    let ok = post(
        &app,
        &a,
        "/templates/submit",
        template(
            &acct,
            "order_update",
            "utility",
            "Hi {{1}}, your order shipped today.",
        ),
    )
    .await;
    let _promo = post(
        &app,
        &a,
        "/templates/submit",
        template(
            &acct,
            "weekend_deal",
            "utility",
            "Hi {{1}}, big discount this weekend only.",
        ),
    )
    .await;
    assert_eq!(ok.body["status"], "pending");
    drain(&state).await;
    assert_eq!(
        fakes
            .meta
            .calls()
            .iter()
            .filter(|c| matches!(c, FakeCall::SubmitTemplate { .. }))
            .count(),
        2
    );
    // Running the job again (Meta retried) submits nothing twice.
    drain(&state).await;

    let synced = post(&app, &a, "/templates/sync", json!({})).await;
    assert_eq!(synced.body["changed"], 2);
    let list = call(
        &app,
        Req::new(Method::GET, "/templates")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await
    .body;
    let by_name = |n: &str| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == n)
            .unwrap()
            .clone()
    };
    assert_eq!(by_name("order_update")["status"], "approved");
    assert_eq!(by_name("weekend_deal")["status"], "rejected");
    assert_eq!(
        by_name("weekend_deal")["rejectionReason"],
        "Promotional content submitted as Utility. Resubmit under the Marketing category."
    );

    // Meta later pauses the approved one (signed webhook).
    let provider: String = sqlx::query_scalar(
        "SELECT provider_template_id FROM message_templates WHERE name = 'order_update'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let body = json!({ "object": "whatsapp_business_account", "entry": [{ "id": "W", "changes": [{
        "field": "message_template_status_update",
        "value": { "event": "PAUSED", "message_template_id": provider.trim_start_matches("tmpl_").parse::<i64>().unwrap(), "reason": "LOW_QUALITY" } }]}]});
    // The fake uses "tmpl_" ids; webhooks carry the bare number, so store that form for this check.
    sqlx::query(
        "UPDATE message_templates SET provider_template_id = $1 WHERE name = 'order_update'",
    )
    .bind(
        provider
            .trim_start_matches("tmpl_")
            .parse::<i64>()
            .unwrap()
            .to_string(),
    )
    .execute(&db)
    .await
    .unwrap();
    let raw = serde_json::to_vec(&body).unwrap();
    let res = app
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
    drain(&state).await;
    let status: (String, Option<String>) = sqlx::query_as(
        "SELECT status, rejection_reason FROM message_templates WHERE name = 'order_update'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(status, ("paused".into(), Some("LOW_QUALITY".into())));

    // Only approved, non-authentication templates can be sent.
    let approved = call(
        &app,
        Req::new(Method::GET, "/templates/approved")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await
    .body;
    assert_eq!(approved.as_array().unwrap().len(), 0);
}

#[sqlx::test]
async fn library_copy_creates_fields_and_remove(db: PgPool) {
    let app = app(db.clone());
    let (a, _acct) = setup(&app, &db).await;
    let starter = json!({
        "name": "appointment_reminder", "category": "utility", "headerFormat": "none",
        "body": "Hi {{1}}, your appointment {{2}} is tomorrow. Reply to reschedule.",
        "footer": "", "buttons": [],
        "variables": [
            { "index": 1, "label": "Name", "source": "contact.name", "sample": "Asha" },
            { "index": 2, "label": "Reference number", "source": "field.reference_number", "sample": "A-12" }
        ],
        "topic": "appointments"
    });
    let r = post(&app, &a, "/templates/from-library", starter.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["language"], "en");
    assert!(
        r.body["accountId"].as_str().unwrap().len() > 10,
        "default account chosen"
    );
    let again = post(&app, &a, "/templates/from-library", starter).await;
    assert_eq!(again.body["name"], "appointment_reminder_1");
    let fields = call(
        &app,
        Req::new(Method::GET, "/contacts")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await
    .body["customFields"]
        .clone();
    assert_eq!(fields[0]["key"], "reference_number");
    assert_eq!(fields.as_array().unwrap().len(), 1);

    // The field is now used by a template, so it can't be deleted.
    let fid = fields[0]["id"].as_str().unwrap();
    let del = call(
        &app,
        Req::new(Method::DELETE, format!("/custom-fields/{fid}"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(del.status, StatusCode::CONFLICT);
    assert!(
        del.message().starts_with(
            "The field \"Reference number\" is used by template \"appointment_reminder"
        ),
        "{}",
        del.message()
    );

    let id = r.body["id"].as_str().unwrap();
    let gone = call(
        &app,
        Req::new(Method::DELETE, format!("/templates/{id}"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    let audit = call(
        &app,
        Req::new(Method::GET, "/audit-logs?resource=templates")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await
    .body;
    assert_eq!(audit[0]["action"], "deleted template appointment_reminder");
}

#[sqlx::test]
async fn templates_are_per_business(db: PgPool) {
    let app = app(db.clone());
    let (a, acct) = setup(&app, &db).await;
    let b = register(&app, &db, "owner@beta.example", "Beta").await;
    let id = post(
        &app,
        &a,
        "/templates",
        template(&acct, "secret", "utility", "Hi {{1}}, hello there friend."),
    )
    .await
    .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for req in [
        Req::new(Method::GET, format!("/templates/{id}")),
        Req::new(Method::POST, format!("/templates/{id}/duplicate")).json(json!({})),
        Req::new(Method::DELETE, format!("/templates/{id}")),
    ] {
        let r = call(&app, req.token(&b.owner.token).org(b.org_id)).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    }
    // B can't attach its template to A's number.
    let r = post(
        &app,
        &b,
        "/templates",
        template(&acct, "mine", "utility", "x"),
    )
    .await;
    assert_eq!(
        r.message(),
        "Choose the WhatsApp account this template belongs to."
    );
    assert_eq!(
        call(
            &app,
            Req::new(Method::GET, "/templates")
                .token(&b.owner.token)
                .org(b.org_id)
        )
        .await
        .body,
        json!([])
    );
}

#[sqlx::test]
async fn demo_templates_are_seeded(db: PgPool) {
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
        Req::new(Method::GET, "/templates")
            .token(&token)
            .org(zenvora_api::seed::DEMO_ORG_ID),
    )
    .await
    .body;
    assert_eq!(list.as_array().unwrap().len(), 8);
    // Agents read approved templates for the inbox, but not the template list.
    let agent = login(&app, "sofia@zenvora-demo.com", "demo-password-1")
        .await
        .body["accessToken"]
        .as_str()
        .unwrap()
        .to_owned();
    let approved = call(
        &app,
        Req::new(Method::GET, "/templates/approved")
            .token(&agent)
            .org(zenvora_api::seed::DEMO_ORG_ID),
    )
    .await;
    assert_eq!(approved.status, StatusCode::OK);
    assert!(approved
        .body
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["status"] == "approved" && t["category"] != "authentication"));
    assert_eq!(
        call(
            &app,
            Req::new(Method::GET, "/templates")
                .token(&agent)
                .org(zenvora_api::seed::DEMO_ORG_ID)
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
}
