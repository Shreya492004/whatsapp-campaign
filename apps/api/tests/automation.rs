//! Automation, chatbots, routing, sequences and the inbound pipeline.

mod support;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{json, Value};
use sqlx::PgPool;
use support::*;
use tower::ServiceExt;
use uuid::Uuid;
use zenvora_api::integrations::meta::OutboundMessage;
use zenvora_api::state::{AppState, Fakes};
use zenvora_api::webhooks::meta::sign;

struct World {
    app: axum::Router,
    state: AppState,
    fakes: Fakes,
    biz: Business,
    db: PgPool,
    pnid: String,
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
    let pnid: String = sqlx::query_scalar(
        "SELECT phone_number_id FROM whatsapp_accounts WHERE organization_id = $1",
    )
    .bind(biz.org_id)
    .fetch_one(db)
    .await
    .unwrap();
    World {
        app,
        state,
        fakes,
        biz,
        db: db.clone(),
        pnid,
    }
}

impl World {
    fn owner(&self, method: Method, path: impl Into<String>) -> Req {
        Req::new(method, path)
            .token(&self.biz.owner.token)
            .org(self.biz.org_id)
    }

    /// Posts a signed customer message (no draining).
    async fn post_inbound(&self, from: &str, wamid: &str, text: &str) {
        let body = json!({ "object": "whatsapp_business_account", "entry": [{ "id": "W", "changes": [{ "field": "messages", "value": {
            "metadata": { "phone_number_id": self.pnid },
            "contacts": [{ "wa_id": from, "profile": { "name": "Riya" } }],
            "messages": [{ "from": from, "id": wamid, "timestamp": "1700000000", "type": "text", "text": { "body": text } }] } }] }] });
        let raw = serde_json::to_vec(&body).unwrap();
        let res = self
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
    }

    async fn inbound(&self, from: &str, wamid: &str, text: &str) {
        self.post_inbound(from, wamid, text).await;
        drain(&self.state).await;
    }

    /// Runs delayed jobs (default action, bot waits) now.
    async fn run_delayed(&self) {
        sqlx::query("UPDATE jobs SET run_at = now() WHERE status = 'queued'")
            .execute(&self.db)
            .await
            .unwrap();
        drain(&self.state).await;
    }

    fn texts(&self) -> Vec<String> {
        self.fakes
            .meta
            .sends()
            .into_iter()
            .filter_map(|(_, m)| match m {
                OutboundMessage::Text { body } => Some(body),
                _ => None,
            })
            .collect()
    }
}

