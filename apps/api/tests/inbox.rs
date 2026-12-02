//! Team Inbox: visibility, the 24-hour window, sending through Meta, notes and
//! mentions, assignment, ratings, settings, masking, receipts, saved replies.

mod support;

use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::PgPool;
use support::*;
use uuid::Uuid;
use zenvora_api::integrations::meta::OutboundMessage;
use zenvora_api::state::{AppState, Fakes};

struct World {
    app: axum::Router,
    state: AppState,
    fakes: Fakes,
    biz: Business,
    agent: Member,
    agent2: Member,
    db: PgPool,
}

async fn world(db: &PgPool) -> World {
    let (app, state, fakes) = harness(db.clone());
    let biz = register(&app, db, "owner@acme.example", "Acme").await;
    call(
        &app,
        Req::new(Method::POST, "/whatsapp-accounts/connect")
            .token(&biz.owner.token)
            .org(biz.org_id)
            .json(json!({
                "businessName": "Acme", "displayName": "Acme", "phoneNumber": "+91 98000 00001"
            })),
    )
    .await;
    add_member(db, biz.org_id, "sofia@acme.example", "agent", "active").await;
    add_member(db, biz.org_id, "dev@acme.example", "agent", "active").await;
    let agent = login_member(&app, db, "sofia@acme.example").await;
    let agent2 = login_member(&app, db, "dev@acme.example").await;
    World {
        app,
        state,
        fakes,
        biz,
        agent,
        agent2,
        db: db.clone(),
    }
}

/// A conversation with one customer message `ago_minutes` ago.
async fn conversation(
    w: &World,
    name: &str,
    phone: &str,
    assignee: Option<Uuid>,
    ago_minutes: i64,
    consent: &str,
) -> String {
    let contact: Uuid = sqlx::query_scalar("INSERT INTO contacts (organization_id, name, phone, consent) VALUES ($1, $2, $3, $4) RETURNING id")
        .bind(w.biz.org_id)
        .bind(name)
        .bind(phone)
        .bind(consent)
        .fetch_one(&w.db)
        .await
        .unwrap();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO conversations (organization_id, contact_id, account_id, assignee_member_id, last_message_at,
                                    last_message_preview, last_customer_message_at, unread)
         SELECT $1, $2, (SELECT id FROM whatsapp_accounts LIMIT 1), $3, now() - make_interval(mins => $4::int), 'Hello?',
                now() - make_interval(mins => $4::int), 1
         RETURNING id",
    )
    .bind(w.biz.org_id)
    .bind(contact)
    .bind(assignee)
    .bind(ago_minutes as i32)
    .fetch_one(&w.db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO messages (organization_id, conversation_id, direction, text, at) VALUES ($1, $2, 'in', 'Hello?', now() - make_interval(mins => $3::int))")
        .bind(w.biz.org_id)
        .bind(id)
        .bind(ago_minutes as i32)
        .execute(&w.db)
        .await
        .unwrap();
    id.to_string()
}

fn req(m: &Member, org: Uuid, method: Method, path: impl Into<String>) -> Req {
    Req::new(method, path).token(&m.token).org(org)
}

