use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg};

/// Width of the picture of a page with one shape (600 x 400 px box) whose only ink is a filled rectangle of `share` of the box width, centred.
fn picture_width(share: f64) -> f64 {
    let (x0, x1) = (300.0 * (1.0 - share), 300.0 * (1.0 + share));
    let shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 100, "y": 100, "w": 600, "h": 400, "stroke": "none", "strokeWidth": 0,
        "parts": [{ "d": format!("M{x0} 0L{x1} 0L{x1} 400L{x0} 400Z"), "fill": "#c0392b", "stroke": "none", "strokeWidth": 0 }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let svg = to_svg(&scene_from_document(&document, 0).unwrap());
    let view = svg.split("viewBox=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a viewBox");
    view.split_whitespace().map(|number| number.parse::<f64>().unwrap()).nth(2).unwrap()
}

/// Visio exports a shape by its painted ink, whatever share of the box the ink covers, along x as along y (probed with synthetic shapes whose
/// ink covered 20 % to 100 % of a 6 x 4 inch box: the picture followed the ink every time).
#[test]
fn ink_covering_most_of_the_box_width_is_exported_by_its_ink() {
    let three_quarters = picture_width(0.75);
    let nine_tenths = picture_width(0.9);
    assert!(three_quarters < 460.0, "the picture is the ink (450 px), not the box (600 px): {three_quarters}");
    assert!(nine_tenths < 550.0 && nine_tenths > three_quarters, "{nine_tenths}");
}
