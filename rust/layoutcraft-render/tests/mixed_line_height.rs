//! A line is as high as its own largest characters, also after larger text (measured in Visio, docs/04): small lines under a large
//! heading stand close together, as do an empty line between them and the line after it.
use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document_with_media, to_svg};

#[test]
fn small_lines_under_a_large_heading_stand_close() {
    let line = |text: &str, size: f64| serde_json::json!({"align": "left", "runs": [{"text": text, "style": {"fontSize": size}}]});
    let document: Document = serde_json::from_value(serde_json::json!({
        "pages": [{"id": "0", "name": "P", "connectors": [], "shapes": [{
            "type": "rectangle", "x": 0.0, "y": 0.0, "w": 300.0, "h": 500.0, "label": "Large", "fontSize": 40.0, "vAlign": "top",
            "rich": {"paragraphs": [line("Large", 40.0), line("one", 10.0), line("two", 10.0), {"align": "left", "runs": []}, line("three", 10.0)]}
        }]}]
    }))
    .unwrap();
    let svg = to_svg(&scene_from_document_with_media(&document, 0, &Default::default()).unwrap());
    let baseline = |word: &str| -> f64 {
        let at = svg.find(&format!(">{word}<")).unwrap_or_else(|| panic!("{word} in {svg}"));
        let element = &svg[svg[..at].rfind("<text ").unwrap()..at];
        let from = element.find(" y=\"").unwrap() + 4;
        element[from..from + element[from..].find('"').unwrap()].parse().unwrap()
    };
    let (one, two, three) = (baseline("one"), baseline("two"), baseline("three"));
    assert!(two - one < 20.0, "two lines of 10 px text: {one} {two}");
    assert!(three - two < 40.0, "with an empty line between: {two} {three}");
}
