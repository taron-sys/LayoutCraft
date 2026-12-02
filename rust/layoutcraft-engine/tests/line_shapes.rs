//! Line shapes whose box is zero wide or has a negative height are drawn (docs/04). Drawings made here.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::{writer::write_package_edit, Package};

/// A page with one line shape from (1, 2) to (`end_x`, `end_y`), written the way Visio writes such shapes.
fn line_to(end_x: f64, end_y: f64) -> Engine {
    let mut blank = Engine::new();
    blank.new_blank(4.0, 4.0, false, "Page-1").unwrap();
    let package = Package::from_bytes(blank.export().unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let (w, h) = (end_x - 1.0, end_y - 2.0);
    let cells: String = [("PinX", 1.0 + w / 2.0), ("PinY", 2.0 + h / 2.0), ("Width", w), ("Height", h), ("LocPinX", w / 2.0), ("LocPinY", h / 2.0), ("BeginX", 1.0), ("BeginY", 2.0), ("EndX", end_x), ("EndY", end_y)]
        .iter()
        .map(|(name, value)| format!("<Cell N='{name}' V='{value}'/>"))
        .collect();
    let page = format!(
        "<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes><Shape ID='1' Type='Shape'>{cells}<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='{w}'/><Cell N='Y' V='{h}'/></Row></Section></Shape></Shapes></PageContents>"
    );
    let bytes = write_package_edit(&package, [(part, page.into_bytes())].into(), &[]).unwrap();
    let mut engine = Engine::new();
    engine.open(bytes).unwrap();
    engine
}

#[test]
fn a_line_that_runs_down_or_straight_up_is_drawn_where_it_runs() {
    for (end_x, end_y) in [(3.0, 0.5), (1.0, 3.5), (1.0, 0.5)] {
        let engine = line_to(end_x, end_y);
        let shapes = &engine.document().unwrap().pages[0].shapes;
        assert_eq!(shapes.len(), 1, "to ({end_x}, {end_y})");
        let line = &shapes[0];
        // the box spans both ends: 96 pixels to the inch, y counted from the top of the 4 inch page
        let near = |a: f64, b: f64| (a - b).abs() < 0.01;
        assert!(near(line.x, 96.0) && near(line.y, (4.0 - f64::max(2.0, end_y)) * 96.0), "to ({end_x}, {end_y}): at {}, {}", line.x, line.y);
        // a box of zero width is kept at a few pixels so that it can be picked
        let wide = (end_x - 1.0) * 96.0;
        assert!((near(line.w, wide) || (wide == 0.0 && line.w < 4.0)) && near(line.h, (end_y - 2.0f64).abs() * 96.0), "to ({end_x}, {end_y}): {} x {}", line.w, line.h);
        assert!(!line.parts.is_empty(), "to ({end_x}, {end_y}): no outline");
    }
}

#[test]
fn a_rounded_bracket_on_a_box_of_zero_width_is_not_cut_away() {
    let mut blank = Engine::new();
    blank.new_blank(4.0, 4.0, false, "Page-1").unwrap();
    let package = Package::from_bytes(blank.export().unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let cells: String = [("PinX", 1.0), ("PinY", 2.0), ("Width", 0.0), ("Height", 2.0), ("LocPinX", 0.0), ("LocPinY", 1.0), ("BeginX", 1.0), ("BeginY", 1.0), ("EndX", 1.0), ("EndY", 3.0), ("Rounding", 0.25)]
        .iter()
        .map(|(name, value)| format!("<Cell N='{name}' V='{value}'/>"))
        .collect();
    // out to the right, up, and back
    let rows: String = [(0.0, 0.0), (1.0, 0.0), (1.0, 2.0), (0.0, 2.0)]
        .iter()
        .enumerate()
        .map(|(at, (x, y))| format!("<Row T='{}' IX='{}'><Cell N='X' V='{x}'/><Cell N='Y' V='{y}'/></Row>", if at == 0 { "MoveTo" } else { "LineTo" }, at + 1))
        .collect();
    let page = format!(
        "<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes><Shape ID='1' Type='Shape'>{cells}<Section N='Geometry' IX='0'><Cell N='NoFill' V='1'/>{rows}</Section></Shape></Shapes></PageContents>"
    );
    let bytes = write_package_edit(&package, [(part, page.into_bytes())].into(), &[]).unwrap();
    let mut engine = Engine::new();
    engine.open(bytes).unwrap();
    let svg = engine.svg(0, false).unwrap().unwrap();
    assert!(!svg.contains("clip-path=\"url(#round"), "{svg}");
    // and the corners are curves
    assert!(svg.contains('C') && svg.split("<path d=\"").skip(1).any(|path| path.split('"').next().unwrap().contains('C')), "{svg}");
}

#[test]
fn a_line_group_that_runs_down_keeps_its_members_in_place() {
    let mut blank = Engine::new();
    blank.new_blank(4.0, 4.0, false, "Page-1").unwrap();
    let package = Package::from_bytes(blank.export().unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let cells = |pairs: &[(&str, f64)]| -> String { pairs.iter().map(|(name, value)| format!("<Cell N='{name}' V='{value}'/>")).collect() };
    // from (1, 3) down to (3, 1); the member is a small square around the middle of the run
    let group = cells(&[("PinX", 2.0), ("PinY", 2.0), ("Width", 2.0), ("Height", -2.0), ("LocPinX", 1.0), ("LocPinY", -1.0), ("BeginX", 1.0), ("BeginY", 3.0), ("EndX", 3.0), ("EndY", 1.0)]);
    let member = cells(&[("PinX", 1.0), ("PinY", -1.0), ("Width", 0.5), ("Height", 0.5), ("LocPinX", 0.25), ("LocPinY", 0.25)]);
    let rows: String = [(0.0, 0.0), (0.5, 0.0), (0.5, 0.5), (0.0, 0.5), (0.0, 0.0)]
        .iter()
        .enumerate()
        .map(|(at, (x, y))| format!("<Row T='{}' IX='{}'><Cell N='X' V='{x}'/><Cell N='Y' V='{y}'/></Row>", if at == 0 { "MoveTo" } else { "LineTo" }, at + 1))
        .collect();
    let page = format!(
        "<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes><Shape ID='1' Type='Group'>{group}<Shapes><Shape ID='2' Type='Shape'>{member}<Section N='Geometry' IX='0'>{rows}</Section></Shape></Shapes></Shape></Shapes></PageContents>"
    );
    let bytes = write_package_edit(&package, [(part, page.into_bytes())].into(), &[]).unwrap();
    let mut engine = Engine::new();
    engine.open(bytes).unwrap();
    let shapes = &engine.document().unwrap().pages[0].shapes;
    let square = shapes.iter().find(|shape| shape.visio_id.as_deref() == Some("2")).unwrap_or_else(|| panic!("no member among {:?}", shapes.len()));
    // 96 pixels to the inch: its middle is the middle of the run, (2, 2) on a page 4 inches high
    assert!((square.x + square.w / 2.0 - 192.0).abs() < 0.01 && (square.y + square.h / 2.0 - 192.0).abs() < 0.01, "{} {} {} {}", square.x, square.y, square.w, square.h);
}

#[test]
fn rounded_corners_shrink_with_the_drawing_scale() {
    let mut blank = Engine::new();
    blank.new_blank(4.0, 4.0, false, "Page-1").unwrap();
    let package = Package::from_bytes(blank.export().unwrap()).unwrap();
    // one inch on paper is ten in the drawing
    let package = Package::from_bytes(&layoutcraft_vsdx::pageops::set_drawing_scale(&package, 0, 1.0, "in", 10.0, "in").unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let cells: String = [("PinX", 20.0), ("PinY", 20.0), ("Width", 20.0), ("Height", 10.0), ("LocPinX", 10.0), ("LocPinY", 5.0), ("Rounding", 2.0)]
        .iter()
        .map(|(name, value)| format!("<Cell N='{name}' V='{value}'/>"))
        .collect();
    let rows: String = [(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0), (0.0, 0.0)]
        .iter()
        .enumerate()
        .map(|(at, (x, y))| format!("<Row T='{}' IX='{}'><Cell N='X' V='{x}'/><Cell N='Y' V='{y}'/></Row>", if at == 0 { "MoveTo" } else { "LineTo" }, at + 1))
        .collect();
    let page = format!(
        "<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes><Shape ID='1' Type='Shape'>{cells}<Section N='Geometry' IX='0'>{rows}</Section></Shape></Shapes></PageContents>"
    );
    let bytes = write_package_edit(&package, [(part, page.into_bytes())].into(), &[]).unwrap();
    let mut engine = Engine::new();
    engine.open(bytes).unwrap();
    let scene = layoutcraft_render::scene_from_document(engine.document().unwrap(), 0).unwrap();
    let layoutcraft_render::SceneItem::Shape(shape) = &scene.items[0] else { panic!("no shape") };
    // a fifth of the height in the drawing stays a fifth of it on the page
    assert!(shape.rounding > 0.0 && shape.rounding < shape.h / 4.0, "{} in {} x {}", shape.rounding, shape.w, shape.h);
}

#[test]
fn an_outline_inside_its_box_gets_rounded_corners_of_its_own() {
    let mut blank = Engine::new();
    blank.new_blank(4.0, 4.0, false, "Page-1").unwrap();
    let package = Package::from_bytes(blank.export().unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let cells: String = [("PinX", 2.0), ("PinY", 2.0), ("Width", 2.0), ("Height", 1.0), ("LocPinX", 1.0), ("LocPinY", 0.5), ("Rounding", 0.2)]
        .iter()
        .map(|(name, value)| format!("<Cell N='{name}' V='{value}'/>"))
        .collect();
    // a frame a tenth of an inch inside the box
    let rows: String = [(0.1, 0.1), (1.9, 0.1), (1.9, 0.9), (0.1, 0.9), (0.1, 0.1)]
        .iter()
        .enumerate()
        .map(|(at, (x, y))| format!("<Row T='{}' IX='{}'><Cell N='X' V='{x}'/><Cell N='Y' V='{y}'/></Row>", if at == 0 { "MoveTo" } else { "LineTo" }, at + 1))
        .collect();
    let page = format!(
        "<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes><Shape ID='1' Type='Shape'>{cells}<Section N='Geometry' IX='0'>{rows}</Section></Shape></Shapes></PageContents>"
    );
    let bytes = write_package_edit(&package, [(part, page.into_bytes())].into(), &[]).unwrap();
    let mut engine = Engine::new();
    engine.open(bytes).unwrap();
    let scene = layoutcraft_render::scene_from_document(engine.document().unwrap(), 0).unwrap();
    let svg = layoutcraft_render::to_svg(&scene);
    // the outline itself is drawn with curves
    assert!(svg.split("<path ").skip(1).any(|path| path.split('"').nth(1).is_some_and(|d| d.contains('C'))), "{svg}");
}
