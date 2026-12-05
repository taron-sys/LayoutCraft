use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg};

/// The SVG of one shape with rounded corners, a line colour and the given geometry in its 100 x 40 box.
fn rounded(path: &str) -> String {
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [{
        "id": "1", "type": "rect", "x": 10, "y": 10, "w": 100, "h": 40, "rounding": 8, "stroke": "#000000", "strokeWidth": 1,
        "parts": [{ "d": path, "fill": "none", "stroke": "#000000", "strokeWidth": 1 }]
    }] }] }))
    .unwrap();
    to_svg(&scene_from_document(&document, 0).unwrap())
}

/// A rounded box gets its outline closed by a rounded rectangle; a line whose ends sit on the corners of its box (a slanted
/// line, the ticks of a dimension line) must not get one drawn around it.
#[test]
fn only_a_shape_that_encloses_an_area_gets_a_rounded_frame() {
    let frame = "rx=\"8\" fill=\"none\"";
    assert!(rounded("M0 0L100 0L100 40L0 40Z").contains(frame));
    for line in ["M0 40L100 0", "M0 0L0 40L0 0Z"] {
        assert!(!rounded(line).contains(frame), "{line}");
    }
}

/// A box whose own geometry already has arcs for its corners (a stencil's Rounded Rectangle) is not clipped by the shape's `Rounding`, which
/// can state any radius (a rounded rectangle of 15 inches): the clip would turn the box into an oval.
#[test]
fn geometry_with_its_own_arcs_is_not_clipped_to_the_rounding_radius() {
    let svg = |path: &str, rounding: u32| {
        let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [{
            "id": "1", "type": "rect", "x": 10, "y": 10, "w": 100, "h": 40, "rounding": rounding, "stroke": "#000000", "strokeWidth": 1,
            "parts": [{ "d": path, "fill": "#cccccc", "stroke": "#000000", "strokeWidth": 1 }]
        }] }] }))
        .unwrap();
        to_svg(&scene_from_document(&document, 0).unwrap())
    };
    let arcs = "M10 0L90 0A10 10 0 0 1 100 10L100 30A10 10 0 0 1 90 40L10 40A10 10 0 0 1 0 30L0 10A10 10 0 0 1 10 0Z";
    assert!(!svg(arcs, 1000).contains("clipPath id=\"round"), "arc corners clipped");
    // arcs the importer flattened into short segments are the same
    let flat = "M10 0L90 0L96 2L99 5L100 10L100 30L99 35L96 38L90 40L10 40L4 38L1 35L0 30L0 10L1 5L4 2L10 0Z";
    assert!(!svg(flat, 1000).contains("clipPath id=\"round"), "flattened corners clipped");
    // the same radius on square corners still rounds them
    assert!(svg("M0 0L100 0L100 40L0 40Z", 1000).contains("clipPath id=\"round"));
}
