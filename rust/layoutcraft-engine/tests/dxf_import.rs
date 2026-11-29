//! File > Open of a DXF drawing (`dxf_import.rs`). The DXF files here are written by the test (group code / value pairs) or by the
//! engine's own DXF export; none comes from a CAD program.
use layoutcraft_engine::Engine;
use layoutcraft_model::{Page, Shape};

/// An ASCII DXF from (group code, value) pairs.
fn dxf(pairs: &[(i32, &str)]) -> Vec<u8> {
    pairs.iter().map(|(code, value)| format!("{code}\n{value}\n")).collect::<String>().into_bytes()
}

/// A drawing in millimetres: two layers (Walls red, Hidden switched off), a block "Door" (a 10 mm line whose colour is ByBlock), and
/// in model space a line, a circle, an arc, a closed polyline with a bulge, a TEXT, an MTEXT, the door placed turned by 90 degrees in
/// green, a hatch and a line on the hidden layer.
fn sample() -> Vec<u8> {
    dxf(&[
        (0, "SECTION"), (2, "HEADER"), (9, "$INSUNITS"), (70, "4"), (0, "ENDSEC"),
        (0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LAYER"), (70, "2"),
        (0, "LAYER"), (2, "Walls"), (70, "0"), (62, "1"), (6, "CONTINUOUS"),
        (0, "LAYER"), (2, "Hidden"), (70, "0"), (62, "-3"), (6, "CONTINUOUS"),
        (0, "ENDTAB"), (0, "ENDSEC"),
        (0, "SECTION"), (2, "BLOCKS"),
        (0, "BLOCK"), (8, "0"), (2, "Door"), (70, "0"), (10, "0"), (20, "0"), (30, "0"), (3, "Door"),
        (0, "LINE"), (8, "0"), (62, "0"), (10, "0"), (20, "0"), (11, "10"), (21, "0"),
        (0, "ENDBLK"), (8, "0"),
        (0, "ENDSEC"),
        (0, "SECTION"), (2, "ENTITIES"),
        (0, "LINE"), (8, "Walls"), (10, "0"), (20, "0"), (11, "100"), (21, "0"),
        (0, "CIRCLE"), (8, "Walls"), (10, "50"), (20, "50"), (40, "20"),
        (0, "ARC"), (8, "Walls"), (10, "150"), (20, "50"), (40, "10"), (50, "0"), (51, "180"),
        (0, "LWPOLYLINE"), (8, "Walls"), (90, "2"), (70, "1"), (10, "0"), (20, "100"), (42, "1"), (10, "20"), (20, "100"),
        (0, "TEXT"), (8, "Walls"), (10, "0"), (20, "-20"), (40, "5"), (1, "Room %%c1"),
        (0, "MTEXT"), (8, "Walls"), (10, "0"), (20, "-40"), (40, "5"), (71, "1"), (1, "First\\PSecond"),
        (0, "INSERT"), (8, "Walls"), (62, "3"), (2, "Door"), (10, "200"), (20, "0"), (50, "90"),
        (0, "HATCH"), (8, "Walls"), (2, "SOLID"), (70, "1"), (91, "0"),
        (0, "LINE"), (8, "Hidden"), (10, "0"), (20, "200"), (11, "50"), (21, "200"),
        (0, "ENDSEC"), (0, "EOF"),
    ])
}

const PX_PER_MM: f64 = 96.0 / 25.4;

fn page(engine: &Engine) -> &Page {
    &engine.document().expect("a drawing").pages[0]
}

fn labelled<'a>(page: &'a Page, label: &str) -> &'a Shape {
    page.shapes.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("a shape reading {label:?}"))
}

fn layer_named(page: &Page, name: &str) -> u32 {
    page.layers.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("a layer {name}")).index
}

