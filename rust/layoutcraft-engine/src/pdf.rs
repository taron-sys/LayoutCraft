//! File > Export > PDF, second half: the one implementation (desktop app, MCP server and, through `vl_export_pdf`, the web shell), ported from `web/pdf.js` (`buildPdf`, docs/34, step N4.9b; removed) and the export of the whole drawing. One PDF page per drawing page: a vector page
//! (`svgpdf`: real paths, text and gradients) when the converter can draw everything on it, otherwise a picture of the page (the web keeps a JPEG; the native app has no JPEG encoder
//! and embeds the rendered page as a Flate-compressed RGB image). Embedded TrueType subsets (`ttf`) are written when the host gives fonts (`export_pdf_with`): the web shell does; the native app has no font files and uses the standard fonts.
//! `tests/pdf_oracle.rs` compares the bytes of the PDFs of the drawings whose pages are all vector pages with what the web writes.
use std::io::Write;

use crate::svgpdf::PdfPage;
use std::collections::HashMap;

use crate::ttf::PdfFonts;
use crate::svgutil::{js_round, js_string};
use crate::Engine;

/// One page of the file.
pub enum PdfPageOut {
    Vector(PdfPage),
    /// A picture of the page: its pixel size, the Flate (zlib) compressed 8 bit RGB rows and the page size in points.
    Raster { pixel_width: u32, pixel_height: u32, rgb_flate: Vec<u8>, width_pt: f64, height_pt: f64 },
    /// A picture of the page that the host drew, as a JPEG.
    Jpeg { pixel_width: u32, pixel_height: u32, jpeg: Vec<u8>, width_pt: f64, height_pt: f64 },
}

/// A picture of one page drawn by the host (`export_pdf_pictures`): baseline RGB JPEG data and its size in pixels.
#[derive(Clone)]
pub struct HostPicture {
    pub jpeg: Vec<u8>,
    pub pixel_width: u32,
    pub pixel_height: u32,
}

fn num(n: f64) -> String {
    js_string(js_round(n * 1000.0) / 1000.0)
}

/// Escape a string for a PDF literal string (Latin-1 only; anything else becomes '?').
fn literal(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        let c = ch as u32;
        if matches!(ch, '(' | ')' | '\\') {
            out.push('\\');
            out.push(ch);
        } else if (32..127).contains(&c) {
            out.push(ch);
        } else if (160..256).contains(&c) {
            out.push_str(&format!("\\{c:03o}"));
        } else {
            out.push('?');
        }
    }
    format!("({out})")
}

/// The PDF as bytes. Object numbers: 1 catalog, 2 page tree, 3 info, then per page the page, its content stream and either its picture or its fonts and patterns.
pub fn build_pdf(pages: &[PdfPageOut], title: &str) -> Result<Vec<u8>, String> {
    build_pdf_with(pages, title, None)
}

/// The numbers of the five objects of an embedded font: the Type0 font, the CID font, the descriptor, the subset file and the ToUnicode map.
struct EmbeddedNumbers {
    font: usize,
    type0: usize,
    cid: usize,
    desc: usize,
    file: usize,
    uni: usize,
}

