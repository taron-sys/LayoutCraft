use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg};

/// The SVG of a page with one 100 x 40 box with a bevel; `painted` gives its geometry a fill.
fn svg_of(painted: bool) -> String {
    let fill = if painted { "#4472c4" } else { "none" };
    let shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 20, "y": 20, "w": 100, "h": 40, "bevel": { "kind": 11, "width": 12.0, "height": 8.0 },
        "parts": [{ "d": "M0 0L100 0L100 40L0 40Z", "fill": fill, "stroke": "none", "strokeWidth": 0.0 }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    to_svg(&scene_from_document(&document, 0).unwrap())
}

/// A bevel shapes the paint of a shape: the heading of the HR flowchart (no fill, no line, a bevel and a reflection in its cells) is only its
/// text in Visio's export, where we drew the grey bevel ring around the empty box.
#[test]
fn a_shape_that_paints_nothing_has_no_bevel() {
    assert!(svg_of(true).contains("bevel"), "a filled shape keeps its bevel");
    assert!(!svg_of(false).contains("bevel"), "geometry with neither fill nor line has no bevel");
}
