//! Vector art as editable shapes: one shape for each path, one group when there are several. Geometry is written relative to
//! each shape's size (`RelMoveTo`, `RelLineTo`, `RelCubBezTo`) and the members follow the group's size by formula, so that the
//! whole resizes like any group. Visio evidence: docs/59-svg-shapes.md.
use layoutcraft_model::art::{Art, ArtFill, ArtLine, ArtPath, ArtRun, ArtSegment};

use crate::draw::{connection_rows, SIDES};
use crate::writer::{next_shape_id, num_text};
use crate::{Error, Package, Result};

/// A box in page inches, y up.
#[derive(Clone, Copy)]
struct Frame {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// The extent of a cubic Bezier in one axis.
fn curve_range(p0: f64, p1: f64, p2: f64, p3: f64) -> (f64, f64) {
    let at = |t: f64| {
        let u = 1.0 - t;
        u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
    };
    let (mut low, mut high) = (p0.min(p3), p0.max(p3));
    // the derivative: a t^2 + b t + c
    let (a, b, c) = (-p0 + 3.0 * p1 - 3.0 * p2 + p3, 2.0 * (p0 - 2.0 * p1 + p2), p1 - p0);
    let mut roots = Vec::new();
    if a.abs() < 1e-12 {
        if b.abs() > 1e-12 {
            roots.push(-c / b);
        }
    } else {
        let d = b * b - 4.0 * a * c;
        if d >= 0.0 {
            roots.extend([(-b + d.sqrt()) / (2.0 * a), (-b - d.sqrt()) / (2.0 * a)]);
        }
    }
    for t in roots.into_iter().filter(|t| *t > 0.0 && *t < 1.0) {
        low = low.min(at(t));
        high = high.max(at(t));
    }
    (low, high)
}

/// (left, top, right, bottom) of a path in the art's pixels.
fn bounds(path: &ArtPath) -> (f64, f64, f64, f64) {
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut add = |x: (f64, f64), y: (f64, f64)| b = (b.0.min(x.0), b.1.min(y.0), b.2.max(x.1), b.3.max(y.1));
    for run in &path.runs {
        let mut at = run.start;
        add((at.0, at.0), (at.1, at.1));
        for segment in &run.segments {
            match *segment {
                ArtSegment::Line(p) => {
                    add((p.0, p.0), (p.1, p.1));
                    at = p;
                }
                ArtSegment::Curve(c1, c2, p) => {
                    add(curve_range(at.0, c1.0, c2.0, p.0), curve_range(at.1, c1.1, c2.1, p.1));
                    at = p;
                }
            }
        }
    }
    b
}

fn cell(name: &str, value: &str) -> String {
    format!("<Cell N='{name}' V='{value}'/>")
}

fn geometry(index: usize, run: &ArtRun, filled: bool, stroked: bool, rel: &dyn Fn((f64, f64)) -> (String, String)) -> String {
    let mut out = format!(
        "<Section N='Geometry' IX='{index}'>{}{}<Cell N='NoShow' V='0'/><Cell N='NoSnap' V='0'/><Cell N='NoQuickDrag' V='0'/>",
        cell("NoFill", if filled { "0" } else { "1" }),
        cell("NoLine", if stroked { "0" } else { "1" }),
    );
    let mut row = 1;
    let mut push = |kind: &str, cells: String| {
        out.push_str(&format!("<Row T='{kind}' IX='{row}'>{cells}</Row>"));
        row += 1;
    };
    let xy = |p: (f64, f64)| {
        let (x, y) = rel(p);
        format!("{}{}", cell("X", &x), cell("Y", &y))
    };
    push("RelMoveTo", xy(run.start));
    let mut at = run.start;
    for segment in &run.segments {
        match *segment {
            ArtSegment::Line(p) => {
                push("RelLineTo", xy(p));
                at = p;
            }
            ArtSegment::Curve(c1, c2, p) => {
                let ((a, b), (c, d)) = (rel(c1), rel(c2));
                push("RelCubBezTo", format!("{}{}{}{}{}", xy(p), cell("A", &a), cell("B", &b), cell("C", &c), cell("D", &d)));
                at = p;
            }
        }
    }
    if run.closed && ((at.0 - run.start.0).abs() > 1e-6 || (at.1 - run.start.1).abs() > 1e-6) {
        push("RelLineTo", xy(run.start));
    }
    out.push_str("</Section>");
    out
}

/// The nearest of the drawing's line patterns: 1 solid, 2 dashed, 3 dotted, 4 dash and dot.
fn line_pattern(line: &ArtLine) -> u32 {
    match line.dashes.as_slice() {
        [] => 1,
        dashes if dashes.len() >= 4 => 4,
        [dash, ..] if *dash <= line.width * 1.5 => 3,
        _ => 2,
    }
}

/// The fill and line cells and sections of a path; `scale` is inches for each pixel of the art.
fn look(path: &ArtPath, scale: f64) -> (String, String) {
    let (mut cells, mut sections) = (String::new(), String::new());
    match &path.fill {
        None => cells.push_str(&cell("FillPattern", "0")),
        Some(ArtFill::Solid(color, clear)) => {
            cells.push_str(&format!("{}{}{}{}", cell("FillForegnd", color), cell("FillForegndTrans", &num_text(clear.clamp(0.0, 1.0))), cell("FillPattern", "1"), cell("FillGradientEnabled", "0")));
        }
        Some(ArtFill::Linear(angle, stops)) => {
            let first = stops.first().map_or("#000000", |s| s.1.as_str());
            let last = stops.last().map_or("#000000", |s| s.1.as_str());
            cells.push_str(&format!(
                "{}{}{}{}{}{}",
                cell("FillForegnd", first),
                cell("FillBkgnd", last),
                cell("FillPattern", "1"),
                cell("FillGradientEnabled", "1"),
                cell("FillGradientDir", "0"),
                cell("FillGradientAngle", &num_text(angle.to_radians())),
            ));
            sections.push_str("<Section N='FillGradient'>");
            for (i, (position, color, clear)) in stops.iter().take(10).enumerate() {
                sections.push_str(&format!("<Row IX='{i}'>{}{}{}</Row>", cell("GradientStopColor", color), cell("GradientStopColorTrans", &num_text(*clear)), cell("GradientStopPosition", &num_text(*position))));
            }
            sections.push_str("</Section>");
        }
    }
    match &path.line {
        None => cells.push_str(&cell("LinePattern", "0")),
        Some(line) => cells.push_str(&format!(
            "{}{}{}{}{}",
            cell("LineColor", &line.color),
            cell("LineColorTrans", &num_text(line.transparency.clamp(0.0, 1.0))),
            cell("LineWeight", &num_text((line.width * scale).max(0.0))),
            cell("LinePattern", &line_pattern(line).to_string()),
            cell("LineCap", if line.round_cap { "0" } else { "1" }),
        )),
    }
    (cells, sections)
}

/// A shape cell with its value and, for a member of the group, the formula that keeps it a fraction of the group's size.
fn sized(name: &str, value: f64, follow: Option<(u64, &str, f64)>) -> String {
    match follow {
        Some((group, of, fraction)) => format!("<Cell N='{name}' V='{}' F='Sheet.{group}!{of}*{}'/>", num_text(value), num_text(fraction)),
        None => cell(name, &num_text(value)),
    }
}

fn frame_cells(frame: Frame, group: Option<(u64, Frame)>) -> String {
    let (pin_x, pin_y) = (frame.x + frame.w / 2.0, frame.y + frame.h / 2.0);
    let follow = |value: f64, of: &'static str| group.map(|(id, whole)| {
        let size = if of == "Width" { whole.w } else { whole.h };
        (id, of, if size > 1e-9 { value / size } else { 0.0 })
    });
    // a member's pin is measured from the group's lower left corner
    let (local_x, local_y) = group.map_or((pin_x, pin_y), |(_, whole)| (pin_x - whole.x, pin_y - whole.y));
    format!(
        "{}{}{}{}<Cell N='LocPinX' V='{}' F='Width*0.5'/><Cell N='LocPinY' V='{}' F='Height*0.5'/><Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/><Cell N='ResizeMode' V='0'/>",
        sized("PinX", local_x, follow(local_x, "Width")),
        sized("PinY", local_y, follow(local_y, "Height")),
        sized("Width", frame.w, follow(frame.w, "Width")),
        sized("Height", frame.h, follow(frame.h, "Height")),
        num_text(frame.w / 2.0),
        num_text(frame.h / 2.0),
    )
}

