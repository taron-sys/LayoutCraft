use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg};

/// (width, height) of the picture of a page with one filled box, from the SVG's viewBox.
fn picture_size(shadow: Option<serde_json::Value>) -> (f64, f64) {
    let mut shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 100, "y": 100, "w": 200, "h": 100, "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.333,
        "parts": [{ "d": "M0 0L200 0L200 100L0 100Z", "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.333 }]
    });
    if let Some(shadow) = shadow {
        shape["shadow"] = shadow;
    }
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let svg = to_svg(&scene_from_document(&document, 0).unwrap());
    let view = svg.split("viewBox=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a viewBox");
    let numbers: Vec<f64> = view.split_whitespace().map(|number| number.parse().unwrap()).collect();
    (numbers[2], numbers[3])
}

/// A shadow moved by (dx, dy) makes the picture wider and higher by that offset once (plus its blur), not twice: the shadow is the box moved,
/// not the box moved and then padded by the offset again.
#[test]
fn a_shadow_adds_its_offset_to_the_picture_once() {
    let (bare_w, bare_h) = picture_size(None);
    let shadow = serde_json::json!({ "dx": 30.0, "dy": 30.0, "blur": 0.0, "color": "#000000", "opacity": 1.0, "kind": 1, "scale": 1.0, "oblique": 0.0 });
    let (w, h) = picture_size(Some(shadow));
    assert!(w >= bare_w + 29.0 && h >= bare_h + 29.0, "the shadow is inside the picture: {w}x{h} against {bare_w}x{bare_h}");
    assert!(w <= bare_w + 31.0 && h <= bare_h + 31.0, "the offset counts once: {w}x{h} against {bare_w}x{bare_h}");
}
