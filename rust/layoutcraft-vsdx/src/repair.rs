//! Open and Repair: the safe repairs of a damaged package, made on a copy and reported.
//!
//! Only damage that was measured to matter is repaired (docs/55): a package without `[Content_Types].xml` or without a relationship
//! that names the main part is refused by Visio, so the content types are rebuilt and the main relationship is put back; a relationship
//! to a part that is not there and an Override for a part that is not there are taken out; a ZIP whose directory is readable but whose
//! entries are not (a wrong CRC, an entry that cannot be inflated) is read entry by entry. Nothing else is touched, and what could not be
//! repaired stays in [`Repaired::remaining`], the findings of [`crate::validate`] on the result.
//!
//! The input is never changed: the result is new bytes. Compiles to WebAssembly (no clock, no file access).
use std::collections::{BTreeMap, BTreeSet};

use roxmltree::Document;

use crate::validate::{validate_bytes, Report};
use crate::{Error, Package, Result};

const CONTENT_TYPES: &str = "[Content_Types].xml";
const ROOT_RELS: &str = "_rels/.rels";
const REL_DOCUMENT: &str = "http://schemas.microsoft.com/visio/2010/relationships/document";
const TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const RELS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const MAX_ENTRIES: usize = 100_000;
const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

/// One thing that was done to the package, or one thing that was lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub rule: &'static str,
    pub part: Option<String>,
    pub message: String,
}

/// The outcome of [`repair`].
#[derive(Debug)]
pub struct Repaired {
    /// The repaired package.
    pub bytes: Vec<u8>,
    /// What was put right.
    pub fixed: Vec<Fix>,
    /// What could not be kept (an entry that could not be read).
    pub dropped: Vec<Fix>,
    /// What is still wrong in the result, by the package check.
    pub remaining: Report,
}

impl Repaired {
    /// `{ fixed: [{rule, part, message}], dropped: [..], remaining: <the report of validate> }`.
    pub fn to_json(&self) -> serde_json::Value {
        let rows = |list: &[Fix]| list.iter().map(|f| serde_json::json!({ "rule": f.rule, "part": f.part, "message": f.message })).collect::<Vec<_>>();
        serde_json::json!({ "fixed": rows(&self.fixed), "dropped": rows(&self.dropped), "remaining": self.remaining.to_json() })
    }

    /// Whether anything was changed or lost.
    pub fn changed(&self) -> bool {
        !self.fixed.is_empty() || !self.dropped.is_empty()
    }
}

fn fix(rule: &'static str, part: Option<&str>, message: impl Into<String>) -> Fix {
    Fix { rule, part: part.map(str::to_string), message: message.into() }
}

/// Repair the package in `bytes`. `extension` (`vsdx`, `vssx`, ...; no dot) says what kind of file it was, for the type of the main part
/// when the content types have to be rebuilt; without it a package that has masters but no page is taken for a stencil.
pub fn repair(bytes: &[u8], extension: Option<&str>) -> Result<Repaired> {
    let mut fixed = Vec::new();
    let mut dropped = Vec::new();
    let mut parts = read_parts(bytes, &mut fixed, &mut dropped)?;

    fix_relationships(&mut parts, &mut fixed);
    fix_root_relationship(&mut parts, &mut fixed);
    fix_content_types(&mut parts, extension, &mut fixed);

    let bytes = write_parts(&parts)?;
    let remaining = validate_bytes(&bytes);
    Ok(Repaired { bytes, fixed, dropped, remaining })
}