/// Add `art` to page `page_index` in the box from (`x0`, `y0`) to (`x1`, `y1`) (page inches, y up) as editable shapes, grouped
/// when there are several. Returns the new package bytes and the new top shape's ID.
pub fn insert_art(package: &Package, page_index: usize, art: &Art, x0: f64, y0: f64, x1: f64, y1: f64) -> Result<(Vec<u8>, String)> {
    if ![x0, y0, x1, y1].iter().all(|v| v.is_finite() && v.abs() < 10_000.0) {
        return Err(Error("the position is not a usable number".to_string()));
    }
    let (left, right, bottom, top) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1));
    if right - left < 0.05 || top - bottom < 0.05 || right - left > 200.0 || top - bottom > 200.0 {
        return Err(Error("the shapes must be 0.05 to 200 in wide and high".to_string()));
    }
    if art.paths.is_empty() || art.width <= 0.0 || art.height <= 0.0 {
        return Err(Error("there is nothing to draw".to_string()));
    }
    let (sx, sy) = ((right - left) / art.width, (top - bottom) / art.height);
    // line widths follow the smaller scale
    let line_scale = sx.min(sy);
    let page_point = |p: (f64, f64)| (left + p.0 * sx, top - p.1 * sy);
    let frames: Vec<Frame> = art
        .paths
        .iter()
        .map(|path| {
            let b = bounds(path);
            let (low, high) = (page_point((b.0, b.3)), page_point((b.2, b.1)));
            Frame { x: low.0, y: low.1, w: high.0 - low.0, h: high.1 - low.1 }
        })
        .collect();
    if frames.iter().any(|f| ![f.x, f.y, f.w, f.h].iter().all(|v| v.is_finite() && v.abs() < 10_000.0)) {
        return Err(Error("a path reaches too far outside the picture".to_string()));
    }
    let first_id = next_shape_id(package, page_index)?;
    let grouped = art.paths.len() > 1;
    let group_frame = frames.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, f| (a.0.min(f.x), a.1.min(f.y), a.2.max(f.x + f.w), a.3.max(f.y + f.h)));
    let group_frame = Frame { x: group_frame.0, y: group_frame.1, w: group_frame.2 - group_frame.0, h: group_frame.3 - group_frame.1 };
    let mut shapes = String::new();
    for (i, (path, frame)) in art.paths.iter().zip(&frames).enumerate() {
        let id = first_id + i as u64 + u64::from(grouped);
        let rel = |p: (f64, f64)| {
            let (x, y) = page_point(p);
            let part = |v: f64, size: f64| num_text(if size > 1e-9 { v / size } else { 0.0 });
            (part(x - frame.x, frame.w), part(y - frame.y, frame.h))
        };
        let (cells, sections) = look(path, line_scale);
        let geometry: String = path.runs.iter().enumerate().map(|(index, run)| geometry(index, run, path.fill.is_some(), path.line.is_some(), &rel)).collect();
        shapes.push_str(&format!(
            "<Shape ID='{id}' NameU='Path.{id}' Name='Path.{id}' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'>{}{sides}{cells}{sections}{geometry}</Shape>",
            frame_cells(*frame, grouped.then_some((first_id, group_frame))),
            sides = if grouped { String::new() } else { connection_rows(&SIDES, frame.w, frame.h) },
        ));
    }
    let shapes = if grouped {
        format!(
            "<Shape ID='{first_id}' NameU='Drawing.{first_id}' Name='Drawing.{first_id}' Type='Group' LineStyle='0' FillStyle='0' TextStyle='0'>{}{}<Shapes>{shapes}</Shapes></Shape>",
            frame_cells(group_frame, None),
            // a connector can be glued to the drawing as a whole, at the middle of a side, as to a shape drawn here
            connection_rows(&SIDES, group_frame.w, group_frame.h)
        )
    } else {
        shapes
    };
    let pages = package.pages()?;
    let page = pages.get(page_index).ok_or_else(|| Error(format!("page {page_index} is out of range")))?;
    let xml = package.text(&page.part)?.to_string();
    crate::draw::insert_shape(package, &page.part, xml, &shapes, first_id)
}
