use layoutcraft_model::Document;
use layoutcraft_render::scene_from_document;

/// The picture of a page holding `shapes`, as (width, height).
fn picture(shapes: Vec<serde_json::Value>) -> (f64, f64) {
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": shapes }] })).unwrap();
    let scene = scene_from_document(&document, 0).unwrap();
    (scene.width, scene.height)
}

/// The frame of a group that holds nothing to paint (no geometry, text, picture or effect) only spans its members, which count for
/// themselves: it must not widen the picture (the seats of a poker table with their callouts: our picture was 10 % wider and 17 % taller).
#[test]
fn the_frame_of_an_empty_group_does_not_widen_the_picture() {
    let painted = serde_json::json!({ "id": "1", "type": "rect", "x": 100, "y": 100, "w": 200, "h": 100, "fill": "#ccddee", "stroke": "#000000", "strokeWidth": 1.0 });
    let empty = |x: f64, y: f64| serde_json::json!({ "id": "2", "type": "custom", "x": x, "y": y, "w": 900, "h": 700, "fill": "none", "stroke": "none", "strokeWidth": 0.0, "parts": [] });
    let alone = picture(vec![painted.clone()]);
    let with_frame = picture(vec![painted.clone(), empty(-300.0, -200.0)]);
    assert!((alone.0 - with_frame.0).abs() < 1.0 && (alone.1 - with_frame.1).abs() < 1.0, "the empty frame is left out: {alone:?} against {with_frame:?}");
    // a page of nothing but such a frame still gets the frame as its picture
    let only_frame = picture(vec![empty(0.0, 0.0)]);
    assert!(only_frame.0 > 800.0 && only_frame.1 > 600.0, "{only_frame:?}");
}
