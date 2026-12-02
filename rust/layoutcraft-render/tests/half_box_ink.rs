use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg};

/// Height of the picture of a page with one box (10 x `h` px) whose only ink is a filled diamond 200 px high, wider than the box, in its middle.
fn picture_height(h: f64) -> f64 {
    let shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 100, "y": 100, "w": 10, "h": h, "stroke": "#000000", "strokeWidth": 1.333,
        "parts": [{ "d": "M0 300L100 200L0 100L-100 200Z", "fill": "#000000", "stroke": "none", "strokeWidth": 0 }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let svg = to_svg(&scene_from_document(&document, 0).unwrap());
    let view = svg.split("viewBox=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a viewBox");
    view.split_whitespace().map(|number| number.parse::<f64>().unwrap()).nth(3).unwrap()
}

/// A box twice as high as its ink does not stretch the picture: ink covering exactly half of the box counts as "less than" the box,
/// as for a milestone diamond that Visio exports by its ink only (gantt stencil, 25 x 25 px).
#[test]
fn ink_covering_half_the_box_is_exported_by_its_ink() {
    let half = picture_height(400.0);
    assert!(half < 210.0, "the picture is the diamond, not the box: {half}");
}
