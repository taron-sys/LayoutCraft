use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg};

/// The deviation of the blur filter of a box whose shadow has the given `ShapeShdwBlur` (pixels).
fn deviation(blur: f64) -> f64 {
    let shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 100, "y": 100, "w": 200, "h": 100, "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.333,
        "parts": [{ "d": "M0 0L200 0L200 100L0 100Z", "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.333 }],
        "shadow": { "dx": 2.0, "dy": 2.0, "blur": blur, "color": "#000000", "opacity": 1.0, "kind": 1, "scale": 1.0, "oblique": 0.0 }
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let svg = to_svg(&scene_from_document(&document, 0).unwrap());
    svg.split("stdDeviation=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a blur filter").parse().unwrap()
}

/// Visio's blur cell is the width of the fade, not its standard deviation: a 4 pt blur (5.3 px) fades over about a quarter of that
/// (the Veeam stencil icons, which a Gaussian of the full value drew three times too soft). A larger blur is still a softer shadow.
#[test]
fn a_shadow_blur_is_a_fade_width_not_a_standard_deviation() {
    let narrow = deviation(5.33);
    assert!(narrow < 5.33 * 0.6, "the deviation is well under the cell: {narrow}");
    assert!(deviation(10.67) > narrow, "a larger blur is softer");
}
