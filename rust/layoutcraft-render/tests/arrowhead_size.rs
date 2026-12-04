use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg};

/// Visio's export of a medium plain arrowhead on a 0.75 pt line is about 8.8 px long and 9.5 px wide (measured at 192 dpi on the
/// connectors of Quick Draw_start.vsdx); the head we drew was 6 px long and 5.4 px wide.
#[test]
fn the_arrowhead_of_a_thin_connector_is_as_large_as_visios() {
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "shapes": [], "connectors": [{
        "id": "c", "from": { "point": { "x": 100, "y": 100 } }, "to": { "point": { "x": 500, "y": 100 } },
        "stroke": "#000000", "strokeWidth": 1.0, "arrowEnd": "triangle"
    }] }] })).unwrap();
    let svg = to_svg(&scene_from_document(&document, 0).unwrap());
    let head = svg.split("<path d=\"M").find(|part| part.contains("stroke-width=\"1\"/>") && part.contains('Z')).expect("an arrowhead");
    let numbers: Vec<f64> = head.split("\" fill").next().unwrap().split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|n| n.parse().ok()).collect();
    assert_eq!(numbers.len(), 6, "tip and two corners: {head}");
    let (tip_x, back_x) = (numbers[0], numbers[2]);
    let width = (numbers[3] - numbers[5]).abs();
    assert!(tip_x - back_x > 8.0 && width > 8.5, "length {} width {width}", tip_x - back_x);
}
