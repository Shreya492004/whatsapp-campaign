//! Route-table harness. Walks every `/api/v1` route the router is built from
//! (`routes::route_specs`) and checks who can reach it:
//! * no / bad / revoked token → 401;
//! * org routes: missing or malformed X-Org-Id → 400, another business →
//!   403, deactivated member → 403, and each role → 403 exactly when the
//!   shared permission matrix denies the route's permission.
//!
//! New routes are covered automatically as later phases add them.

mod support;

use axum::http::{Method, StatusCode};
use sqlx::PgPool;
use support::*;
use uuid::Uuid;
use zenvora_api::permissions::{has_permission, Role};
use zenvora_api::routes::{route_specs, Access};

struct World {
    app: axum::Router,
    org_a: Uuid,
    org_b: Uuid,
    members: Vec<(Role, Member)>,
    deactivated: Member,
    revoked: Member,
}

async fn world(db: &PgPool) -> World {
    let app = app(db.clone());
    let a = register(&app, db, "owner-a@example.com", "Business A").await;
    let b = register(&app, db, "owner-b@example.com", "Business B").await;

    let mut members = vec![(Role::Owner, a.owner.clone())];
    for role in [Role::Admin, Role::Marketer, Role::Agent, Role::Viewer] {
        let email = format!("{}-a@example.com", role.as_str());
        add_member(db, a.org_id, &email, role.as_str(), "active").await;
        members.push((role, login_member(&app, db, &email).await));
    }

    // Logs in while active, then gets deactivated: the token is still valid,
    // the membership is not.
    add_member(db, a.org_id, "gone-a@example.com", "admin", "active").await;
    let deactivated = login_member(&app, db, "gone-a@example.com").await;
    sqlx::query("UPDATE organization_members SET status = 'deactivated' WHERE user_id = $1")
        .bind(deactivated.user_id)
        .execute(db)
        .await
        .unwrap();

    // Logs out: the access token is unexpired but its session is revoked.
    add_member(db, a.org_id, "loggedout-a@example.com", "admin", "active").await;
    let revoked = login_member(&app, db, "loggedout-a@example.com").await;
    let out = call(
        &app,
        Req::new(Method::POST, "/auth/logout").cookie(&revoked.refresh),
    )
    .await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);

    World {
        app,
        org_a: a.org_id,
        org_b: b.org_id,
        members,
        deactivated,
        revoked,
    }
}

fn req(method: &Method, path: &str) -> Req {
    Req::new(method.clone(), concrete_path(path))
}

#[sqlx::test]
async fn every_route_enforces_auth_tenancy_and_role(db: PgPool) {
    let w = world(&db).await;
    let specs = route_specs();
    assert!(specs.len() >= 9, "route table looks empty");
    let mut checked = 0;

    for spec in &specs {
        let ctx = format!("{} {}", spec.method, spec.path);
        if spec.access == Access::Public {
            continue;
        }
        checked += 1;

        // Anonymous, garbage token, and a logged-out session.
        let r = call(&w.app, req(&spec.method, spec.path).org(w.org_a)).await;
        assert_error_shape(&r, StatusCode::UNAUTHORIZED, &format!("{ctx} anonymous"));
        let r = call(
            &w.app,
            req(&spec.method, spec.path).token("not.a.jwt").org(w.org_a),
        )
        .await;
        assert_error_shape(&r, StatusCode::UNAUTHORIZED, &format!("{ctx} bad token"));
        let r = call(
            &w.app,
            req(&spec.method, spec.path)
                .token(&w.revoked.token)
                .org(w.org_a),
        )
        .await;
        assert_error_shape(&r, StatusCode::UNAUTHORIZED, &format!("{ctx} logged out"));
        assert_eq!(r.code(), "session_ended", "{ctx}");

        let Access::Org(permission) = spec.access else {
            // User routes: any live session may call them.
            let owner = &w.members[0].1;
            let r = call(&w.app, req(&spec.method, spec.path).token(&owner.token)).await;
            assert!(
                r.status != StatusCode::UNAUTHORIZED && r.status != StatusCode::FORBIDDEN,
                "{ctx} signed in: {} {}",
                r.status,
                r.body
            );
            continue;
        };

        let owner = &w.members[0].1;
        let r = call(&w.app, req(&spec.method, spec.path).token(&owner.token)).await;
        assert_error_shape(&r, StatusCode::BAD_REQUEST, &format!("{ctx} no org"));
        assert_eq!(r.code(), "org_required");
        let r = call(
            &w.app,
            req(&spec.method, spec.path)
                .token(&owner.token)
                .org("not-a-uuid"),
        )
        .await;
        assert_error_shape(&r, StatusCode::BAD_REQUEST, &format!("{ctx} bad org"));

        // Another business, and one that does not exist, look the same.
        for other in [w.org_b, Uuid::new_v4()] {
            let r = call(
                &w.app,
                req(&spec.method, spec.path).token(&owner.token).org(other),
            )
            .await;
            assert_error_shape(&r, StatusCode::FORBIDDEN, &format!("{ctx} foreign org"));
            assert_eq!(r.code(), "not_a_member", "{ctx}");
        }

        let r = call(
            &w.app,
            req(&spec.method, spec.path)
                .token(&w.deactivated.token)
                .org(w.org_a),
        )
        .await;
        assert_error_shape(&r, StatusCode::FORBIDDEN, &format!("{ctx} deactivated"));
        assert_eq!(r.code(), "member_deactivated", "{ctx}");

        for (role, member) in &w.members {
            let r = call(
                &w.app,
                req(&spec.method, spec.path)
                    .token(&member.token)
                    .org(w.org_a),
            )
            .await;
            let allowed = permission.is_none_or(|p| has_permission(*role, p));
            if allowed {
                assert!(
                    r.status != StatusCode::UNAUTHORIZED && r.status != StatusCode::FORBIDDEN,
                    "{ctx} as {role}: expected access, got {} {}",
                    r.status,
                    r.body
                );
            } else {
                assert_error_shape(&r, StatusCode::FORBIDDEN, &format!("{ctx} as {role}"));
                assert_eq!(r.code(), "forbidden", "{ctx} as {role}");
            }
        }
    }
    assert!(checked > 0);
}