/// The parts of the package: all of them from a ZIP the strict reader accepts, else those the central directory lists and that can be read.
fn read_parts(bytes: &[u8], fixed: &mut Vec<Fix>, dropped: &mut Vec<Fix>) -> Result<BTreeMap<String, Vec<u8>>> {
    if let Ok(package) = Package::from_bytes(bytes) {
        return Ok(package.names().filter(|name| !name.ends_with('/')).filter_map(|name| package.entry(name).map(|data| (name.to_string(), data.to_vec()))).collect());
    }
    let archive = craft_zip::lenient::parse(bytes, MAX_ENTRIES).map_err(|e| Error(format!("nothing can be recovered: the ZIP directory cannot be read ({e})")))?;
    let mut parts = BTreeMap::new();
    let mut crc_ignored = 0usize;
    for entry in &archive.entries {
        if entry.name.ends_with('/') {
            continue;
        }
        if crate::normalize_part_name(&entry.name).is_err() {
            dropped.push(fix("zip-entry-unsafe-name", Some(&entry.name), "the entry has a name that cannot be a part name"));
            continue;
        }
        if parts.contains_key(&entry.name) {
            dropped.push(fix("zip-entry-duplicate", Some(&entry.name), "a second entry has the same name; the first was kept"));
            continue;
        }
        match craft_zip::lenient::read_entry(bytes, entry, MAX_ENTRY_BYTES) {
            Ok(data) => {
                parts.insert(entry.name.clone(), data);
            }
            Err(craft_zip::lenient::ZipError::CrcMismatch { .. }) => match craft_zip::lenient::read_entry_unverified(bytes, entry, MAX_ENTRY_BYTES) {
                Ok(data) => {
                    crc_ignored += 1;
                    fixed.push(fix("zip-crc-mismatch", Some(&entry.name), "the data does not match its checksum; it was kept as it is"));
                    parts.insert(entry.name.clone(), data);
                }
                Err(e) => dropped.push(fix("zip-entry-unreadable", Some(&entry.name), format!("the entry cannot be read: {e}"))),
            },
            Err(e) => dropped.push(fix("zip-entry-unreadable", Some(&entry.name), format!("the entry cannot be read: {e}"))),
        }
    }
    if parts.is_empty() {
        return Err(Error("nothing can be recovered: no entry of the ZIP can be read".into()));
    }
    fixed.push(fix(
        "zip-recovered",
        None,
        format!("the ZIP could not be read as a whole; {} of {} entries were read one by one from its directory ({crc_ignored} with a wrong checksum)", parts.len(), archive.entries.len()),
    ));
    Ok(parts)
}

/// The source part of a `.rels` part, or `""` for the package itself.
fn rels_source(rels: &str) -> Option<String> {
    if rels == ROOT_RELS {
        return Some(String::new());
    }
    let (dir, file) = rels.rsplit_once('/')?;
    let folder = dir.strip_suffix("_rels")?;
    Some(format!("{folder}{}", file.strip_suffix(".rels")?))
}

/// Cut the byte `ranges` out of `text` (ranges of elements that do not overlap).
fn cut(text: &str, mut ranges: Vec<std::ops::Range<usize>>) -> String {
    ranges.sort_by_key(|range| std::cmp::Reverse(range.start));
    let mut out = text.to_string();
    for range in ranges {
        out.replace_range(range, "");
    }
    out
}

/// Take out the relationships whose internal target is not in the package.
fn fix_relationships(parts: &mut BTreeMap<String, Vec<u8>>, fixed: &mut Vec<Fix>) {
    let present: BTreeSet<String> = parts.keys().cloned().collect();
    let rels_names: Vec<String> = parts.keys().filter(|name| name.ends_with(".rels")).cloned().collect();
    for name in rels_names {
        let Some(source) = rels_source(&name) else { continue };
        let Some(text) = parts.get(&name).and_then(|data| std::str::from_utf8(data).ok()).map(str::to_string) else { continue };
        let Ok(document) = Document::parse(&text) else { continue };
        let mut gone = Vec::new();
        for node in document.descendants().filter(|n| n.is_element() && n.tag_name().name() == "Relationship") {
            if node.attribute("TargetMode").is_some_and(|mode| mode.eq_ignore_ascii_case("External")) {
                continue;
            }
            let target = node.attribute("Target").unwrap_or("");
            let base = if source.is_empty() { "x" } else { source.as_str() };
            let missing = match crate::resolve_target(base, target) {
                Ok(part) => !present.contains(&part),
                Err(_) => true,
            };
            if missing {
                gone.push(node.range());
                fixed.push(fix("repair-relationship-removed", Some(&name), format!("the relationship {} to {target} was taken out: the target is not in the package", node.attribute("Id").unwrap_or("?"))));
            }
        }
        if !gone.is_empty() {
            let cleaned = cut(&text, gone);
            parts.insert(name, cleaned.into_bytes());
        }
    }
}

