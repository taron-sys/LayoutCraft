//! The fresh writer keeps a page's layers and the shapes' layer membership. The drawing is made here: a blank drawing read back as a
//! model, with shapes and layers added.
use std::io::Cursor;

use layoutcraft_model::Document;
use layoutcraft_vsdx::{import_document, write_blank_document, write_fresh_document, BlankOptions, Package};
use serde_json::json;

fn blank() -> Document {
    let options = BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() };
    import_document(&Package::from_reader(Cursor::new(write_blank_document(&options).unwrap())).unwrap()).unwrap()
}

fn shape(id: &str, x: f64, layers: &[u32]) -> serde_json::Value {
    json!({"type": "shape", "visioId": id, "x": x, "y": 96.0, "w": 96.0, "h": 48.0, "rot": 0.0, "flipX": false, "flipY": false, "label": id,
        "layers": layers, "parts": []})
}

fn written(document: &Document) -> (Package, Document) {
    let package = Package::from_reader(Cursor::new(write_fresh_document(document).unwrap())).unwrap();
    let back = import_document(&package).unwrap();
    (package, back)
}

#[test]
fn layers_and_membership_survive_a_fresh_write() {
    let mut document = blank();
    let page = &mut document.pages[0];
    page.layers = serde_json::from_value(json!([
        {"index": 0, "name": "Walls", "visible": true, "print": true, "locked": false},
        {"index": 1, "name": "Notes & hidden", "visible": false, "print": false, "locked": true}
    ]))
    .unwrap();
    page.shapes = serde_json::from_value(json!([shape("1", 96.0, &[0]), shape("2", 288.0, &[1, 0]), shape("3", 480.0, &[])])).unwrap();
    let (_, back) = written(&document);
    let page = &back.pages[0];
    let layer = |name: &str| page.layers.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("the layer {name}"));
    let (walls, notes) = (layer("Walls"), layer("Notes & hidden"));
    assert!(walls.visible && walls.print && !walls.locked);
    assert!(!notes.visible && !notes.print && notes.locked);
    let on = |label: &str| page.shapes.iter().find(|s| s.label == label).unwrap().layers.clone();
    assert_eq!(on("1"), [walls.index]);
    let mut both = on("2");
    both.sort_unstable();
    assert_eq!(both, [walls.index.min(notes.index), walls.index.max(notes.index)]);
    assert!(on("3").is_empty());
}

#[test]
fn a_page_without_layers_gets_no_layer_section() {
    let mut document = blank();
    document.pages[0].shapes = serde_json::from_value(json!([shape("1", 96.0, &[])])).unwrap();
    let (package, back) = written(&document);
    assert!(back.pages[0].layers.is_empty());
    let pages = package.text("visio/pages/pages.xml").unwrap();
    assert!(!pages.contains("<Section N='Layer'"));
}
