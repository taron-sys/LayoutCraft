#![cfg(private_fixtures)] // reads the private test corpus (docs/38-private-fixtures.md)
use layoutcraft_vsdx::{import_document, Package};
use std::path::PathBuf;

/// A drawing with an Office and a custom (Azure) theme part whose scheme numbers differ, and no page that states a theme: Visio draws the page without a
/// theme, so its connectors are not the blue of the custom scheme and its background is white.
#[test]
fn pages_without_a_theme_ignore_the_theme_parts_of_a_mixed_drawing() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/Documents/azure-architecture-center/mongodb-atlas-multi-region.vsdx");
    let document = import_document(&Package::open(path).unwrap()).unwrap();
    let page = &document.pages[0];
    assert!(!page.connectors.is_empty());
    assert!(page.connectors.iter().all(|connector| connector.stroke.as_deref() != Some("#4672c4")), "connectors keep the blue of the custom scheme");
}
