//! The Gitea/Forgejo-compatible API, at `/api/v1` (D135), for outside tools: tea, Renovate,
//! Woodpecker, the stock runners, GitLab's Gitea importer, and Halite Deploy's Forgejo code.
//!
//! Every endpoint is mounted through [`CompatRouter`], so the compatibility report (D147)
//! counts exactly what is served. None is implemented yet.

use crate::AppState;
use crate::compat::CompatRouter;

/// The compatible endpoints.
#[must_use]
pub fn router() -> CompatRouter<AppState> {
    CompatRouter::default()
}
