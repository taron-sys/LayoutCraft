#![cfg(private_fixtures)] // reads the private test corpus (docs/38-private-fixtures.md)
use layoutcraft_vsdx::{import_document, Package};
use std::path::PathBuf;

/// The text of a themed shape takes the theme's font style: the boxes of the HR flowchart come out bold in Visio (Character.Style 17), through
/// QuickStyleFontMatrix, the active variation's `fontIdx` and the theme's `vt:fontStyles`, though neither the shape nor its style names a Style.
#[test]
fn text_takes_the_font_style_of_the_theme() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/learning/Visio2013-StepByStep/Chapter08/HR Recruiting Flowchart for Chapter08B_start.vsdx");
    let document = import_document(&Package::open(source).unwrap()).unwrap();
    let shape = document
        .pages
        .iter()
        .flat_map(|page| &page.shapes)
        .find(|shape| shape.label == "Fill out tax forms")
        .expect("the tax forms box");
    let rich = serde_json::to_string(&shape.rich).unwrap();
    assert!(rich.contains("\"bold\":true"), "the themed text is bold: {rich}");
}
