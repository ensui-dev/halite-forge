//! The HTTP surface: the health check and the answer for unknown addresses.

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use halite_core::About;
use halite_db::testing::TestDb;
use halite_forge::{AppState, router};
use http_body_util::BodyExt as _;
use tower::ServiceExt as _;

const ABOUT: About = About::new("halite-forge", "0.0.0-test");

async fn get(state: AppState, path: &str) -> (StatusCode, axum::http::HeaderMap, serde_json::Value) {
    let response = router(state).oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (parts.status, parts.headers, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn healthz_reports_the_database() {
    let db = TestDb::new().await;
    let (status, headers, body) = get(AppState { pool: db.pool.clone(), about: ABOUT }, "/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(body["status"], "ok");
    assert_eq!(body["about"]["name"], "halite-forge");
    assert_eq!(body["checks"][0]["name"], "database");

    db.pool.close().await;
    let (status, _, body) = get(AppState { pool: db.pool.clone(), about: ABOUT }, "/healthz").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "down");
}

#[tokio::test]
async fn an_unknown_address_is_a_problem_document() {
    let db = TestDb::new().await;
    for path in ["/", "/api/forge/v1/nothing", "/api/v1/version"] {
        let (status, headers, body) = get(AppState { pool: db.pool.clone(), about: ABOUT }, path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json", "{path}");
        assert_eq!(body["code"], "not_found", "{path}");
        assert_eq!(body["status"], 404, "{path}");
        assert_eq!(body["type"], "about:blank", "{path}");
    }
}
