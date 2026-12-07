//! Open and Repair through the engine: a package that the strict check finds broken opens as a repaired copy, and a package that cannot be
//! repaired leaves the open drawing alone. Nothing here needs a file of someone else.
use std::collections::BTreeMap;

use layoutcraft_engine::Engine;
use layoutcraft_vsdx::writer::write_package_edit;
use layoutcraft_vsdx::{write_blank_document, BlankOptions, Package};

fn blank() -> Vec<u8> {
    write_blank_document(&BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() }).expect("blank drawing")
}

#[test]
fn a_package_without_content_types_opens_repaired_and_the_report_says_what_was_done() {
    let package = Package::from_bytes(&blank()).expect("package");
    let broken = write_package_edit(&package, BTreeMap::new(), &["[Content_Types].xml".to_string()]).expect("rewrite");
    let mut engine = Engine::new();
    let report: serde_json::Value = serde_json::from_str(&engine.open_repaired(broken.clone(), Some("vsdx")).expect("repairs")).expect("json");
    assert_eq!(engine.page_count(), Some(1));
    assert_eq!(report["fixed"][0]["rule"], "repair-content-types-rebuilt");
    assert_eq!(report["remaining"]["errors"], 0);
    // what the drawing holds now is the repaired package, not the damaged one
    let held = engine.export().expect("a drawing is open").to_vec();
    assert!(Package::from_bytes(&held).expect("opens").contains("[Content_Types].xml"));
    assert_ne!(held, broken);
}

#[test]
fn a_package_that_cannot_be_repaired_leaves_the_open_drawing_alone() {
    let mut engine = Engine::new();
    engine.open(blank()).expect("opens");
    let before = engine.export().expect("open").to_vec();
    let message = engine.open_repaired(b"not a package".to_vec(), None).unwrap_err();
    assert!(message.contains("cannot be repaired"), "{message}");
    assert_eq!(engine.export().expect("still open"), &before[..]);
    // a healthy package is opened as it is, with nothing fixed
    let healthy: serde_json::Value = serde_json::from_str(&engine.open_repaired(blank(), Some("vsdx")).expect("opens")).expect("json");
    assert_eq!(healthy["fixed"].as_array().map(Vec::len), Some(0));
}