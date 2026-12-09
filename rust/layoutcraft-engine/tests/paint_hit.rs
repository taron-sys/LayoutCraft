//! What a click picks among overlapping shapes: `shape_paints_at` says whether a shape paints at a point, so that a shape seen
//! through the empty part of a larger one can be picked. The SVG files are hand written.
use layoutcraft_engine::Engine;
use layoutcraft_render::{scene_from_document, shape_paints_at, SceneItem, SceneShape};

/// An L: a bar along the top and one down the left side; the lower right of its frame is empty.
const ELL: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'><path d='M0 0 H100 V20 H20 V100 H0 Z' fill='#2f6fb5'/></svg>";
/// A square ring (a hole in the middle) and an unfilled line across the bottom.
const RING: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'>\
<path d='M0 0 H100 V80 H0 Z M20 20 V60 H80 V20 Z' fill='#ffcc00' fill-rule='evenodd'/>\
<path d='M0 95 H100' stroke='#000000' stroke-width='2' fill='none'/></svg>";

fn shapes(engine: &Engine) -> Vec<SceneShape> {
    let scene = scene_from_document(engine.document().unwrap(), 0).unwrap();
    scene.items.into_iter().filter_map(|item| if let SceneItem::Shape(shape) = item { Some(*shape) } else { None }).collect()
}

/// Whether `shape` paints at the point (`fx`, `fy`) of its frame (0 to 1 from its top left corner).
fn paints(shape: &SceneShape, fx: f64, fy: f64, reach: f64) -> Option<bool> {
    shape_paints_at(shape, shape.x + fx * shape.w, shape.y + fy * shape.h, reach)
}

#[test]
fn a_shape_paints_on_its_fill_and_not_in_the_empty_part_of_its_frame_also_when_turned() {
    let mut engine = Engine::default();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let id = engine.insert_svg_shapes(0, ELL.as_bytes(), 1.0, 1.0, 3.0, 3.0).unwrap();
    let ell = |engine: &Engine| shapes(engine).into_iter().find(|shape| shape.visio_id.as_deref() == Some(id.as_str())).expect("the L is one shape");
    let shape = ell(&engine);
    assert_eq!(paints(&shape, 0.5, 0.1, 0.0), Some(true), "the top bar");
    assert_eq!(paints(&shape, 0.1, 0.5, 0.0), Some(true), "the left bar");
    assert_eq!(paints(&shape, 0.7, 0.7, 0.0), Some(false), "the empty lower right");
    // a click just beside the fill still picks it; one well away does not
    let edge = (shape.x + 0.3 * shape.w, shape.y + 0.2 * shape.h + 2.0);
    assert_eq!(shape_paints_at(&shape, edge.0, edge.1, 0.0), Some(false));
    assert_eq!(shape_paints_at(&shape, edge.0, edge.1, 4.0), Some(true));

    // half a turn: the empty corner is now at the upper left of the frame
    engine.edit(0, 11, &id, std::f64::consts::PI, 0.0, 0.0, 0.0, 0).unwrap();
    let turned = ell(&engine);
    assert!(turned.rot.abs() > 1.0, "the shape is turned: {}", turned.rot);
    // both points read the other way round before the turn
    assert_eq!(paints(&turned, 0.1, 0.5, 0.0), Some(false), "where the left bar was");
    assert_eq!(paints(&turned, 0.9, 0.9, 0.0), Some(true), "the bars, turned to the lower right");
}

#[test]
fn the_hole_of_a_ring_and_the_side_of_a_line_are_not_painted() {
    let mut engine = Engine::default();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine.insert_svg_shapes(0, RING.as_bytes(), 1.0, 1.0, 3.0, 3.0).unwrap();
    let all = shapes(&engine);
    let ring = all.iter().find(|shape| shape.parts.iter().any(|part| part.fill != "none")).expect("the ring");
    let line = all.iter().find(|shape| shape.parts.iter().all(|part| part.fill == "none") && !shape.parts.is_empty()).expect("the line");
    assert_eq!(paints(ring, 0.1, 0.5, 0.0), Some(true), "the ring");
    assert_eq!(paints(ring, 0.5, 0.5, 0.0), Some(false), "its hole");
    let (x, y) = (line.x + line.w / 2.0, line.y + line.h / 2.0);
    assert_eq!(shape_paints_at(line, x, y, 0.0), Some(true), "on the line");
    assert_eq!(shape_paints_at(line, x, y - 10.0, 3.0), Some(false), "well beside it");
}
