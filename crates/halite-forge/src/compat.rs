//! Compatibility with other Git hosts (D147): what Forge implements of their interfaces, measured
//! from the code rather than written by hand.
//!
//! - **Declared by mounting.** A compatible endpoint is mounted only through [`CompatRouter`],
//!   which records it as it adds the route, so the record and the router can't disagree.
//! - **Measured against the real interface.** Each [`Target`]'s interface is the list of
//!   operations in its published spec, checked in under `compat/` and written by
//!   `scripts/compat-spec.py` (methods and paths only). Coverage is how many of those operations
//!   Forge mounts. A mounted endpoint that's in no target's list is a mistake, and a test fails.
//! - **Verified by real clients.** A target is `supported` only when conformance runs with its
//!   real clients pass for everything mounted. Until those runs exist, implemented operations
//!   count as `untested`, never as supported.

use std::collections::BTreeSet;

use axum::Router;
use axum::handler::Handler;
use axum::routing::{MethodFilter, on};
use serde::Serialize;
use utoipa::ToSchema;

/// The kind of interface a target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    /// A Git host's HTTP API (e.g. Gitea's `/api/v1`).
    GitHostApi,
    /// A CI runner's protocol.
    Runner,
    /// A CI workflow file format.
    WorkflowFormat,
    /// A package registry protocol.
    PackageRegistry,
    /// Moving repositories in or out.
    ImportExport,
    /// Mirroring to or from another Git host.
    Mirror,
}

/// Another Git host's interface that Forge implements some or all of.
#[derive(Debug)]
pub struct Target {
    /// Stable identifier, e.g. `gitea-api`.
    pub id: &'static str,
    /// Display name, e.g. `Gitea API`.
    pub name: &'static str,
    /// What kind of interface it is.
    pub area: Area,
    /// The upstream version the operation list was taken from.
    pub version: &'static str,
    /// The operation list (`compat/<name>-<version>.txt`).
    operations: &'static str,
}

/// Every target, in display order.
pub const TARGETS: &[Target] = &[
    Target {
        id: "gitea-api",
        name: "Gitea API",
        area: Area::GitHostApi,
        version: "28.4.0",
        operations: include_str!("../compat/gitea-28.4.0.txt"),
    },
    Target {
        id: "forgejo-api",
        name: "Forgejo API",
        area: Area::GitHostApi,
        version: "17.0.3",
        operations: include_str!("../compat/forgejo-17.0.3.txt"),
    },
];

/// One HTTP operation: a method and a path in the spec's form (`/repos/{owner}/{repo}`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
pub struct Operation {
    /// The HTTP method, upper case.
    pub method: String,
    /// The path, relative to the API's base, with `{name}` parameters.
    pub path: String,
}

impl Operation {
    fn new(method: &str, path: &str) -> Self {
        Self { method: method.to_owned(), path: path.to_owned() }
    }
}

impl Target {
    /// The operations of the target's published spec.
    #[must_use]
    pub fn operations(&self) -> BTreeSet<Operation> {
        self.operations
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| l.split_once(' ').map(|(m, p)| Operation::new(m, p)))
            .collect()
    }
}

/// A router for compatible endpoints that records each one it mounts.
pub struct CompatRouter<S> {
    router: Router<S>,
    mounted: Vec<Operation>,
}

impl<S: Clone + Send + Sync + 'static> Default for CompatRouter<S> {
    fn default() -> Self {
        Self { router: Router::new(), mounted: Vec::new() }
    }
}

impl<S: Clone + Send + Sync + 'static> CompatRouter<S> {
    /// Mounts `handler` for `method` (e.g. `GET`) at `path` (the spec's form) and records it.
    ///
    /// # Panics
    /// If `method` isn't an HTTP method axum routes by.
    #[must_use]
    pub fn route<H, T>(mut self, method: &'static str, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, S>,
        T: 'static,
    {
        let filter = match method {
            "GET" => MethodFilter::GET,
            "PUT" => MethodFilter::PUT,
            "POST" => MethodFilter::POST,
            "DELETE" => MethodFilter::DELETE,
            "PATCH" => MethodFilter::PATCH,
            "HEAD" => MethodFilter::HEAD,
            "OPTIONS" => MethodFilter::OPTIONS,
            other => panic!("not an HTTP method: {other}"),
        };
        self.router = self.router.route(path, on(filter, handler));
        self.mounted.push(Operation::new(method, path));
        self
    }

    /// The router, and every operation mounted on it.
    pub fn finish(self) -> (Router<S>, Vec<Operation>) {
        (self.router, self.mounted)
    }
}

/// How far Forge implements a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Every operation is implemented and verified with the target's real clients.
    Supported,
    /// Some operations are implemented and verified with real clients; others aren't yet.
    Partial,
    /// Some operations are implemented, but none is verified with real clients yet.
    Untested,
    /// Nothing is implemented yet.
    NotYet,
}

impl Status {
    fn of(implemented: usize, verified: usize, total: usize) -> Self {
        match (implemented, verified) {
            (0, _) => Self::NotYet,
            (_, 0) => Self::Untested,
            (_, v) if v == total => Self::Supported,
            _ => Self::Partial,
        }
    }
}