#[sqlx::test]
async fn agents_see_their_own_and_unassigned(db: PgPool) {
    let w = world(&db).await;
    let o = w.biz.org_id;
    let mine = conversation(
        &w,
        "Mine",
        "+919800000101",
        Some(w.agent.member_id),
        5,
        "opted_in",
    )
    .await;
    let theirs = conversation(
        &w,
        "Theirs",
        "+919800000102",
        Some(w.agent2.member_id),
        5,
        "opted_in",
    )
    .await;
    let open = conversation(&w, "Open", "+919800000103", None, 5, "opted_in").await;

    let list = call(&w.app, req(&w.agent, o, Method::GET, "/conversations"))
        .await
        .body;
    let ids: Vec<&str> = list["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert!(
        ids.contains(&mine.as_str())
            && ids.contains(&open.as_str())
            && !ids.contains(&theirs.as_str())
    );
    assert_eq!(list["labels"].as_array().unwrap().len(), 6);
    assert_eq!(list["settings"]["replyTargetMinutes"], 30);
    let r = call(
        &w.app,
        req(&w.agent, o, Method::GET, format!("/conversations/{theirs}")),
    )
    .await;
    assert_eq!(
        (r.status, r.message()),
        (StatusCode::NOT_FOUND, "Conversation not found.")
    );
    let owner_view = call(&w.app, req(&w.biz.owner, o, Method::GET, "/conversations"))
        .await
        .body;
    assert_eq!(owner_view["conversations"].as_array().unwrap().len(), 3);

    // Opening a thread clears unread; masking hides numbers from agents.
    let t = call(
        &w.app,
        req(&w.agent, o, Method::GET, format!("/conversations/{mine}")),
    )
    .await
    .body;
    assert_eq!(t["conversation"]["unread"], 0);
    assert_eq!(t["windowOpen"], true);
    assert_eq!(t["contact"]["phone"], "+919800000101");
    call(
        &w.app,
        req(&w.biz.owner, o, Method::PATCH, "/inbox/settings")
            .json(json!({"maskPhonesForAgents": true})),
    )
    .await;
    let list = call(&w.app, req(&w.agent, o, Method::GET, "/conversations"))
        .await
        .body;
    assert!(list["conversations"][0]["contactPhone"]
        .as_str()
        .unwrap()
        .contains('•'));

    // Agents may claim an unassigned chat but not reassign.
    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{open}/assign"),
        )
        .json(json!({"memberId": w.agent2.member_id})),
    )
    .await;
    assert_eq!(r.message(), "Only admins can reassign conversations.");
    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{open}/assign"),
        )
        .json(json!({"memberId": w.agent.member_id})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn replies_follow_the_24_hour_window(db: PgPool) {
    let w = world(&db).await;
    let o = w.biz.org_id;
    let fresh = conversation(&w, "Fresh", "+919800000201", None, 10, "opted_in").await;
    let stale = conversation(&w, "Stale", "+919800000202", None, 25 * 60, "opted_out").await;

    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{fresh}/reply"),
        )
        .json(json!({"text": "  "})),
    )
    .await;
    assert_eq!(r.message(), "Type a message first.");
    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{fresh}/reply"),
        )
        .json(json!({"text": "Sure, on it!"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    assert_eq!(
        w.fakes.meta.sends()[0],
        (
            "+919800000201".to_owned(),
            OutboundMessage::Text {
                body: "Sure, on it!".into()
            }
        )
    );
    let t = call(
        &w.app,
        req(&w.agent, o, Method::GET, format!("/conversations/{fresh}")),
    )
    .await
    .body;
    let last = t["messages"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(
        (
            last["direction"].as_str(),
            last["status"].as_str(),
            last["author"].as_str()
        ),
        (Some("out"), Some("sent"), Some("User sofia@acme.example"))
    );
    assert_eq!(
        t["conversation"]["assigneeId"],
        w.agent.member_id.to_string(),
        "replying claims the chat"
    );
    let frt = t["conversation"]["firstResponseMs"].as_i64().unwrap();
    assert!((9 * 60_000..=11 * 60_000).contains(&frt), "{frt}");
    assert!(t["waitingSince"].is_null());

    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{stale}/reply"),
        )
        .json(json!({"text": "Hi"})),
    )
    .await;
    assert_eq!(
        r.message(),
        "The 24-hour customer service window has closed. Send an approved template instead."
    );

    // Outside the window: approved templates only, and marketing needs opt-in.
    let tpl: Uuid = sqlx::query_scalar("INSERT INTO message_templates (organization_id, name, language, category, header_format, body, variables, status) VALUES ($1, 'promo', 'en', 'marketing', 'none', 'Hi {{1}}, new offers are here for you today.', '[{\"index\":1,\"label\":\"Name\",\"source\":\"contact.name\",\"sample\":\"there\"}]', 'approved') RETURNING id")
        .bind(o).fetch_one(&db).await.unwrap();
    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{stale}/template"),
        )
        .json(json!({"templateId": tpl})),
    )
    .await;
    assert_eq!(
        r.message(),
        "This contact hasn't opted in to marketing messages."
    );
    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{fresh}/template"),
        )
        .json(json!({"templateId": tpl})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let t = call(
        &w.app,
        req(&w.agent, o, Method::GET, format!("/conversations/{fresh}")),
    )
    .await
    .body;
    assert_eq!(
        t["messages"].as_array().unwrap().last().unwrap()["text"],
        "Hi Fresh, new offers are here for you today."
    );

    // Blocking.
    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{fresh}/block"),
        )
        .json(json!({"blocked": true})),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "agents lack inbox:all");
    call(
        &w.app,
        req(
            &w.biz.owner,
            o,
            Method::POST,
            format!("/conversations/{fresh}/block"),
        )
        .json(json!({"blocked": true})),
    )
    .await;
    let r = call(
        &w.app,
        req(
            &w.biz.owner,
            o,
            Method::POST,
            format!("/conversations/{fresh}/reply"),
        )
        .json(json!({"text": "x"})),
    )
    .await;
    assert_eq!(
        r.message(),
        "This contact is blocked. Unblock them to reply."
    );

    sqlx::query("UPDATE subscriptions SET status = 'expired'")
        .execute(&db)
        .await
        .unwrap();
    let r = call(
        &w.app,
        req(
            &w.biz.owner,
            o,
            Method::POST,
            format!("/conversations/{stale}/reply"),
        )
        .json(json!({"text": "x"})),
    )
    .await;
    assert_eq!(
        r.message(),
        "Your subscription is expired. Sending is paused until it's active again."
    );
}

