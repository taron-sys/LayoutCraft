use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, SceneItem};

/// The scene text of the one shape of a page whose label is "Title", with `text_in_body` as given.
fn drawn_text(text_in_body: bool) -> Option<String> {
    let shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 100, "y": 100, "w": 200, "h": 80, "label": "Title", "textInBody": text_in_body,
        "parts": [{ "d": "M0 0L200 0L200 80L0 80Z", "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.0 }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let scene = scene_from_document(&document, 0).unwrap();
    scene.items.iter().find_map(|item| match item {
        SceneItem::Shape(shape) => Some(shape.text.as_ref().map(|text| format!("{text:?}"))),
        SceneItem::Connector(_) => None,
    })?
}

/// A shape whose text the group body already paints keeps its label (editing, export) but the scene draws no second copy of it.
#[test]
fn a_shape_whose_text_the_body_paints_has_no_text_in_the_scene() {
    assert!(drawn_text(false).is_some_and(|text| text.contains("Title")), "an ordinary shape draws its label");
    assert!(drawn_text(true).is_none(), "the body paints it");
}

/// The flag is a model field that is left out of the JSON while it is false, so saved models and goldens do not change.
#[test]
fn the_flag_is_not_serialized_while_false() {
    let shape: layoutcraft_model::Shape = serde_json::from_value(serde_json::json!({ "id": "1", "type": "rect", "x": 0, "y": 0, "w": 1, "h": 1 })).unwrap();
    assert!(!serde_json::to_string(&shape).unwrap().contains("textInBody"));
    let mut painted = shape.clone();
    painted.text_in_body = true;
    let round: layoutcraft_model::Shape = serde_json::from_str(&serde_json::to_string(&painted).unwrap()).unwrap();
    assert!(round.text_in_body, "the flag survives a save and reload");
}

/// The scene index of the shape drawing the page-number text "7", on a page with a title block (a body with that text), a grey circle
/// after it and the member shape of the text after the circle; and the index of the circle.
fn page_number_order() -> (Option<usize>, usize) {
    let sub = serde_json::json!({ "x": 100, "y": 20, "w": 40, "h": 20, "text": "7", "fontSize": 12.0, "fontFamily": "Calibri", "color": "#000000",
        "bold": false, "italic": false, "underline": false, "align": "center", "vAlign": "middle", "pad": true });
    let block = serde_json::json!({ "id": "1", "type": "rect", "x": 0, "y": 0, "w": 300, "h": 100, "subTexts": [sub],
        "parts": [{ "d": "M0 0L300 0L300 100L0 100Z", "fill": "none", "stroke": "none", "strokeWidth": 0.0 }] });
    let circle = serde_json::json!({ "id": "2", "type": "ellipse", "x": 90, "y": 10, "w": 60, "h": 60,
        "parts": [{ "d": "M0 0L60 0L60 60L0 60Z", "fill": "#c8c8c8", "stroke": "#000000", "strokeWidth": 1.0 }] });
    let member = serde_json::json!({ "id": "3", "type": "rect", "x": 100, "y": 20, "w": 40, "h": 40, "label": "7", "textInBody": true,
        "parts": [{ "d": "M0 0L40 0L40 40L0 40Z", "fill": "none", "stroke": "none", "strokeWidth": 0.0 }] });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [block, circle, member] }] })).unwrap();
    let scene = scene_from_document(&document, 0).unwrap();
    let shapes: Vec<&layoutcraft_render::SceneShape> = scene.items.iter().filter_map(|item| match item { SceneItem::Shape(shape) => Some(&**shape), _ => None }).collect();
    let text_at = shapes.iter().position(|shape| shape.texts.iter().any(|text| format!("{text:?}").contains("\"7\"")));
    (text_at, shapes.iter().position(|shape| shape.visio_id.as_deref() == Some("2") || shape.parts.iter().any(|part| part.fill == "#c8c8c8")).unwrap())
}

/// A text that a body paints for a member is drawn with the member, over the shapes between the two (the circle behind a page number),
/// not under them.
#[test]
fn a_body_text_of_a_member_is_drawn_over_the_shapes_between() {
    let (text, circle) = page_number_order();
    assert!(text.is_some_and(|text| text > circle), "the text is drawn after the circle: text {text:?}, circle {circle}");
}
