use std::collections::BTreeMap;

use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document_with_media, to_svg};

/// The top edge (page y) of the `<image>` that a picture of the given crop cells (inches) is drawn with, in a shape 100 high at y = 50.
fn image_top(offset_y: f64, scale_y: f64) -> f64 {
    let shape = serde_json::json!({
        "id": "p", "visioId": "1", "type": "image", "x": 20, "y": 50, "w": 200, "h": 100, "fill": "none", "stroke": "none", "strokeWidth": 0.0, "z": 0.0,
        "image": { "mediaId": "m1", "mediaType": "image/jpeg", "foreignType": "Bitmap", "offsetX": 0.0, "offsetY": offset_y, "scaleX": 1.0, "scaleY": scale_y }
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let media = BTreeMap::from([("m1".to_string(), vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3])]);
    let svg = to_svg(&scene_from_document_with_media(&document, 0, &media).unwrap());
    let tag = &svg[svg.find("<image").expect("an image")..];
    let at = tag.find(" y=\"").unwrap() + 4;
    tag[at..at + tag[at..].find('"').unwrap()].parse().unwrap()
}

/// `ImgOffsetY` runs up from the shape's bottom edge to the picture's bottom edge (page y runs down). Of a picture three times as tall as its
/// shape, lowering it by one shape height moves it down by that height: the shape then shows a higher part of the picture.
#[test]
fn a_picture_taller_than_its_shape_is_placed_from_the_bottom_edge() {
    let at_bottom = image_top(0.0, 3.0);
    let lowered = image_top(-1.0, 3.0);
    assert!(lowered < at_bottom + 100.0 + 1e-6 && lowered > at_bottom, "lowering the picture moves it down: {at_bottom} -> {lowered}");
    assert!((lowered - at_bottom - 100.0).abs() < 1e-6, "by the offset, one shape height: {at_bottom} -> {lowered}");
    assert!(image_top(0.0, 1.0) == 50.0, "a picture of the shape's own size stays on the shape");
}
