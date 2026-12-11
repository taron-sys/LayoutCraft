//! The size of the exported picture for single synthetic shapes, as measured in Visio (a hidden instance exported each one-shape page at 192
//! pixels per inch; sizes in inches below, times 96 for scene pixels). Each row is one measured mechanism; a tolerance of 3 px covers the one
//! pixel outline the probe shapes carried. Provenance: one-shape pages written by our own writer and exported through the application's automation
//! interface; the numbers are the measured sizes. No Microsoft file or asset is used.
use layoutcraft_model::Document;
use layoutcraft_render::scene_from_document;
use serde_json::{json, Value};

const TOLERANCE: f64 = 3.0;

/// The picture (width, height) in px of a page holding this one shape.
fn picture(shape: Value) -> (f64, f64) {
    let document: Document = serde_json::from_value(json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let scene = scene_from_document(&document, 0).unwrap();
    (scene.width, scene.height)
}

fn check(name: &str, shape: Value, visio_in: (f64, f64)) {
    let (w, h) = picture(shape);
    let (vw, vh) = (visio_in.0 * 96.0, visio_in.1 * 96.0);
    assert!((w - vw).abs() <= TOLERANCE && (h - vh).abs() <= TOLERANCE, "{name}: ours {w:.1}x{h:.1} px, Visio {vw:.1}x{vh:.1} px");
}

/// A 6 x 4 in box (576 x 384 px) whose only ink is the middle `share` of it along one axis.
fn inked(axis_x: bool, share: f64) -> Value {
    let (w, h) = (576.0, 384.0);
    let d = if axis_x {
        let (x0, x1) = (w * (1.0 - share) / 2.0, w * (1.0 + share) / 2.0);
        format!("M{x0} 0L{x1} 0L{x1} {h}L{x0} {h}Z")
    } else {
        let (y0, y1) = (h * (1.0 - share) / 2.0, h * (1.0 + share) / 2.0);
        format!("M0 {y0}L{w} {y0}L{w} {y1}L0 {y1}Z")
    };
    json!({ "id": "1", "type": "rect", "x": 100, "y": 100, "w": w, "h": h, "stroke": "none", "strokeWidth": 0, "parts": [{ "d": d, "fill": "#c0392b", "stroke": "none", "strokeWidth": 0 }] })
}

/// A 2 x 1 in filled box (192 x 96 px) with extra fields.
fn boxed(extra: Value) -> Value {
    let mut shape = json!({ "id": "1", "type": "rect", "x": 100, "y": 100, "w": 192, "h": 96, "fill": "#c0392b", "stroke": "none", "strokeWidth": 0 });
    for (key, value) in extra.as_object().unwrap() {
        shape[key] = value.clone();
    }
    shape
}

#[test]
fn ink_share_along_x_and_y() {
    check("ink 20 % of the width", inked(true, 0.2), (1.208, 4.005));
    check("ink 75 % of the width", inked(true, 0.75), (4.505, 4.005));
    check("ink 90 % of the width", inked(true, 0.9), (5.411, 4.005));
    check("ink 20 % of the height", inked(false, 0.2), (6.005, 0.813));
    check("ink 97 % of the height", inked(false, 0.97), (6.005, 3.891));
}

#[test]
fn glow_soft_edges_and_shadows() {
    let glow = |size_in: f64| boxed(json!({ "glow": { "radius": size_in * 96.0, "color": "#ff0000", "opacity": 1.0 } }));
    check("glow 0.05 in", glow(0.05), (2.08, 1.08));
    check("glow 0.15 in", glow(0.15), (2.24, 1.24));
    check("glow 0.30 in", glow(0.30), (2.46, 1.46));
    check("soft edges 0.3 in", boxed(json!({ "softEdge": { "radius": 28.8 } })), (2.0, 1.0));
    let shadow = |dx: f64, dy: f64, blur: f64| boxed(json!({ "shadow": { "dx": dx, "dy": dy, "blur": blur, "color": "#000000", "opacity": 1.0, "kind": 1 } }));
    check("shadow 0.1 in right and down", shadow(9.6, 9.6, 0.0), (2.11, 1.11));
    check("shadow 0.3 in right and down", shadow(28.8, 28.8, 0.0), (2.31, 1.31));
    check("shadow blur 0.3 in", shadow(0.0, 0.0, 28.8), (2.61, 1.61));
    check("shadow 0.2 in up and left", shadow(-19.2, -19.2, 0.0), (2.21, 1.21));
}

#[test]
fn a_turned_rectangle_is_exported_by_its_turned_outline() {
    let turned = |degrees: f64| json!({ "id": "1", "type": "rect", "x": 100, "y": 100, "w": 288, "h": 96, "fill": "#c0392b", "stroke": "none", "strokeWidth": 0, "rot": degrees });
    check("turned 0", turned(0.0), (3.0, 1.0));
    check("turned 30", turned(30.0), (3.11, 2.38));
    check("turned 45", turned(45.0), (2.84, 2.84));
    check("turned 90", turned(90.0), (1.0, 3.0));
    check("turned 135", turned(135.0), (2.84, 2.84));
}

/// A 2 x 0.3 in filled box (192 x 28.8 px) holding "Hello" at the given size in points, centred.
fn labelled(pt: f64) -> Value {
    boxed(json!({ "h": 28.8, "label": "Hello", "fontSize": pt * 96.0 / 72.0, "align": "center", "vAlign": "middle", "parts": [{ "d": "M0 0L192 0L192 28.8L0 28.8Z", "fill": "#c0392b", "stroke": "none", "strokeWidth": 0 }] }))
}

#[test]
fn text_that_does_not_fit_a_painted_box_grows_the_picture_with_its_padding() {
    // the picture reaches the padded ink of the text (half an em at the sides, a quarter above, 0.4 below), as for a text-only shape,
    // even when the text itself still fits the box (14 pt in a 0.3 in box)
    check("10 pt in 0.3 in: the padded text fits", labelled(10.0), (2.0, 0.30));
    check("14 pt in 0.3 in", labelled(14.0), (2.0, 0.38));
    check("18 pt in 0.3 in", labelled(18.0), (2.0, 0.48));
}

#[test]
fn text_that_overflows_a_turned_shape_or_a_turned_text_block_still_grows_the_picture() {
    // "Hello there" at 24 pt in a 2 x 0.3 in box: upright the picture is 0.64 in high (above); the same text on a shape turned by 90 or 180 degrees
    // reaches its padded ink too (the picture used to stay at the box). The turned-text-block rows (45 and 90 degrees: 1.81 and 1.92 in high)
    // depend on the width of the text, so on the font, and are not asserted here.
    let on = |extra: Value| {
        let mut shape = labelled(24.0);
        shape["label"] = json!("Hello there");
        for (key, value) in extra.as_object().unwrap() {
            shape[key] = value.clone();
        }
        shape
    };
    check("shape turned 90", on(json!({ "rot": 90.0 })), (0.64, 2.0));
    check("shape turned 180", on(json!({ "rot": 180.0 })), (2.0, 0.64));
}

#[test]
fn geometry_that_hangs_out_of_its_box_is_the_edge_of_the_picture_not_the_empty_box() {
    // an unfilled curve (the probe: an ArcTo with a sagitta of half the chord, a semicircle) whose chord runs through the middle of the box: Visio exported a picture
    // exactly as large as the curve (4 x 2 in in the probe; here a V of half that size), not the curve together with the empty half of the box above it
    let hanging = boxed(json!({ "fill": "none", "parts": [{ "d": "M0 48L96 144L192 48", "fill": "none", "stroke": "#000000", "strokeWidth": 0.96 }] }));
    let (w, h) = picture(hanging);
    assert!((w - 192.0).abs() <= TOLERANCE, "width {w}");
    assert!((h - 96.0).abs() <= TOLERANCE, "height {h}: the picture is the V (96 px), not the V plus the empty box above it");
}

#[test]
fn a_bullet_widens_the_picture_of_a_text_only_shape() {
    // "Hello world" at 12 pt in a wide box, left aligned: with a bullet Visio's picture is 0.59 in wider than without (1.59 against 1.00 in):
    // the line then spans from the bullet to the end of its text, which starts 0.573 in after the bullet. The difference is asserted, not the
    // widths, because the width of the text depends on the font.
    let lined = |bullet: bool| {
        json!({ "id": "1", "type": "rect", "x": 100, "y": 100, "w": 384, "h": 96, "fill": "none", "stroke": "none", "strokeWidth": 0, "label": "Hello world",
            "fontSize": 16.0, "align": "left", "vAlign": "middle", "textBox": { "x": 0, "y": 0, "w": 384, "h": 96 },
            "rich": { "paragraphs": [{ "align": "left", "bullet": bullet, "bulletStr": "•", "indent": 0.0, "runs": [{ "text": "Hello world", "style": { "fontSize": 16.0 } }] }] } })
    };
    let plain = picture(lined(false)).0;
    let bulleted = picture(lined(true)).0;
    assert!(bulleted - plain >= 0.55 * 96.0 && bulleted - plain <= 0.62 * 96.0, "plain {plain:.1} px, bulleted {bulleted:.1} px; Visio: 0.59 in wider");
}

#[test]
fn the_shadow_of_a_turned_shape_is_its_turned_outline_moved_by_the_offset() {
    // a 2 x 1 in box with a shadow 0.2 in right and down: upright the picture grows by 0.2 in each way (2.21 x 1.21 above); turned by 30 or
    // 90 degrees the offset still counts, in page directions (the picture used to ignore it for a turned shape)
    let shadowed = |degrees: f64| boxed(json!({ "rot": degrees, "shadow": { "dx": 19.2, "dy": 19.2, "blur": 0.0, "color": "#000000", "opacity": 1.0, "kind": 1 } }));
    check("turned 30 with an offset shadow", shadowed(30.0), (2.44, 2.08));
    check("turned 90 with an offset shadow", shadowed(90.0), (1.21, 2.21));
}

#[test]
fn a_label_on_a_thin_line_grows_the_picture_with_its_padding() {
    // a 4 in line (a shape 2 px high) with a 24 pt label: Visio exported 4.00 x 0.64 in. The label overshoots the thin box by far more than a
    // hair, so the allowance that keeps an icon's glyph overshoot out of the picture does not apply (ours was 0.48 in high). The relation is
    // asserted, not the exact height, because the label's width and ink depend on the font.
    let line = json!({ "id": "1", "type": "custom", "x": 100, "y": 100, "w": 384, "h": 2, "fill": "none", "stroke": "#000000", "strokeWidth": 0.96,
        "label": "Label", "fontSize": 32.0, "align": "center", "vAlign": "middle",
        "parts": [{ "d": "M0 0L384 0", "fill": "none", "stroke": "#000000", "strokeWidth": 0.96 }],
        "textBox": { "x": 5.3, "y": -23.5, "w": 373.3, "h": 18.1 } });
    let (w, h) = picture(line);
    assert!((w - 384.0).abs() <= TOLERANCE, "width {w}");
    assert!(h >= 0.58 * 96.0 && h <= 0.70 * 96.0, "height {h} px: Visio 0.64 in = 61 px");
}

#[test]
fn the_square_end_of_a_thick_open_line_reaches_the_corner_of_its_cap() {
    // a 4 in line of weight 0.3 in with square ends: Visio exported 4.42 x 0.42 in (the line plus the corner of the cap, w / sqrt 2 = 0.21 in,
    // at both ends and on both sides); with round ends 4.30 x 0.30 in
    let line = |dash: &str| boxed(json!({ "w": 384, "h": 192, "fill": "none", "parts": [{ "d": "M0 96L384 96", "fill": "none", "stroke": "#000000", "strokeWidth": 28.8, "dash": dash }] }));
    check("round ends", line("solid"), (4.30, 0.30));
    check("square ends", line("solid+square"), (4.42, 0.42));
}
