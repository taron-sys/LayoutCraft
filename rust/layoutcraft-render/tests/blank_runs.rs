use layoutcraft_model::Document;
use layoutcraft_render::scene_from_document;

/// The picture of a page with one painted box 120 px wide and 10 px high holding the left-aligned label `label` (11 pt).
fn scene_of(label: &str) -> (f64, f64) {
    let shape = serde_json::json!({
        "id": "1", "type": "custom", "x": 10, "y": 10, "w": 120, "h": 10, "label": label, "fontSize": 11.0, "fontFamily": "Arial", "align": "left", "vAlign": "top",
        "parts": [{ "d": "M0 0L120 0L120 10L0 10Z", "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.0 }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let scene = scene_from_document(&document, 0).unwrap();
    (scene.width, scene.height)
}

/// Labels padded with runs of blanks (the messages of the GIT sequence diagrams: "Fast-forward" followed by 98 blanks, then the next sentence)
/// take the room of the blanks when a line is filled, so the next sentence starts a new line, and the blanks that hang at the end of that line
/// reach the picture's edge although nothing is drawn there.
#[test]
fn a_run_of_blanks_takes_its_room_in_the_line_and_hangs_into_the_picture() {
    let (_, one_space) = scene_of("aaa bbb ccc");
    let (width_padded, padded) = scene_of(&format!("aaa{}bbb ccc", " ".repeat(40)));
    assert!(padded > one_space, "the blanks push the next word to a new line: {padded} against {one_space}");
    let (width_plain, _) = scene_of("aaa bbb ccc");
    assert!(width_padded > width_plain + 20.0, "the blanks at the end of the line widen the picture: {width_padded} against {width_plain}");
}
