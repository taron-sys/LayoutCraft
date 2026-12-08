//! File > Open of a DXF drawing. The model space of the drawing becomes a new drawing of one page: a shape for each line, arc, circle,
//! ellipse, polyline, spline and filled solid, a text shape for each TEXT, MTEXT and block attribute. Block references (INSERT, also
//! arrays) and the blocks of dimensions are drawn out into their parts. Each DXF layer the drawing uses becomes a layer of the page (hidden
//! when the DXF layer is off or frozen). Colours and line weights come from the entity, its layer or its block reference.
//!
//! The file is read by `craft-dxf` (ASCII and binary DXF, from Autodesk's published DXF reference); curves come from its `paths` module
//! as Bézier paths and are flattened here into short straight segments, since the page is written by the fresh writer, which keeps only
//! straight segments. Coordinates use the drawing's units (`$INSUNITS`); a drawing larger than `MAX_SIDE_IN` is scaled down to fit and
//! the summary says by how much. What is not drawn (hatches, images, viewports, external references...) is counted in the summary,
//! and text placement is an approximation (Visio text boxes are not CAD text).
//!
//! The whole page, with its layers, is built in one go (`write_fresh_document`) and opened: one package write however large the drawing.
use std::collections::BTreeMap;

use craft_dxf::model::{self as dxf, Color, Entity, EntityKind, EntityRecord, Lineweight};
use kurbo::{Affine, BezPath, PathEl, Point};
use serde_json::{json, Value};

use crate::Engine;

const PX_PER_IN: f64 = 96.0;
/// The space around the drawing on the page.
const MARGIN_IN: f64 = 0.5;
/// A drawing whose longer side is larger than this on the page is scaled down to it (44 in is the long side of an ANSI E sheet).
const MAX_SIDE_IN: f64 = 44.0;
/// Most shapes one import makes: more is refused with a message rather than cut off without one.
pub const MAX_SHAPES: usize = 50_000;
/// Block references inside blocks: deeper nesting (or a block that refers to itself) stops there.
const MAX_DEPTH: usize = 16;
/// How far a flattened curve may stray from the true curve, on the page.
const TOLERANCE_IN: f64 = 0.004;
/// The text height of a DXF font is its capital height; a Visio font size is the em size, about this much larger.
const EM_PER_CAP: f64 = 1.0 / 0.7;

/// What an import made, and what it left out.
#[derive(Debug, Clone, PartialEq)]
pub struct DxfSummary {
    pub shapes: usize,
    pub texts: usize,
    pub layers: usize,
    /// The unit the drawing's coordinates were read in ("mm", "inch"...).
    pub units: String,
    /// Page inches per drawing inch: 1 unless the drawing was scaled down to fit.
    pub scale: f64,
    /// Entities that were not drawn, by kind.
    pub skipped: BTreeMap<String, usize>,
    /// Things drawn only approximately, by kind.
    pub approximated: BTreeMap<String, usize>,
}

impl DxfSummary {
    /// One sentence for the host to show after the import.
    pub fn notice(&self) -> String {
        let mut out = format!("{} shape(s), {} of them text, on {} layer(s), in {}", self.shapes, self.texts, self.layers, self.units);
        if self.scale < 1.0 {
            out.push_str(&format!(", scaled to {:.3} of its size to fit the page", self.scale));
        }
        let list = |items: &BTreeMap<String, usize>| items.iter().map(|(kind, n)| format!("{n} {kind}")).collect::<Vec<_>>().join(", ");
        if !self.skipped.is_empty() {
            out.push_str(&format!(". Not imported: {}", list(&self.skipped)));
        }
        if !self.approximated.is_empty() {
            out.push_str(&format!(". Approximated: {}", list(&self.approximated)));
        }
        out
    }
}

/// Something to put on the page, in DXF world coordinates.
enum Item {
    Path { path: BezPath, fill: Option<[u8; 3]>, colour: [u8; 3], weight_mm: f64, layer: String },
    Text { at: Point, height: f64, angle: f64, text: String, colour: [u8; 3], layer: String, align: Align },
}

/// Where a text's anchor point sits on its box.
#[derive(Clone, Copy)]
struct Align {
    /// 0 left, 1 centre, 2 right.
    horizontal: u8,
    /// 0 baseline (TEXT), 1 top, 2 middle, 3 bottom (MTEXT).
    vertical: u8,
}

