//! An SVG file from outside, made safe to keep in a drawing and to show.
//!
//! The file is parsed and written out again by `usvg`: what comes out is self contained, with no scripts, no style sheets and
//! no references to other files or addresses (they are never loaded), and a PNG of it is drawn for programs that cannot show SVG.
//! What had to be left out is said in `notes`.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use resvg::{tiny_skia, usvg};

/// The largest SVG file that is read.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
const MAX_ELEMENTS: usize = 50_000;
const MAX_DEPTH: usize = 64;
/// The long side of the PNG drawn from an SVG, in pixels.
const MAX_RASTER: f32 = 2048.0;

#[derive(Debug)]
pub struct SvgPicture {
    /// The cleaned, self contained SVG.
    pub svg: String,
    /// The same picture drawn as PNG.
    pub png: Vec<u8>,
    /// The size the SVG states, in pixels (96 per inch).
    pub width: f32,
    pub height: f32,
    /// What was left out or changed, for the user.
    pub notes: Vec<String>,
}

/// Whether `bytes` look like an SVG file: XML whose first element is `svg`.
pub fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    let mut text = String::from_utf8_lossy(head);
    let mut rest = text.to_mut().trim_start_matches('\u{feff}').trim_start();
    loop {
        let end = if rest.starts_with("<?") {
            "?>"
        } else if rest.starts_with("<!--") {
            "-->"
        } else if rest.starts_with("<!") {
            ">"
        } else {
            break;
        };
        match rest.find(end) {
            Some(at) => rest = rest[at + end.len()..].trim_start(),
            // the preamble is longer than what was looked at
            None => return bytes.len() > head.len() && String::from_utf8_lossy(bytes).contains("<svg"),
        }
    }
    rest.starts_with("<svg") || rest.starts_with("<svg:svg")
}

/// The limits on what a file may hold, and the things we mention when they are left out.
fn inspect(text: &str, notes: &mut Vec<String>) -> Result<(), String> {
    // entity declarations can make a small file expand without end; no ordinary SVG needs them
    if let Some(at) = text.find("<!DOCTYPE") {
        let declaration = &text[at..];
        if declaration.find('[').is_some_and(|open| declaration.find('>').is_none_or(|end| open < end)) {
            return Err("the SVG declares its own entities, which is not supported".to_string());
        }
    }
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let document = roxmltree::Document::parse_with_options(text, options).map_err(|e| format!("the file is not readable SVG: {e}"))?;
    let (mut elements, mut external, mut scripts, mut animated) = (0usize, false, false, false);
    let mut stack = vec![(document.root_element(), 1usize)];
    while let Some((node, depth)) = stack.pop() {
        elements += 1;
        if elements > MAX_ELEMENTS {
            return Err(format!("the SVG has more than {MAX_ELEMENTS} elements"));
        }
        if depth > MAX_DEPTH {
            return Err(format!("the SVG is nested deeper than {MAX_DEPTH} elements"));
        }
        let name = node.tag_name().name();
        scripts |= name == "script" || name == "foreignObject" || node.attributes().any(|a| a.name().starts_with("on"));
        animated |= name.starts_with("animate") || name == "set";
        // links (`a`) are not content that would be loaded
        external |= name != "a" && node.attributes().any(|a| a.name() == "href" && !a.value().starts_with('#') && !a.value().starts_with("data:"));
        if name == "style" {
            external |= node.text().is_some_and(|css| css.contains("@import") || css.contains("url(http"));
        }
        stack.extend(node.children().filter(roxmltree::Node::is_element).map(|child| (child, depth + 1)));
    }
    if external {
        notes.push("Links to other files or web addresses were not loaded.".to_string());
    }
    if scripts {
        notes.push("Scripts and embedded web content were left out.".to_string());
    }
    if animated {
        notes.push("Animations were left out; the picture shows the first state.".to_string());
    }
    Ok(())
}

