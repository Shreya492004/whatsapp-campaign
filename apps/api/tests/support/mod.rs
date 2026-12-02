//! Shared helpers for HTTP integration tests. Each `#[sqlx::test]` gets its
//! own database on the compose Postgres (port 5434) with migrations applied.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;
use zenvora_api::{build_router, AppState, Config};

pub const PASSWORD: &str = "correct-horse-battery";

pub fn app(db: PgPool) -> Router {
    app_with_fakes(db).0
}

/// The app plus handles on its fake integrations (sent email, ...).
pub fn app_with_fakes(db: PgPool) -> (Router, zenvora_api::state::Fakes) {
    let (router, _, fakes) = harness(db);
    (router, fakes)
}

/// Router, state (to drain the job queue) and fakes.
pub fn harness(db: PgPool) -> (Router, AppState, zenvora_api::state::Fakes) {
    zenvora_api::init();
    let (state, fakes) = AppState::with_fakes(db, Config::for_tests("unused"));
    (build_router(state.clone()), state, fakes)
}

/// Runs every due background job now.
pub async fn drain(state: &AppState) -> usize {
    zenvora_api::jobs::worker::drain(state).await
}

/// Sets a business's plan (tests start on the Growth trial).
pub async fn set_plan(db: &PgPool, org_id: Uuid, plan: &str) {
    sqlx::query("UPDATE subscriptions SET plan_id = $2 WHERE organization_id = $1")
        .bind(org_id)
        .bind(plan)
        .execute(db)
        .await
        .unwrap();
}

pub struct Res {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

impl Res {
    pub fn code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or("")
    }

    pub fn message(&self) -> &str {
        self.body["error"]["message"].as_str().unwrap_or("")
    }

    /// The refresh token from Set-Cookie, if one was set (not a removal).
    pub fn refresh_cookie(&self) -> Option<String> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|v| v.starts_with("zenvora_refresh=") && !v.starts_with("zenvora_refresh=;"))
            .map(|v| {
                v.trim_start_matches("zenvora_refresh=")
                    .split(';')
                    .next()
                    .unwrap()
                    .to_owned()
            })
            .filter(|v| !v.is_empty())
    }

    pub fn set_cookie_header(&self) -> String {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Default, Clone)]
pub struct Req {
    pub method: Option<Method>,
    pub path: String,
    pub token: Option<String>,
    pub org: Option<String>,
    pub body: Option<Value>,
    pub cookie: Option<String>,
}

impl Req {
    pub fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            method: Some(method),
            path: path.into(),
            ..Default::default()
        }
    }
    pub fn token(mut self, t: &str) -> Self {
        self.token = Some(t.to_owned());
        self
    }
    pub fn org(mut self, id: impl ToString) -> Self {
        self.org = Some(id.to_string());
        self
    }
    pub fn json(mut self, body: Value) -> Self {
        self.body = Some(body);
        self
    }
    pub fn cookie(mut self, refresh: &str) -> Self {
        self.cookie = Some(refresh.to_owned());
        self
    }
}

pub async fn call(app: &Router, req: Req) -> Res {
    let method = req.method.unwrap_or(Method::GET);
    let mut b = Request::builder()
        .method(method.clone())
        .uri(format!("/api/v1{}", req.path))
        .header(
            header::USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0) Chrome/131.0 Safari/537.36",
        );
    if let Some(t) = &req.token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    if let Some(o) = &req.org {
        b = b.header("x-org-id", o);
    }
    if let Some(c) = &req.cookie {
        b = b.header(header::COOKIE, format!("zenvora_refresh={c}"));
    }
    let body = match req.body {
        Some(v) => {
            b = b.header(header::CONTENT_TYPE, "application/json");
            Body::from(serde_json::to_vec(&v).unwrap())
        }
        None if method != Method::GET && method != Method::DELETE => {
            b = b.header(header::CONTENT_TYPE, "application/json");
            Body::from("{}")
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| panic!("non-JSON body: {}", String::from_utf8_lossy(&bytes)))
    };
    Res {
        status,
        headers,
        body,
    }
}

