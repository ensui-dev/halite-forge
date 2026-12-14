//! Halite Forge: Git hosting, code review, CI and the package registry for the Halite suite.
//!
//! The server is an API only; the web frontend is the Next.js app in `web/` (D115). Two APIs:
//! - Forge's own, at `/api/forge/v1`, described by an OpenAPI document checked in at
//!   `web/lib/api/openapi.json` (see [`api`]), for the web and phone apps;
//! - the Gitea/Forgejo-compatible one, at `/api/v1`, for outside tools (D135).
//!
//! The requirements are in docs-halite, `forge/01-requirements.md`.

pub mod api;
pub mod compat;
pub mod config;
pub mod db;
pub mod gitea;

use std::sync::Arc;

use axum::Router;
use halite_core::About;

/// What the server needs to answer requests.
#[derive(Clone)]
pub struct AppState {
    /// The database.
    pub pool: db::PgPool,
    /// This binary's name and version.
    pub about: About,
}

/// Every route the server answers.
pub fn router(state: AppState) -> Router {
    let (gitea, mounted) = gitea::router().finish();
    let report = Arc::new(compat::Report::new(&mounted));
    api::router(report).nest("/api/v1", gitea).with_state(state)
}
