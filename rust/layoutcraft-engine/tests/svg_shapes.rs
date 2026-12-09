//! An SVG file as editable shapes: a group of native shapes that looks like the file, resizes as one, and goes to draw.io and
//! Excalidraw. The SVG is hand written.
use layoutcraft_engine::Engine;

const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='200' height='100' viewBox='0 0 200 100'>\
<defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='0'><stop offset='0' stop-color='#ff0000'/><stop offset='1' stop-color='#0000ff'/></linearGradient></defs>\
<rect x='0' y='0' width='80' height='100' rx='10' fill='#2f6fb5' stroke='#12345a' stroke-width='4'/>\
<path d='M100 20 H140 V60 H100 Z M110 30 V50 H130 V30 Z' fill='#ffcc00' fill-rule='evenodd'/>\
<path d='M150 90 C150 20 200 20 200 90 Z' fill='url(#g)'/>\
<line x1='90' y1='95' x2='140' y2='95' stroke='#000000' stroke-width='2' stroke-dasharray='8 4'/>\
</svg>";

fn blank() -> Engine {
    let mut engine = Engine::default();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine
}

/// The RGB of the drawn page at (`x`, `y`) inches from the page's top left corner.
fn pixel(engine: &Engine, x: f64, y: f64) -> [u8; 3] {
    let page = engine.svg(0, false).unwrap().unwrap();
    // the picture of a page is cropped to what is on it: show the whole sheet instead
    let (head, body) = page.split_once(" role=").unwrap();
    assert!(head.contains("viewBox"));
    let page = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1056\" height=\"816\" role={body}");
    let tree = resvg::usvg::Tree::from_str(&page, &Default::default()).unwrap();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(1056, 816).unwrap();
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(&tree, Default::default(), &mut pixmap.as_mut());
    let p = pixmap.pixel((x * 96.0) as u32, (y * 96.0) as u32).unwrap();
    [p.red(), p.green(), p.blue()]
}

#[test]
fn the_shapes_look_like_the_file_and_form_one_group() {
    let mut engine = blank();
    // 200 x 100 px of the file onto 4 x 2 in with the top left corner at (1, 7.5): one file pixel is 0.02 in, 1 in from the top
    let id = engine.insert_svg_shapes(0, SVG.as_bytes(), 1.0, 5.5, 5.0, 7.5).unwrap();
    assert!(engine.take_picture_notice().is_none());
    let at = |engine: &Engine, x: f64, y: f64| pixel(engine, 1.0 + x * 0.02, 1.0 + y * 0.02);
    assert_eq!(at(&engine, 40.0, 50.0), [0x2f, 0x6f, 0xb5], "the rounded rectangle");
    assert_eq!(at(&engine, 105.0, 25.0), [0xff, 0xcc, 0x00], "the frame");
    assert_eq!(at(&engine, 120.0, 40.0), [255, 255, 255], "its hole");
    assert_eq!(at(&engine, 175.0, 10.0), [255, 255, 255], "above the curve");
    let (left, right) = (at(&engine, 160.0, 75.0), at(&engine, 192.0, 75.0));
    assert!(left[0] > left[2] && right[2] > right[0], "red to blue: {left:?} {right:?}");

    let saved = engine.export().unwrap().to_vec();
    assert!(!layoutcraft_vsdx::validate::validate_bytes(&saved).has_errors());
    // one shape for each path, all inside one group
    assert_eq!(engine.document().unwrap().pages[0].shapes.len(), 4);

    let drawio = engine.export_drawio().unwrap();
    // the outlines with a fill go as SVG pictures, the open line stays a line
    assert_eq!(drawio.matches("image=data:image/svg+xml,").count(), 3, "{drawio}");
    assert!(drawio.contains("edge=") && engine.export_notice("drawio", 0).is_some(), "{drawio}");
    let excalidraw = engine.export_excalidraw(0).unwrap().to_string();
    assert!(excalidraw.contains("#2f6fb5") && excalidraw.contains("image/svg+xml"), "Excalidraw keeps the fills: {excalidraw}");
    // the members follow the group: twice as large about the top left corner, everything is twice as far from it
    engine.edit(0, 1, &id, 8.0, 4.0, 0.0, 1.0, 0).unwrap();
    assert_eq!(pixel(&engine, 1.0 + 40.0 * 0.04, 1.0 + 50.0 * 0.04), [0x2f, 0x6f, 0xb5]);
    assert_eq!(pixel(&engine, 1.0 + 105.0 * 0.04, 1.0 + 25.0 * 0.04), [0xff, 0xcc, 0x00]);
    assert_eq!(pixel(&engine, 1.0 + 120.0 * 0.04, 1.0 + 40.0 * 0.04), [255, 255, 255]);
}