/// Put back the relationship that names the main part.
fn fix_root_relationship(parts: &mut BTreeMap<String, Vec<u8>>, fixed: &mut Vec<Fix>) {
    if !parts.contains_key("visio/document.xml") {
        return;
    }
    let existing = parts.get(ROOT_RELS).and_then(|data| std::str::from_utf8(data).ok()).map(str::to_string);
    if let Some(text) = &existing {
        if let Ok(document) = Document::parse(text) {
            let names_main = document.descendants().filter(|n| n.is_element() && n.tag_name().name() == "Relationship").any(|n| {
                let kind = n.attribute("Type").unwrap_or("");
                (kind.ends_with("/officeDocument") || kind.ends_with("/relationships/document")) && crate::resolve_target("x", n.attribute("Target").unwrap_or("")).is_ok_and(|part| parts.contains_key(&part))
            });
            if names_main {
                return;
            }
        }
    }
    let element = |id: &str| format!("<Relationship Id=\"{id}\" Type=\"{REL_DOCUMENT}\" Target=\"visio/document.xml\"/>");
    let kept = existing.as_deref().filter(|text| Document::parse(text).is_ok());
    let rebuilt = match kept.and_then(|text| text.rfind("</Relationships>").map(|at| (text, at))) {
        Some((text, at)) => {
            let ids: BTreeSet<String> = Document::parse(text).map(|d| d.descendants().filter_map(|n| n.attribute("Id").map(str::to_string)).collect()).unwrap_or_default();
            let id = (1..).map(|n| format!("rIdMain{n}")).find(|id| !ids.contains(id)).unwrap_or_default();
            format!("{}{}{}", &text[..at], element(&id), &text[at..])
        }
        None => format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"{RELS_NS}\">{}</Relationships>", element("rIdMain1")),
    };
    parts.insert(ROOT_RELS.to_string(), rebuilt.into_bytes());
    fixed.push(fix("repair-main-relationship", Some(ROOT_RELS), "the relationship that names visio/document.xml as the main part was put back"));
}

/// The type of the main part for a file ending `extension`, or for a package of this shape.
fn main_part_type(extension: Option<&str>, stencil_shaped: bool) -> &'static str {
    match extension.map(str::to_ascii_lowercase).as_deref() {
        Some("vssx") => "application/vnd.ms-visio.stencil.main+xml",
        Some("vstx") => "application/vnd.ms-visio.template.main+xml",
        Some("vsdm") => "application/vnd.ms-visio.drawing.macroEnabled.main+xml",
        Some("vssm") => "application/vnd.ms-visio.stencil.macroEnabled.main+xml",
        Some("vstm") => "application/vnd.ms-visio.template.macroEnabled.main+xml",
        Some("vsdx") => "application/vnd.ms-visio.drawing.main+xml",
        _ if stencil_shaped => "application/vnd.ms-visio.stencil.main+xml",
        _ => "application/vnd.ms-visio.drawing.main+xml",
    }
}

/// The content type a part of a Visio package has, by its name (the types our own writers and Visio's files use).
fn part_type(part: &str, extension: Option<&str>, stencil_shaped: bool) -> Option<&'static str> {
    let numbered = |prefix: &str| part.strip_prefix(prefix).and_then(|rest| rest.strip_suffix(".xml")).is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()));
    Some(match part {
        "visio/document.xml" => main_part_type(extension, stencil_shaped),
        "visio/masters/masters.xml" => "application/vnd.ms-visio.masters+xml",
        "visio/pages/pages.xml" => "application/vnd.ms-visio.pages+xml",
        "visio/windows.xml" => "application/vnd.ms-visio.windows+xml",
        "visio/comments.xml" => "application/vnd.ms-visio.comments+xml",
        "docProps/core.xml" => "application/vnd.openxmlformats-package.core-properties+xml",
        "docProps/app.xml" => "application/vnd.openxmlformats-officedocument.extended-properties+xml",
        "docProps/custom.xml" => "application/vnd.openxmlformats-officedocument.custom-properties+xml",
        _ if numbered("visio/masters/master") => "application/vnd.ms-visio.master+xml",
        _ if numbered("visio/pages/page") => "application/vnd.ms-visio.page+xml",
        _ if numbered("visio/theme/theme") => "application/vnd.openxmlformats-officedocument.theme+xml",
        _ => return None,
    })
}

