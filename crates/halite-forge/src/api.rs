//! The HTTP surface.
//!
//! - `GET /healthz`: the suite's health report (`halite_core::Health`), 503 when down.
//! - Forge's own API, `/api/forge/v1` (D135): JSON, described by the OpenAPI document
//!   [`openapi_json`], checked in at `web/lib/api/openapi.json`. Errors are RFC 9457 problem
//!   documents (`application/problem+json`) with a `code` for programs, as in Halite Deploy.
//! - `GET /api/forge/v1/compatibility` and `GET /api/forge/v1/compatibility/{target}`: how far
//!   Forge implements each other Git host's interface, measured from what's mounted (D147).
//!   Public, no sign-in.
//! - The Gitea/Forgejo-compatible API, `/api/v1` (D135): see [`crate::gitea`].
//!
//! Anything else is a 404 problem document.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use halite_core::{Check, Health, Status};
use serde::Serialize;
use utoipa::ToSchema;

use crate::AppState;
use crate::compat::{Report, TargetDetail, TargetSummary};

/// The routes, before the state is attached; `report` is the compatibility of what's mounted.
pub fn router(report: Arc<Report>) -> Router<AppState> {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/forge/v1/compatibility", get(compatibility))
        .route("/api/forge/v1/compatibility/{target}", get(compatibility_target))
        .layer(Extension(report))
        .fallback(not_found)
}

/// The compatibility report changes only with a new release; let caches keep it a while.
const COMPATIBILITY_CACHE: &str = "public, max-age=300";

/// Every other Git host interface Forge measures itself against, in short.
#[utoipa::path(get, path = "/compatibility", responses((status = 200, body = Vec<TargetSummary>)))]
async fn compatibility(Extension(report): Extension<Arc<Report>>) -> Response {
    ([(header::CACHE_CONTROL, COMPATIBILITY_CACHE)], axum::Json(report.summaries())).into_response()
}

/// One interface in full: which operations Forge implements, and which it doesn't yet.
#[utoipa::path(
    get,
    path = "/compatibility/{target}",
    params(("target" = String, Path, description = "The interface, e.g. `gitea-api`.")),
    responses(
        (status = 200, body = TargetDetail),
        (status = 404, description = "There's no such interface.", body = Problem)
    )
)]
async fn compatibility_target(
    Extension(report): Extension<Arc<Report>>,
    Path(target): Path<String>,
) -> Response {
    match report.detail(&target) {
        Some(detail) => ([(header::CACHE_CONTROL, COMPATIBILITY_CACHE)], axum::Json(detail)).into_response(),
        None => {
            Problem::new(StatusCode::NOT_FOUND, "not_found", "There's no such interface.").into_response()
        }
    }
}

async fn healthz(State(state): State<AppState>) -> Response {
    let database = if halite_db::healthy(&state.pool).await {
        Check { name: "database", status: Status::Ok, detail: None }
    } else {
        Check { name: "database", status: Status::Down, detail: Some("the database doesn't answer".into()) }
    };
    let health = Health::new(state.about, vec![database]);
    let code = if health.status == Status::Down { StatusCode::SERVICE_UNAVAILABLE } else { StatusCode::OK };
    (code, [(header::CACHE_CONTROL, "no-store")], axum::Json(health)).into_response()
}

async fn not_found() -> Response {
    Problem::new(StatusCode::NOT_FOUND, "not_found", "There's nothing at this address.").into_response()
}

/// An error (RFC 9457).
#[derive(Debug, Serialize, ToSchema)]
pub struct Problem {
    /// Always `about:blank`.
    #[serde(rename = "type")]
    pub kind: String,
    /// The HTTP status's name.
    pub title: String,
    /// The HTTP status.
    pub status: u16,
    /// What went wrong, as a sentence.
    pub detail: String,
    /// What went wrong, for programs (e.g. `not_found`).
    pub code: String,
}

impl Problem {
    /// A problem with this status, code and sentence.
    #[must_use]
    pub fn new(status: StatusCode, code: &str, detail: &str) -> Self {
        Self {
            kind: "about:blank".into(),
            title: status.canonical_reason().unwrap_or("Error").into(),
            status: status.as_u16(),
            detail: detail.into(),
            code: code.into(),
        }
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let body = serde_json::to_vec(&self).unwrap_or_default();
        (status, [(header::CONTENT_TYPE, "application/problem+json")], body).into_response()
    }
}

/// Forge's own API, described for the web and phone apps (D135).
#[derive(utoipa::OpenApi)]
#[openapi(
    info(title = "Halite Forge API", version = "1", description = "Forge's own API, for its web and phone apps."),
    servers((url = "/api/forge/v1")),
    paths(compatibility, compatibility_target),
    components(schemas(Problem))
)]
struct ForgeApi;

/// The OpenAPI document of Forge's own API, as pretty JSON with a final newline. The web
/// frontend's types are generated from it (`web/lib/api`).
#[must_use]
pub fn openapi_json() -> String {
    use utoipa::OpenApi as _;
    let mut json = ForgeApi::openapi().to_pretty_json().unwrap_or_default();
    json.push('\n');
    json
}