#[test]
fn what_shapes_cannot_do_is_reported_and_an_empty_file_is_refused() {
    let mut engine = blank();
    let filtered = "<svg xmlns='http://www.w3.org/2000/svg' width='50' height='50'><filter id='f'><feGaussianBlur stdDeviation='3'/></filter><rect width='40' height='40' filter='url(#f)'/></svg>";
    engine.insert_svg_shapes(0, filtered.as_bytes(), 1.0, 1.0, 2.0, 2.0).unwrap();
    assert!(engine.take_picture_notice().is_some_and(|n| n.contains("filters")));
    assert!(engine.insert_svg_shapes(0, b"not svg", 1.0, 1.0, 2.0, 2.0).is_err());
}

#[test]
fn svg_files_become_masters_of_a_stencil_that_can_be_saved_and_dropped() {
    let mut engine = blank();
    let made: serde_json::Value = serde_json::from_str(&engine.stencil_new().unwrap()).unwrap();
    let stencil = made["index"].as_u64().unwrap() as usize;
    let shapes: serde_json::Value = serde_json::from_str(&engine.stencil_add_svg(stencil, SVG.as_bytes(), "Badge").unwrap()).unwrap();
    // a file that holds only a picture cannot become shapes: its master is the picture
    let dot = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==";
    let only_picture = format!("<svg xmlns='http://www.w3.org/2000/svg' width='96' height='96'><image href='data:image/png;base64,{dot}' width='96' height='96'/></svg>");
    let picture: serde_json::Value = serde_json::from_str(&engine.stencil_add_svg(stencil, only_picture.as_bytes(), "Badge").unwrap()).unwrap();
    assert_ne!(shapes["name"], picture["name"], "a second master of a name is told apart");
    assert!(picture["notes"].to_string().contains("picture"), "{picture}");

    let saved = engine.stencil_export(stencil).unwrap();
    let again: serde_json::Value = serde_json::from_str(&engine.stencil_open(saved).unwrap()).unwrap();
    assert_eq!(again["masters"].as_array().unwrap().len(), 2, "{again}");
    let reopened = again["index"].as_u64().unwrap() as usize;
    engine.stencil_drop(0, reopened, shapes["id"].as_str().unwrap(), 3.0, 4.0).unwrap();
    engine.stencil_drop(0, reopened, picture["id"].as_str().unwrap(), 7.0, 4.0).unwrap();
    let page = engine.svg(0, false).unwrap().unwrap();
    assert!(page.contains("#2f6fb5") && page.contains("#ffcc00"), "the dropped shapes keep their colours");
    assert!(page.contains("data:image/svg+xml"), "the dropped picture is still the SVG");
    let report = layoutcraft_vsdx::validate::validate_bytes(engine.export().unwrap());
    assert!(!report.has_errors(), "{report:#?}");
}

/// A connector can be glued to an imported drawing as a whole (issue 229: it offered nothing to attach an arrow to): the group, and a file of one
/// path, have the four connection points of a drawn shape.
#[test]
fn an_imported_drawing_has_connection_points_for_connectors() {
    let mut engine = blank();
    let group = engine.insert_svg_shapes(0, SVG.as_bytes(), 1.0, 5.5, 5.0, 7.5).unwrap();
    let points: serde_json::Value = serde_json::from_str(&engine.connection_points_json(0, &group).unwrap()).unwrap();
    assert_eq!(points.as_array().map(Vec::len), Some(4), "the group: {points}");
    // the points are the middles of the sides of the box the file was placed in: (1, 5.5) to (5, 7.5) on the page
    let (xs, ys): (Vec<f64>, Vec<f64>) = points.as_array().unwrap().iter().map(|p| (p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap())).unzip();
    assert!(xs.iter().all(|x| (1.0 - 1e-6..=5.0 + 1e-6).contains(x)) && ys.iter().all(|y| (5.5 - 1e-6..=7.5 + 1e-6).contains(y)), "{points}");
    assert!(xs.iter().any(|x| (x - 5.0).abs() < 1e-6) && xs.iter().any(|x| (x - 1.0).abs() < 1e-6) && ys.iter().any(|y| (y - 7.5).abs() < 1e-6) && ys.iter().any(|y| (y - 5.5).abs() < 1e-6), "{points}");

    let mut single = blank();
    let one = single.insert_svg_shapes(0, "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'><rect width='100' height='100' fill='#336699'/></svg>".as_bytes(), 1.0, 1.0, 3.0, 3.0).unwrap();
    let points: serde_json::Value = serde_json::from_str(&single.connection_points_json(0, &one).unwrap()).unwrap();
    assert_eq!(points.as_array().map(Vec::len), Some(4), "the single shape: {points}");
}
