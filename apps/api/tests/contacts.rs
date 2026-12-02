//! Contacts, tags, custom fields, saved lists, consent, masking, CSV jobs.

mod support;

use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::PgPool;
use support::*;
use uuid::Uuid;

fn contact(name: &str, phone: &str) -> Value {
    json!({ "name": name, "phone": phone, "email": "", "tagIds": [], "fields": {}, "consent": "opted_in", "consentSource": "" })
}

async fn post(app: &axum::Router, m: &Member, org: Uuid, path: &str, body: Value) -> Res {
    call(
        app,
        Req::new(Method::POST, path)
            .token(&m.token)
            .org(org)
            .json(body),
    )
    .await
}

async fn snapshot(app: &axum::Router, m: &Member, org: Uuid) -> Value {
    call(
        app,
        Req::new(Method::GET, "/contacts").token(&m.token).org(org),
    )
    .await
    .body
}

#[sqlx::test]
async fn create_update_consent_and_messages(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let o = a.org_id;

    let r = post(
        &app,
        &a.owner,
        o,
        "/contacts",
        contact("  Asha Rao ", "+91 98765 43210"),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    assert_eq!(r.body["phone"], "+919876543210");
    assert_eq!(r.body["name"], "Asha Rao");
    assert_eq!(r.body["consentSource"], "Added manually");
    assert!(r.body["consentAt"].is_string());
    let id = r.body["id"].as_str().unwrap().to_owned();

    let cases = [
        (contact(" ", "+919800000001"), "Name is required."),
        (
            contact("X", "98765"),
            "Enter the phone number with country code, like +91 98765 43210.",
        ),
        (
            contact("X", "+91-98765-43210"),
            "A contact with this phone number already exists: Asha Rao.",
        ),
        (
            json!({"name": "X", "phone": "+919800000001", "email": "nope", "consent": "unknown"}),
            "Enter a valid email address.",
        ),
    ];
    for (body, message) in cases {
        assert_eq!(
            post(&app, &a.owner, o, "/contacts", body).await.message(),
            message
        );
    }

    // Changing consent records when and why; opting out stamps the time.
    let mut body = contact("Asha Rao", "+919876543210");
    body["consent"] = json!("opted_out");
    body["email"] = json!(" ASHA@Example.com ");
    let r = call(
        &app,
        Req::new(Method::PUT, format!("/contacts/{id}"))
            .token(&a.owner.token)
            .org(o)
            .json(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let c = call(
        &app,
        Req::new(Method::GET, format!("/contacts/{id}"))
            .token(&a.owner.token)
            .org(o),
    )
    .await
    .body;
    assert_eq!(c["contact"]["consent"], "opted_out");
    assert_eq!(c["contact"]["consentSource"], "Updated manually");
    assert_eq!(c["contact"]["email"], "asha@example.com");
    assert!(c["contact"]["optedOutAt"].is_string());

    let audit = call(
        &app,
        Req::new(Method::GET, "/audit-logs?resource=contacts")
            .token(&a.owner.token)
            .org(o),
    )
    .await
    .body;
    assert_eq!(
        audit[0]["action"],
        "changed consent for Asha Rao to opted out"
    );
    assert_eq!(audit[1]["action"], "added contact Asha Rao");

    let missing = call(
        &app,
        Req::new(Method::GET, format!("/contacts/{}", Uuid::new_v4()))
            .token(&a.owner.token)
            .org(o),
    )
    .await;
    assert_eq!(
        (missing.status, missing.message()),
        (StatusCode::NOT_FOUND, "Contact not found.")
    );
}

#[sqlx::test]
async fn agents_see_masked_phones_when_enabled(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    add_member(&db, a.org_id, "agent@acme.example", "agent", "active").await;
    let agent = login_member(&app, &db, "agent@acme.example").await;
    let c = post(
        &app,
        &a.owner,
        a.org_id,
        "/contacts",
        contact("Asha", "+919876543210"),
    )
    .await;

    assert_eq!(
        snapshot(&app, &agent, a.org_id).await["contacts"][0]["phone"],
        "+919876543210"
    );
    sqlx::query("UPDATE organizations SET mask_phones_for_agents = true")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        snapshot(&app, &agent, a.org_id).await["contacts"][0]["phone"],
        "•••••••••210"
    );
    let id = c.body["id"].as_str().unwrap();
    let detail = call(
        &app,
        Req::new(Method::GET, format!("/contacts/{id}"))
            .token(&agent.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(detail.body["contact"]["phone"], "•••••••••210");
    // Owners still see the number.
    assert_eq!(
        snapshot(&app, &a.owner, a.org_id).await["contacts"][0]["phone"],
        "+919876543210"
    );
}

#[sqlx::test]
async fn tags_fields_and_lists(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let o = a.org_id;

    let vip = post(&app, &a.owner, o, "/tags", json!({"name": "VIP"})).await;
    assert_eq!(vip.status, StatusCode::CREATED);
    assert_eq!(
        post(&app, &a.owner, o, "/tags", json!({"name": " vip "}))
            .await
            .message(),
        "A tag with this name already exists."
    );
    assert_eq!(
        post(&app, &a.owner, o, "/tags", json!({"name": ""}))
            .await
            .message(),
        "Enter a tag name."
    );
    let vip_id = vip.body["id"].as_str().unwrap().to_owned();

    let f = post(
        &app,
        &a.owner,
        o,
        "/custom-fields",
        json!({"label": "Order count", "type": "number"}),
    )
    .await;
    assert_eq!(f.body["key"], "order_count");
    assert_eq!(
        post(
            &app,
            &a.owner,
            o,
            "/custom-fields",
            json!({"label": "First name", "type": "text"})
        )
        .await
        .message(),
        "\"First name\" is built in. Choose another attribute name."
    );
    assert_eq!(
        post(
            &app,
            &a.owner,
            o,
            "/custom-fields",
            json!({"label": "order count", "type": "text"})
        )
        .await
        .message(),
        "A field with this name already exists."
    );

    // Saved lists validate with the shared rules.
    let bad = post(&app, &a.owner, o, "/segments", json!({"name": "Big", "groups": [[{"attribute": "field.order_count", "operator": "gt", "value": "ten"}]]})).await;
    assert_eq!(bad.message(), "Order count needs a number.");
    let ok = post(&app, &a.owner, o, "/segments", json!({"name": "VIPs", "description": "", "groups": [[{"attribute": "tag", "operator": "equals", "value": vip_id}]]})).await;
    assert_eq!(ok.status, StatusCode::CREATED, "{}", ok.body);

    // In use: the tag can't be deleted while the list needs it.
    let del = call(
        &app,
        Req::new(Method::DELETE, format!("/tags/{vip_id}"))
            .token(&a.owner.token)
            .org(o),
    )
    .await;
    assert_eq!(del.status, StatusCode::CONFLICT);
    assert_eq!(
        del.message(),
        "The tag \"VIP\" is used by saved list \"VIPs\". Change that first."
    );
    let list_id = snapshot(&app, &a.owner, o).await["segments"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    call(
        &app,
        Req::new(Method::DELETE, format!("/segments/{list_id}"))
            .token(&a.owner.token)
            .org(o),
    )
    .await;
    let del = call(
        &app,
        Req::new(Method::DELETE, format!("/tags/{vip_id}"))
            .token(&a.owner.token)
            .org(o),
    )
    .await;
    assert_eq!(del.status, StatusCode::NO_CONTENT);

    // Tagging, then opting out.
    let c = post(
        &app,
        &a.owner,
        o,
        "/contacts",
        contact("Ravi", "+919800000001"),
    )
    .await;
    let cid = c.body["id"].as_str().unwrap().to_owned();
    let tag = post(&app, &a.owner, o, "/tags", json!({"name": "Lead"}))
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = post(
        &app,
        &a.owner,
        o,
        "/contacts/tag",
        json!({"ids": [cid], "tagId": tag}),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = post(
        &app,
        &a.owner,
        o,
        &format!("/contacts/{cid}/opt-out"),
        json!({}),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let snap = snapshot(&app, &a.owner, o).await;
    assert_eq!(snap["contacts"][0]["tagIds"][0], tag);
    assert_eq!(snap["contacts"][0]["consent"], "opted_out");
    assert_eq!(snap["contacts"][0]["consentSource"], "Opted out manually");
    assert_eq!(snap["limits"]["tags"], 50);
    assert_eq!(snap["csvExport"], "full");
}

#[sqlx::test]
async fn tag_quota_holds_under_concurrency(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    set_plan(&db, a.org_id, "starter").await; // 10 tags
    let mut tasks = Vec::new();
    for i in 0..16 {
        let (app, owner, org) = (app.clone(), a.owner.clone(), a.org_id);
        tasks.push(tokio::spawn(async move {
            post(&app, &owner, org, "/tags", json!({"name": format!("t{i}")}))
                .await
                .status
        }));
    }
    let mut created = 0;
    for t in tasks {
        if t.await.unwrap() == StatusCode::CREATED {
            created += 1;
        }
    }
    assert_eq!(created, 10);
}

#[sqlx::test]
async fn csv_import_and_export_jobs(db: PgPool) {
    let (app, state, _f) = harness(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let o = a.org_id;
    post(
        &app,
        &a.owner,
        o,
        "/contacts",
        contact("Existing", "+919800000009"),
    )
    .await;

    let csv = "Name,Phone,Email,Tags\nAsha,+91 98000 00001,asha@x.co,VIP;New\n,+919800000002,,\nRavi,98000,,\nDup,+919800000001,,\nOld,+919800000009,,\nMeera,+919800000003,bad-email,\n";
    let preview = post(
        &app,
        &a.owner,
        o,
        "/contacts/import/preview",
        json!({"text": csv}),
    )
    .await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    let problems: Vec<Value> = preview
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["problem"].clone())
        .collect();
    assert_eq!(
        problems,
        vec![
            Value::Null,
            json!("Missing name"),
            json!("Phone needs a country code (e.g. +91…)"),
            json!("Duplicate phone in this file"),
            json!("Already a contact (skipped)"),
            json!("Invalid email"),
        ]
    );
    assert_eq!(preview.body[0]["tags"], json!(["VIP", "New"]));
    assert_eq!(preview.body[0]["line"], 2);

    // The browser could lie about problems; the server re-checks every row.
    let mut rows = preview.body.clone();
    for r in rows.as_array_mut().unwrap() {
        r["problem"] = Value::Null;
    }
    let start = post(
        &app,
        &a.owner,
        o,
        "/contacts/imports",
        json!({"rows": rows, "consentSource": "Event sign-up", "fileBytes": 4096}),
    )
    .await;
    assert_eq!(start.status, StatusCode::ACCEPTED, "{}", start.body);
    let run = start.body["id"].as_str().unwrap().to_owned();
    drain(&state).await;
    let status = call(
        &app,
        Req::new(Method::GET, format!("/contacts/imports/{run}"))
            .token(&a.owner.token)
            .org(o),
    )
    .await
    .body;
    assert_eq!(status["status"], "done");
    assert_eq!(
        (status["created"].as_i64(), status["skipped"].as_i64()),
        (Some(1), Some(5))
    );
    let snap = snapshot(&app, &a.owner, o).await;
    assert_eq!(snap["contacts"].as_array().unwrap().len(), 2);
    assert_eq!(
        snap["tags"].as_array().unwrap().len(),
        2,
        "VIP and New created"
    );
    let storage: i64 =
        sqlx::query_scalar("SELECT storage_used_bytes FROM organizations WHERE id = $1")
            .bind(o)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(storage, 4096);

    // Export: Starter is limited to 100 rows; here everything fits.
    let ids: Vec<Value> = snap["contacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].clone())
        .collect();
    let start = post(
        &app,
        &a.owner,
        o,
        "/contacts/exports",
        json!({"contactIds": ids}),
    )
    .await;
    let run = start.body["id"].as_str().unwrap().to_owned();
    drain(&state).await;
    let done = call(
        &app,
        Req::new(Method::GET, format!("/contacts/exports/{run}"))
            .token(&a.owner.token)
            .org(o),
    )
    .await
    .body;
    assert_eq!(done["status"], "done");
    assert_eq!(done["truncated"], false);
    let csv = done["csv"].as_str().unwrap();
    assert!(
        csv.starts_with(
            "name,phone,email,tags,consent,consent_source,consent_at,opted_out_at,created_at\r\n"
        ),
        "{csv}"
    );
    assert!(
        csv.contains("Asha,'+919800000001,asha@x.co,VIP;New,opted_in,Event sign-up,"),
        "{csv}"
    );

    let audit = call(
        &app,
        Req::new(Method::GET, "/audit-logs?resource=contacts")
            .token(&a.owner.token)
            .org(o),
    )
    .await
    .body;
    assert_eq!(audit[0]["action"], "exported 2 contacts to CSV");
    assert_eq!(audit[1]["action"], "imported 1 contacts from CSV");
}

#[sqlx::test]
async fn limited_exports_stop_at_100_rows(db: PgPool) {
    let (app, state, _f) = harness(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    set_plan(&db, a.org_id, "starter").await;
    let mut ids = Vec::new();
    for i in 0..105 {
        let id: Uuid = sqlx::query_scalar("INSERT INTO contacts (organization_id, name, phone, consent) VALUES ($1, $2, $3, 'opted_in') RETURNING id")
            .bind(a.org_id)
            .bind(format!("C{i}"))
            .bind(format!("+9198000{i:05}"))
            .fetch_one(&db)
            .await
            .unwrap();
        ids.push(id);
    }
    let start = post(
        &app,
        &a.owner,
        a.org_id,
        "/contacts/exports",
        json!({"contactIds": ids}),
    )
    .await;
    let run = start.body["id"].as_str().unwrap().to_owned();
    drain(&state).await;
    let done = call(
        &app,
        Req::new(Method::GET, format!("/contacts/exports/{run}"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await
    .body;
    assert_eq!(done["truncated"], true);
    assert_eq!(done["csv"].as_str().unwrap().lines().count(), 101);
}

#[sqlx::test]
async fn other_businesses_contacts_are_unreachable(db: PgPool) {
    let (app, state, _f) = harness(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let b = register(&app, &db, "owner@beta.example", "Beta").await;
    let ca = post(
        &app,
        &a.owner,
        a.org_id,
        "/contacts",
        contact("Secret", "+919800000001"),
    )
    .await
    .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let tag_a = post(&app, &a.owner, a.org_id, "/tags", json!({"name": "A-only"}))
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let bt = &b.owner;
    let bo = b.org_id;
    assert_eq!(
        call(
            &app,
            Req::new(Method::GET, format!("/contacts/{ca}"))
                .token(&bt.token)
                .org(bo)
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(
            &app,
            Req::new(Method::PUT, format!("/contacts/{ca}"))
                .token(&bt.token)
                .org(bo)
                .json(contact("Hacked", "+919800000002"))
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        post(&app, bt, bo, &format!("/contacts/{ca}/opt-out"), json!({}))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    post(&app, bt, bo, "/contacts/delete", json!({"ids": [ca]})).await;
    // B can't attach A's tag to its own contacts, nor export A's contacts.
    let cb = post(&app, bt, bo, "/contacts", contact("Mine", "+919800000003"))
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        post(
            &app,
            bt,
            bo,
            "/contacts/tag",
            json!({"ids": [cb], "tagId": tag_a})
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut with_foreign_tag = contact("Mine", "+919800000003");
    with_foreign_tag["tagIds"] = json!([tag_a]);
    assert_eq!(
        call(
            &app,
            Req::new(Method::PUT, format!("/contacts/{cb}"))
                .token(&bt.token)
                .org(bo)
                .json(with_foreign_tag)
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let run = post(
        &app,
        bt,
        bo,
        "/contacts/exports",
        json!({"contactIds": [ca]}),
    )
    .await
    .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    drain(&state).await;
    let done = call(
        &app,
        Req::new(Method::GET, format!("/contacts/exports/{run}"))
            .token(&bt.token)
            .org(bo),
    )
    .await
    .body;
    assert!(!done["csv"].as_str().unwrap().contains("Secret"));
    // A's export run is not visible to B either.
    assert_eq!(
        call(
            &app,
            Req::new(Method::GET, format!("/contacts/exports/{run}"))
                .token(&a.owner.token)
                .org(a.org_id)
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );

    let still: String = sqlx::query_scalar("SELECT name FROM contacts WHERE id = $1::uuid")
        .bind(&ca)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(still, "Secret");
}

#[sqlx::test]
async fn demo_contacts_are_seeded(db: PgPool) {
    zenvora_api::seed::seed_demo(&db, "demo-password-1")
        .await
        .unwrap();
    let app = app(db.clone());
    let owner = login(&app, "taylor@zenvora-demo.com", "demo-password-1").await;
    let token = owner.body["accessToken"].as_str().unwrap();
    let snap = call(
        &app,
        Req::new(Method::GET, "/contacts")
            .token(token)
            .org(zenvora_api::seed::DEMO_ORG_ID),
    )
    .await
    .body;
    assert_eq!(snap["contacts"].as_array().unwrap().len(), 42);
    assert_eq!(snap["customFields"].as_array().unwrap().len(), 3);
    assert_eq!(snap["segments"].as_array().unwrap().len(), 2);
}
