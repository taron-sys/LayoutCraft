use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg};

/// Width of the picture of a page with one box whose outline is `d`.
fn picture_width(d: &str) -> f64 {
    let shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 100, "y": 100, "w": 800, "h": 400, "stroke": "#000000", "strokeWidth": 1.333,
        "parts": [{ "d": d, "fill": "none", "stroke": "#000000", "strokeWidth": 1.333 }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let svg = to_svg(&scene_from_document(&document, 0).unwrap());
    let view = svg.split("viewBox=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a viewBox");
    view.split_whitespace().map(|number| number.parse::<f64>().unwrap()).nth(2).unwrap()
}

/// A moveto that no drawing follows (a spline row starts at the box corner and then jumps to its first point) is no ink: it must not
/// stretch the picture to the box corner.
#[test]
fn a_moveto_without_drawing_does_not_widen_the_picture() {
    let curve = "M300 100L500 50L700 100L500 300Z";
    let plain = picture_width(curve);
    let with_move = picture_width(&format!("M0 400{curve}"));
    assert!((plain - with_move).abs() < 0.01, "{with_move} against {plain}");
}
