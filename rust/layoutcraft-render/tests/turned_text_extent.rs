use layoutcraft_model::Document;
use layoutcraft_render::scene_from_document;

/// The width of the picture of a page with one 400 x 40 text box (no fill, no line) turned by `rot` degrees.
fn width_of(rot: f64) -> f64 {
    let shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 100, "y": 100, "w": 400, "h": 40, "rot": rot, "label": "Plan",
        "fill": "none", "stroke": "none", "strokeWidth": 0.0, "fontSize": 12.0, "align": "center"
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    scene_from_document(&document, 0).unwrap().width
}

/// A shape that paints nothing and holds only text is exported by Visio as the text; turned, it is the turned text (the labels of the PDCA
/// diagram turned by 15 degrees: our page was 21 px wider than Visio's, whose picture ends with the text).
#[test]
fn a_turned_text_only_shape_is_sized_by_its_text_not_its_frame() {
    assert!(width_of(0.0) < 200.0, "the unturned box is already sized by its text: {}", width_of(0.0));
    assert!(width_of(-15.0) < 200.0, "the turned box is sized by its text: {}", width_of(-15.0));
}
