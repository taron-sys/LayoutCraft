#![cfg(private_fixtures)] // reads the private test corpus (docs/38-private-fixtures.md)
use layoutcraft_vsdx::{import_document, Package};
use std::path::PathBuf;

/// A shape that names no QuickStyleEffectsMatrix itself (the Process box of a flowchart master) takes it from its style chain: Visio reports
/// ShdwPattern 1, an offset, a blur of 0.0417 in and a transparency of 0.78 for it, so the box casts the theme shadow like the terminator
/// next to it (whose master names matrix 102).
#[test]
fn a_shape_takes_the_theme_shadow_of_its_style_chain() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/learning/Visio2013-StepByStep/Chapter02/Quick Draw_start.vsdx");
    let document = import_document(&Package::open(source).unwrap()).unwrap();
    let page = &document.pages[1];
    let process = page.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some("6")).expect("the Process box");
    let shadow = process.shadow.as_ref().expect("the Process box casts the theme shadow");
    assert!(shadow.blur > 3.0 && shadow.blur < 5.0, "blur 0.0417 in is 4 px: {}", shadow.blur);
    assert!((shadow.opacity - 0.22).abs() < 0.01, "transparency 0.78: {}", shadow.opacity);
}