/// Read an SVG file. Nothing outside the file is ever loaded.
pub fn load(bytes: &[u8]) -> Result<SvgPicture, String> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return Err("compressed SVG (.svgz) is not supported; save it as .svg".to_string());
    }
    if bytes.len() > MAX_BYTES {
        return Err("the SVG is larger than 5 MB".to_string());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "the SVG is not UTF-8 text".to_string())?.trim_start_matches('\u{feff}');
    let mut notes = Vec::new();
    inspect(text, &mut notes)?;

    let nested = Arc::new(AtomicUsize::new(0));
    let mut options = crate::png::usvg_options();
    options.resources_dir = None;
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let counter = nested.clone();
    let keep_raster = usvg::ImageHrefResolver::default_data_resolver();
    options.image_href_resolver.resolve_data = Box::new(move |mime, data, options| {
        // an SVG inside the SVG would be parsed with its own references; it is left out
        if matches!(mime, "image/png" | "image/jpeg" | "image/jpg" | "image/gif") {
            keep_raster(mime, data, options)
        } else {
            counter.fetch_add(1, Ordering::Relaxed);
            None
        }
    });
    let tree = usvg::Tree::from_str(text, &options).map_err(|e| format!("the file is not readable SVG: {e}"))?;
    if nested.load(Ordering::Relaxed) > 0 {
        notes.push("Pictures inside the SVG that are not PNG, JPEG or GIF were left out.".to_string());
    }
    if text.contains("<text") && options.fontdb.is_empty() {
        notes.push("Text in the SVG could not be drawn here: no fonts are available.".to_string());
    }
    if !tree.root().has_children() {
        return Err("the SVG shows nothing".to_string());
    }
    let size = tree.size();
    let (width, height) = (size.width(), size.height());
    // small pictures are drawn larger so that they stay sharp when enlarged
    let scale = (MAX_RASTER / width.max(height)).min(4.0);
    let (w, h) = ((width * scale).round().max(1.0) as u32, (height * scale).round().max(1.0) as u32);
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or("the SVG is too large to draw")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(w as f32 / width, h as f32 / height), &mut pixmap.as_mut());
    let png = pixmap.encode_png().map_err(|e| e.to_string())?;
    let svg = tree.to_string(&usvg::WriteOptions::default());
    Ok(SvgPicture { svg, png, width, height, notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='120' height='60'>";

    fn svg(body: &str) -> Vec<u8> {
        format!("<?xml version='1.0'?><!-- drawn by hand -->{HEAD}{body}</svg>").into_bytes()
    }

    #[test]
    fn a_drawing_keeps_its_size_and_comes_out_with_a_png() {
        let bytes = svg("<rect width='120' height='60' fill='#336699'/>");
        assert!(is_svg(&bytes) && !is_svg(b"<html><svg/></html>") && !is_svg(b"\x89PNG"));
        let picture = load(&bytes).unwrap();
        assert!(picture.width > picture.height && picture.notes.is_empty());
        assert!(picture.png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(picture.svg.contains("<path") && picture.svg.contains("#336699"));
    }

    #[test]
    fn nothing_outside_the_file_is_loaded_and_scripts_are_gone() {
        // a real file next to the test, so a resolver that read paths would find it
        let secret = std::env::temp_dir().join(format!("layoutcraft-svg-{}.png", std::process::id()));
        std::fs::write(&secret, load(&svg("<rect width='9' height='9'/>")).unwrap().png).unwrap();
        let path = secret.to_string_lossy().replace('\\', "/");
        let inner = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciLz4=";
        let picture = load(&svg(&format!(
            "<style>@import url(http://example.invalid/a.css);</style><script>alert(1)</script><rect onclick='x()' width='9' height='9'/><image href='{path}' width='20' height='20'/><image href='http://example.invalid/b.png' width='9' height='9'/><image href='{inner}' width='9' height='9'/>"
        )))
        .unwrap();
        std::fs::remove_file(secret).ok();
        for gone in ["<image", "script", "onclick", "example.invalid", "layoutcraft-svg"] {
            assert!(!picture.svg.contains(gone), "{gone}: {}", picture.svg);
        }
        assert_eq!(picture.notes.len(), 3, "{:?}", picture.notes);
    }

    #[test]
    fn files_that_could_grow_without_end_are_refused() {
        let entities = format!("<!DOCTYPE svg [<!ENTITY a 'aaaa'>]>{HEAD}<rect width='9' height='9'/></svg>");
        assert!(load(entities.as_bytes()).is_err());
        let deep = svg(&format!("{}<rect width='9' height='9'/>{}", "<g>".repeat(200), "</g>".repeat(200)));
        assert!(load(&deep).unwrap_err().contains("nested"));
        assert!(load(&svg("")).is_err(), "nothing to show");
    }
}