/// `build_pdf` with the fonts the vector pages embed (`fonts`; the pages refer to them by index): each is written once for the whole file.
pub fn build_pdf_with(pages: &[PdfPageOut], title: &str, fonts: Option<&PdfFonts>) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err("A PDF needs at least one page".to_string());
    }
    let mut out: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = vec![0];
    let begin = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, n: usize| {
        if offsets.len() <= n {
            offsets.resize(n + 1, 0);
        }
        offsets[n] = out.len();
        out.extend_from_slice(format!("{n} 0 obj\n").as_bytes());
    };
    out.extend_from_slice(b"%PDF-1.4\n");
    out.extend_from_slice(&[0x25, 0xe2, 0xe3, 0xcf, 0xd3, 0x0a]);
    let mut next = 4usize;
    struct Numbered {
        page: usize,
        content: usize,
        /// (object number, whether it is an embedded font written with the others at the end)
        font_nos: Vec<(usize, bool)>,
        pattern_nos: Vec<usize>,
        image: usize,
    }
    let mut embedded_objs: Vec<EmbeddedNumbers> = Vec::new();
    let mut numbered: Vec<Numbered> = Vec::new();
    for p in pages {
        let page = next;
        next += 1;
        let content = next;
        next += 1;
        numbered.push(match p {
            PdfPageOut::Vector(v) => {
                let mut font_nos = Vec::new();
                for (base, _) in &v.fonts {
                    let embedded = v.embedded.iter().find(|(key, _)| key == base).map(|(_, index)| *index);
                    match embedded {
                        Some(font) => {
                            if !embedded_objs.iter().any(|o| o.font == font) {
                                embedded_objs.push(EmbeddedNumbers { font, type0: next, cid: next + 1, desc: next + 2, file: next + 3, uni: next + 4 });
                                next += 5;
                            }
                            font_nos.push((embedded_objs.iter().find(|o| o.font == font).map_or(0, |o| o.type0), true));
                        }
                        None => {
                            font_nos.push((next, false));
                            next += 1;
                        }
                    }
                }
                let pattern_nos = v.patterns.iter().map(|_| { next += 1; next - 1 }).collect();
                Numbered { page, content, font_nos, pattern_nos, image: 0 }
            }
            PdfPageOut::Raster { .. } | PdfPageOut::Jpeg { .. } => {
                let image = next;
                next += 1;
                Numbered { page, content, font_nos: vec![], pattern_nos: vec![], image }
            }
        });
    }
    if !embedded_objs.is_empty() && fonts.is_none() {
        return Err("a page uses an embedded font that was not given".to_string());
    }
    let kids: Vec<String> = numbered.iter().map(|n| format!("{} 0 R", n.page)).collect();
    begin(&mut out, &mut offsets, 1);
    out.extend_from_slice(b"<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    begin(&mut out, &mut offsets, 2);
    out.extend_from_slice(format!("<< /Type /Pages /Kids [{}] /Count {} >>\nendobj\n", kids.join(" "), pages.len()).as_bytes());
    begin(&mut out, &mut offsets, 3);
    out.extend_from_slice(format!("<< /Title {} /Producer (LayoutCraft) >>\nendobj\n", literal(title)).as_bytes());
    for (p, n) in pages.iter().zip(&numbered) {
        match p {
            PdfPageOut::Vector(v) => {
                let (w, h) = (num(v.width_pt), num(v.height_pt));
                let fonts: Vec<String> = v.fonts.iter().zip(&n.font_nos).map(|((_, res), (no, _))| format!("/{res} {no} 0 R")).collect();
                let gs: Vec<String> = v.gstates.iter().map(|(_, name, dict)| format!("/{name} {dict}")).collect();
                let pats: Vec<String> = v.patterns.iter().zip(&n.pattern_nos).map(|((name, _), no)| format!("/{name} {no} 0 R")).collect();
                begin(&mut out, &mut offsets, n.page);
                out.extend_from_slice(
                    format!(
                        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /ProcSet [/PDF /Text] {}{}{}>> /Contents {} 0 R >>\nendobj\n",
                        if fonts.is_empty() { String::new() } else { format!("/Font << {} >> ", fonts.join(" ")) },
                        if gs.is_empty() { String::new() } else { format!("/ExtGState << {} >> ", gs.join(" ")) },
                        if pats.is_empty() { String::new() } else { format!("/Pattern << {} >> ", pats.join(" ")) },
                        n.content
                    )
                    .as_bytes(),
                );
                begin(&mut out, &mut offsets, n.content);
                out.extend_from_slice(format!("<< /Length {} >>\nstream\n", v.content.len()).as_bytes());
                out.extend_from_slice(v.content.as_bytes());
                out.extend_from_slice(b"\nendstream\nendobj\n");
                for ((base, _), (no, embedded)) in v.fonts.iter().zip(&n.font_nos) {
                    if *embedded {
                        continue;
                    }
                    begin(&mut out, &mut offsets, *no);
                    out.extend_from_slice(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>\nendobj\n").as_bytes());
                }
                for ((_, dict), no) in v.patterns.iter().zip(&n.pattern_nos) {
                    begin(&mut out, &mut offsets, *no);
                    out.extend_from_slice(format!("{dict}\nendobj\n").as_bytes());
                }
            }
            PdfPageOut::Raster { pixel_width, pixel_height, rgb_flate: data, width_pt, height_pt } | PdfPageOut::Jpeg { pixel_width, pixel_height, jpeg: data, width_pt, height_pt } => {
                let filter = if matches!(p, PdfPageOut::Jpeg { .. }) { "DCTDecode" } else { "FlateDecode" };
                let (w, h) = (num(*width_pt), num(*height_pt));
                begin(&mut out, &mut offsets, n.page);
                out.extend_from_slice(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /XObject << /Im0 {} 0 R >> /ProcSet [/PDF /ImageC] >> /Contents {} 0 R >>\nendobj\n", n.image, n.content).as_bytes());
                let stream = format!("q {w} 0 0 {h} 0 0 cm /Im0 Do Q\n");
                begin(&mut out, &mut offsets, n.content);
                out.extend_from_slice(format!("<< /Length {} >>\nstream\n{stream}endstream\nendobj\n", stream.len()).as_bytes());
                begin(&mut out, &mut offsets, n.image);
                out.extend_from_slice(format!("<< /Type /XObject /Subtype /Image /Width {pixel_width} /Height {pixel_height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /{filter} /Length {} >>\nstream\n", data.len()).as_bytes());
                out.extend_from_slice(data);
                out.extend_from_slice(b"\nendstream\nendobj\n");
            }
        }
    }
    for o in &embedded_objs {
        let Some(font) = fonts.map(|f| f.font(o.font)) else { continue };
        let mut gids: Vec<(u16, u32)> = font.used().to_vec();
        gids.sort_by_key(|(g, _)| *g);
        let base = format!("{}+{}", font.tag(), font.name);
        let file = font.subset();
        let scale = 1000.0 / f64::from(font.units_per_em);
        let scaled = |v: i16| js_string(js_round(f64::from(v) * scale));
        begin(&mut out, &mut offsets, o.type0);
        out.extend_from_slice(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{base} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>\nendobj\n", o.cid, o.uni).as_bytes());
        begin(&mut out, &mut offsets, o.cid);
        let widths: Vec<String> = gids.iter().map(|(g, _)| format!("{g} [{}]", num(font.width(*g)))).collect();
        out.extend_from_slice(
            format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{base} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /DW 1000 /W [{}] /CIDToGIDMap /Identity >>\nendobj\n", o.desc, widths.join(" "))
                .as_bytes(),
        );
        begin(&mut out, &mut offsets, o.desc);
        out.extend_from_slice(
            format!(
                "<< /Type /FontDescriptor /FontName /{base} /Flags 4 /FontBBox [{}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {} 0 R >>\nendobj\n",
                font.bbox.iter().map(|v| scaled(*v)).collect::<Vec<_>>().join(" "),
                num(font.italic_angle),
                scaled(font.ascent),
                scaled(font.descent),
                scaled(font.cap_height),
                o.file
            )
            .as_bytes(),
        );
        begin(&mut out, &mut offsets, o.file);
        out.extend_from_slice(format!("<< /Length {} /Length1 {} >>\nstream\n", file.len(), file.len()).as_bytes());
        out.extend_from_slice(&file);
        out.extend_from_slice(b"\nendstream\nendobj\n");
        // ToUnicode: every used glyph id -> its code point (UTF-16BE)
        let utf16 = |cp: u32| -> String {
            let units: Vec<u32> = if cp > 0xffff { vec![0xd800 + ((cp - 0x10000) >> 10), 0xdc00 + ((cp - 0x10000) & 0x3ff)] } else { vec![cp] };
            units.iter().map(|u| format!("{u:04x}")).collect()
        };
        let map: Vec<String> = gids.iter().map(|(g, cp)| format!("<{g:04x}> <{}>", utf16(*cp))).collect();
        let mut body = String::new();
        for chunk in map.chunks(100) {
            body.push_str(&format!("{} beginbfchar\n{}\nendbfchar\n", chunk.len(), chunk.join("\n")));
        }
        let cmap = format!("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <ffff>\nendcodespacerange\n{body}endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        begin(&mut out, &mut offsets, o.uni);
        out.extend_from_slice(format!("<< /Length {} >>\nstream\n{cmap}endstream\nendobj\n", cmap.len()).as_bytes());
    }
    let total = next;
    let xref = out.len();
    let mut table = format!("xref\n0 {total}\n0000000000 65535 f \n");
    for n in 1..total {
        table.push_str(&format!("{:010} 00000 n \n", offsets.get(n).copied().unwrap_or(0)));
    }
    out.extend_from_slice(table.as_bytes());
    out.extend_from_slice(format!("trailer\n<< /Size {total} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes());
    Ok(out)
}

/// The result of exporting the drawing.
pub struct PdfExport {
    pub bytes: Vec<u8>,
    pub pages: usize,
    pub vector_pages: usize,
    /// why a page became a picture: "page 3: <clipPath>"
    pub fallbacks: Vec<String>,
    /// how many fonts the file embeds
    pub embedded_fonts: usize,
    /// the pages (counted from 0) that the core drew as pictures itself, because the host gave none
    pub drawn_pictures: Vec<usize>,
}

impl Engine {
    /// File > Export > PDF: every page of the drawing as a PDF page (vector when the converter can draw it, else a picture of the page at `scale` times 96 dpi).
    pub fn export_pdf(&self, scale: f64) -> Result<PdfExport, String> {
        self.export_pdf_with(scale, "#ffffff", None)
    }

    /// The same on paper of the colour `paper` (CSS colour), with the fonts the vector pages may embed as TrueType subsets (`None`: the standard fonts only).
    pub fn export_pdf_with(&self, scale: f64, paper: &str, fonts: Option<PdfFonts>) -> Result<PdfExport, String> {
        self.export_pdf_pictures(scale, paper, fonts, &HashMap::new())
    }

    /// The same, with pictures the host drew itself (by page, counted from 0) for pages the vector converter cannot draw. A host without installed fonts (the
    /// browser build) has to give them: the core's own rasteriser would leave the text out there. `PdfExport::drawn_pictures` says which pages still need one.
    pub fn export_pdf_pictures(&self, scale: f64, paper: &str, mut fonts: Option<PdfFonts>, pictures: &HashMap<usize, HostPicture>) -> Result<PdfExport, String> {
        if let Some(f) = fonts.as_mut() {
            f.reset_used();
        }
        let count = self.page_count().ok_or("no document")?;
        let names: serde_json::Value = serde_json::from_str(&self.page_names_json()?).map_err(|e| e.to_string())?;
        let scale = scale.clamp(1.0, 4.0);
        let mut pages = Vec::new();
        let (mut vector_pages, mut fallbacks, mut drawn_pictures) = (0, Vec::new(), Vec::new());
        for p in 0..count {
            match self.pdf_page_with(p, paper, fonts.as_mut())? {
                Ok(v) => {
                    vector_pages += 1;
                    pages.push(PdfPageOut::Vector(v));
                }
                Err(why) => {
                    fallbacks.push(format!("page {}: {}", p + 1, why.0));
                    if let Some(picture) = pictures.get(&p) {
                        if !picture.jpeg.starts_with(&[0xff, 0xd8]) || picture.pixel_width == 0 || picture.pixel_height == 0 {
                            return Err(format!("the picture of page {} is not a JPEG", p + 1));
                        }
                        let points = |pixels: u32| (f64::from(pixels) / scale) * 0.75;
                        pages.push(PdfPageOut::Jpeg { pixel_width: picture.pixel_width, pixel_height: picture.pixel_height, jpeg: picture.jpeg.clone(), width_pt: points(picture.pixel_width), height_pt: points(picture.pixel_height) });
                        continue;
                    }
                    drawn_pictures.push(p);
                    let (w, h, rgb) = self.render_page_rgb(p, scale)?;
                    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                    z.write_all(&rgb).map_err(|e| e.to_string())?;
                    let rgb_flate = z.finish().map_err(|e| e.to_string())?;
                    pages.push(PdfPageOut::Raster { pixel_width: w, pixel_height: h, rgb_flate, width_pt: (w as f64 / scale) * 0.75, height_pt: (h as f64 / scale) * 0.75 });
                }
            }
        }
        let title = names.get(0).and_then(serde_json::Value::as_str).filter(|n| !n.is_empty()).unwrap_or("Drawing").to_string();
        let bytes = build_pdf_with(&pages, &title, fonts.as_ref())?;
        Ok(PdfExport { bytes, pages: count, vector_pages, fallbacks, embedded_fonts: fonts.as_ref().map_or(0, PdfFonts::embedded_count), drawn_pictures })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> PdfPage {
        PdfPage { content: "q\nQ\n".into(), fonts: vec![("Helvetica".into(), "F1".into())], gstates: vec![("0.5/1".into(), "GS1".into(), "<< /Type /ExtGState /ca 0.5 /CA 1 >>".into())], patterns: vec![], embedded: vec![], width_pt: 144.0, height_pt: 72.0 }
    }

    #[test]
    fn a_vector_page_file_has_the_objects_the_xref_points_at() {
        let pdf = build_pdf(&[PdfPageOut::Vector(page())], "T (x)").unwrap();
        let text = String::from_utf8_lossy(&pdf).to_string();
        assert!(text.starts_with("%PDF-1.4\n"));
        assert!(text.contains("/Title (T \\(x\\)) /Producer (LayoutCraft)"));
        assert!(text.contains("/MediaBox [0 0 144 72] /Resources << /ProcSet [/PDF /Text] /Font << /F1 6 0 R >> /ExtGState << /GS1 << /Type /ExtGState /ca 0.5 /CA 1 >> >> >> /Contents 5 0 R"));
        // the cross reference table: every offset starts the object it names (offsets are byte offsets: the file starts with bytes above 127)
        let latin: String = pdf.iter().map(|b| *b as char).collect();
        let start: usize = latin.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        let tail = &pdf[start..];
        assert!(tail.starts_with(b"xref\n0 7\n0000000000 65535 f \n"));
        let table = String::from_utf8_lossy(tail).to_string();
        for line in table.lines().skip(3).take(6) {
            let off: usize = line[..10].parse().unwrap();
            assert!(pdf[off..].starts_with(&format!("{} 0 obj", 1 + table.lines().skip(3).position(|l| l == line).unwrap()).into_bytes()), "{line}");
        }
        assert!(text.ends_with("%%EOF\n"));
    }

    #[test]
    fn a_picture_page_names_its_image_and_titles_are_latin_1() {
        let raster = PdfPageOut::Raster { pixel_width: 2, pixel_height: 1, rgb_flate: vec![1, 2, 3], width_pt: 10.5, height_pt: 5.0 };
        let pdf = build_pdf(&[raster], "\u{e9}\u{4e2d}").unwrap();
        let text = String::from_utf8_lossy(&pdf).to_string();
        assert!(text.contains("/Title (\\351?)"));
        assert!(text.contains("/XObject << /Im0 6 0 R >>"));
        assert!(text.contains("q 10.5 0 0 5 0 0 cm /Im0 Do Q\n"));
        assert!(text.contains("/Filter /FlateDecode /Length 3 >>"));
        assert!(build_pdf(&[], "x").is_err());
    }
}
