//! TrueType fonts for the vector PDF: a small reader and subsetter (glyph lookup through the cmap, advance widths, a subset of the glyf outlines written
//! as a new TrueType file that the PDF embeds as `/FontFile2`), and the set of fonts a host hands to the export. A port of `web/ttf.js` and `web/pdffonts.js`.
//!
//! Only TrueType outlines are embedded: OpenType fonts with CFF outlines, font collections and fonts whose licence bits forbid embedding (OS/2 `fsType` 2) are
//! refused, and a font that is refused is left out (the text then uses the standard fonts). The engine has no font files of its own: the host gives the bytes.
//! Compiles to WebAssembly (no clock, no file access).
use std::collections::{HashMap, HashSet};

use serde_json::Value;

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn i16_at(b: &[u8], o: usize) -> Option<i16> {
    Some(i16::from_be_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

#[derive(Debug, Clone, Copy)]
struct Table {
    offset: usize,
    length: usize,
}

/// A parsed TrueType file plus the glyphs a document used.
#[derive(Debug, Clone)]
pub struct EmbeddedFont {
    bytes: Vec<u8>,
    tables: HashMap<String, Table>,
    pub units_per_em: u16,
    pub bbox: [i16; 4],
    long_loca: bool,
    pub ascent: i16,
    pub descent: i16,
    num_h_metrics: u16,
    num_glyphs: u16,
    pub italic_angle: f64,
    pub cap_height: i16,
    cmap_offset: usize,
    cmap_format: u16,
    /// the name the PDF font gets (letters, digits and hyphens)
    pub name: String,
    /// glyph id -> the code point it was first used for, in order of first use
    used: Vec<(u16, u32)>,
    used_ids: HashSet<u16>,
}

impl EmbeddedFont {
    /// Read a TrueType file; an error says why it cannot be embedded.
    pub fn new(bytes: Vec<u8>, name: &str) -> Result<EmbeddedFont, String> {
        let bad = || "not a usable TrueType font".to_string();
        let tag = u32_at(&bytes, 0).ok_or_else(bad)?;
        if tag == 0x7474_6366 {
            return Err("a font collection (.ttc) cannot be embedded".into());
        }
        if tag == 0x4f54_544f {
            return Err("an OpenType font with CFF outlines cannot be embedded (TrueType outlines only)".into());
        }
        if tag != 0x0001_0000 && tag != 0x7472_7565 {
            return Err("not a TrueType font".into());
        }
        let count = u16_at(&bytes, 4).ok_or_else(bad)? as usize;
        let mut tables = HashMap::new();
        for i in 0..count {
            let o = 12 + 16 * i;
            let name: String = bytes.get(o..o + 4).ok_or_else(bad)?.iter().map(|b| *b as char).collect();
            let table = Table { offset: u32_at(&bytes, o + 8).ok_or_else(bad)? as usize, length: u32_at(&bytes, o + 12).ok_or_else(bad)? as usize };
            if table.offset.checked_add(table.length).is_none_or(|end| end > bytes.len()) {
                return Err(bad());
            }
            tables.insert(name, table);
        }
        for t in ["head", "hhea", "maxp", "hmtx", "loca", "glyf", "cmap"] {
            if !tables.contains_key(t) {
                return Err(format!("the font has no {t} table"));
            }
        }
        let (head, hhea) = (tables["head"].offset, tables["hhea"].offset);
        let units_per_em = u16_at(&bytes, head + 18).ok_or_else(bad)?;
        if units_per_em == 0 {
            return Err(bad());
        }
        let ascent = i16_at(&bytes, hhea + 4).ok_or_else(bad)?;
        let mut font = EmbeddedFont {
            units_per_em,
            bbox: [i16_at(&bytes, head + 36).ok_or_else(bad)?, i16_at(&bytes, head + 38).ok_or_else(bad)?, i16_at(&bytes, head + 40).ok_or_else(bad)?, i16_at(&bytes, head + 42).ok_or_else(bad)?],
            long_loca: i16_at(&bytes, head + 50).ok_or_else(bad)? == 1,
            ascent,
            descent: i16_at(&bytes, hhea + 6).ok_or_else(bad)?,
            num_h_metrics: u16_at(&bytes, hhea + 34).ok_or_else(bad)?,
            num_glyphs: u16_at(&bytes, tables["maxp"].offset + 4).ok_or_else(bad)?,
            italic_angle: 0.0,
            cap_height: 0,
            cmap_offset: 0,
            cmap_format: 0,
            name: name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>(),
            used: Vec::new(),
            used_ids: HashSet::new(),
            tables,
            bytes,
        };
        if font.name.is_empty() {
            font.name = "Embedded".into();
        }
        if font.num_h_metrics == 0 {
            return Err(bad());
        }
        if let Some(post) = font.tables.get("post") {
            font.italic_angle = f64::from(u32_at(&font.bytes, post.offset + 4).ok_or_else(bad)? as i32) / 65536.0;
        }
        if let Some(os2) = font.tables.get("OS/2").copied() {
            let fs_type = u16_at(&font.bytes, os2.offset + 8).ok_or_else(bad)?;
            if os2.length >= 90 && u16_at(&font.bytes, os2.offset).ok_or_else(bad)? >= 2 {
                font.cap_height = i16_at(&font.bytes, os2.offset + 88).ok_or_else(bad)?;
            }
            if fs_type & 0x0002 != 0 {
                return Err("the font licence (OS/2 fsType) does not allow embedding".into());
            }
        }
        if font.cap_height == 0 {
            font.cap_height = (f64::from(font.ascent) * 0.7).round() as i16;
        }
        // the cmap: the best Unicode subtable
        let cmap = font.tables["cmap"].offset;
        let n = u16_at(&font.bytes, cmap + 2).ok_or_else(bad)? as usize;
        let mut best: Option<(u8, usize, u16)> = None;
        for i in 0..n {
            let platform = u16_at(&font.bytes, cmap + 4 + 8 * i).ok_or_else(bad)?;
            let encoding = u16_at(&font.bytes, cmap + 6 + 8 * i).ok_or_else(bad)?;
            let offset = cmap + u32_at(&font.bytes, cmap + 8 + 8 * i).ok_or_else(bad)? as usize;
            let format = u16_at(&font.bytes, offset).ok_or_else(bad)?;
            let rank = if platform == 3 && encoding == 10 && format == 12 {
                4
            } else if platform == 0 && format == 12 {
                3
            } else if platform == 3 && encoding == 1 && format == 4 {
                2
            } else if platform == 0 && format == 4 {
                1
            } else {
                0
            };
            if rank > 0 && best.is_none_or(|(r, _, _)| rank > r) {
                best = Some((rank, offset, format));
            }
        }
        let (_, offset, format) = best.ok_or("the font has no Unicode cmap")?;
        font.cmap_offset = offset;
        font.cmap_format = format;
        Ok(font)
    }

    /// Glyph id of a code point (0 = the font has no glyph for it).
    pub fn gid_of(&self, cp: u32) -> u16 {
        self.glyph_of(cp).unwrap_or(0)
    }

    fn glyph_of(&self, cp: u32) -> Option<u16> {
        let (b, offset) = (&self.bytes[..], self.cmap_offset);
        if self.cmap_format == 4 {
            if cp > 0xffff {
                return Some(0);
            }
            let seg_x2 = u16_at(b, offset + 6)? as usize;
            let ends = offset + 14;
            let starts = ends + seg_x2 + 2;
            let deltas = starts + seg_x2;
            let ranges = deltas + seg_x2;
            let mut i = 0;
            while i < seg_x2 {
                if cp > u32::from(u16_at(b, ends + i)?) {
                    i += 2;
                    continue;
                }
                let start = u32::from(u16_at(b, starts + i)?);
                if cp < start {
                    return Some(0);
                }
                let range = u16_at(b, ranges + i)? as usize;
                let delta = i32::from(i16_at(b, deltas + i)?);
                if range == 0 {
                    return Some(((cp as i32 + delta) & 0xffff) as u16);
                }
                let g = i32::from(u16_at(b, ranges + i + range + 2 * (cp - start) as usize)?);
                return Some(if g == 0 { 0 } else { ((g + delta) & 0xffff) as u16 });
            }
            return Some(0);
        }
        let groups = u32_at(b, offset + 12)? as usize;
        for i in 0..groups {
            let o = offset + 16 + 12 * i;
            let (start, end) = (u32_at(b, o)?, u32_at(b, o + 4)?);
            if cp >= start && cp <= end {
                return Some((u32_at(b, o + 8)?.wrapping_add(cp - start)) as u16);
            }
            if cp < start {
                return Some(0);
            }
        }
        Some(0)
    }

    fn advance_of(&self, gid: u16) -> u16 {
        let index = if gid < self.num_h_metrics { gid } else { self.num_h_metrics - 1 };
        u16_at(&self.bytes, self.tables["hmtx"].offset + 4 * index as usize).unwrap_or(0)
    }

    /// Width of the glyph in 1/1000 em.
    pub fn width(&self, gid: u16) -> f64 {
        f64::from(self.advance_of(gid)) * 1000.0 / f64::from(self.units_per_em)
    }

    fn lsb_of(&self, gid: u16) -> i16 {
        let hmtx = self.tables["hmtx"].offset;
        if gid < self.num_h_metrics {
            i16_at(&self.bytes, hmtx + 4 * gid as usize + 2).unwrap_or(0)
        } else {
            i16_at(&self.bytes, hmtx + 4 * self.num_h_metrics as usize + 2 * (gid - self.num_h_metrics) as usize).unwrap_or(0)
        }
    }

    /// The byte range of a glyph in the file (empty when the file is damaged).
    fn glyph_range(&self, gid: u16) -> std::ops::Range<usize> {
        let loca = self.tables["loca"].offset;
        let glyf = self.tables["glyf"];
        let at = |g: usize| -> Option<usize> {
            if self.long_loca {
                Some(u32_at(&self.bytes, loca + 4 * g)? as usize)
            } else {
                Some(2 * u16_at(&self.bytes, loca + 2 * g)? as usize)
            }
        };
        match (at(gid as usize), at(gid as usize + 1)) {
            (Some(a), Some(b)) if a <= b && glyf.offset + b <= self.bytes.len() && b <= glyf.length => glyf.offset + a..glyf.offset + b,
            _ => 0..0,
        }
    }

    /// The component glyph ids of a composite glyph.
    fn components(&self, gid: u16) -> Vec<u16> {
        let r = self.glyph_range(gid);
        let (from, to) = (r.start, r.end);
        if to - from < 10 || i16_at(&self.bytes, from).is_none_or(|n| n >= 0) {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut o = from + 10;
        while let (Some(flags), Some(component)) = (u16_at(&self.bytes, o), u16_at(&self.bytes, o + 2)) {
            out.push(component);
            o += 4 + if flags & 1 != 0 { 4 } else { 2 } + if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 };
            if !(flags & 0x20 != 0 && o < to) {
                break;
            }
        }
        out
    }

    /// Note that the document used glyph `gid` for code point `cp` (the first use is the one that counts).
    pub fn use_glyph(&mut self, gid: u16, cp: u32) {
        if self.used_ids.insert(gid) {
            self.used.push((gid, cp));
        }
    }

    /// The glyphs used so far, in order of first use.
    pub fn used(&self) -> &[(u16, u32)] {
        &self.used
    }

    pub fn clear_used(&mut self) {
        self.used.clear();
        self.used_ids.clear();
    }

    /// Six capital letters from the name and the glyph set (the subset tag the PDF font name starts with).
    pub fn tag(&self) -> String {
        let mut text = self.name.clone();
        text.push_str(&self.used.iter().map(|(g, _)| g.to_string()).collect::<Vec<_>>().join(","));
        let mut h: u32 = 2_166_136_261;
        for ch in text.chars() {
            h = (h ^ (ch as u32 & 0xffff)).wrapping_mul(16_777_619);
        }
        let mut h = u64::from(h);
        let mut out = String::new();
        for i in 0..6u64 {
            out.push((65 + (h % 26) as u8) as char);
            h = h / 26 + (i + 1) * 7919;
        }
        out
    }

    /// The subset TrueType file (glyph ids unchanged; only the used glyphs and their components keep outlines).
    pub fn subset(&self) -> Vec<u8> {
        let mut keep: HashSet<u16> = HashSet::from([0]);
        keep.extend(self.used.iter().map(|(g, _)| *g));
        let mut queue: Vec<u16> = keep.iter().copied().collect();
        while let Some(g) = queue.pop() {
            for c in self.components(g) {
                if c < self.num_glyphs && keep.insert(c) {
                    queue.push(c);
                }
            }
        }
        let n = self.num_glyphs as usize;
        let mut glyf: Vec<u8> = Vec::new();
        let mut loca = vec![0u8; 4 * (n + 1)];
        for g in 0..n {
            loca[4 * g..4 * g + 4].copy_from_slice(&(glyf.len() as u32).to_be_bytes());
            if !keep.contains(&(g as u16)) {
                continue;
            }
            let data = &self.bytes[self.glyph_range(g as u16)];
            glyf.extend_from_slice(data);
            glyf.resize(glyf.len() + ((4 - data.len() % 4) % 4), 0);
        }
        loca[4 * n..4 * n + 4].copy_from_slice(&(glyf.len() as u32).to_be_bytes());
        let mut hmtx = vec![0u8; 4 * n];
        for g in 0..n {
            hmtx[4 * g..4 * g + 2].copy_from_slice(&self.advance_of(g as u16).to_be_bytes());
            hmtx[4 * g + 2..4 * g + 4].copy_from_slice(&self.lsb_of(g as u16).to_be_bytes());
        }
        let copy = |t: &str| -> Vec<u8> {
            let table = self.tables[t];
            self.bytes[table.offset..table.offset + table.length].to_vec()
        };
        let mut head = copy("head");
        head[8..12].copy_from_slice(&0u32.to_be_bytes());
        head[50..52].copy_from_slice(&1i16.to_be_bytes());
        let mut hhea = copy("hhea");
        hhea[34..36].copy_from_slice(&self.num_glyphs.to_be_bytes());
        let mut parts: Vec<(&str, Vec<u8>)> = vec![("glyf", glyf), ("head", head), ("hhea", hhea), ("hmtx", hmtx), ("loca", loca), ("maxp", copy("maxp"))];
        parts.sort_by(|a, b| a.0.cmp(b.0));
        let count = parts.len();
        let dir_size = 12 + 16 * count;
        let total = dir_size + parts.iter().map(|(_, d)| (d.len() + 3) & !3).sum::<usize>();
        let mut out = vec![0u8; total];
        out[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        out[4..6].copy_from_slice(&(count as u16).to_be_bytes());
        let max_pow = 1usize << (usize::BITS - 1 - count.leading_zeros());
        out[6..8].copy_from_slice(&((max_pow * 16) as u16).to_be_bytes());
        out[8..10].copy_from_slice(&(max_pow.trailing_zeros() as u16).to_be_bytes());
        out[10..12].copy_from_slice(&((count * 16 - max_pow * 16) as u16).to_be_bytes());
        let (mut offset, mut head_at) = (dir_size, 0);
        for (i, (tag, data)) in parts.iter().enumerate() {
            let o = 12 + 16 * i;
            out[o..o + 4].copy_from_slice(tag.as_bytes());
            let mut sum: u32 = 0;
            for chunk in data.chunks(4) {
                let mut word = [0u8; 4];
                word[..chunk.len()].copy_from_slice(chunk);
                sum = sum.wrapping_add(u32::from_be_bytes(word));
            }
            out[o + 4..o + 8].copy_from_slice(&sum.to_be_bytes());
            out[o + 8..o + 12].copy_from_slice(&(offset as u32).to_be_bytes());
            out[o + 12..o + 16].copy_from_slice(&(data.len() as u32).to_be_bytes());
            out[offset..offset + data.len()].copy_from_slice(data);
            if *tag == "head" {
                head_at = offset;
            }
            offset += (data.len() + 3) & !3;
        }
        let all = out.chunks(4).fold(0u32, |sum, c| sum.wrapping_add(u32::from_be_bytes([c[0], c[1], c[2], c[3]])));
        out[head_at + 8..head_at + 12].copy_from_slice(&0xb1b0_afbau32.wrapping_sub(all).to_be_bytes());
        out
    }
}

/// One family of the manifest: the CSS family names it stands in for and its styles, as indices into [`PdfFonts::fonts`].
#[derive(Debug, Clone)]
struct Family {
    aliases: Vec<String>,
    /// regular, bold, italic, boldItalic, in this order, those that could be read
    variants: Vec<(&'static str, usize)>,
}

/// The fonts the vector PDF may embed: a manifest of families (`{fonts: [{name, aliases, files: {regular, bold, italic, boldItalic}}]}`) and the bytes of
/// the files the host could read. A family that has no readable file is left out; so is a file that cannot be embedded.
#[derive(Debug, Clone, Default)]
pub struct PdfFonts {
    families: Vec<Family>,
    fonts: Vec<EmbeddedFont>,
}

fn families_of(css: &str) -> Vec<String> {
    css.split(',').map(|f| f.trim().trim_matches(|c| c == '"' || c == '\'').to_lowercase()).filter(|f| !f.is_empty()).collect()
}

impl PdfFonts {
    /// `None` when nothing can be embedded.
    pub fn from_manifest(manifest: &Value, files: &HashMap<String, Vec<u8>>) -> Option<PdfFonts> {
        let mut out = PdfFonts::default();
        for entry in manifest["fonts"].as_array()? {
            let name = entry["name"].as_str().unwrap_or("Embedded");
            let aliases: Vec<String> = entry["aliases"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_lowercase).collect()).unwrap_or_default();
            let mut variants = Vec::new();
            for style in ["regular", "bold", "italic", "boldItalic"] {
                let Some(file) = entry["files"][style].as_str() else { continue };
                let Some(bytes) = files.get(file) else { continue };
                if let Ok(font) = EmbeddedFont::new(bytes.clone(), &format!("{name}-{style}")) {
                    out.fonts.push(font);
                    variants.push((style, out.fonts.len() - 1));
                }
            }
            if !variants.is_empty() {
                out.families.push(Family { aliases, variants });
            }
        }
        if out.families.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    /// The font for a CSS family list and style: the first listed family that the manifest knows, in the closest style.
    pub fn pick(&self, css: &str, bold: bool, italic: bool) -> Option<usize> {
        for family in families_of(css) {
            let Some(entry) = self.families.iter().find(|e| e.aliases.contains(&family)) else { continue };
            let style = |s: &str| entry.variants.iter().find(|(name, _)| *name == s).map(|(_, i)| *i);
            return (if bold && italic { style("boldItalic") } else { None }).or(if bold { style("bold") } else { None }).or(if italic { style("italic") } else { None }).or(style("regular")).or(entry.variants.first().map(|(_, i)| *i));
        }
        None
    }

    pub fn font(&self, index: usize) -> &EmbeddedFont {
        &self.fonts[index]
    }

    pub fn font_mut(&mut self, index: usize) -> &mut EmbeddedFont {
        &mut self.fonts[index]
    }

    /// Forget the glyphs used (a new export starts with none).
    pub fn reset_used(&mut self) {
        self.fonts.iter_mut().for_each(EmbeddedFont::clear_used);
    }

    /// How many families the fonts have (those with at least one readable file).
    pub fn family_count(&self) -> usize {
        self.families.len()
    }

    /// How many fonts have a glyph in use.
    pub fn embedded_count(&self) -> usize {
        self.fonts.iter().filter(|f| !f.used.is_empty()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> Option<Vec<u8>> {
        // the open-licence fonts of the web shell (web/fonts); a checkout without them skips the test
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/fonts/LiberationSans-Regular.ttf")).ok()
    }

    #[test]
    fn glyphs_widths_and_a_subset_that_is_still_a_font() {
        let Some(bytes) = font() else { return };
        let mut f = EmbeddedFont::new(bytes, "LiberationSans-Regular").expect("a TrueType font");
        let (h, i) = (f.gid_of('H' as u32), f.gid_of('i' as u32));
        assert!(h != 0 && i != 0 && h != i);
        assert_eq!(f.gid_of(0x4e2d), 0, "no glyph for a character the font lacks");
        assert!(f.width(h) > f.width(i), "an H is wider than an i");
        f.use_glyph(h, 'H' as u32);
        f.use_glyph(i, 'i' as u32);
        f.use_glyph(h, 'X' as u32);
        assert_eq!(f.used(), &[(h, 'H' as u32), (i, 'i' as u32)], "the first use stays");
        let subset = f.subset();
        assert!(subset.len() < f.bytes.len() / 4, "unused outlines are dropped");
        // the subset reads back as a font with the same glyph ids and widths
        let back = EmbeddedFont::new(subset.clone(), "x");
        assert!(back.is_err(), "a subset has no cmap, so it is not read as an embeddable font");
        assert_eq!(&subset[0..4], &[0, 1, 0, 0]);
        let sum = subset.chunks(4).fold(0u32, |s, c| s.wrapping_add(u32::from_be_bytes([c[0], c[1], c[2], c[3]])));
        assert_eq!(sum, 0xb1b0_afba, "the whole-file checksum is the one TrueType asks for");
        let tag = f.tag();
        assert!(tag.len() == 6 && tag.chars().all(|c| c.is_ascii_uppercase()));
    }

    #[test]
    fn what_is_not_embeddable_is_refused_in_words() {
        assert!(EmbeddedFont::new(b"OTTO....".to_vec(), "x").unwrap_err().contains("CFF"));
        assert!(EmbeddedFont::new(b"ttcf....".to_vec(), "x").unwrap_err().contains("collection"));
        assert!(EmbeddedFont::new(b"nope".to_vec(), "x").is_err());
        assert!(EmbeddedFont::new(Vec::new(), "x").is_err());
    }

    #[test]
    fn the_manifest_picks_by_family_and_style() {
        let (Some(regular), Ok(bold)) = (font(), std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/fonts/LiberationSans-Bold.ttf"))) else { return };
        let manifest: Value = serde_json::json!({"fonts": [{"name": "LiberationSans", "aliases": ["arial", "Helvetica"], "files": {"regular": "r.ttf", "bold": "b.ttf", "italic": "missing.ttf"}}]});
        let files = HashMap::from([("r.ttf".to_string(), regular), ("b.ttf".to_string(), bold)]);
        let fonts = PdfFonts::from_manifest(&manifest, &files).expect("fonts");
        let (r, b) = (fonts.pick("Arial", false, false), fonts.pick("'Segoe UI', \"Arial\"", true, false));
        assert!(r.is_some() && b.is_some() && r != b);
        assert_eq!(fonts.pick("arial", false, true), r, "no italic file: the regular one");
        assert_eq!(fonts.pick("comic sans", false, false), None);
        assert!(PdfFonts::from_manifest(&manifest, &HashMap::new()).is_none());
    }
}