/// A text to place: where its anchor is (world), how tall its capitals are, its angle (radians, counter-clockwise), its look and layer.
struct TextSpec<'t> {
    at: Point,
    height: f64,
    angle: f64,
    text: &'t str,
    colour: [u8; 3],
    layer: &'t str,
    align: Align,
}

/// What a block reference hands down to the entities of its block.
#[derive(Clone)]
struct Context {
    transform: Affine,
    /// The reference's layer, for entities of the block on layer "0".
    layer: Option<String>,
    /// The reference's colour and line weight, for entities that are ByBlock.
    colour: [u8; 3],
    weight_mm: f64,
    depth: usize,
}

struct Reader<'a> {
    document: &'a dxf::Document<'a>,
    layers: BTreeMap<String, dxf::Layer>,
    default_weight_mm: f64,
    items: Vec<Item>,
    skipped: BTreeMap<String, usize>,
    approximated: BTreeMap<String, usize>,
}

fn rgb_of(index: u8) -> [u8; 3] {
    // index 7 is white on a dark CAD screen and black on paper: the page is paper
    if index == 7 { [0, 0, 0] } else { dxf::aci::rgb(index) }
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// The 2D transform of an object coordinate system with this extrusion direction (a mirrored block has (0, 0, -1)).
fn ocs(normal: dxf::Point) -> Affine {
    if normal[2] > 0.0 && normal[0].abs() < 1e-12 && normal[1].abs() < 1e-12 {
        return Affine::IDENTITY;
    }
    let [ax, ay, _] = dxf::ocs_axes(normal);
    Affine::new([ax[0], ax[1], ay[0], ay[1], 0.0, 0.0])
}

impl<'a> Reader<'a> {
    fn skip(&mut self, kind: &str) {
        *self.skipped.entry(kind.to_string()).or_default() += 1;
    }

    fn approximate(&mut self, kind: &str) {
        *self.approximated.entry(kind.to_string()).or_default() += 1;
    }

    fn layer_of(&self, common: &dxf::Common, context: &Context) -> String {
        match &context.layer {
            Some(outer) if common.layer == "0" => outer.clone(),
            _ => common.layer.clone(),
        }
    }

    fn colour_of(&self, common: &dxf::Common, layer: &str, context: &Context) -> [u8; 3] {
        let of_layer = || match self.layers.get(layer).map(|l| l.color) {
            Some(Color::Index(i)) => rgb_of(i),
            Some(Color::Rgb(c)) => c,
            _ => [0, 0, 0],
        };
        match common.color {
            Color::ByLayer => of_layer(),
            Color::ByBlock => context.colour,
            Color::Index(i) => rgb_of(i),
            Color::Rgb(c) => c,
        }
    }

    fn weight_of(&self, common: &dxf::Common, layer: &str, context: &Context) -> f64 {
        let resolve = |weight: Lineweight| match weight {
            Lineweight::Hundredths(v) => Some(f64::from(v) / 100.0),
            Lineweight::Default => Some(self.default_weight_mm),
            _ => None,
        };
        match common.lineweight {
            Lineweight::ByBlock => context.weight_mm,
            Lineweight::ByLayer => self.layers.get(layer).and_then(|l| resolve(l.lineweight)).unwrap_or(self.default_weight_mm),
            other => resolve(other).unwrap_or(self.default_weight_mm),
        }
    }

    fn count(&self) -> Result<(), String> {
        if self.items.len() > MAX_SHAPES {
            return Err(format!("The drawing has more than {MAX_SHAPES} shapes to import"));
        }
        Ok(())
    }

    fn entities(&mut self, records: &[EntityRecord<'a>], context: &Context) -> Result<(), String> {
        for record in records {
            if context.depth == 0 && record.paper_space() {
                continue;
            }
            let entity = Entity::read(record);
            if !entity.common.visible {
                continue;
            }
            self.entity(record, &entity, context)?;
            self.count()?;
        }
        Ok(())
    }

    fn entity(&mut self, record: &EntityRecord<'a>, entity: &Entity, context: &Context) -> Result<(), String> {
        let layer = self.layer_of(&entity.common, context);
        let colour = self.colour_of(&entity.common, &layer, context);
        let weight_mm = self.weight_of(&entity.common, &layer, context);
        let normal = entity.common.extrusion;
        match &entity.kind {
            EntityKind::Line { .. } | EntityKind::Circle { .. } | EntityKind::Arc { .. } | EntityKind::Ellipse { .. } | EntityKind::LwPolyline(_) => {
                self.paths(craft_dxf::paths::entity_paths(&entity.kind, normal), record.kind, colour, weight_mm, &layer, context);
            }
            EntityKind::Polyline(polyline) if !polyline.is_mesh() && !polyline.is_polyface() => {
                self.paths(craft_dxf::paths::entity_paths(&entity.kind, normal), record.kind, colour, weight_mm, &layer, context);
            }
            EntityKind::Spline(spline) => match craft_dxf::paths::spline_path(spline) {
                Ok(Some(path)) => self.paths(vec![path], record.kind, colour, weight_mm, &layer, context),
                _ => self.skip("splines that could not be read"),
            },
            EntityKind::Solid { corners } | EntityKind::Trace { corners } => {
                // the corners of a SOLID go 1, 2, 4, 3 around its outline
                let mut path = BezPath::new();
                for (n, at) in [0, 1, 3, 2].into_iter().enumerate() {
                    let p = ocs(normal) * Point::new(corners[at][0], corners[at][1]);
                    if n == 0 { path.move_to(p) } else { path.line_to(p) }
                }
                path.close_path();
                self.items.push(Item::Path { path: context.transform * path, fill: Some(colour), colour, weight_mm, layer });
            }
            EntityKind::Face3d { corners, .. } => {
                let mut path = BezPath::new();
                for (n, c) in corners.iter().enumerate() {
                    let p = Point::new(c[0], c[1]);
                    if n == 0 { path.move_to(p) } else { path.line_to(p) }
                }
                path.close_path();
                self.approximate("3D faces (drawn flat)");
                self.items.push(Item::Path { path: context.transform * path, fill: None, colour, weight_mm, layer });
            }
            EntityKind::Text(text) => {
                let align = Align { horizontal: match text.halign { 1 | 4 => 1, 2 => 2, _ => 0 }, vertical: 0 };
                // an aligned text is placed at its alignment point
                let at = if text.halign != 0 { text.align.unwrap_or(text.insert) } else { text.insert };
                let at = context.transform * (ocs(normal) * Point::new(at[0], at[1]));
                let value = decode_text(&text.value);
                self.text(TextSpec { at, height: text.height, angle: text.rotation.to_radians(), text: &value, colour, layer: &layer, align }, context);
            }
            EntityKind::MText(mtext) => {
                let attach = mtext.attach.clamp(1, 9) - 1;
                let align = Align { horizontal: attach % 3, vertical: attach / 3 + 1 };
                let at = context.transform * (ocs(normal) * Point::new(mtext.insert[0], mtext.insert[1]));
                let value = plain_mtext(&mtext.contents);
                self.text(TextSpec { at, height: mtext.height, angle: mtext.angle(), text: &value, colour, layer: &layer, align }, context);
            }
            EntityKind::Insert(insert) => self.insert(insert, &entity.common, &layer, colour, weight_mm, context)?,
            EntityKind::Dimension(dimension) => match dimension.block.as_deref().and_then(|name| self.document.block(name)) {
                Some(block) => {
                    let inner = Context { transform: context.transform, layer: Some(layer), colour, weight_mm, depth: context.depth + 1 };
                    if inner.depth > MAX_DEPTH {
                        self.skip("blocks nested too deeply");
                    } else {
                        let entities = block.entities.clone();
                        self.entities(&entities, &inner)?;
                    }
                }
                None => self.skip("dimensions without their block"),
            },
            EntityKind::Polyline(_) => self.skip("meshes"),
            EntityKind::Hatch(_) => self.skip("hatches"),
            EntityKind::Image(_) => self.skip("pictures"),
            EntityKind::Wipeout(_) => self.skip("wipeouts"),
            EntityKind::Viewport(_) => {}
            EntityKind::Point { .. } => self.skip("points"),
            _ => {
                let kind = record.kind.to_ascii_lowercase();
                self.skip(&format!("{kind} entities"));
            }
        }
        Ok(())
    }

    fn paths(&mut self, paths: Vec<BezPath>, kind: &str, colour: [u8; 3], weight_mm: f64, layer: &str, context: &Context) {
        if paths.is_empty() {
            self.skip(&format!("{} entities that could not be read", kind.to_ascii_lowercase()));
        }
        for path in paths {
            self.items.push(Item::Path { path: context.transform * path, fill: None, colour, weight_mm, layer: layer.to_string() });
        }
    }

    fn text(&mut self, spec: TextSpec<'_>, context: &Context) {
        if spec.text.trim().is_empty() || !(spec.height.is_finite() && spec.height > 0.0) {
            return;
        }
        // the block's scale and turn apply to the text too
        let scale = context.transform.determinant().abs().sqrt();
        let axis = context.transform * Point::new(spec.angle.cos(), spec.angle.sin()) - context.transform * Point::ZERO;
        self.approximate("text (position and size)");
        self.items.push(Item::Text {
            at: spec.at,
            height: spec.height * scale,
            angle: axis.y.atan2(axis.x),
            text: spec.text.to_string(),
            colour: spec.colour,
            layer: spec.layer.to_string(),
            align: spec.align,
        });
    }

    fn insert(&mut self, insert: &dxf::Insert, common: &dxf::Common, layer: &str, colour: [u8; 3], weight_mm: f64, context: &Context) -> Result<(), String> {
        // the attributes are placed in world coordinates already
        for (attrib_common, attrib) in &insert.attribs {
            if attrib_common.visible && attrib.flags & 1 == 0 {
                let a_layer = self.layer_of(attrib_common, context);
                let a_colour = self.colour_of(attrib_common, &a_layer, context);
                let text = &attrib.text;
                let at = if text.halign != 0 { text.align.unwrap_or(text.insert) } else { text.insert };
                let at = context.transform * (ocs(attrib_common.extrusion) * Point::new(at[0], at[1]));
                let align = Align { horizontal: match text.halign { 1 | 4 => 1, 2 => 2, _ => 0 }, vertical: 0 };
                let value = decode_text(&text.value);
                self.text(TextSpec { at, height: text.height, angle: text.rotation.to_radians(), text: &value, colour: a_colour, layer: &a_layer, align }, context);
            }
        }
        let Some(block) = self.document.block(&insert.block) else {
            self.skip("block references to a missing block");
            return Ok(());
        };
        if block.is_xref() {
            self.skip("external references");
            return Ok(());
        }
        if context.depth + 1 > MAX_DEPTH {
            self.skip("blocks nested too deeply");
            return Ok(());
        }
        let base = block.base();
        let entities = block.entities.clone();
        let place = context.transform
            * ocs(common.extrusion)
            * Affine::translate((insert.insert[0], insert.insert[1]))
            * Affine::rotate(insert.rotation.to_radians())
            * Affine::scale_non_uniform(insert.scale[0], insert.scale[1]);
        for row in 0..insert.rows.clamp(1, 1000) {
            for column in 0..insert.columns.clamp(1, 1000) {
                let offset = Affine::translate((column as f64 * insert.column_spacing - base[0], row as f64 * insert.row_spacing - base[1]));
                let inner = Context { transform: place * offset, layer: Some(layer.to_string()), colour, weight_mm, depth: context.depth + 1 };
                self.entities(&entities, &inner)?;
            }
        }
        Ok(())
    }
}

/// TEXT strings: the caret codes, and `%%c` / `%%d` / `%%p` / `%%%` (diameter, degree, plus-minus, percent).
fn decode_text(value: &str) -> String {
    let text = dxf::text::decode_line(value);
    let text = craft_dxf::mtext::unescape_codes(&text).into_owned();
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("%%") {
        out.push_str(&rest[..at]);
        let code = rest[at + 2..].chars().next();
        match code.map(|c| c.to_ascii_lowercase()) {
            Some('c') => out.push('\u{2300}'),
            Some('d') => out.push('\u{b0}'),
            Some('p') => out.push('\u{b1}'),
            Some('%') => out.push('%'),
            // %%u and %%o switch underline and overline: not drawn
            Some('u' | 'o') => {}
            _ => {
                out.push_str("%%");
                rest = &rest[at + 2..];
                continue;
            }
        }
        rest = &rest[at + 2 + code.map_or(0, char::len_utf8)..];
    }
    out.push_str(rest);
    out
}

/// MTEXT contents as plain text: paragraphs (`\P`) become lines, formatting codes and groups are dropped, a stacked fraction (`\Sa^b;`)
/// becomes `a/b`.
fn plain_mtext(contents: &str) -> String {
    let decoded = dxf::text::decode_contents(contents);
    let decoded = craft_dxf::mtext::unescape_codes(&decoded).into_owned();
    let chars: Vec<char> = decoded.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        match c {
            '{' | '}' => i += 1,
            '\\' => {
                let code = chars.get(i + 1).copied();
                i += 2;
                match code {
                    Some('P') => out.push('\n'),
                    Some('~') => out.push(' '),
                    Some(literal @ ('\\' | '{' | '}')) => out.push(literal),
                    Some('S') => {
                        let end = chars[i..].iter().position(|&c| c == ';').map_or(chars.len(), |n| i + n);
                        let stacked: String = chars[i..end].iter().collect();
                        out.push_str(&stacked.replace(['^', '#'], "/"));
                        i = end + 1;
                    }
                    Some(code) if craft_dxf::mtext::takes_arg(code) => {
                        i = chars[i..].iter().position(|&c| c == ';').map_or(chars.len(), |n| i + n + 1);
                    }
                    // toggles without an argument (\L \l \O \o \K \k \X ...)
                    _ => {}
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Inches per unit of `$INSUNITS`, and the unit's name. Unitless drawings are read in millimetres when `$MEASUREMENT` says metric, else
/// in inches.
fn units(code: i64, measurement: Option<i64>) -> (f64, &'static str) {
    match code {
        1 => (1.0, "inches"),
        2 => (12.0, "feet"),
        3 => (63_360.0, "miles"),
        4 => (1.0 / 25.4, "millimetres"),
        5 => (1.0 / 2.54, "centimetres"),
        6 => (1000.0 / 25.4, "metres"),
        7 => (1_000_000.0 / 25.4, "kilometres"),
        8 => (1e-6, "microinches"),
        9 => (1e-3, "mils"),
        10 => (36.0, "yards"),
        13 => (1e-3 / 25.4, "micrometres"),
        14 => (100.0 / 25.4, "decimetres"),
        _ if measurement == Some(1) => (1.0 / 25.4, "millimetres (the drawing names no unit)"),
        _ => (1.0, "inches (the drawing names no unit)"),
    }
}

/// The corners (left, bottom, right, top) of a text's box around its anchor, in the text's own frame (x along the text, y up), in drawing
/// units. A TEXT's anchor is on the baseline of its line; an MTEXT's is at the top, middle or bottom of its block.
fn text_box(lines: &[&str], height: f64, align: Align) -> (f64, f64, f64, f64) {
    let em = height * EM_PER_CAP;
    let width = lines.iter().map(|line| line.chars().count()).max().unwrap_or(0) as f64 * em * 0.55 + em * 0.4;
    let tall = lines.len().max(1) as f64 * em * 1.2;
    let left = match align.horizontal {
        1 => -width / 2.0,
        2 => -width,
        _ => -em * 0.2,
    };
    let top = match align.vertical {
        // the first line's capitals and some room above them
        0 => em * 0.9,
        1 => 0.0,
        2 => tall / 2.0,
        _ => tall,
    };
    (left, top - tall, left + width, top)
}

/// The fresh-writer shapes for the items, on a page whose drawing is `bounds` (world) at `scale` page inches per world unit.
fn shapes(items: &[Item], bounds: kurbo::Rect, scale: f64) -> (Vec<Value>, Vec<String>) {
    let to_page = |p: Point| Point::new((p.x - bounds.x0) * scale * PX_PER_IN + MARGIN_IN * PX_PER_IN, (bounds.y1 - p.y) * scale * PX_PER_IN + MARGIN_IN * PX_PER_IN);
    let tolerance = TOLERANCE_IN / scale;
    let mut out = Vec::with_capacity(items.len());
    let mut layers = Vec::with_capacity(items.len());
    for item in items {
        let id = (out.len() + 1).to_string();
        match item {
            Item::Path { path, fill, colour, weight_mm, .. } => {
                let mut subpaths: Vec<(Vec<Point>, bool)> = Vec::new();
                kurbo::flatten(path.elements().iter().copied(), tolerance, |el| match el {
                    PathEl::MoveTo(p) => subpaths.push((vec![to_page(p)], false)),
                    PathEl::LineTo(p) => {
                        if let Some((points, _)) = subpaths.last_mut() {
                            points.push(to_page(p));
                        }
                    }
                    PathEl::ClosePath => {
                        if let Some((_, closed)) = subpaths.last_mut() {
                            *closed = true;
                        }
                    }
                    _ => {}
                });
                subpaths.retain(|(points, _)| points.len() > 1);
                let all = subpaths.iter().flat_map(|(points, _)| points.iter());
                let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for p in all {
                    (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
                }
                if subpaths.is_empty() || !x0.is_finite() {
                    continue;
                }
                let stroke = hex(*colour);
                let weight = (weight_mm / 25.4 * PX_PER_IN).max(0.5);
                let fill = fill.map_or("none".to_string(), hex);
                let parts: Vec<Value> = subpaths
                    .iter()
                    .map(|(points, closed)| {
                        let mut d = String::new();
                        for (n, p) in points.iter().enumerate() {
                            d.push_str(&format!("{}{:.3} {:.3} ", if n == 0 { "M" } else { "L" }, p.x - x0, p.y - y0));
                        }
                        if *closed {
                            d.push('Z');
                        }
                        json!({"d": d.trim_end(), "fill": if *closed { fill.clone() } else { "none".to_string() }, "stroke": stroke, "strokeWidth": weight})
                    })
                    .collect();
                out.push(json!({"type": "shape", "visioId": id, "x": x0, "y": y0, "w": x1 - x0, "h": y1 - y0, "rot": 0.0, "flipX": false, "flipY": false,
                    "label": "", "fill": fill, "stroke": stroke, "strokeWidth": weight, "parts": parts}));
            }
            Item::Text { at, height, angle, text, colour, align, .. } => {
                let lines: Vec<&str> = text.lines().collect();
                let (left, bottom, right, top) = text_box(&lines, *height, *align);
                // the box's centre in the world, then on the page; the box is drawn unturned and turned about its centre
                let centre = Affine::translate(at.to_vec2()) * Affine::rotate(*angle) * Point::new((left + right) / 2.0, (bottom + top) / 2.0);
                let centre = to_page(centre);
                let (w, h) = ((right - left) * scale * PX_PER_IN, (top - bottom) * scale * PX_PER_IN);
                let font = height * EM_PER_CAP * scale * PX_PER_IN;
                let horizontal = ["left", "center", "right"][usize::from(align.horizontal.min(2))];
                out.push(json!({"type": "shape", "visioId": id, "x": centre.x - w / 2.0, "y": centre.y - h / 2.0, "w": w, "h": h,
                    "rot": -angle.to_degrees(), "flipX": false, "flipY": false, "label": text, "fill": "none", "stroke": "none",
                    "fontSize": font, "textColor": hex(*colour), "align": horizontal, "parts": []}));
            }
        }
        layers.push(match item {
            Item::Path { layer, .. } | Item::Text { layer, .. } => layer.clone(),
        });
    }
    (out, layers)
}

/// The extent of the items in world coordinates (a text counts with its box).
fn bounds(items: &[Item]) -> Option<kurbo::Rect> {
    use kurbo::Shape as _;
    let mut rect: Option<kurbo::Rect> = None;
    let mut add = |r: kurbo::Rect| rect = Some(rect.map_or(r, |old| old.union(r)));
    for item in items {
        match item {
            Item::Path { path, .. } => add(path.bounding_box()),
            Item::Text { at, height, angle, text, align, .. } => {
                let lines: Vec<&str> = text.lines().collect();
                let (left, bottom, right, top) = text_box(&lines, *height, *align);
                let place = Affine::translate(at.to_vec2()) * Affine::rotate(*angle);
                add((place * kurbo::Rect::new(left, bottom, right, top).to_path(0.1)).bounding_box());
            }
        }
    }
    rect.filter(|r| r.x0.is_finite() && r.y0.is_finite() && r.x1.is_finite() && r.y1.is_finite())
}

/// Read a DXF file and make it the engine's drawing.
pub fn import_dxf(engine: &mut Engine, bytes: &[u8]) -> Result<DxfSummary, String> {
    let tags = craft_dxf::parse_with_limit(bytes, craft_dxf::max_tags()).map_err(|e| format!("This is not a DXF file that can be read ({e})"))?;
    let document = dxf::Document::read(&tags);
    if document.sections == 0 {
        return Err("This is not a DXF drawing (it has no sections)".to_string());
    }
    let (unit_in, unit_name) = units(document.header.insunits(), document.header.measurement());
    let layers: BTreeMap<String, dxf::Layer> = document.layers().into_iter().map(|layer| (layer.name.clone(), layer)).collect();
    let lwdefault = document.header.lwdefault();
    let mut reader = Reader {
        document: &document,
        layers,
        default_weight_mm: if lwdefault == 0 || lwdefault > 211 { 0.25 } else { f64::from(lwdefault) / 100.0 },
        items: Vec::new(),
        skipped: BTreeMap::new(),
        approximated: BTreeMap::new(),
    };
    let top = Context { transform: Affine::IDENTITY, layer: None, colour: [0, 0, 0], weight_mm: reader.default_weight_mm, depth: 0 };
    let entities = document.entities.clone();
    reader.entities(&entities, &top)?;
    let Some(world) = bounds(&reader.items) else {
        return Err("The DXF drawing has nothing this import can draw in its model space".to_string());
    };
    let longest = world.width().max(world.height()) * unit_in;
    let fit = if longest > MAX_SIDE_IN { MAX_SIDE_IN / longest } else { 1.0 };
    let scale = unit_in * fit;
    let (mut shapes, shape_layers) = shapes(&reader.items, world, scale);
    let texts = reader.items.iter().filter(|item| matches!(item, Item::Text { .. })).count();

    // one page layer per DXF layer the drawing uses, in the order they first appear; hidden when the DXF layer is off or frozen
    let mut used: Vec<String> = Vec::new();
    for name in &shape_layers {
        if !used.contains(name) {
            used.push(name.clone());
        }
    }
    let layers: Vec<Value> = used
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let shown = reader.layers.get(name).is_none_or(|layer| layer.on && !layer.frozen);
            json!({"index": index, "name": name, "visible": shown, "print": shown, "locked": false})
        })
        .collect();
    for (shape, name) in shapes.iter_mut().zip(&shape_layers) {
        shape["layers"] = json!([used.iter().position(|n| n == name)]);
    }

    // the page: a blank drawing's document with these shapes and layers, written fresh and opened
    let width = (world.width() * scale + 2.0 * MARGIN_IN).max(1.0);
    let height = (world.height() * scale + 2.0 * MARGIN_IN).max(1.0);
    engine.new_blank(width, height, unit_name.contains("metre"), "DXF")?;
    let mut model = engine.document().cloned().ok_or("no document")?;
    let page = model.pages.first_mut().ok_or("the blank drawing has no page")?;
    page.shapes = serde_json::from_value(Value::Array(shapes)).map_err(|e| format!("the imported shapes could not be built: {e}"))?;
    page.layers = serde_json::from_value(Value::Array(layers)).map_err(|e| format!("the layers could not be built: {e}"))?;
    let shape_count = page.shapes.len();
    let package = layoutcraft_vsdx::write_fresh_document(&model).map_err(|e| e.to_string())?;
    engine.open(package)?;
    Ok(DxfSummary {
        shapes: shape_count,
        texts,
        layers: used.len(),
        units: unit_name.to_string(),
        scale: fit,
        skipped: reader.skipped,
        approximated: reader.approximated,
    })
}

impl Engine {
    /// File > Open of a `.dxf`: the drawing's model space as a new drawing (see the module comment).
    pub fn import_dxf(&mut self, bytes: &[u8]) -> Result<DxfSummary, String> {
        self.not_while_editing_a_master()?;
        import_dxf(self, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_codes_become_characters() {
        assert_eq!(decode_text("%%c50 %%p0.1 90%%d 5%%%"), "\u{2300}50 \u{b1}0.1 90\u{b0} 5%");
        assert_eq!(decode_text("%%uunder%%u"), "under");
        assert_eq!(decode_text("100%% sure"), "100%% sure");
    }

    #[test]
    fn mtext_formatting_is_dropped_and_paragraphs_become_lines() {
        assert_eq!(plain_mtext("{\\fArial|b1;Title}\\PSecond\\~line"), "Title\nSecond line");
        assert_eq!(plain_mtext("1\\S1^2; in"), "11/2 in");
        assert_eq!(plain_mtext("a\\\\b \\{c\\}"), "a\\b {c}");
    }

    #[test]
    fn unitless_drawings_follow_the_measurement_setting() {
        assert_eq!(units(4, None).0, 1.0 / 25.4);
        assert!(units(0, Some(1)).1.starts_with("millimetres"));
        assert!(units(0, Some(0)).1.starts_with("inches"));
    }
}
