use layoutcraft_model::Document;
use layoutcraft_render::scene_from_document;

/// Visio ends the picture with the painted box of a group, not with its frame: the rounded boxes of the GIT sequence diagrams are drawn 94 %
/// of the group's height (a group of 1.97 in holds a box of 1.86 in), and Visio's pages are 10 px shorter than the frames made them.
#[test]
fn the_picture_ends_with_the_painted_box_when_it_is_a_bit_shorter_than_the_frame() {
    let shape = serde_json::json!({
        "id": "1", "type": "custom", "x": 10, "y": 10, "w": 60, "h": 100,
        "parts": [{ "d": "M0 6L60 6L60 100L0 100Z", "fill": "#f0f0f0", "stroke": "none", "strokeWidth": 0.0 }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let scene = scene_from_document(&document, 0).unwrap();
    assert!(scene.height < 97.0, "the 100 px frame is not the extent: {}", scene.height);
}
