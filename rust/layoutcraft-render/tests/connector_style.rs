use layoutcraft_model::{ConnectorText, Document};
use layoutcraft_render::{scene_from_document, to_svg};

/// The SVG of a page with two boxes and an elbow connector with the label "Yes please" between them.
fn svg(style: Option<ConnectorText>, corner_radius: Option<f64>) -> String {
    let shape = |id: &str, x: f64, y: f64| serde_json::json!({
        "id": id, "type": "rect", "x": x, "y": y, "w": 80, "h": 40, "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.0,
        "parts": [{ "d": "M0 0L80 0L80 40L0 40Z", "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.0 }]
    });
    let connector = serde_json::json!({
        "id": "c1", "from": { "point": { "x": 140, "y": 120 } }, "to": { "point": { "x": 300, "y": 200 } }, "route": "elbow",
        "waypoints": [{ "x": 140, "y": 160 }, { "x": 300, "y": 160 }], "label": "Yes please", "labelPoint": { "x": 220, "y": 150 },
        "stroke": "#000000", "strokeWidth": 1.0
    });
    let mut document: Document = serde_json::from_value(serde_json::json!({
        "pages": [{ "name": "p", "shapes": [shape("a", 100.0, 80.0), shape("b", 260.0, 200.0)], "connectors": [connector] }]
    })).unwrap();
    document.pages[0].connectors[0].label_style = style;
    document.pages[0].connectors[0].corner_radius = corner_radius;
    to_svg(&scene_from_document(&document, 0).unwrap())
}

fn style() -> ConnectorText {
    ConnectorText { font_size: 8.0, font_family: "Calibri".into(), color: "#0070c0".into(), bold: false, italic: false, angle: 0.0, width: None }
}

/// A connector without a style keeps the renderer's default label; with one it takes the font, size and colour of the connector's own text.
#[test]
fn a_connector_label_takes_its_own_font_size_and_colour() {
    let plain = svg(None, None);
    assert!(plain.contains(r##"font-size="11""##) && plain.contains("#1b2733"), "the default look is unchanged");
    let styled = svg(Some(style()), None);
    assert!(styled.contains(r#"font-size="8""#) && styled.contains("#0070c0") && styled.contains("Calibri"), "{styled}");
}

/// A text angle turns the label about its pin; a text width wraps it.
#[test]
fn a_connector_label_is_turned_by_its_angle_and_wrapped_to_its_width() {
    let upright = svg(Some(style()), None);
    assert!(!upright.contains("rotate("));
    assert_eq!(upright.matches("<text").count(), 1 + 0, "{upright}");
    let turned = svg(Some(ConnectorText { angle: -std::f64::consts::FRAC_PI_2, ..style() }), None);
    assert!(turned.contains(r#"rotate(90 "#), "Visio's -90 degrees is a quarter turn clockwise on screen: {turned}");
    let narrow = svg(Some(ConnectorText { width: Some(20.0), ..style() }), None);
    assert!(narrow.matches("<text").count() > upright.matches("<text").count(), "a narrow text block wraps the label");
}

/// The corners of an elbow route are rounded by the connector's radius, and are sharp without one.
#[test]
fn an_elbow_connector_rounds_its_corners_by_its_radius() {
    let sharp = svg(None, None);
    let round = svg(None, Some(12.0));
    let path = |svg: &str| svg.split("<path d=\"").filter(|part| part.contains("stroke=\"#000000\"")).map(|part| part.split('"').next().unwrap().to_string()).collect::<Vec<_>>().join(" ");
    assert!(!path(&sharp).contains('A') || path(&sharp) == path(&round), "no rounding without a radius");
    assert!(path(&round).contains("A12 12"), "{}", path(&round));
}

/// A connector end of the dot kind (42) is drawn as a filled circle, as a shape's line end already is; before, a connector drew nothing for it.
#[test]
fn a_connector_draws_the_dot_line_end() {
    let draw = |kind: Option<u32>| {
        let shape = |id: &str, x: f64, y: f64| serde_json::json!({
            "id": id, "type": "rect", "x": x, "y": y, "w": 80, "h": 40,
            "parts": [{ "d": "M0 0L80 0L80 40L0 40Z", "fill": "#ffffff", "stroke": "#000000", "strokeWidth": 1.0 }]
        });
        let connector = serde_json::json!({ "id": "c1", "from": { "point": { "x": 140, "y": 120 } }, "to": { "point": { "x": 300, "y": 200 } },
            "route": "straight", "stroke": "#000000", "strokeWidth": 1.0 });
        let mut document: Document = serde_json::from_value(serde_json::json!({
            "pages": [{ "name": "p", "shapes": [shape("a", 100.0, 80.0), shape("b", 260.0, 200.0)], "connectors": [connector] }]
        })).unwrap();
        document.pages[0].connectors[0].begin_line_end = kind.map(|kind| layoutcraft_model::LineEnd { kind, size: 2 });
        to_svg(&scene_from_document(&document, 0).unwrap())
    };
    assert!(!draw(None).contains("<circle"));
    assert!(draw(Some(42)).contains("<circle"), "the dot end is a circle");
}
