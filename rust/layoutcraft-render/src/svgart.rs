//! The paths of a (cleaned) SVG as vector art, to become editable shapes. Text arrives as outlines. What the shapes of a drawing
//! cannot do (filters, masks, clipping, patterns) is named in the notes, so that the picture can be offered instead.
use std::collections::BTreeSet;

use layoutcraft_model::art::{Art, ArtFill, ArtLine, ArtPath, ArtRun, ArtSegment};
use resvg::usvg::{self, tiny_skia_path as skia};

/// The most paths and curve segments that are turned into shapes.
const MAX_PATHS: usize = 2_000;
const MAX_SEGMENTS: usize = 100_000;

#[derive(Default)]
struct Walk {
    art: Art,
    segments: usize,
    left_out: BTreeSet<&'static str>,
}

fn color(c: usvg::Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue)
}

fn point(transform: skia::Transform, mut p: skia::Point) -> (f64, f64) {
    transform.map_point(&mut p);
    (f64::from(p.x), f64::from(p.y))
}

impl Walk {
    fn runs(&mut self, path: &usvg::Path) -> Vec<ArtRun> {
        let transform = path.abs_transform();
        let mut runs: Vec<ArtRun> = Vec::new();
        let mut open: Option<ArtRun> = None;
        let mut last = skia::Point::zero();
        let mut first = skia::Point::zero();
        for segment in path.data().segments() {
            self.segments += 1;
            use skia::PathSegment as S;
            if let S::MoveTo(p) = segment {
                runs.extend(open.take().filter(|run| !run.segments.is_empty()));
                open = Some(ArtRun { start: point(transform, p), segments: Vec::new(), closed: false });
                (first, last) = (p, p);
                continue;
            }
            if let S::Close = segment {
                if let Some(mut run) = open.take().filter(|run| !run.segments.is_empty()) {
                    run.closed = true;
                    runs.push(run);
                }
                last = first;
                continue;
            }
            // a segment after Close without a new MoveTo starts where the closed run did
            let run = open.get_or_insert_with(|| ArtRun { start: point(transform, last), segments: Vec::new(), closed: false });
            match segment {
                S::LineTo(p) => {
                    run.segments.push(ArtSegment::Line(point(transform, p)));
                    last = p;
                }
                S::QuadTo(control, p) => {
                    let toward = |from: skia::Point| skia::Point::from_xy(from.x + (control.x - from.x) * 2.0 / 3.0, from.y + (control.y - from.y) * 2.0 / 3.0);
                    run.segments.push(ArtSegment::Curve(point(transform, toward(last)), point(transform, toward(p)), point(transform, p)));
                    last = p;
                }
                S::CubicTo(a, b, p) => {
                    run.segments.push(ArtSegment::Curve(point(transform, a), point(transform, b), point(transform, p)));
                    last = p;
                }
                S::MoveTo(_) | S::Close => {}
            }
        }
        runs.extend(open.filter(|run| !run.segments.is_empty()));
        runs
    }

    fn fill(&mut self, fill: &usvg::Fill, transform: skia::Transform, opacity: f32) -> Option<ArtFill> {
        let clear = |own: f32| f64::from(1.0 - own * opacity);
        match fill.paint() {
            usvg::Paint::Color(c) => Some(ArtFill::Solid(color(*c), clear(fill.opacity().get()))),
            usvg::Paint::LinearGradient(gradient) => {
                let to_page = transform.pre_concat(gradient.transform());
                let a = point(to_page, skia::Point::from_xy(gradient.x1(), gradient.y1()));
                let b = point(to_page, skia::Point::from_xy(gradient.x2(), gradient.y2()));
                let angle = (b.1 - a.1).atan2(b.0 - a.0).to_degrees().rem_euclid(360.0);
                let stops = gradient.stops().iter().map(|s| (f64::from(s.offset().get()), color(s.color()), clear(s.opacity().get() * fill.opacity().get()))).collect();
                Some(ArtFill::Linear(angle, stops))
            }
            usvg::Paint::RadialGradient(gradient) => {
                self.left_out.insert("radial gradients (filled with their middle colour)");
                let stops = gradient.stops();
                let middle = stops.get(stops.len() / 2)?;
                Some(ArtFill::Solid(color(middle.color()), clear(middle.opacity().get() * fill.opacity().get())))
            }
            usvg::Paint::Pattern(_) => {
                self.left_out.insert("pattern fills");
                None
            }
        }
    }

