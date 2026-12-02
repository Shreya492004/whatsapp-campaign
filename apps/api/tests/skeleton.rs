//! Phase 0: the HTTP skeleton against a real PostgreSQL (compose.dev.yaml, port 5434).
//! `#[sqlx::test]` creates a fresh database per test and applies ./migrations.

use std::time::Duration;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tower::ServiceExt;
use zenvora_api::{build_router, AppState, Config};

fn app(db: PgPool) -> Router {
    build_router(AppState::new(db, Config::for_tests("unused")))
}

async fn send(app: Router, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Value) {
    let res = app.oneshot(req).await.expect("router never fails");
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("body is JSON")
    };
    (status, headers, json)
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

#[sqlx::test]
async fn health_reports_database_up(db: PgPool) {
    let (status, headers, body) = send(app(db), get("/api/health")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
    assert_eq!(body["database"], "up");
    assert!(headers.contains_key("x-request-id"), "request id is echoed");
}

#[tokio::test]
async fn health_reports_database_down_with_503() {
    // Nothing listens on port 1, so every query fails.
    let db = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(500))
        .connect_lazy("postgres://nobody:nothing@127.0.0.1:1/none")
        .unwrap();
    let (status, _, body) = send(app(db), get("/api/health")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "degraded");
    assert_eq!(body["database"], "down");
}

#[sqlx::test]
async fn migrations_create_organizations(db: PgPool) {
    let id: uuid::Uuid =
        sqlx::query_scalar("INSERT INTO organizations (name) VALUES ('Demo Company') RETURNING id")
            .fetch_one(&db)
            .await
            .unwrap();
    let name: String = sqlx::query_scalar("SELECT name FROM organizations WHERE id = $1")
        .bind(id)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(name, "Demo Company");

    let blank = sqlx::query("INSERT INTO organizations (name) VALUES ('   ')")
        .execute(&db)
        .await;
    assert!(blank.is_err(), "blank organization names are rejected");
}

#[sqlx::test]
async fn unknown_routes_use_the_error_shape(db: PgPool) {
    for uri in ["/api/v1/nothing-here", "/api/nope", "/elsewhere"] {
        let (status, _, body) = send(app(db.clone()), get(uri)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
        assert_eq!(body["error"]["code"], "not_found", "{uri}");
        assert!(body["error"]["message"].as_str().unwrap().len() > 5);
    }
}

#[sqlx::test]
async fn wrong_method_uses_the_error_shape(db: PgPool) {
    let req = Request::post("/api/health").body(Body::empty()).unwrap();
    let (status, _, body) = send(app(db), req).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(body["error"]["code"], "method_not_allowed");
}

/// A route with the same JSON extractor and body limit that real routes use.
fn echo_app() -> Router {
    use axum::extract::DefaultBodyLimit;
    use zenvora_api::ApiJson;

    #[derive(serde::Deserialize, serde::Serialize)]
    struct Input {
        name: String,
    }
    Router::new()
        .route(
            "/echo",
            axum::routing::post(|ApiJson(input): ApiJson<Input>| async { ApiJson(input) }),
        )
        .layer(DefaultBodyLimit::max(1024 * 1024))
}

fn post_json(body: impl Into<Body>) -> Request<Body> {
    Request::post("/echo")
        .header(header::CONTENT_TYPE, "application/json")
        .body(body.into())
        .unwrap()
}

#[tokio::test]
async fn json_rejections_use_the_error_shape() {
    let (status, _, body) = send(echo_app(), post_json(r#"{"name":"Asha"}"#)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Asha");

    let (status, _, body) = send(echo_app(), post_json("{not json")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");

    let (status, _, body) = send(echo_app(), post_json("{}")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "validation_failed");
    assert_eq!(
        body["error"]["message"],
        "The request body is invalid: missing field `name`"
    );

    let missing_type = Request::post("/echo").body(Body::from("{}")).unwrap();
    let (status, _, body) = send(echo_app(), missing_type).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(body["error"]["code"], "unsupported_media_type");

    let huge = format!(r#"{{"name":"{}"}}"#, "x".repeat(2 * 1024 * 1024));
    let (status, _, body) = send(echo_app(), post_json(huge)).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["error"]["code"], "payload_too_large");
}

#[sqlx::test]
async fn cors_allows_the_web_app_with_credentials(db: PgPool) {
    let preflight = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/health")
        .header(header::ORIGIN, "http://localhost:5173")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
        .header(
            header::ACCESS_CONTROL_REQUEST_HEADERS,
            "content-type,authorization,x-org-id,idempotency-key",
        )
        .body(Body::empty())
        .unwrap();
    let (status, headers, _) = send(app(db.clone()), preflight).await;
    assert!(status.is_success());
    assert_eq!(
        headers[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "http://localhost:5173"
    );
    assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_CREDENTIALS], "true");
    let allowed = headers[header::ACCESS_CONTROL_ALLOW_HEADERS]
        .to_str()
        .unwrap()
        .to_ascii_lowercase();
    for h in ["x-org-id", "idempotency-key", "authorization"] {
        assert!(allowed.contains(h), "{h} allowed");
    }

    let foreign = Request::get("/api/health")
        .header(header::ORIGIN, "https://evil.example")
        .body(Body::empty())
        .unwrap();
    let (_, headers, _) = send(app(db), foreign).await;
    assert!(!headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
}
