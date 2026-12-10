use layoutcraft_model::Document;
use layoutcraft_render::scene_from_document;

/// The width of the picture of a page with one 200 x 100 px box and the given extra fields.
fn width_with(extra: serde_json::Value) -> f64 {
    let mut shape = serde_json::json!({ "id": "1", "type": "rect", "x": 100, "y": 100, "w": 200, "h": 100, "fill": "#c0392b", "stroke": "#000000", "strokeWidth": 1.0 });
    for (key, value) in extra.as_object().unwrap() {
        shape[key] = value.clone();
    }
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    scene_from_document(&document, 0).unwrap().width
}

/// Probed with synthetic shapes in Visio: a glow reaches about 0.8 of its size beyond the shape (not all of it), and soft edges fade
/// inwards, so they add nothing outside the box.
#[test]
fn a_glow_reaches_less_than_its_size_and_soft_edges_reach_nowhere() {
    let plain = width_with(serde_json::json!({}));
    let glow = width_with(serde_json::json!({ "glow": { "radius": 30.0, "color": "#ff0000", "opacity": 1.0 } }));
    let soft = width_with(serde_json::json!({ "softEdge": { "radius": 30.0 } }));
    assert!(glow > plain + 2.0 * 20.0 && glow < plain + 2.0 * 30.0, "a glow of 30 px adds less than 30 px a side: {plain} -> {glow}");
    assert!((soft - plain).abs() < 1.0, "soft edges add nothing: {plain} -> {soft}");
}
