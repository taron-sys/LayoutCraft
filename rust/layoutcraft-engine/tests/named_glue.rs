//! Connectors glued to connection points that have names of their own, and 1-D groups with glued ends.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::{writer::write_package_edit, Package};

fn cells(pairs: &[(&str, f64)]) -> String {
    pairs.iter().map(|(name, value)| format!("<Cell N='{name}' V='{value}'/>")).collect()
}

fn boxed(id: u32, x: f64, y: f64, extra: &str) -> String {
    format!("<Shape ID='{id}' Type='Shape'>{}{extra}</Shape>", cells(&[("PinX", x), ("PinY", y), ("Width", 2.0), ("Height", 1.0), ("LocPinX", 1.0), ("LocPinY", 0.5)]))
}

/// A 1-D shape from `begin` to `end` (page inches), with `inside` after its cells.
fn one_d(id: u32, kind: &str, begin: (f64, f64), end: (f64, f64), inside: &str) -> String {
    let width = end.0 - begin.0;
    format!(
        "<Shape ID='{id}' Type='{kind}'>{}{inside}</Shape>",
        cells(&[("PinX", begin.0 + width / 2.0), ("PinY", begin.1), ("Width", width), ("Height", 0.0), ("LocPinX", width / 2.0), ("LocPinY", 0.0), ("BeginX", begin.0), ("BeginY", begin.1), ("EndX", end.0), ("EndY", end.1)])
    )
}

fn drawing() -> Vec<u8> {
    let mut blank = Engine::new();
    blank.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let package = Package::from_bytes(blank.export().unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    // shape 1 has the points "In" (left middle) and "Out" (right middle)
    let points = "<Section N='Connection'><Row N='In'><Cell N='X' V='0'/><Cell N='Y' V='0.5'/></Row><Row N='Out'><Cell N='X' V='2'/><Cell N='Y' V='0.5'/></Row></Section>";
    let member = format!("<Shapes>{}</Shapes>", boxed(5, 0.5, 0.0, ""));
    let shapes = [
        boxed(1, 3.0, 4.0, points),
        boxed(2, 8.0, 4.0, ""),
        one_d(3, "Shape", (4.0, 4.0), (7.0, 4.0), "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='3'/><Cell N='Y' V='0'/></Row></Section>"),
        one_d(4, "Group", (2.0, 4.0), (4.0, 4.0), &member),
        boxed(6, 5.0, 1.0, ""),
    ]
    .concat();
    let glue = |from: u32, end: &str, sheet: u32, cell: &str| format!("<Connect FromSheet='{from}' FromCell='{end}X' ToSheet='{sheet}' ToCell='{cell}'/>");
    let connects = [glue(3, "Begin", 1, "Connections.In.X"), glue(3, "End", 2, "PinX"), glue(4, "Begin", 1, "Connections.In.X"), glue(4, "End", 1, "Connections.Out.X")].concat();
    let page = format!("<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes>{shapes}</Shapes><Connects>{connects}</Connects></PageContents>");
    write_package_edit(&package, [(part, page.into_bytes())].into(), &[]).unwrap()
}

/// The XML of the page-level shape `id` of the first page.
fn shape(engine: &Engine, id: u32) -> String {
    let package = Package::from_bytes(engine.export().unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let xml = package.text(&part).unwrap().replace('"', "'");
    let start = xml.find(&format!("<Shape ID='{id}'")).unwrap();
    let rest = &xml[start..];
    let next = [rest[1..].find("<Shape ID='6'"), rest.find("<Connects>")].into_iter().flatten().min().unwrap_or(rest.len());
    rest[..next].to_string()
}

fn cell(xml: &str, name: &str) -> f64 {
    let at = xml.find(&format!("N='{name}'")).unwrap();
    let value = &xml[at + xml[at..].find("V='").unwrap() + 3..];
    value[..value.find('\'').unwrap()].parse().unwrap()
}

#[test]
fn moving_another_shape_leaves_a_glued_one_d_group_alone() {
    let mut engine = Engine::new();
    engine.open(drawing()).unwrap();
    let before = shape(&engine, 4);
    engine.edit(0, 2, "6", 0.3, 0.3, 0.0, 0.0, 0).unwrap();
    assert_eq!(shape(&engine, 4), before);
    // nor is it rewritten when the shape it is glued to moves: its members are its drawing
    engine.edit(0, 2, "1", 0.0, 1.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(shape(&engine, 4), before);
}

#[test]
fn a_connector_glued_to_a_named_point_follows_that_point() {
    let mut engine = Engine::new();
    engine.open(drawing()).unwrap();
    engine.edit(0, 2, "1", 0.0, 1.0, 0.0, 0.0, 0).unwrap();
    let connector = shape(&engine, 3);
    // "In" of the moved box: its left side, halfway up, although the other shape lies to the right
    assert!((cell(&connector, "BeginX") - 2.0).abs() < 1e-3 && (cell(&connector, "BeginY") - 5.0).abs() < 1e-3, "{connector}");
}