/// A signed-in member of one business.
#[derive(Debug, Clone)]
pub struct Member {
    pub user_id: Uuid,
    pub member_id: Uuid,
    pub email: String,
    pub token: String,
    pub refresh: String,
}

pub struct Business {
    pub org_id: Uuid,
    pub owner: Member,
}

/// Registers a new business through the API.
pub async fn register(app: &Router, db: &PgPool, email: &str, business: &str) -> Business {
    let res = call(
        app,
        Req::new(Method::POST, "/auth/register").json(json!({
            "businessName": business,
            "ownerName": format!("{business} Owner"),
            "email": email,
            "phone": "+91 98765 43210",
            "timezone": "Asia/Kolkata",
            "password": PASSWORD,
        })),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "register: {}", res.body);
    let org_id: Uuid = res.body["orgId"].as_str().unwrap().parse().unwrap();
    let user_id = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(db)
        .await
        .unwrap();
    Business {
        org_id,
        owner: Member {
            user_id,
            member_id: res.body["actor"]["id"].as_str().unwrap().parse().unwrap(),
            email: email.into(),
            token: res.body["accessToken"].as_str().unwrap().into(),
            refresh: res.refresh_cookie().expect("refresh cookie"),
        },
    }
}

/// Creates a user with a membership directly in the database (invitations
/// arrive in Phase 2). Returns the user id and member id.
pub async fn add_member(
    db: &PgPool,
    org_id: Uuid,
    email: &str,
    role: &str,
    status: &str,
) -> (Uuid, Uuid) {
    let hash = zenvora_api::auth::password::hash(PASSWORD.into())
        .await
        .unwrap();
    let user_id: Uuid = match sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_optional(db)
        .await
        .unwrap()
    {
        Some(id) => id,
        None => sqlx::query_scalar(
            "INSERT INTO users (email, name, password_hash) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(email)
        .bind(format!("User {email}"))
        .bind(&hash)
        .fetch_one(db)
        .await
        .unwrap(),
    };
    let member_id = sqlx::query_scalar(
        "INSERT INTO organization_members (organization_id, user_id, role, status)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(org_id)
    .bind(user_id)
    .bind(role)
    .bind(status)
    .fetch_one(db)
    .await
    .unwrap();
    (user_id, member_id)
}

/// Logs in with the test password; returns the raw response.
pub async fn login(app: &Router, email: &str, password: &str) -> Res {
    call(
        app,
        Req::new(Method::POST, "/auth/login").json(json!({ "email": email, "password": password })),
    )
    .await
}

/// Logs in a user with exactly one active membership.
pub async fn login_member(app: &Router, db: &PgPool, email: &str) -> Member {
    let res = login(app, email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::OK, "login {email}: {}", res.body);
    assert_eq!(res.body["kind"], "org");
    let user_id = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(db)
        .await
        .unwrap();
    Member {
        user_id,
        member_id: res.body["actor"]["id"].as_str().unwrap().parse().unwrap(),
        email: email.into(),
        token: res.body["accessToken"].as_str().unwrap().into(),
        refresh: res.refresh_cookie().expect("refresh cookie"),
    }
}

/// Fills `{param}` segments with random UUIDs.
pub fn concrete_path(path: &str) -> String {
    path.split('/')
        .map(|seg| {
            if seg.starts_with('{') && seg.ends_with('}') {
                Uuid::new_v4().to_string()
            } else {
                seg.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn assert_error_shape(res: &Res, status: StatusCode, ctx: &str) {
    assert_eq!(res.status, status, "{ctx}: {}", res.body);
    assert!(
        !res.code().is_empty(),
        "{ctx}: error code missing: {}",
        res.body
    );
    assert!(
        res.message().len() > 5,
        "{ctx}: error message missing: {}",
        res.body
    );
}