    fn line(&mut self, stroke: &usvg::Stroke, transform: skia::Transform, opacity: f32) -> Option<ArtLine> {
        let paint = match stroke.paint() {
            usvg::Paint::Color(c) => *c,
            usvg::Paint::LinearGradient(g) => {
                self.left_out.insert("gradient lines (drawn in one colour)");
                g.stops().first()?.color()
            }
            usvg::Paint::RadialGradient(g) => {
                self.left_out.insert("gradient lines (drawn in one colour)");
                g.stops().first()?.color()
            }
            usvg::Paint::Pattern(_) => {
                self.left_out.insert("pattern lines");
                return None;
            }
        };
        // a transform scales the line with the path
        let scale = f64::from((transform.sx * transform.sy - transform.kx * transform.ky).abs()).sqrt();
        Some(ArtLine {
            color: color(paint),
            transparency: f64::from(1.0 - stroke.opacity().get() * opacity),
            width: f64::from(stroke.width().get()) * scale,
            dashes: stroke.dasharray().map(|d| d.iter().map(|v| f64::from(*v) * scale).collect()).unwrap_or_default(),
            round_cap: stroke.linecap() == usvg::LineCap::Round,
        })
    }

    fn group(&mut self, group: &usvg::Group, opacity: f32) -> Result<(), String> {
        if !group.filters().is_empty() {
            self.left_out.insert("filters (shadows, blurs)");
        }
        if group.mask().is_some() {
            self.left_out.insert("masks");
        }
        if group.clip_path().is_some() {
            self.left_out.insert("clipping");
        }
        if group.blend_mode() != usvg::BlendMode::Normal {
            self.left_out.insert("blend modes");
        }
        let opacity = opacity * group.opacity().get();
        for node in group.children() {
            match node {
                usvg::Node::Group(inner) => self.group(inner, opacity)?,
                usvg::Node::Text(text) => self.group(text.flattened(), opacity)?,
                usvg::Node::Image(_) => {
                    self.left_out.insert("pictures inside the SVG");
                }
                usvg::Node::Path(path) => {
                    if !path.is_visible() {
                        continue;
                    }
                    let runs = self.runs(path);
                    let transform = path.abs_transform();
                    let fill = path.fill().and_then(|fill| self.fill(fill, transform, opacity));
                    let line = path.stroke().and_then(|stroke| self.line(stroke, transform, opacity));
                    if runs.is_empty() || (fill.is_none() && line.is_none()) {
                        continue;
                    }
                    if self.art.paths.len() >= MAX_PATHS || self.segments > MAX_SEGMENTS {
                        return Err(format!("the SVG is too detailed for editable shapes (more than {MAX_PATHS} paths or {MAX_SEGMENTS} segments); insert it as a picture"));
                    }
                    self.art.paths.push(ArtPath { runs, fill, line });
                }
            }
        }
        Ok(())
    }
}

/// The art of a cleaned SVG (`svgfile::load(..).svg`).
pub fn art(svg: &str) -> Result<Art, String> {
    let tree = usvg::Tree::from_str(svg, &crate::png::usvg_options()).map_err(|e| format!("the SVG cannot be read: {e}"))?;
    let mut walk = Walk::default();
    walk.art.width = f64::from(tree.size().width());
    walk.art.height = f64::from(tree.size().height());
    walk.group(tree.root(), 1.0)?;
    if walk.art.paths.is_empty() {
        return Err("the SVG has no shapes; insert it as a picture".to_string());
    }
    if !walk.left_out.is_empty() {
        let list: Vec<&str> = walk.left_out.iter().copied().collect();
        walk.art.notes.push(format!("Not carried into the shapes: {}.", list.join(", ")));
    }
    Ok(walk.art)
}
