//! The compatibility report (D147) is measured from what's mounted: these fail when a
//! compatible endpoint is mounted that no target's spec has, or when the report stops
//! matching the router.

use halite_forge::compat::{self, Status};
use halite_forge::gitea;

#[test]
fn every_compatible_endpoint_is_in_a_target_spec() {
    let (_router, mounted) = gitea::router().finish();
    let unknown = compat::unknown(&mounted);
    assert!(unknown.is_empty(), "mounted, but in no target's spec (a typo in the path?): {unknown:?}");
}

#[test]
fn the_report_counts_what_the_gitea_router_mounts() {
    let (_router, mounted) = gitea::router().finish();
    let report = compat::Report::new(&mounted);
    for summary in report.summaries() {
        let detail = report.detail(summary.id).unwrap();
        assert_eq!(detail.implemented_operations.len(), summary.implemented, "{}", summary.id);
        assert_eq!(summary.implemented + detail.missing_operations.len(), summary.total, "{}", summary.id);
        assert!(
            detail.implemented_operations.iter().all(|op| mounted.contains(op)),
            "{}: only mounted operations count",
            summary.id
        );
        assert_ne!(
            summary.status,
            Status::Supported,
            "{}: nothing is verified by real clients yet",
            summary.id
        );
    }
}
