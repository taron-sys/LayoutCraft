use layoutcraft_model::Document;
use layoutcraft_render::scene_from_document;

/// The height of the picture of a page holding a filled box and a text-only heading at `heading_y` (px, y down; the page starts at 0).
fn height_with_heading_at(heading_y: f64) -> f64 {
    let boxed = serde_json::json!({ "id": "1", "type": "rect", "x": 100, "y": 300, "w": 200, "h": 100, "fill": "#ccddee", "stroke": "#000000", "strokeWidth": 1.0 });
    let heading = serde_json::json!({
        "id": "2", "type": "rect", "x": 100, "y": heading_y, "w": 300, "h": 60, "label": "Static Structure",
        "fill": "none", "stroke": "none", "strokeWidth": 0.0, "fontSize": 36.0, "align": "center"
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [boxed, heading] }] })).unwrap();
    scene_from_document(&document, 0).unwrap().height
}

/// A watermark heading that lies wholly above the page is not in Visio's picture (the SCCM 2010 model: our picture was 36 % taller); one
/// that sits on the page, or straddles its top edge, is.
#[test]
fn a_text_only_heading_wholly_above_the_page_does_not_widen_the_picture() {
    let on_the_page = height_with_heading_at(10.0);
    let above = height_with_heading_at(-200.0);
    let straddling = height_with_heading_at(-30.0);
    assert!(above < on_the_page, "the heading above the page is left out: {above} against {on_the_page}");
    assert!(straddling > above, "a heading that reaches onto the page is kept: {straddling} against {above}");
}