#[sqlx::test]
async fn notes_mentions_ratings_and_settings(db: PgPool) {
    let w = world(&db).await;
    let o = w.biz.org_id;
    let c = conversation(
        &w,
        "Asha",
        "+919800000301",
        Some(w.agent.member_id),
        3,
        "opted_in",
    )
    .await;
    sqlx::query("UPDATE users SET name = 'Dev Patel' WHERE email = 'dev@acme.example'")
        .execute(&db)
        .await
        .unwrap();
    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{c}/notes"),
        )
        .json(json!({"text": "Can @dev take this?"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let t = call(
        &w.app,
        req(&w.agent, o, Method::GET, format!("/conversations/{c}")),
    )
    .await
    .body;
    assert_eq!(t["notes"][0]["mentions"][0], w.agent2.member_id.to_string());
    let mine = call(
        &w.app,
        req(&w.agent, o, Method::GET, "/conversations/notes/mine"),
    )
    .await
    .body;
    assert_eq!(mine[0]["contactName"], "Asha");
    let fav = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{c}/favorite"),
        ),
    )
    .await
    .body;
    assert_eq!(fav["favorite"], true);

    // Settings validation and audit.
    let bad = call(
        &w.app,
        req(&w.biz.owner, o, Method::PATCH, "/inbox/settings")
            .json(json!({"replyTargetMinutes": 2.5})),
    )
    .await;
    assert_eq!(
        bad.message(),
        "The reply target must be a whole number of minutes, from 1 to 10080 (7 days)."
    );
    let ok = call(
        &w.app,
        req(&w.biz.owner, o, Method::PATCH, "/inbox/settings")
            .json(json!({"ratingEnabled": true, "replyTargetMinutes": null})),
    )
    .await;
    assert_eq!(ok.body["replyTargetMinutes"], Value::Null);
    let audit = call(
        &w.app,
        req(&w.biz.owner, o, Method::GET, "/audit-logs?resource=inbox"),
    )
    .await
    .body;
    let actions: Vec<&str> = audit
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["action"].as_str().unwrap())
        .collect();
    assert!(
        actions.contains(&"turned off the reply target")
            && actions.contains(&"turned on satisfaction ratings")
    );

    // Resolving asks for a rating (window open), credited to the assignee.
    let r = call(
        &w.app,
        req(
            &w.agent,
            o,
            Method::POST,
            format!("/conversations/{c}/status"),
        )
        .json(json!({"status": "resolved"})),
    )
    .await;
    assert_eq!(r.body, json!({"sent": true, "reason": null}));
    let r = call(
        &w.app,
        req(
            &w.biz.owner,
            o,
            Method::POST,
            format!("/conversations/{c}/status"),
        )
        .json(json!({"status": "open"})),
    )
    .await;
    assert_eq!(r.body, Value::Null);
    let r = call(
        &w.app,
        req(
            &w.biz.owner,
            o,
            Method::POST,
            format!("/conversations/{c}/status"),
        )
        .json(json!({"status": "resolved"})),
    )
    .await;
    assert_eq!(
        r.body["reason"],
        "this contact was already asked in the last 24 hours."
    );
    let r = call(
        &w.app,
        req(
            &w.biz.owner,
            o,
            Method::POST,
            format!("/conversations/{c}/rating"),
        )
        .json(json!({"score": 6})),
    )
    .await;
    assert_eq!(r.message(), "Ratings go from 1 to 5.");
    let r = call(
        &w.app,
        req(
            &w.biz.owner,
            o,
            Method::POST,
            format!("/conversations/{c}/rating"),
        )
        .json(json!({"score": 5})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(
        &w.app,
        req(
            &w.biz.owner,
            o,
            Method::POST,
            format!("/conversations/{c}/rating"),
        )
        .json(json!({"score": 5})),
    )
    .await;
    assert_eq!(
        r.message(),
        "There's no rating request waiting for an answer."
    );

    // Workload: agents get only their own row.
    let mine = call(&w.app, req(&w.agent, o, Method::GET, "/inbox/workload"))
        .await
        .body;
    assert_eq!(mine.as_array().unwrap().len(), 1);
    assert_eq!(mine[0]["avgRating"], 5.0);
    assert_eq!(mine[0]["resolved"], 1);
    let all = call(&w.app, req(&w.biz.owner, o, Method::GET, "/inbox/workload"))
        .await
        .body;
    assert_eq!(all.as_array().unwrap().len(), 3);
}

#[sqlx::test]
async fn delivery_receipts_move_forward_only(db: PgPool) {
    let w = world(&db).await;
    let c = conversation(&w, "Asha", "+919800000401", None, 3, "opted_in").await;
    call(
        &w.app,
        req(
            &w.agent,
            w.biz.org_id,
            Method::POST,
            format!("/conversations/{c}/reply"),
        )
        .json(json!({"text": "Hi"})),
    )
    .await;
    let wamid: String =
        sqlx::query_scalar("SELECT provider_message_id FROM messages WHERE direction = 'out'")
            .fetch_one(&db)
            .await
            .unwrap();
    let org = {
        // Re-use the webhook path end to end.
        let pnid: String = sqlx::query_scalar("SELECT phone_number_id FROM whatsapp_accounts")
            .fetch_one(&db)
            .await
            .unwrap();
        zenvora_api::tenancy::resolve_phone_number_id(&db, &pnid)
            .await
            .unwrap()
            .unwrap()
    };
    for (st, ts) in [("read", 10), ("delivered", 5), ("failed", 20)] {
        let ev = zenvora_api::webhooks::meta::MetaEvent::Status {
            phone_number_id: String::new(),
            wamid: wamid.clone(),
            status: st.into(),
            timestamp: ts,
            recipient: String::new(),
            error_code: None,
            error_title: None,
        };
        zenvora_api::delivery::apply_status(&w.state, &org, &ev)
            .await
            .unwrap();
    }
    let status: String = sqlx::query_scalar("SELECT status FROM messages WHERE direction = 'out'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(status, "read");
    let _ = &w.fakes;
}

#[sqlx::test]
async fn saved_replies(db: PgPool) {
    let w = world(&db).await;
    let o = w.biz.org_id;
    let post = |body: Value| req(&w.biz.owner, o, Method::POST, "/saved-replies").json(body);
    let bad = call(
        &w.app,
        post(json!({"shortcut": "Hi There", "title": "x", "text": "y"})),
    )
    .await;
    assert_eq!(
        bad.message(),
        "Shortcuts use lowercase letters, numbers and dashes (up to 24)."
    );
    let ok = call(&w.app, post(json!({"shortcut": "/Price", "title": "Price list", "text": "Hi {first_name}, here are our prices."}))).await;
    assert_eq!(ok.status, StatusCode::CREATED);
    let dup = call(
        &w.app,
        post(json!({"shortcut": "price", "title": "x", "text": "y"})),
    )
    .await;
    assert_eq!(
        dup.message(),
        "\"/price\" is already used by another reply."
    );
    let r = call(
        &w.app,
        req(&w.agent, o, Method::POST, "/saved-replies")
            .json(json!({"shortcut": "x", "title": "x", "text": "y"})),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "agents read but don't manage"
    );
    let list = call(&w.app, req(&w.agent, o, Method::GET, "/saved-replies"))
        .await
        .body;
    assert_eq!(list[0]["shortcut"], "price");
    let id = list[0]["id"].as_str().unwrap();
    let del = call(
        &w.app,
        req(
            &w.biz.owner,
            o,
            Method::DELETE,
            format!("/saved-replies/{id}"),
        ),
    )
    .await;
    assert_eq!(del.status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn other_businesses_conversations_are_unreachable(db: PgPool) {
    let w = world(&db).await;
    let c = conversation(&w, "Secret", "+919800000501", None, 3, "opted_in").await;
    let b = register(&w.app, &db, "owner@beta.example", "Beta").await;
    for (method, path, body) in [
        (Method::GET, format!("/conversations/{c}"), None),
        (
            Method::POST,
            format!("/conversations/{c}/reply"),
            Some(json!({"text": "hi"})),
        ),
        (
            Method::POST,
            format!("/conversations/{c}/notes"),
            Some(json!({"text": "hi"})),
        ),
        (
            Method::POST,
            format!("/conversations/{c}/assign"),
            Some(json!({"memberId": null})),
        ),
    ] {
        let mut r = Req::new(method, path).token(&b.owner.token).org(b.org_id);
        if let Some(body) = body {
            r = r.json(body);
        }
        assert_eq!(call(&w.app, r).await.status, StatusCode::NOT_FOUND);
    }
    assert!(w.fakes.meta.sends().is_empty());
}

#[sqlx::test]
async fn demo_inbox_is_seeded(db: PgPool) {
    zenvora_api::seed::seed_demo(&db, "demo-password-1")
        .await
        .unwrap();
    let app = app(db.clone());
    let token = login(&app, "sofia@zenvora-demo.com", "demo-password-1")
        .await
        .body["accessToken"]
        .as_str()
        .unwrap()
        .to_owned();
    let o = zenvora_api::seed::DEMO_ORG_ID;
    let list = call(
        &app,
        Req::new(Method::GET, "/conversations").token(&token).org(o),
    )
    .await
    .body;
    assert!(!list["conversations"].as_array().unwrap().is_empty());
    let replies = call(
        &app,
        Req::new(Method::GET, "/saved-replies").token(&token).org(o),
    )
    .await
    .body;
    assert_eq!(replies.as_array().unwrap().len(), 4);
}
