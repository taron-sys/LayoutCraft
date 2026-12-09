//! Whether a shape paints at a point: what a click picks when shapes overlap. A shape whose frame covers the point but whose
//! fill and line do not (the outline of a ring, a flower drawn over small circles) lets the click through to the shape below.

use crate::scene::{ScenePart, SceneShape};

/// Whether `shape` paints at the scene point (`x`, `y`) (px, y down), allowing `reach` px around its fill and lines, so that a
/// thin line can be picked. `None` when its geometry alone does not say what it shows: a picture, a text, or parts that paint
/// nothing (a host then uses the frame, as before).
pub fn shape_paints_at(shape: &SceneShape, x: f64, y: f64, reach: f64) -> Option<bool> {
    if shape.image.is_some() || shape.text.is_some() || !shape.texts.is_empty() {
        return None;
    }
    let painting: Vec<&ScenePart> = shape.parts.iter().filter(|part| fills(part) || strokes(part)).collect();
    if painting.is_empty() {
        return None;
    }
    // into the shape's own coordinates: the parts are drawn from its top left corner, turned about its middle
    let (cx, cy) = (shape.x + shape.w / 2.0, shape.y + shape.h / 2.0);
    let (sin, cos) = (-shape.rot.to_radians()).sin_cos();
    let (dx, dy) = (x - cx, y - cy);
    let local = (cx + dx * cos - dy * sin - shape.x, cy + dx * sin + dy * cos - shape.y);
    Some(painting.iter().any(|part| part_paints_at(part, local, reach.max(0.0))))
}

fn fills(part: &ScenePart) -> bool {
    (part.fill != "none" && part.fill_opacity > 0.0) || part.fill_gradient.is_some() || part.fill_pattern.is_some()
}

fn strokes(part: &ScenePart) -> bool {
    part.stroke != "none" && part.stroke_width > 0.0 && part.stroke_opacity > 0.0
}

/// One pixel around the point, with the part drawn solid in it: the fill as it is, the line `reach` wider on each side.
fn part_paints_at(part: &ScenePart, (x, y): (f64, f64), reach: f64) -> bool {
    let line = if strokes(part) { part.stroke_width } else { 0.0 } + 2.0 * reach;
    let fill = if fills(part) { r##" fill="#000" fill-rule="evenodd""## } else { r#" fill="none""# };
    let d = part.d.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1" viewBox="{} {} 1 1"><path d="{d}"{fill} stroke="#000" stroke-width="{line}" stroke-linejoin="round" stroke-linecap="round"/></svg>"##,
        x - 0.5,
        y - 0.5
    );
    let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()) else {
        return false;
    };
    let Some(mut pixmap) = resvg::tiny_skia::Pixmap::new(1, 1) else {
        return false;
    };
    resvg::render(&tree, resvg::tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap.pixel(0, 0).is_some_and(|pixel| pixel.alpha() > 0)
}
