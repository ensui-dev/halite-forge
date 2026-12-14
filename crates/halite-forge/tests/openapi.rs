//! Forge's own API's OpenAPI document is checked in (`web/lib/api/openapi.json`), and the web
//! frontend's types will be generated from it: this fails when the API changes without the
//! document. `UPDATE_OPENAPI=1 cargo test -p halite-forge --test openapi` writes the new one.

use std::path::Path;

#[test]
fn the_checked_in_openapi_document_is_current() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/lib/api/openapi.json");
    let current = halite_forge::api::openapi_json();
    if std::env::var_os("UPDATE_OPENAPI").is_some() {
        std::fs::write(&path, &current).unwrap();
    }
    let checked_in = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        checked_in == current,
        "web/lib/api/openapi.json is out of date: run `UPDATE_OPENAPI=1 cargo test -p halite-forge --test openapi`"
    );
}

#[test]
fn the_document_is_forge_s_own_api() {
    let doc: serde_json::Value = serde_json::from_str(&halite_forge::api::openapi_json()).unwrap();
    assert_eq!(doc["servers"][0]["url"], "/api/forge/v1");
    assert!(doc["components"]["schemas"]["Problem"].is_object());
    for path in ["/compatibility", "/compatibility/{target}"] {
        assert!(doc["paths"][path]["get"].is_object(), "{path}");
    }
    let statuses = &doc["components"]["schemas"]["Status"]["enum"];
    assert_eq!(statuses.as_array().map(Vec::len), Some(4), "{statuses}");
}
