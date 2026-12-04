use layoutcraft_model::Document;
use layoutcraft_render::scene_from_document;

/// The height of the picture of a page with one painted box `h` px high holding the label "S" of 20 px (15 pt).
fn height_of_page(h: f64) -> f64 {
    let shape = serde_json::json!({
        "id": "1", "type": "custom", "x": 10, "y": 10, "w": 24, "h": h, "label": "S", "fontSize": 15.0, "fontFamily": "Arial", "text": "S", "align": "center",
        "parts": [{ "d": format!("M0 0L24 0L24 {h}L0 {h}Z"), "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.0 }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    scene_from_document(&document, 0).unwrap().height
}

/// A label a little taller than its box (the "S" of the actor icons of the GIT sequence diagrams: a 20 px glyph box over a 17 px frame) does not
/// hang below the shape: Visio's picture ends with the shape, ours had 11 px of room for a label beneath it. A label that is clearly taller
/// than its box still gets the room.
#[test]
fn a_label_that_overshoots_its_box_slightly_adds_no_hanging_room() {
    let slight = height_of_page(15.5);
    let clear = height_of_page(10.0);
    assert!(slight < 25.0, "the page is the box and the overshoot: {slight}");
    assert!(clear > slight, "a label that clearly hangs keeps its room: {clear} against {slight}");
}
