use layoutcraft_model::Document;
use layoutcraft_render::scene_from_document;

/// How far (px) the picture of a page reaches below a bottom-aligned, text-only shape of the given font size (px): the box ends at y = 600.
fn reach_below_box(font_size: f64) -> f64 {
    let boxed = serde_json::json!({ "id": "1", "type": "rect", "x": 100, "y": 100, "w": 300, "h": 200, "fill": "#ccddee", "stroke": "#000000", "strokeWidth": 1.0 });
    let label = serde_json::json!({
        "id": "2", "type": "rect", "x": 100, "y": 500, "w": 200, "h": 100, "label": "Hello", "fill": "none", "stroke": "none", "strokeWidth": 0.0,
        "fontSize": font_size, "align": "center", "vAlign": "bottom"
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [boxed, label] }] })).unwrap();
    let scene = scene_from_document(&document, 0).unwrap();
    scene.min_y + scene.height - 600.0
}

/// Visio's picture ends below the text of a bottom-aligned, text-only shape by a little less than half an em (probed with synthetic shapes at
/// 8 to 36 pt: 0.42 em of the font size below the box). It grows with the font size and stays under half an em.
#[test]
fn the_picture_reaches_less_than_half_an_em_below_bottom_aligned_text() {
    for size in [16.0, 48.0] {
        let reach = reach_below_box(size);
        assert!(reach > 0.0 && reach < 0.5 * size, "at {size} px the picture reaches {reach} px below the box");
    }
    assert!(reach_below_box(48.0) > reach_below_box(16.0));
}