/// One target's compatibility in short.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TargetSummary {
    /// Stable identifier, e.g. `gitea-api`.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// What kind of interface it is.
    pub area: Area,
    /// The upstream version measured against.
    pub version: &'static str,
    /// How far it's implemented.
    pub status: Status,
    /// Operations of the target that Forge implements.
    pub implemented: usize,
    /// Implemented operations that conformance runs with real clients have verified.
    pub verified: usize,
    /// All operations of the target.
    pub total: usize,
}

/// One target's compatibility in full.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TargetDetail {
    /// The summary.
    #[serde(flatten)]
    pub summary: TargetSummary,
    /// The operations Forge implements.
    pub implemented_operations: Vec<Operation>,
    /// The operations Forge doesn't implement yet.
    pub missing_operations: Vec<Operation>,
}

/// Forge's compatibility with every target, from what's mounted.
#[derive(Debug, Clone)]
pub struct Report {
    details: Vec<TargetDetail>,
}

impl Report {
    /// Measures the mounted operations against every target.
    #[must_use]
    pub fn new(mounted: &[Operation]) -> Self {
        let mounted: BTreeSet<&Operation> = mounted.iter().collect();
        let details = TARGETS
            .iter()
            .map(|target| {
                let all = target.operations();
                let (implemented, missing): (Vec<Operation>, Vec<Operation>) =
                    all.iter().cloned().partition(|op| mounted.contains(op));
                // No conformance runs exist yet, so nothing is verified.
                let verified = 0;
                let summary = TargetSummary {
                    id: target.id,
                    name: target.name,
                    area: target.area,
                    version: target.version,
                    status: Status::of(implemented.len(), verified, all.len()),
                    implemented: implemented.len(),
                    verified,
                    total: all.len(),
                };
                TargetDetail { summary, implemented_operations: implemented, missing_operations: missing }
            })
            .collect();
        Self { details }
    }

    /// Every target in short.
    #[must_use]
    pub fn summaries(&self) -> Vec<TargetSummary> {
        self.details.iter().map(|d| d.summary.clone()).collect()
    }

    /// One target in full.
    #[must_use]
    pub fn detail(&self, id: &str) -> Option<&TargetDetail> {
        self.details.iter().find(|d| d.summary.id == id)
    }
}

/// Mounted operations that are in no target's spec: each one is a mistake (a typo in a path,
/// or an endpoint no Git host has).
#[must_use]
pub fn unknown(mounted: &[Operation]) -> Vec<Operation> {
    let known: BTreeSet<Operation> = TARGETS.iter().flat_map(Target::operations).collect();
    mounted.iter().filter(|op| !known.contains(op)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_has_a_readable_operation_list() {
        for target in TARGETS {
            let ops = target.operations();
            assert!(ops.len() > 100, "{}: {} operations", target.id, ops.len());
            for op in &ops {
                assert!(
                    ["GET", "PUT", "POST", "DELETE", "PATCH", "HEAD", "OPTIONS"]
                        .contains(&op.method.as_str()),
                    "{}: {op:?}",
                    target.id
                );
                assert!(op.path.starts_with('/'), "{}: {op:?}", target.id);
            }
        }
        let ids: BTreeSet<_> = TARGETS.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), TARGETS.len(), "target ids are unique");
    }

    #[test]
    fn status_follows_what_is_implemented_and_verified() {
        assert_eq!(Status::of(0, 0, 10), Status::NotYet);
        assert_eq!(Status::of(3, 0, 10), Status::Untested);
        assert_eq!(Status::of(3, 2, 10), Status::Partial);
        assert_eq!(Status::of(10, 10, 10), Status::Supported);
    }

    #[test]
    fn coverage_counts_only_operations_in_the_spec() {
        let mounted = vec![
            Operation::new("GET", "/version"),
            Operation::new("GET", "/repos/{owner}/{repo}"),
            Operation::new("GET", "/not/a/real/endpoint"),
        ];
        let report = Report::new(&mounted);
        let gitea = report.detail("gitea-api").unwrap();
        assert_eq!(gitea.summary.implemented, 2);
        assert_eq!(gitea.summary.status, Status::Untested);
        assert_eq!(gitea.summary.implemented + gitea.missing_operations.len(), gitea.summary.total);
        assert!(!gitea.missing_operations.contains(&Operation::new("GET", "/version")));
        assert_eq!(unknown(&mounted), vec![Operation::new("GET", "/not/a/real/endpoint")]);
        assert!(report.detail("nope").is_none());
    }

    #[test]
    fn the_router_records_what_it_mounts() {
        async fn ok() {}
        let (_router, mounted) = CompatRouter::<()>::default()
            .route("GET", "/repos/{owner}/{repo}", ok)
            .route("DELETE", "/repos/{owner}/{repo}", ok)
            .finish();
        assert_eq!(
            mounted,
            vec![
                Operation::new("GET", "/repos/{owner}/{repo}"),
                Operation::new("DELETE", "/repos/{owner}/{repo}")
            ]
        );
    }
}
