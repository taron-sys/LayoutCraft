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

/// The baseline of each word drawn on a page with top-aligned 2.2 x 3 in boxes side by side, one for each text, after a save and
/// reopen when `round_trip`.
fn baselines(texts: &[&str], round_trip: bool) -> Vec<(String, f64)> {
    let mut blank = Engine::new();
    blank.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let package = Package::from_bytes(blank.export().unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let shapes: String = texts
        .iter()
        .enumerate()
        .map(|(index, text)| {
            let x = 1.5 + 2.5 * index as f64;
            let cells: String = [("PinX", x), ("PinY", 3.0), ("Width", 2.2), ("Height", 3.0), ("LocPinX", 1.1), ("LocPinY", 1.5), ("VerticalAlign", 0.0)]
                .iter()
                .map(|(n, v)| format!("<Cell N='{n}' V='{v}'/>"))
                .collect();
            format!("<Shape ID='{}' Type='Shape'>{cells}<Text>{text}</Text></Shape>", index + 1)
        })
        .collect();
    let page = format!("<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes>{shapes}</Shapes></PageContents>");
    let bytes = write_package_edit(&package, [(part, page.into_bytes())].into(), &[]).unwrap();
    let mut engine = Engine::new();
    engine.open(bytes).unwrap();
    if round_trip {
        let saved = engine.export().unwrap().to_vec();
        engine = Engine::new();
        engine.open(saved).unwrap();
    }
    let svg = engine.svg(0, false).unwrap().unwrap();
    svg.split("<text ")
        .skip(1)
        .filter_map(|element| {
            let y: f64 = element.split(" y=\"").nth(1)?.split('"').next()?.parse().ok()?;
            let word: String = element.split("<tspan").skip(1).filter_map(|span| span.split('>').nth(1)?.split('<').next()).collect();
            (!word.is_empty()).then_some((word, y))
        })
        .collect()
}

fn baseline(lines: &[(String, f64)], word: &str) -> f64 {
    lines.iter().find(|(text, _)| text == word).unwrap_or_else(|| panic!("{word} drawn in {lines:?}")).1
}

#[test]
fn empty_lines_at_the_start_of_a_text_push_it_down() {
    // #108: Visio draws FOURTH on the fourth line of the block, three line heights below FIRST
    for round_trip in [false, true] {
        let lines = baselines(&["\n\n\nFOURTH", "FIRST", "one\ntwo\nthree\nfour"], round_trip);
        let fourth = baseline(&lines, "FOURTH");
        assert!(fourth > baseline(&lines, "FIRST"), "{lines:?}");
        assert!((fourth - baseline(&lines, "four")).abs() < 0.01, "on the fourth line: {lines:?}");
    }
}

#[test]
fn an_empty_line_in_the_middle_of_a_text_takes_its_room() {
    for round_trip in [false, true] {
        let lines = baselines(&["A\n\nB", "one\ntwo\nthree"], round_trip);
        assert!((baseline(&lines, "B") - baseline(&lines, "three")).abs() < 0.01, "B on the third line: {lines:?}");
    }
}