#[test]
fn a_drawing_in_millimetres_keeps_its_sizes_layers_and_colours() {
    let mut engine = Engine::new();
    let summary = engine.import_dxf(&sample()).unwrap();
    assert!(summary.units.starts_with("millimetres"), "{}", summary.notice());
    assert_eq!(summary.scale, 1.0, "a small drawing is not scaled");
    assert!(summary.skipped.keys().any(|k| k.contains("hatch")), "the hatch is reported as not imported: {}", summary.notice());
    let page = page(&engine);
    assert_eq!(page.shapes.len(), summary.shapes);

    // the 100 mm wall is 100 mm long on the page, red from its layer
    let wall = page.shapes.iter().find(|s| (s.w - 100.0 * PX_PER_MM).abs() < 1.0 && s.h < 3.0).expect("the 100 mm line");
    assert_eq!(wall.stroke.as_deref(), Some("#ff0000"));
    // the circle is 40 mm across both ways
    assert!(page.shapes.iter().any(|s| (s.w - 40.0 * PX_PER_MM).abs() < 1.0 && (s.h - 40.0 * PX_PER_MM).abs() < 1.0), "the circle");
    // the door, turned by 90 degrees, stands upright, green from its block reference
    let door = page.shapes.iter().find(|s| (s.h - 10.0 * PX_PER_MM).abs() < 1.0 && s.w < 3.0).expect("the upright door line");
    assert_eq!(door.stroke.as_deref(), Some("#00ff00"));

    // texts, with the diameter sign and the paragraph break
    let room = labelled(page, "Room \u{2300}1");
    assert!(room.font_size.is_some_and(|size| size > 5.0 * PX_PER_MM), "the font is larger than the capital height");
    labelled(page, "First\nSecond");

    // the layers: the hidden DXF layer is a hidden page layer, and the wall is on Walls
    let (walls, hidden) = (layer_named(page, "Walls"), layer_named(page, "Hidden"));
    assert!(wall.layers.contains(&walls));
    assert!(door.layers.contains(&walls), "a block's layer-0 entity takes the reference's layer");
    assert!(!page.layers.iter().find(|l| l.index == hidden).unwrap().visible);
    assert!(page.shapes.iter().any(|s| s.layers.contains(&hidden)));
    assert_eq!(summary.layers, 2);
}

#[test]
fn a_drawing_larger_than_a_sheet_is_scaled_down_to_fit() {
    // a 20 m line (787 in)
    let big = dxf(&[
        (0, "SECTION"), (2, "HEADER"), (9, "$INSUNITS"), (70, "6"), (0, "ENDSEC"),
        (0, "SECTION"), (2, "ENTITIES"), (0, "LINE"), (8, "0"), (10, "0"), (20, "0"), (11, "20"), (21, "0"), (0, "ENDSEC"), (0, "EOF"),
    ]);
    let mut engine = Engine::new();
    let summary = engine.import_dxf(&big).unwrap();
    assert!(summary.scale < 1.0);
    assert!(summary.notice().contains("scaled"), "{}", summary.notice());
    let line = &page(&engine).shapes[0];
    assert!(line.w / 96.0 <= 44.0 + 0.01, "the line fits the largest sheet: {} in", line.w / 96.0);
}

#[test]
fn the_engines_own_dxf_export_reads_back_with_its_shapes() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    engine.draw(0, 2, 5.0, 1.0, 7.0, 3.0).unwrap();
    let exported = engine.export_dxf(0).unwrap();
    let mut back = Engine::new();
    let summary = back.import_dxf(exported.dxf.as_bytes()).unwrap();
    let page = page(&back);
    assert!(summary.shapes >= 2, "{}", summary.notice());
    // the 2 x 1 in rectangle and the 2 x 2 in ellipse, at their sizes (the export is in inches)
    assert!(page.shapes.iter().any(|s| (s.w - 192.0).abs() < 2.0 && (s.h - 96.0).abs() < 2.0), "the rectangle");
    assert!(page.shapes.iter().any(|s| (s.w - 192.0).abs() < 2.0 && (s.h - 192.0).abs() < 2.0), "the ellipse");
}

#[test]
fn a_file_that_is_not_dxf_says_so_and_keeps_no_drawing() {
    let mut engine = Engine::new();
    let error = engine.import_dxf(b"PK\x03\x04 a zip, not a drawing").unwrap_err();
    assert!(error.contains("DXF"), "{error}");
    assert!(engine.document().is_none());
}

