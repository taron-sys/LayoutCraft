use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg};

/// Height of the picture of a page with one narrow shape (20 x 150 px) turned a quarter turn, whose label (about 120 x 19 px) hangs beside
/// it. `text_rot` is the angle Visio gives the text on top of the shape's turn.
fn picture_height(text_rot: f64) -> f64 {
    let shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 400, "y": 150, "w": 20, "h": 150, "stroke": "#000000", "strokeWidth": 1.0, "rot": -90,
        "label": "Customer look up", "fontSize": 16, "textRot": text_rot,
        "textBox": { "x": -24, "y": 81, "w": 119, "h": 19.2 },
        "parts": [{ "d": "M0 0L20 0L20 150L0 150Z", "fill": "none", "stroke": "#000000", "strokeWidth": 1 }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let svg = to_svg(&scene_from_document(&document, 0).unwrap());
    let view = svg.split("viewBox=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a viewBox");
    view.split_whitespace().map(|number| number.parse::<f64>().unwrap()).nth(3).unwrap()
}

/// A label that stays upright on a turned shape (the shape turns by -90 degrees, its text by -270) lies along the picture's width, so it must not
/// make the picture as high as the label is long (Basic UML component: 35 px of empty space above the drawing).
#[test]
fn an_upright_label_on_a_turned_shape_does_not_stretch_the_picture_upwards() {
    let upright = picture_height(-270f64.to_radians());
    let turned = picture_height(0.0);
    assert!(upright + 40.0 < turned, "upright {upright}, turned with the shape {turned}");
}