#[sqlx::test]
async fn audit_log_is_per_business(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "a@example.com", "Alpha Traders").await;
    let b = register(&app, &db, "b@example.com", "Beta Stores").await;

    let ra = call(
        &app,
        Req::new(Method::GET, "/audit-logs")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(ra.status, StatusCode::OK);
    let entries = ra.body.as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0]["action"],
        "created the organization Alpha Traders"
    );
    assert_eq!(entries[0]["resource"], "settings");
    assert_eq!(entries[0]["actor"], "Alpha Traders Owner");

    // B's owner sees only B's history, and cannot read A's with A's id.
    let rb = call(
        &app,
        Req::new(Method::GET, "/audit-logs")
            .token(&b.owner.token)
            .org(b.org_id),
    )
    .await;
    let actions: Vec<_> = rb
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].clone())
        .collect();
    assert_eq!(actions, vec!["created the organization Beta Stores"]);
    let cross = call(
        &app,
        Req::new(Method::GET, "/audit-logs")
            .token(&b.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(cross.status, StatusCode::FORBIDDEN);

    // Resource filter.
    let filtered = call(
        &app,
        Req::new(Method::GET, "/audit-logs?resource=team")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(filtered.body.as_array().unwrap().len(), 0);
}

#[sqlx::test]
async fn sessions_belong_to_their_user(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "a@example.com", "Alpha").await;
    add_member(&db, a.org_id, "colleague@example.com", "admin", "active").await;
    let colleague = login_member(&app, &db, "colleague@example.com").await;

    // The colleague lists only their own session, marked current.
    let mine = call(
        &app,
        Req::new(Method::GET, "/sessions")
            .token(&colleague.token)
            .org(a.org_id),
    )
    .await;
    let list = mine.body.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["current"], true);
    assert_eq!(list[0]["device"], "Chrome on Windows");

    // The owner tries to sign out the colleague's session by id: nothing happens.
    let colleague_session = list[0]["id"].as_str().unwrap();
    let r = call(
        &app,
        Req::new(Method::DELETE, format!("/sessions/{colleague_session}"))
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let still = call(
        &app,
        Req::new(Method::GET, "/auth/me").token(&colleague.token),
    )
    .await;
    assert_eq!(still.status, StatusCode::OK, "colleague still signed in");

    // "others" keeps the current session and ends the rest.
    let second = login(&app, "colleague@example.com", PASSWORD).await;
    let second_token = second.body["accessToken"].as_str().unwrap().to_owned();
    let r = call(
        &app,
        Req::new(Method::DELETE, "/sessions/others")
            .token(&colleague.token)
            .org(a.org_id),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let gone = call(&app, Req::new(Method::GET, "/auth/me").token(&second_token)).await;
    assert_eq!(gone.status, StatusCode::UNAUTHORIZED);
    let kept = call(
        &app,
        Req::new(Method::GET, "/auth/me").token(&colleague.token),
    )
    .await;
    assert_eq!(kept.status, StatusCode::OK);

    let audit = call(
        &app,
        Req::new(Method::GET, "/audit-logs?resource=settings")
            .token(&a.owner.token)
            .org(a.org_id),
    )
    .await;
    let actions: Vec<_> = audit
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap().to_owned())
        .collect();
    assert!(actions.contains(&"signed out all other sessions".to_owned()));
}

#[sqlx::test]
async fn database_rejects_cross_business_references(db: PgPool) {
    let app = app(db.clone());
    let a = register(&app, &db, "a@example.com", "Alpha").await;
    let b = register(&app, &db, "b@example.com", "Beta").await;
    // An audit row in B that names a member of A violates the composite FK.
    let r = sqlx::query(
        "INSERT INTO audit_log (organization_id, actor_member_id, actor_name, action)
         VALUES ($1, $2, 'x', 'y')",
    )
    .bind(b.org_id)
    .bind(a.owner.member_id)
    .execute(&db)
    .await;
    assert!(r.is_err(), "composite foreign key must reject it");
}
