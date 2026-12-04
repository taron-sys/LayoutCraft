#![cfg(private_fixtures)] // reads the private examples (docs/38-private-fixtures.md)
use layoutcraft_vsdx::{import_document, Package};
use std::path::PathBuf;

/// The AWS drawings hold a theme part, but their page states no theme and their connectors name only the bare `THEMEVAL()` of the "Default Svg Style":
/// Visio draws such connectors (and their arrowheads) black, not in the blue of the theme's connector colour (probe export of the page).
#[test]
fn connectors_of_a_page_without_a_theme_keep_the_colour_of_their_line_style() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/drawings/cloud/AWS - Git to S3 Webhooks.vsdx");
    let document = import_document(&Package::open(path).unwrap()).unwrap();
    let page = &document.pages[0];
    assert!(!page.connectors.is_empty());
    assert!(page.connectors.iter().all(|connector| connector.stroke.as_deref() == Some("#000000")), "the connectors are black");
}
