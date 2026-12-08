//! A shadow is cast by what is drawn: a drawing that fills only the lower half of its box (a cloud in a square box) does not
//! widen the picture by the empty half of the box (measured against Visio's export, docs/04).
use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document_with_media, to_svg};

#[test]
fn the_empty_part_of_a_box_casts_no_shadow() {
    let document: Document = serde_json::from_value(serde_json::json!({
        "pages": [{"id": "0", "name": "P", "connectors": [], "shapes": [{
            "type": "custom", "x": 100.0, "y": 100.0, "w": 100.0, "h": 100.0, "label": "", "fill": "#336699", "stroke": "none",
            "parts": [{"d": "M0 100L100 100L100 50L0 50Z", "fill": "#336699", "stroke": "none"}],
            "shadow": {"dx": 1.0, "dy": 3.0, "blur": 4.0, "color": "#000000", "opacity": 0.3, "kind": 1}
        }]}]
    }))
    .unwrap();
    let svg = to_svg(&scene_from_document_with_media(&document, 0, &Default::default()).unwrap());
    let view = &svg[svg.find("viewBox=\"").unwrap() + 9..];
    let top: f64 = view.split_whitespace().nth(1).unwrap().parse().unwrap();
    assert!(top > 130.0, "the picture starts near the drawn half, not at the box: {top}");
}