/// The type a file extension has when a package says nothing else.
fn extension_type(extension: &str) -> Option<&'static str> {
    Some(match extension {
        "rels" => "application/vnd.openxmlformats-package.relationships+xml",
        "xml" => "application/xml",
        "emf" => "image/x-emf",
        "wmf" => "image/x-wmf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

fn extension_of(part: &str) -> String {
    part.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// Rebuild `[Content_Types].xml` when it is missing or cannot be read; else give a type to the parts it leaves out and drop the
/// Overrides of parts that are not there.
fn fix_content_types(parts: &mut BTreeMap<String, Vec<u8>>, extension: Option<&str>, fixed: &mut Vec<Fix>) {
    let stencil_shaped = parts.contains_key("visio/masters/masters.xml") && !parts.keys().any(|name| name.starts_with("visio/pages/page") && name != "visio/pages/pages.xml" && name.ends_with(".xml"));
    let existing = parts.get(CONTENT_TYPES).and_then(|data| std::str::from_utf8(data).ok()).map(str::to_string).filter(|text| Document::parse(text).is_ok());
    let names: Vec<String> = parts.keys().filter(|name| *name != CONTENT_TYPES).cloned().collect();

    let Some(text) = existing else {
        let mut defaults: BTreeSet<String> = BTreeSet::from(["rels".to_string(), "xml".to_string()]);
        let mut overrides = String::new();
        let mut typed = 0usize;
        for name in &names {
            if let Some(kind) = part_type(name, extension, stencil_shaped) {
                overrides.push_str(&format!("<Override PartName=\"/{name}\" ContentType=\"{kind}\"/>"));
                typed += 1;
            } else {
                let ext = extension_of(name);
                if extension_type(&ext).is_some() {
                    defaults.insert(ext);
                }
            }
        }
        let default_rows: String = defaults.iter().filter_map(|ext| extension_type(ext).map(|kind| format!("<Default Extension=\"{ext}\" ContentType=\"{kind}\"/>"))).collect();
        let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"{TYPES_NS}\">{default_rows}{overrides}</Types>");
        let was = if parts.contains_key(CONTENT_TYPES) { "could not be read" } else { "was missing" };
        parts.insert(CONTENT_TYPES.to_string(), xml.into_bytes());
        fixed.push(fix("repair-content-types-rebuilt", Some(CONTENT_TYPES), format!("[Content_Types].xml {was}; it was written again ({typed} parts typed by name)")));
        return;
    };

    let Ok(document) = Document::parse(&text) else { return };
    let mut default_ext = BTreeSet::new();
    let mut override_names: BTreeMap<String, (String, std::ops::Range<usize>)> = BTreeMap::new();
    for node in document.descendants().filter(|n| n.is_element()) {
        match node.tag_name().name() {
            "Default" => {
                if let Some(ext) = node.attribute("Extension") {
                    default_ext.insert(ext.to_ascii_lowercase());
                }
            }
            "Override" => {
                if let Some(name) = node.attribute("PartName") {
                    override_names.insert(name.trim_start_matches('/').to_ascii_lowercase(), (name.to_string(), node.range()));
                }
            }
            _ => {}
        }
    }
    let present: BTreeSet<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
    let stale: Vec<(String, std::ops::Range<usize>)> = override_names.iter().filter(|(lower, _)| !present.contains(*lower)).map(|(_, (written, range))| (written.clone(), range.clone())).collect();
    let mut additions = String::new();
    let mut added = Vec::new();
    for name in &names {
        let lower = name.to_ascii_lowercase();
        if override_names.contains_key(&lower) || default_ext.contains(&extension_of(name)) {
            continue;
        }
        if let Some(kind) = part_type(name, extension, stencil_shaped) {
            additions.push_str(&format!("<Override PartName=\"/{name}\" ContentType=\"{kind}\"/>"));
            added.push(name.clone());
        }
    }
    if stale.is_empty() && additions.is_empty() {
        return;
    }
    let mut result = cut(&text, stale.iter().map(|(_, range)| range.clone()).collect());
    if !additions.is_empty() {
        let Some(at) = result.rfind("</Types>") else { return };
        result.insert_str(at, &additions);
    }
    parts.insert(CONTENT_TYPES.to_string(), result.into_bytes());
    for (written, _) in stale {
        fixed.push(fix("repair-override-removed", Some(CONTENT_TYPES), format!("the Override for {written} was taken out: the part is not in the package")));
    }
    for name in added {
        fixed.push(fix("repair-content-type-added", Some(&name), "the part had no content type; one was added by its name"));
    }
}

/// A new ZIP of `parts`, `[Content_Types].xml` first.
fn write_parts(parts: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).system(zip::System::Dos);
    let order = std::iter::once(CONTENT_TYPES).chain(parts.keys().map(String::as_str).filter(|name| *name != CONTENT_TYPES));
    for name in order {
        let Some(data) = parts.get(name) else { continue };
        writer.start_file(name, options)?;
        writer.write_all(data)?;
    }
    Ok(writer.finish()?.into_inner())
}
