//! Team members and invitations (teamService.ts rules on the server).

mod support;

use axum::http::{Method, StatusCode};
use serde_json::json;
use sqlx::PgPool;
use support::*;
use uuid::Uuid;

async fn invite(app: &axum::Router, m: &Member, org: Uuid, email: &str, role: &str) -> Res {
    call(
        app,
        Req::new(Method::POST, "/invitations")
            .token(&m.token)
            .org(org)
            .json(json!({ "email": email, "role": role })),
    )
    .await
}

#[sqlx::test]
async fn invite_sends_email_and_shows_in_snapshot(db: PgPool) {
    let (app, state, fakes) = harness(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;

    let r = invite(
        &app,
        &a.owner,
        a.org_id,
        " New.Agent@Acme.example ",
        "agent",
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    assert_eq!(r.body["email"], "new.agent@acme.example");
    assert_eq!(r.body["status"], "pending");
    assert_eq!(r.body["invitedBy"], "Acme Owner");
    let id = r.body["id"].as_str().unwrap().to_owned();

    assert_eq!(drain(&state).await, 1, "the email job ran");
    let sent = fakes.mailer.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "new.agent@acme.example");
    assert!(sent[0]
        .text
        .contains(&format!("http://localhost:5173/invite/{id}")));
    assert!(sent[0].subject.contains("Acme"));

    let snap = call(
        &app,
        Req::new(Method::GET, "/team")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(snap.status, StatusCode::OK);
    assert_eq!(snap.body["planName"], "Growth");
    assert_eq!(snap.body["seatLimit"], 5);
    assert_eq!(snap.body["seatsUsed"], 2, "owner + pending invite");
    assert_eq!(snap.body["members"].as_array().unwrap().len(), 1);
    assert_eq!(snap.body["invitations"][0]["id"], id);
    assert_eq!(
        snap.body["audit"][0]["action"],
        "invited new.agent@acme.example as Agent"
    );

    set_plan(&db, a.org_id, "enterprise").await;
    let snap = call(
        &app,
        Req::new(Method::GET, "/team")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert!(
        snap.body["seatLimit"].is_null(),
        "Custom seats travel as null"
    );
}

#[sqlx::test]
async fn invite_rules_and_messages(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    add_member(&db, a.org_id, "admin@acme.example", "admin", "active").await;
    let admin = login_member(&app, &db, "admin@acme.example").await;

    let cases = [
        (
            &a.owner,
            "",
            "agent",
            StatusCode::UNPROCESSABLE_ENTITY,
            "Enter an email address.",
        ),
        (
            &a.owner,
            "nope",
            "agent",
            StatusCode::UNPROCESSABLE_ENTITY,
            "Enter a valid email address, like name@company.com.",
        ),
        (
            &admin,
            "x@acme.example",
            "admin",
            StatusCode::FORBIDDEN,
            "You can't invite someone as Admin.",
        ),
        (
            &a.owner,
            "x@acme.example",
            "owner",
            StatusCode::FORBIDDEN,
            "You can't invite someone as Owner.",
        ),
        (
            &a.owner,
            "admin@acme.example",
            "agent",
            StatusCode::CONFLICT,
            "This person is already a member of the organization.",
        ),
    ];
    for (who, email, role, status, message) in cases {
        let r = invite(&app, who, a.org_id, email, role).await;
        assert_eq!((r.status, r.message()), (status, message), "{email} {role}");
    }
    assert_eq!(
        invite(&app, &admin, a.org_id, "x@acme.example", "viewer")
            .await
            .status,
        StatusCode::CREATED
    );
    let dup = invite(&app, &a.owner, a.org_id, "X@acme.example", "agent").await;
    assert_eq!(
        dup.message(),
        "A pending invitation already exists for this email."
    );
}

#[sqlx::test]
async fn seats_hold_under_concurrent_invites(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    set_plan(&db, a.org_id, "starter").await; // 2 seats: the owner + one more

    let mut tasks = Vec::new();
    for i in 0..10 {
        let (app, owner, org) = (app.clone(), a.owner.clone(), a.org_id);
        tasks.push(tokio::spawn(async move {
            invite(&app, &owner, org, &format!("p{i}@acme.example"), "agent").await
        }));
    }
    let mut created = 0;
    for t in tasks {
        let r = t.await.unwrap();
        if r.status == StatusCode::CREATED {
            created += 1;
        } else {
            assert_eq!(r.status, StatusCode::FORBIDDEN);
            assert_eq!(r.code(), "quota_exceeded");
            assert_eq!(
                r.message(),
                "Your Starter plan allows 2 team member seats. Remove one or upgrade to add more."
            );
        }
    }
    assert_eq!(created, 1);
    let pending: i64 =
        sqlx::query_scalar("SELECT count(*) FROM invitations WHERE status = 'pending'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(pending, 1);
}

#[sqlx::test]
async fn resend_revoke_and_expiry(db: PgPool) {
    let (app, state, fakes) = harness(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let id = invite(&app, &a.owner, a.org_id, "late@acme.example", "agent")
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let t = a.owner.token.as_str();

    // Expired invitations show as expired and can be resent.
    sqlx::query("UPDATE invitations SET expires_at = now() - interval '1 day'")
        .execute(&db)
        .await
        .unwrap();
    let snap = call(&app, Req::new(Method::GET, "/team").token(t).org(a.org_id)).await;
    assert_eq!(snap.body["invitations"][0]["status"], "expired");
    assert_eq!(
        snap.body["seatsUsed"], 1,
        "expired invitations free their seat"
    );
    let r = call(
        &app,
        Req::new(Method::POST, format!("/invitations/{id}/resend"))
            .token(t)
            .org(a.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    drain(&state).await;
    assert_eq!(fakes.mailer.sent().len(), 2, "resend emails again");
    let snap = call(&app, Req::new(Method::GET, "/team").token(t).org(a.org_id)).await;
    assert_eq!(snap.body["invitations"][0]["status"], "pending");

    let r = call(
        &app,
        Req::new(Method::POST, format!("/invitations/{id}/revoke"))
            .token(t)
            .org(a.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let again = call(
        &app,
        Req::new(Method::POST, format!("/invitations/{id}/revoke"))
            .token(t)
            .org(a.org_id),
    )
    .await;
    assert_eq!(again.message(), "Only pending invitations can be revoked.");
    let resend = call(
        &app,
        Req::new(Method::POST, format!("/invitations/{id}/resend"))
            .token(t)
            .org(a.org_id),
    )
    .await;
    assert_eq!(resend.message(), "This invitation can't be resent.");
    let missing = call(
        &app,
        Req::new(
            Method::POST,
            format!("/invitations/{}/revoke", Uuid::new_v4()),
        )
        .token(t)
        .org(a.org_id),
    )
    .await;
    assert_eq!(
        (missing.status, missing.message()),
        (StatusCode::NOT_FOUND, "This invitation no longer exists.")
    );
}

#[sqlx::test]
async fn member_management_rules(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let (_, admin_id) = add_member(&db, a.org_id, "admin@acme.example", "admin", "active").await;
    let (_, admin2_id) = add_member(&db, a.org_id, "admin2@acme.example", "admin", "active").await;
    let (_, agent_id) = add_member(&db, a.org_id, "agent@acme.example", "agent", "active").await;
    let admin = login_member(&app, &db, "admin@acme.example").await;
    let o = a.org_id;

    let patch = |m: &Member, id: Uuid, what: &str, body: serde_json::Value| {
        Req::new(Method::PATCH, format!("/members/{id}/{what}"))
            .token(&m.token)
            .org(o)
            .json(body)
    };
    // Admins manage marketers/agents/viewers, not other admins, not the owner, not themselves.
    for (target, msg) in [
        (admin2_id, "You can't manage this member."),
        (a.owner.member_id, "You can't manage this member."),
        (admin_id, "You can't manage this member."),
    ] {
        let r = call(
            &app,
            patch(&admin, target, "role", json!({"role": "viewer"})),
        )
        .await;
        assert_eq!((r.status, r.message()), (StatusCode::FORBIDDEN, msg));
    }
    let r = call(
        &app,
        patch(&admin, agent_id, "role", json!({"role": "admin"})),
    )
    .await;
    assert_eq!(r.message(), "You can't assign the Admin role.");
    let r = call(
        &app,
        patch(&admin, agent_id, "role", json!({"role": "marketer"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    // The owner manages admins.
    let r = call(
        &app,
        patch(
            &a.owner,
            admin2_id,
            "status",
            json!({"status": "deactivated"}),
        ),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    // Reactivation needs a free seat: Starter has 2, three are active.
    set_plan(&db, o, "starter").await;
    let r = call(
        &app,
        patch(&a.owner, admin2_id, "status", json!({"status": "active"})),
    )
    .await;
    assert_eq!(r.code(), "quota_exceeded");
    set_plan(&db, o, "growth").await;
    let r = call(
        &app,
        patch(&a.owner, admin2_id, "status", json!({"status": "active"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    let r = call(
        &app,
        Req::new(Method::DELETE, format!("/members/{agent_id}"))
            .token(&admin.token)
            .org(o),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(
        &app,
        Req::new(Method::DELETE, format!("/members/{agent_id}"))
            .token(&admin.token)
            .org(o),
    )
    .await;
    assert_eq!(
        (r.status, r.message()),
        (StatusCode::NOT_FOUND, "This member no longer exists.")
    );

    let snap = call(
        &app,
        Req::new(Method::GET, "/team").token(&a.owner.token).org(o),
    )
    .await;
    let actions: Vec<_> = snap.body["audit"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        actions,
        [
            "removed User agent@acme.example from the organization",
            "reactivated User admin2@acme.example",
            "deactivated User admin2@acme.example",
            "changed User agent@acme.example's role from Agent to Marketer",
        ]
    );
    // A deactivated-then-removed member loses access immediately.
    let active = call(
        &app,
        Req::new(Method::GET, "/members/active")
            .token(&admin.token)
            .org(o),
    )
    .await;
    assert_eq!(active.body.as_array().unwrap().len(), 3);
}

#[sqlx::test]
async fn accept_new_and_existing_accounts(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let b = register(&app, &db, "owner@beta.example", "Beta").await;

    // A brand-new person.
    let id = invite(&app, &a.owner, a.org_id, "new@acme.example", "marketer")
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let page = call(
        &app,
        Req::new(Method::GET, format!("/public/invitations/{id}")),
    )
    .await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.body["orgName"], "Acme");
    assert_eq!(page.body["invitation"]["role"], "marketer");

    let short = call(
        &app,
        Req::new(Method::POST, format!("/public/invitations/{id}/accept"))
            .json(json!({"name": "Nia", "password": "short"})),
    )
    .await;
    assert_eq!(short.message(), "Use a password of at least 10 characters.");
    let ok = call(
        &app,
        Req::new(Method::POST, format!("/public/invitations/{id}/accept"))
            .json(json!({"name": "Nia", "password": PASSWORD})),
    )
    .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.body);
    assert_eq!(ok.body["actor"]["role"], "marketer");
    assert_eq!(ok.body["orgId"], a.org_id.to_string());
    assert!(ok.refresh_cookie().is_some());
    let used = call(
        &app,
        Req::new(Method::POST, format!("/public/invitations/{id}/accept"))
            .json(json!({"name": "Nia", "password": PASSWORD})),
    )
    .await;
    assert_eq!(used.message(), "This invitation has already been used.");

    // The owner of Beta, invited to Acme, proves the existing account.
    let id = invite(&app, &a.owner, a.org_id, "owner@beta.example", "viewer")
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let wrong = call(
        &app,
        Req::new(Method::POST, format!("/public/invitations/{id}/accept"))
            .json(json!({"name": "x", "password": "not-the-password"})),
    )
    .await;
    assert_eq!(wrong.code(), "existing_account_password");
    let ok = call(
        &app,
        Req::new(Method::POST, format!("/public/invitations/{id}/accept"))
            .json(json!({"name": "ignored", "password": PASSWORD})),
    )
    .await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.body["actor"]["name"], "Beta Owner");
    let both = login(&app, "owner@beta.example", PASSWORD).await;
    assert_eq!(both.body["kind"], "choose");
    let _ = b;

    // Notification and audit in Acme.
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notifications WHERE organization_id = $1 AND kind = 'invitation'",
    )
    .bind(a.org_id)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(n, 2);

    // Revoked / expired / unknown links.
    let id = invite(&app, &a.owner, a.org_id, "gone@acme.example", "agent")
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    call(
        &app,
        Req::new(Method::POST, format!("/invitations/{id}/revoke"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    let r = call(
        &app,
        Req::new(Method::POST, format!("/public/invitations/{id}/accept"))
            .json(json!({"name": "G", "password": PASSWORD})),
    )
    .await;
    assert_eq!(r.message(), "This invitation was revoked.");
    let r = call(
        &app,
        Req::new(
            Method::GET,
            format!("/public/invitations/{}", Uuid::new_v4()),
        ),
    )
    .await;
    assert_eq!(
        (r.status, r.message()),
        (StatusCode::NOT_FOUND, "This invitation link is invalid.")
    );
    let r = call(
        &app,
        Req::new(Method::GET, "/public/invitations/not-a-uuid"),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn concurrent_accepts_join_once(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let id = invite(&app, &a.owner, a.org_id, "twice@acme.example", "agent")
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut tasks = Vec::new();
    for _ in 0..5 {
        let (app, id) = (app.clone(), id.clone());
        tasks.push(tokio::spawn(async move {
            call(
                &app,
                Req::new(Method::POST, format!("/public/invitations/{id}/accept"))
                    .json(json!({"name": "T", "password": PASSWORD})),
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
async fn other_businesses_records_are_unreachable(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "owner@acme.example", "Acme").await;
    let b = register(&app, &db, "owner@beta.example", "Beta").await;
    let a_invite = invite(&app, &a.owner, a.org_id, "x@acme.example", "agent")
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (_, a_member) = add_member(&db, a.org_id, "agent@acme.example", "agent", "active").await;

    // B's owner, acting in B, names A's records: they do not exist in B.
    let o = b.org_id;
    let t = b.owner.token.as_str();
    for req in [
        Req::new(Method::POST, format!("/invitations/{a_invite}/revoke")),
        Req::new(Method::POST, format!("/invitations/{a_invite}/resend")),
        Req::new(Method::DELETE, format!("/members/{a_member}")),
        Req::new(Method::PATCH, format!("/members/{a_member}/role"))
            .json(json!({"role": "viewer"})),
    ] {
        let r = call(&app, req.token(t).org(o)).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    }
    let still: String = sqlx::query_scalar("SELECT status FROM invitations WHERE id = $1::uuid")
        .bind(&a_invite)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(still, "pending");
}
