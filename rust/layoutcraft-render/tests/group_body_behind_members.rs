use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, SceneItem};

/// The painting order of a group with a label background and one member: the visio ids, back to front.
fn order(group_fill: &str) -> Vec<String> {
    let group = serde_json::json!({
        "id": "g", "visioId": "1", "type": "rect", "x": 100, "y": 100, "w": 200, "h": 100, "label": "Card", "textBkgnd": "#ffffff",
        "fill": group_fill, "stroke": "#000000", "strokeWidth": 1.0, "z": 0.0
    });
    let member = serde_json::json!({
        "id": "m", "visioId": "2", "type": "rect", "x": 120, "y": 120, "w": 60, "h": 40, "fill": "#cc0000", "stroke": "#000000", "strokeWidth": 1.0, "z": 1.0,
        "group": { "id": "1" }
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [group, member] }] })).unwrap();
    scene_from_document(&document, 0)
        .unwrap()
        .items
        .iter()
        .filter_map(|item| match item {
            SceneItem::Shape(shape) => shape.visio_id.clone(),
            _ => None,
        })
        .collect()
}

/// Visio paints a group's own body, then its members, then its text. Raising the whole group over its members for the sake of a label
/// background also laid the body's fill over their pictures (the card of an Endace master showed as a blank gradient); a group with no
/// filled body is still raised, so that its label stays on top.
#[test]
fn a_filled_group_body_stays_behind_its_members() {
    assert_eq!(order("#dddddd"), ["1", "2"], "the filled body is behind the member");
    assert_eq!(order("none"), ["2", "1"], "a body that paints nothing is raised so that its label lies over the member");
}