#[sqlx::test]
async fn roles_and_workflow_quota(db: PgPool) {
    let w = world(&db).await;
    add_member(&db, w.biz.org_id, "sofia@acme.example", "agent", "active").await;
    add_member(&db, w.biz.org_id, "mo@acme.example", "marketer", "active").await;
    let agent = login_member(&w.app, &db, "sofia@acme.example").await;
    let marketer = login_member(&w.app, &db, "mo@acme.example").await;
    let wf = json!({ "name": "Hi", "type": "welcome", "config": { "message": "Welcome!" } });
    for m in [&agent, &marketer] {
        let r = call(
            &w.app,
            Req::new(Method::GET, "/automation")
                .token(&m.token)
                .org(w.biz.org_id),
        )
        .await;
        assert_error_shape(&r, StatusCode::FORBIDDEN, "automation view");
        let r = call(
            &w.app,
            Req::new(Method::POST, "/automation/workflows")
                .token(&m.token)
                .org(w.biz.org_id)
                .json(wf.clone()),
        )
        .await;
        assert_error_shape(&r, StatusCode::FORBIDDEN, "automation manage");
    }
    // A marketer manages sequences, an agent doesn't see them.
    let r = call(
        &w.app,
        Req::new(Method::GET, "/sequences")
            .token(&marketer.token)
            .org(w.biz.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = call(
        &w.app,
        Req::new(Method::GET, "/sequences")
            .token(&agent.token)
            .org(w.biz.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    let r = call(
        &w.app,
        w.owner(Method::POST, "/automation/workflows")
            .json(json!({ "name": " ", "type": "welcome", "config": {} })),
    )
    .await;
    assert_eq!(r.message(), "Give the workflow a name.");
    let r = call(
        &w.app,
        w.owner(Method::POST, "/automation/workflows")
            .json(json!({ "name": "x", "type": "welcome", "config": {} })),
    )
    .await;
    assert_eq!(r.message(), "Welcome message is required.");

    // Starter allows 1 workflow: two at once, exactly one wins.
    set_plan(&db, w.biz.org_id, "starter").await;
    let (a, b) = tokio::join!(
        call(
            &w.app,
            w.owner(Method::POST, "/automation/workflows")
                .json(wf.clone())
        ),
        call(
            &w.app,
            w.owner(Method::POST, "/automation/workflows")
                .json(wf.clone())
        ),
    );
    let mut codes = [a.status, b.status];
    codes.sort();
    assert_eq!(codes, [StatusCode::CREATED, StatusCode::FORBIDDEN]);
    let denied = if a.status == StatusCode::FORBIDDEN {
        a
    } else {
        b
    };
    assert_eq!(denied.code(), "quota_exceeded");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM workflows")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test]
async fn only_one_welcome_rule_and_reorder(db: PgPool) {
    let w = world(&db).await;
    set_plan(&db, w.biz.org_id, "pro").await;
    for name in ["A", "B"] {
        let r = call(
            &w.app,
            w.owner(Method::POST, "/automation/workflows")
                .json(json!({ "name": name, "type": "welcome", "config": { "message": "Hi" } })),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED);
    }
    let snap = call(&w.app, w.owner(Method::GET, "/automation")).await.body;
    let ids: Vec<String> = snap["workflows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap().to_owned())
        .collect();
    // New workflows start on: switching the second off then on again clashes with the first.
    call(
        &w.app,
        w.owner(
            Method::POST,
            format!("/automation/workflows/{}/enabled", ids[1]),
        )
        .json(json!({ "enabled": false })),
    )
    .await;
    let r = call(
        &w.app,
        w.owner(
            Method::POST,
            format!("/automation/workflows/{}/enabled", ids[1]),
        )
        .json(json!({ "enabled": true })),
    )
    .await;
    assert_eq!(
        r.message(),
        "Turn off \"A\" first. Only one welcome response can be active."
    );
    let r = call(
        &w.app,
        w.owner(Method::PUT, "/automation/workflows/order")
            .json(json!({ "ids": [ids[1]] })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = call(
        &w.app,
        w.owner(Method::PUT, "/automation/workflows/order")
            .json(json!({ "ids": [ids[1], ids[0]] })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let snap = call(&w.app, w.owner(Method::GET, "/automation")).await.body;
    assert_eq!(snap["workflows"][0]["name"], "B");
}

async fn keyword_action(w: &World, body: Value) -> Res {
    call(
        &w.app,
        w.owner(Method::POST, "/automation/keyword-actions")
            .json(body),
    )
    .await
}

#[sqlx::test]
async fn keyword_reply_runs_once_even_when_the_webhook_is_replayed(db: PgPool) {
    let w = world(&db).await;
    let r = keyword_action(&w, json!({ "keywords": ["Price"], "match": "contains", "reply": "Plans start at 499.", "savedReplyId": null, "chatbotId": null, "optOut": false })).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let r = keyword_action(&w, json!({ "keywords": ["price"], "match": "exact", "reply": "x", "savedReplyId": null, "chatbotId": null, "optOut": false })).await;
    assert_eq!(
        r.message(),
        "\"price\" is already used by another keyword action."
    );
    let r = keyword_action(&w, json!({ "keywords": ["stop"], "match": "contains", "reply": "x", "savedReplyId": null, "chatbotId": null, "optOut": true })).await;
    assert_eq!(
        r.message(),
        "Opt-out keywords must use exact match, so ordinary messages don't unsubscribe anyone."
    );

    w.inbound("919800000010", "wamid.A", "What is the price?")
        .await;
    assert_eq!(w.texts(), vec!["Plans start at 499.".to_owned()]);
    // The same webhook again: nothing new is stored or sent.
    w.inbound("919800000010", "wamid.A", "What is the price?")
        .await;
    assert_eq!(w.texts().len(), 1);
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM messages WHERE direction = 'in'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(stored, 1);
    // A new message within 24 hours: loop prevention holds the reply back.
    w.inbound("919800000010", "wamid.B", "price again?").await;
    assert_eq!(w.texts().len(), 1);
    // The contact and conversation were created from the message.
    let (name, consent): (String, String) = sqlx::query_as("SELECT name, consent FROM contacts")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!((name.as_str(), consent.as_str()), ("Riya", "unknown"));
    let out: (String, String) =
        sqlx::query_as("SELECT author, status FROM messages WHERE direction = 'out'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(out, ("Automatic message".to_owned(), "sent".to_owned()));
    let triggered: i32 = sqlx::query_scalar("SELECT triggered FROM keyword_actions")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(triggered, 2);
}

#[sqlx::test]
async fn opt_out_keyword_and_default_action(db: PgPool) {
    let w = world(&db).await;
    keyword_action(&w, json!({ "keywords": ["stop"], "match": "exact", "reply": "You're unsubscribed.", "savedReplyId": null, "chatbotId": null, "optOut": true })).await;
    let r = call(&w.app, w.owner(Method::PUT, "/automation/default-action").json(json!({ "enabled": true, "message": "We'll be with you soon.", "waitMinutes": 10, "oncePerDay": true }))).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    let r = call(
        &w.app,
        w.owner(Method::PUT, "/automation/default-action").json(
            json!({ "enabled": true, "message": "x", "waitMinutes": 1.5, "oncePerDay": true }),
        ),
    )
    .await;
    assert_eq!(r.message(), "Wait between 1 and 1,440 minutes.");

    w.inbound("919800000011", "wamid.S", "STOP").await;
    let consent: String = sqlx::query_scalar("SELECT consent FROM contacts")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(consent, "opted_out");
    assert_eq!(w.texts(), vec!["You're unsubscribed.".to_owned()]);

    // Nothing matches: the fallback waits 10 minutes, then goes out once.
    w.inbound("919800000012", "wamid.D1", "hello there").await;
    assert_eq!(w.texts().len(), 1);
    w.run_delayed().await;
    assert_eq!(w.texts().last().unwrap(), "We'll be with you soon.");
    w.inbound("919800000012", "wamid.D2", "anyone?").await;
    w.run_delayed().await;
    assert_eq!(w.texts().len(), 2, "once per day");
}

#[sqlx::test]
async fn an_agent_reply_cancels_the_default_action(db: PgPool) {
    let w = world(&db).await;
    call(
        &w.app,
        w.owner(Method::PUT, "/automation/default-action").json(
            json!({ "enabled": true, "message": "Busy!", "waitMinutes": 5, "oncePerDay": false }),
        ),
    )
    .await;
    w.inbound("919800000013", "wamid.E", "hello").await;
    let conv: Uuid = sqlx::query_scalar("SELECT id FROM conversations")
        .fetch_one(&db)
        .await
        .unwrap();
    let r = call(
        &w.app,
        w.owner(Method::POST, format!("/conversations/{conv}/reply"))
            .json(json!({ "text": "Hi, how can I help?" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    w.run_delayed().await;
    assert_eq!(w.texts(), vec!["Hi, how can I help?".to_owned()]);
}

fn bot_graph() -> Value {
    json!({
        "name": "Menu",
        "description": "",
        "trigger": { "kind": "keyword", "keywords": ["Menu"] },
        "blocks": [
            { "id": "s", "type": "start", "x": 0, "y": 0, "data": {} },
            { "id": "q", "type": "question", "x": 1, "y": 0, "data": { "text": "Your city?", "saveTo": "city", "validation": "text", "retryText": "" } },
            { "id": "e", "type": "end", "x": 2, "y": 0, "data": { "text": "Thanks, {city}!" } }
        ],
        "connections": [
            { "id": "c1", "from": "s", "port": "next", "to": "q" },
            { "id": "c2", "from": "q", "port": "next", "to": "e" }
        ]
    })
}

#[sqlx::test]
async fn chatbot_runs_on_incoming_messages(db: PgPool) {
    let w = world(&db).await;
    call(
        &w.app,
        w.owner(Method::POST, "/custom-fields")
            .json(json!({ "label": "City", "type": "text" })),
    )
    .await;
    let bot = call(
        &w.app,
        w.owner(Method::POST, "/chatbots")
            .json(json!({ "name": "Menu" })),
    )
    .await;
    assert_eq!(bot.status, StatusCode::CREATED);
    let id = bot.body["id"].as_str().unwrap().to_owned();
    let r = call(
        &w.app,
        w.owner(Method::PUT, format!("/chatbots/{id}"))
            .json(bot_graph()),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["trigger"]["keywords"], json!(["menu"]));
    let r = call(
        &w.app,
        w.owner(Method::POST, format!("/chatbots/{id}/enabled"))
            .json(json!({ "enabled": true })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    // A live bot can't be saved broken.
    let mut broken = bot_graph();
    broken["blocks"][1]["data"]["text"] = json!("");
    let r = call(
        &w.app,
        w.owner(Method::PUT, format!("/chatbots/{id}")).json(broken),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        r.message()
            .starts_with("This bot is live, so it can't be saved with problems:"),
        "{}",
        r.message()
    );

    w.inbound("919800000020", "wamid.M1", "menu").await;
    assert_eq!(w.texts(), vec!["Your city?".to_owned()]);
    w.inbound("919800000020", "wamid.M2", "Pune").await;
    assert_eq!(w.texts().last().unwrap(), "Thanks, Pune!");
    let city: Option<String> = sqlx::query_scalar("SELECT fields ->> 'city' FROM contacts")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(city.as_deref(), Some("Pune"));
    let (runs, completed): (i32, i32) = sqlx::query_as("SELECT runs, completed FROM chatbots")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!((runs, completed), (1, 1));
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM chatbot_sessions")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(sessions, 0);
    // Keyword actions that start it block deleting it.
    keyword_action(&w, json!({ "keywords": ["start"], "match": "exact", "reply": "", "savedReplyId": null, "chatbotId": id, "optOut": false })).await;
    let r = call(&w.app, w.owner(Method::DELETE, format!("/chatbots/{id}"))).await;
    assert_eq!(
        r.message(),
        "It's started by keyword action \"start\". Change that first."
    );
}

#[sqlx::test]
async fn routing_respects_the_cap_under_concurrency(db: PgPool) {
    let w = world(&db).await;
    let owner_member = w.biz.owner.member_id;
    let r = call(
        &w.app,
        w.owner(Method::POST, "/routing/teams")
            .json(json!({ "name": "Support", "memberIds": [owner_member, Uuid::new_v4()] })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let snap = call(&w.app, w.owner(Method::GET, "/routing")).await.body;
    let team = snap["teams"][0].clone();
    assert_eq!(
        team["memberIds"].as_array().unwrap().len(),
        1,
        "unknown members are dropped"
    );
    let r = call(&w.app, w.owner(Method::POST, "/routing/rules").json(json!({
        "name": "Everyone", "condition": { "kind": "any" }, "target": { "kind": "team", "teamId": team["id"], "strategy": "least_busy" } }))).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let r = call(
        &w.app,
        w.owner(Method::PUT, "/routing/settings")
            .json(json!({ "maxOpenPerAgent": 1, "fallbackTeamId": null })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(
        &w.app,
        w.owner(
            Method::DELETE,
            format!("/routing/teams/{}", team["id"].as_str().unwrap()),
        ),
    )
    .await;
    assert_eq!(
        r.message(),
        "This team is used by rule \"Everyone\". Change that first."
    );

    w.post_inbound("919800000030", "wamid.R1", "hi").await;
    w.post_inbound("919800000031", "wamid.R2", "hi").await;
    // Two workers at once.
    let s1 = w.state.clone();
    let s2 = w.state.clone();
    let (a, b) = tokio::join!(
        tokio::spawn(async move { zenvora_api::jobs::worker::run_due(&s1, "w1", 1).await }),
        tokio::spawn(async move { zenvora_api::jobs::worker::run_due(&s2, "w2", 1).await }),
    );
    a.unwrap();
    b.unwrap();
    drain(&w.state).await;
    let assigned: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM conversations WHERE assignee_member_id IS NOT NULL",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(assigned, 1);
    let matched: i32 = sqlx::query_scalar("SELECT matched FROM routing_rules")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(matched, 1);
}

#[sqlx::test]
async fn sequences_send_each_step_once(db: PgPool) {
    let w = world(&db).await;
    let tag = call(
        &w.app,
        w.owner(Method::POST, "/tags")
            .json(json!({ "name": "VIP" })),
    )
    .await;
    let tag_id = tag.body["id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| panic!("{:?}", tag.body));
    let contact: Uuid = sqlx::query_scalar(
        "INSERT INTO contacts (organization_id, name, phone, consent) VALUES ($1, 'Asha', '+919800000040', 'opted_in') RETURNING id",
    )
    .bind(w.biz.org_id)
    .fetch_one(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO contact_tags (organization_id, contact_id, tag_id) VALUES ($1, $2, $3::uuid)",
    )
    .bind(w.biz.org_id)
    .bind(contact)
    .bind(&tag_id)
    .execute(&db)
    .await
    .unwrap();
    let template: Uuid = sqlx::query_scalar(
        "INSERT INTO message_templates (organization_id, name, language, category, header_format, body, status)
         VALUES ($1, 'welcome_offer', 'en', 'marketing', 'none', 'Hello!', 'approved') RETURNING id",
    )
    .bind(w.biz.org_id)
    .fetch_one(&db)
    .await
    .unwrap();
    let draft = json!({ "name": "Onboarding", "entry": { "kind": "tag", "tagId": tag_id }, "exitOnReply": true, "steps": [
        { "id": "a", "delay": 0, "unit": "minutes", "templateId": template },
        { "id": "b", "delay": 2, "unit": "days", "templateId": template }
    ]});
    let r = call(&w.app, w.owner(Method::POST, "/sequences").json(draft)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["id"].as_str().unwrap().to_owned();
    let r = call(
        &w.app,
        w.owner(Method::POST, format!("/sequences/{id}/enabled"))
            .json(json!({ "enabled": true })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    drain(&w.state).await;
    // Ticks again (reads tick too): still one message.
    for _ in 0..2 {
        let r = call(&w.app, w.owner(Method::GET, format!("/sequences/{id}"))).await;
        assert_eq!(r.body["enrollments"][0]["sent"], 1);
        drain(&w.state).await;
    }
    let templates = w
        .fakes
        .meta
        .sends()
        .into_iter()
        .filter(|(_, m)| matches!(m, OutboundMessage::Template { .. }))
        .count();
    assert_eq!(templates, 1);
    let r = call(&w.app, w.owner(Method::GET, "/sequences")).await;
    assert_eq!(
        r.body[0]["stats"]["steps"],
        json!([{ "sent": 1, "waiting": 0 }, { "sent": 0, "waiting": 1 }])
    );
    // A reply ends it.
    w.inbound("919800000040", "wamid.Q", "thanks").await;
    let r = call(&w.app, w.owner(Method::GET, format!("/sequences/{id}"))).await;
    assert_eq!(r.body["enrollments"][0]["status"], "exited");
    assert_eq!(r.body["enrollments"][0]["exitReason"], "replied");
    // The tag is in use.
    let r = call(&w.app, w.owner(Method::DELETE, format!("/tags/{tag_id}"))).await;
    assert!(
        r.message().contains("sequence \"Onboarding\""),
        "{}",
        r.message()
    );
}
