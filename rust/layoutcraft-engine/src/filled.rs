//! Filled outlines in the draw.io and Excalidraw exports. A freely drawn outline becomes a line there; where that would lose its
//! fill (or a hole in it), the shape goes as an SVG picture of exactly what is drawn here.
use serde_json::Value;

use crate::excalidraw_export::{classify, flatten_path, Kind};
use crate::Engine;

fn num(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn parts(shape: &Value) -> &[Value] {
    shape["parts"].as_array().map_or(&[], Vec::as_slice)
}

/// The closed outlines of a part that enclose an area.
fn areas(part: &Value) -> usize {
    flatten_path(text(part, "d"))
        .iter()
        .filter(|o| {
            let p = &o.points;
            let twice: f64 = (0..p.len()).map(|i| p[i][0] * p[(i + 1) % p.len()][1] - p[(i + 1) % p.len()][0] * p[i][1]).sum();
            o.closed && twice.abs() > 2.0
        })
        .count()
}

fn filled(part: &Value) -> bool {
    !matches!(text(part, "fill"), "" | "none") && areas(part) > 0
}

/// Whether the shape is a freely drawn outline with a fill, which a plain line would lose.
pub(crate) fn has_fill(shape: &Value) -> bool {
    text(shape, "type") == "custom" && parts(shape).iter().any(filled) && classify(parts(shape), num(shape, "w"), num(shape, "h")).0 == Kind::Polyline
}

/// The one fill colour Excalidraw's filled lines can show, or `None` when the shape needs a picture there: holes, several
/// colours or a gradient.
pub(crate) fn single_fill(shape: &Value) -> Option<&str> {
    let mut colour = None;
    for part in parts(shape).iter().filter(|p| filled(p)) {
        if areas(part) > 1 || part.get("fillGradient").is_some_and(|g| !g.is_null()) || colour.is_some_and(|c| c != text(part, "fill")) {
            return None;
        }
        colour = Some(text(part, "fill"));
    }
    colour
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= chunk.len() { TABLE[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// A picture of the shape: the SVG as base64, and how far it reaches beyond the shape's box (half the widest line).
pub(crate) struct Picture {
    pub data: String,
    pub margin: f64,
}

pub(crate) fn picture(shape: &Value) -> Picture {
    let (w, h) = (num(shape, "w"), num(shape, "h"));
    let margin = parts(shape).iter().filter(|p| !matches!(text(p, "stroke"), "" | "none")).map(|p| num(p, "strokeWidth") / 2.0).fold(0.0, f64::max);
    let (vw, vh) = (w + 2.0 * margin, h + 2.0 * margin);
    let flag = |key: &str| shape.get(key).and_then(Value::as_bool).unwrap_or(false);
    let flip = match (flag("flipX"), flag("flipY")) {
        (false, false) => String::new(),
        (x, y) => format!(" transform=\"translate({} {}) scale({} {})\"", if x { w } else { 0.0 }, if y { h } else { 0.0 }, if x { -1 } else { 1 }, if y { -1 } else { 1 }),
    };
    let safe = |s: &str| s.chars().filter(|c| !matches!(c, '"' | '<' | '>' | '&')).collect::<String>();
    let mut body = String::new();
    for (i, part) in parts(shape).iter().enumerate() {
        let mut fill = safe(if text(part, "fill").is_empty() { "none" } else { text(part, "fill") });
        if let Some(gradient) = part.get("fillGradient").filter(|g| !g.is_null()) {
            // clockwise from left-to-right; the line spans the box in that direction
            let angle = num(gradient, "angle");
            let (cos, sin) = (angle.cos(), angle.sin());
            let half = (w * cos.abs() + h * sin.abs()) / 2.0;
            body.push_str(&format!(
                "<linearGradient id=\"g{i}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">",
                w / 2.0 - cos * half,
                h / 2.0 - sin * half,
                w / 2.0 + cos * half,
                h / 2.0 + sin * half
            ));
            for stop in gradient["stops"].as_array().map_or(&[][..], Vec::as_slice) {
                body.push_str(&format!("<stop offset=\"{}\" stop-color=\"{}\" stop-opacity=\"{}\"/>", num(stop, "position"), safe(text(stop, "color")), stop["opacity"].as_f64().unwrap_or(1.0)));
            }
            body.push_str("</linearGradient>");
            fill = format!("url(#g{i})");
        }
        let stroke = safe(if text(part, "stroke").is_empty() { "none" } else { text(part, "stroke") });
        let dash = match text(part, "dash") {
            d if d.starts_with("pat3") || d.starts_with("dot") => format!(" stroke-dasharray=\"{0} {0}\"", num(part, "strokeWidth").max(1.0)),
            d if d.starts_with("solid") || d.is_empty() => String::new(),
            _ => format!(" stroke-dasharray=\"{} {}\"", num(part, "strokeWidth").max(1.0) * 4.0, num(part, "strokeWidth").max(1.0) * 2.0),
        };
        body.push_str(&format!(
            "<path d=\"{}\" fill=\"{fill}\" fill-opacity=\"{}\" fill-rule=\"evenodd\" stroke=\"{stroke}\" stroke-width=\"{}\"{dash}/>",
            safe(text(part, "d")),
            part["fillOpacity"].as_f64().unwrap_or(1.0),
            num(part, "strokeWidth"),
        ));
    }
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{vw}\" height=\"{vh}\" viewBox=\"{} {} {vw} {vh}\"><g{flip}>{body}</g></svg>", -margin, -margin);
    Picture { data: base64(svg.as_bytes()), margin }
}

impl Engine {
    /// What an export turns into pictures, for the user: `format` is "drawio" (every page) or "excalidraw" (page `page`).
    pub fn export_notice(&self, format: &str, page: usize) -> Option<String> {
        let model: Value = serde_json::from_str(&self.json()?).ok()?;
        let pages = model["pages"].as_array()?;
        let count: usize = pages
            .iter()
            .enumerate()
            .filter(|(i, _)| format == "drawio" || *i == page)
            .flat_map(|(_, p)| p["shapes"].as_array().map_or(&[][..], Vec::as_slice))
            .filter(|s| has_fill(s) && (format == "drawio" || (format == "excalidraw" && single_fill(s).is_none())))
            .count();
        (count > 0).then(|| {
            let what = if count == 1 { "1 filled shape went into the file as a picture".to_string() } else { format!("{count} filled shapes went into the file as pictures") };
            format!("{what}, so that the fill is kept.")
        })
    }
}
