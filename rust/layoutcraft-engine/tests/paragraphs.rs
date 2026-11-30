//! Where a paragraph begins and which formatting row it takes (measured in Visio, docs/04). Drawings made here.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::{writer::write_package_edit, Package};

/// The paragraphs, as (text, alignment), of a shape whose text element holds `text`; row 0 aligns left, row 1 right.
fn paragraphs(text: &str) -> Vec<(String, String)> {
    let mut blank = Engine::new();
    blank.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let package = Package::from_bytes(blank.export().unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let cells: String = [("PinX", 4.0), ("PinY", 3.0), ("Width", 6.0), ("Height", 2.0), ("LocPinX", 3.0), ("LocPinY", 1.0)].iter().map(|(n, v)| format!("<Cell N='{n}' V='{v}'/>")).collect();
    let rows = "<Section N='Paragraph'><Row IX='0'><Cell N='HorzAlign' V='0'/></Row><Row IX='1'><Cell N='HorzAlign' V='2'/></Row></Section>";
    let page = format!("<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes><Shape ID='1' Type='Shape'>{cells}{rows}<Text>{text}</Text></Shape></Shapes></PageContents>");
    let bytes = write_package_edit(&package, [(part, page.into_bytes())].into(), &[]).unwrap();
    let mut engine = Engine::new();
    engine.open(bytes).unwrap();
    let rich = engine.document().unwrap().pages[0].shapes[0].rich.clone().expect("formatted text");
    rich["paragraphs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["runs"].as_array().unwrap().iter().filter_map(|run| run["text"].as_str()).collect(), p["align"].as_str().unwrap().to_string()))
        .collect()
}

fn list(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items.iter().map(|(text, align)| (text.to_string(), align.to_string())).collect()
}

#[test]
fn a_row_named_inside_a_line_neither_breaks_it_nor_changes_it() {
    assert_eq!(paragraphs("<pp IX='0'/>left then <pp IX='1'/>on it goes"), list(&[("left then on it goes", "left")]));
    assert_eq!(paragraphs("<pp IX='1'/>right then <pp IX='0'/>on it goes"), list(&[("right then on it goes", "right")]));
}

#[test]
fn a_row_named_after_a_line_break_is_the_new_paragraphs_and_the_next_ones_keep_it() {
    assert_eq!(paragraphs("<pp IX='0'/>first\n<pp IX='1'/>second\nthird"), list(&[("first", "left"), ("second", "right"), ("third", "right")]));
    // the row named in mid-line is not carried to the next paragraph either
    assert_eq!(paragraphs("<pp IX='0'/>aaa <pp IX='1'/>bbb\nccc"), list(&[("aaa bbb", "left"), ("ccc", "left")]));
}
