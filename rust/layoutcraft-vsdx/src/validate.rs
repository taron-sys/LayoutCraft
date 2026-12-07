//! A read-only check of a `.vsdx` / `.vssx` package: which parts are wrong, and where.
//!
//! Nothing here changes a package or the save path. The report is deterministic: the same bytes give the same
//! list in the same order. A rule fires only for what the Open Packaging Conventions (ECMA-376 part 2) or
//! the file format documentation says is wrong, and what the importer cannot read anyway (a part that is not
//! UTF-8, an XML declaration it refuses); a file that Visio itself saved must give no error.
//!
//! Layers, in the order they are built: the ZIP (this file), the package (content types, relationships, XML that is
//! well formed), the drawing (references between shapes, masters and connectors).
//!
//! Compiles to WebAssembly: no clock, no file access (the caller reads the bytes).
use std::collections::{BTreeMap, BTreeSet};

use roxmltree::Document;

use crate::{Error, Package};

const CONTENT_TYPES: &str = "[Content_Types].xml";
const ROOT_RELS: &str = "_rels/.rels";

/// How serious a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// The package is wrong: a reader may refuse it or lose data.
    Error,
    /// Not valid, but readers cope.
    Warning,
    /// A fact worth knowing.
    Info,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

/// One finding: a rule, how serious it is, where, and what is wrong in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// A stable name such as `opc-relationship-dangling`; tests and tools match on it, never on the message.
    pub rule: &'static str,
    pub severity: Severity,
    /// The package part the finding is about, when there is one.
    pub part: Option<String>,
    pub message: String,
}

/// The findings for one package, ordered by part, then rule, then message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub diagnostics: Vec<Diagnostic>,
    /// True when the importer can open the package (the strict reader accepted the ZIP).
    pub opens: bool,
}

impl Report {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|d| d.severity == Severity::Error)
    }

    /// The rules that fired, in report order, without repeats.
    pub fn rules(&self) -> Vec<&'static str> {
        let mut seen = BTreeSet::new();
        self.diagnostics.iter().filter(|d| seen.insert(d.rule)).map(|d| d.rule).collect()
    }

    pub fn count(&self, severity: Severity) -> usize {
        self.diagnostics.iter().filter(|d| d.severity == severity).count()
    }

    fn push(&mut self, rule: &'static str, severity: Severity, part: Option<&str>, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic { rule, severity, part: part.map(str::to_string), message: message.into() });
    }

    fn sort(&mut self) {
        self.diagnostics.sort_by(|a, b| {
            (a.part.as_deref().unwrap_or(""), a.rule, &a.message).cmp(&(b.part.as_deref().unwrap_or(""), b.rule, &b.message))
        });
        self.diagnostics.dedup();
    }

    /// `{ "opens": bool, "errors": n, "warnings": n, "diagnostics": [{rule, severity, part, message}] }`.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "opens": self.opens,
            "errors": self.count(Severity::Error),
            "warnings": self.count(Severity::Warning),
            "diagnostics": self.diagnostics.iter().map(|d| serde_json::json!({
                "rule": d.rule,
                "severity": d.severity.name(),
                "part": d.part,
                "message": d.message,
            })).collect::<Vec<_>>(),
        })
    }

    /// One line per finding, then a summary line.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for d in &self.diagnostics {
            match &d.part {
                Some(part) => out.push_str(&format!("{} {} [{}] {}\n", d.severity.name(), d.rule, part, d.message)),
                None => out.push_str(&format!("{} {} {}\n", d.severity.name(), d.rule, d.message)),
            }
        }
        out.push_str(&format!("{} errors, {} warnings\n", self.count(Severity::Error), self.count(Severity::Warning)));
        out
    }
}

/// Check the bytes of a package. A file that is not a readable ZIP gets findings about the ZIP; one that is gets
/// the findings of [`validate_package`].
pub fn validate_bytes(bytes: &[u8]) -> Report {
    let mut report = Report::default();
    match Package::from_bytes(bytes) {
        Ok(package) => {
            report = validate_package(&package);
        }
        Err(error) => zip_findings(&mut report, bytes, &error),
    }
    report.sort();
    report
}

/// Why `bytes` could not be read as a package, as findings.
fn zip_findings(report: &mut Report, bytes: &[u8], error: &Error) {
    if bytes.is_empty() {
        report.push("zip-empty", Severity::Error, None, "the file is empty (0 bytes)");
        return;
    }
    if !craft_zip::lenient::looks_like_zip(bytes) && craft_zip::lenient::find_eocd(bytes).is_none() {
        report.push("zip-not-zip", Severity::Error, None, "the file is not a ZIP archive: it has no ZIP signature and no end record");
        return;
    }
    report.push("zip-unreadable", Severity::Error, None, format!("the ZIP cannot be read: {error}"));
    // what the directory still lists, to say how much of the file is there
    match craft_zip::lenient::parse(bytes, 100_000) {
        Ok(archive) => {
            report.push(
                "zip-directory-readable",
                Severity::Info,
                None,
                format!("the central directory lists {} of {} entries", archive.entries.len(), archive.declared_entries),
            );
            for warning in &archive.warnings {
                report.push("zip-directory-warning", Severity::Warning, None, warning.clone());
            }
            let mut seen = BTreeSet::new();
            for entry in &archive.entries {
                if !seen.insert(entry.name.as_str()) {
                    report.push("zip-duplicate-name", Severity::Error, Some(&entry.name), "two ZIP entries have this name");
                }
            }
        }
        Err(directory) => report.push("zip-directory-unreadable", Severity::Error, None, format!("the central directory cannot be read: {directory}")),
    }
}

/// The content types declared by `[Content_Types].xml`: extension defaults (lower case) and part overrides.
struct ContentTypes {
    defaults: BTreeMap<String, String>,
    /// Keyed by the lower-cased part name without the leading slash.
    overrides: BTreeMap<String, String>, // lower-cased part name -> the name as written
}

fn read_content_types(package: &Package, report: &mut Report) -> Option<ContentTypes> {
    let Some(bytes) = package.entry(CONTENT_TYPES) else {
        report.push("opc-content-types-missing", Severity::Error, None, "the package has no [Content_Types].xml");
        return None;
    };
    let text = std::str::from_utf8(bytes).ok()?;
    let document = Document::parse(text).ok()?;
    let mut found = ContentTypes { defaults: BTreeMap::new(), overrides: BTreeMap::new() };
    for node in document.descendants().filter(|n| n.is_element()) {
        match node.tag_name().name() {
            "Default" => {
                if let (Some(extension), Some(kind)) = (node.attribute("Extension"), node.attribute("ContentType")) {
                    found.defaults.insert(extension.to_ascii_lowercase(), kind.to_string());
                }
            }
            "Override" => {
                if let (Some(name), Some(_)) = (node.attribute("PartName"), node.attribute("ContentType")) {
                    found.overrides.insert(name.trim_start_matches('/').to_ascii_lowercase(), name.to_string());
                }
            }
            _ => {}
        }
    }
    Some(found)
}

/// The part a `.rels` part belongs to: `a/_rels/b.xml.rels` is for `a/b.xml`, `_rels/.rels` for the package (`""`).
fn rels_source(rels: &str) -> Option<String> {
    if rels == ROOT_RELS {
        return Some(String::new());
    }
    let (dir, file) = rels.rsplit_once('/')?;
    let folder = dir.strip_suffix("_rels")?;
    let source = file.strip_suffix(".rels")?;
    Some(format!("{folder}{source}"))
}

/// Check a package the strict reader has opened.
pub fn validate_package(package: &Package) -> Report {
    let mut report = Report { opens: true, diagnostics: Vec::new() };
    let names: Vec<&str> = package.names().filter(|name| !name.ends_with('/')).collect();

    // XML that is well formed, and readable the way the importer reads it
    let mut malformed = BTreeSet::new();
    for name in &names {
        if !(name.ends_with(".xml") || name.ends_with(".rels")) {
            continue;
        }
        let Some(bytes) = package.entry(name) else { continue };
        let Ok(text) = std::str::from_utf8(bytes) else {
            report.push("xml-not-utf8", Severity::Error, Some(name), "the part is not UTF-8 text, which is what the reader expects");
            malformed.insert(name.to_string());
            continue;
        };
        if text.contains("<!DOCTYPE") || text.contains("<!ENTITY") {
            report.push("xml-declaration-refused", Severity::Error, Some(name), "the part has a DOCTYPE or ENTITY declaration, which the reader refuses");
            malformed.insert(name.to_string());
            continue;
        }
        if let Err(error) = Document::parse(text) {
            report.push("xml-malformed", Severity::Error, Some(name), format!("the XML is not well formed: {error}"));
            malformed.insert(name.to_string());
        }
    }

    // content types
    let content_types = read_content_types(package, &mut report);
    if let Some(types) = &content_types {
        for name in &names {
            if *name == CONTENT_TYPES {
                continue;
            }
            let extension = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
            let covered = types.overrides.contains_key(&name.to_ascii_lowercase()) || (!extension.is_empty() && types.defaults.contains_key(&extension));
            if !covered {
                report.push("opc-part-without-content-type", Severity::Error, Some(name), "no Default for its extension and no Override for the part in [Content_Types].xml");
            }
        }
        let present: BTreeSet<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
        for (declared, written) in &types.overrides {
            if !present.contains(declared) {
                report.push("opc-override-without-part", Severity::Warning, Some(CONTENT_TYPES), format!("an Override names {written}, which is not in the package"));
            }
        }
    }

    // relationships
    let present: BTreeSet<&str> = names.iter().copied().collect();
    let mut main_part_found = false;
    for name in &names {
        if !name.ends_with(".rels") || malformed.contains(*name) {
            continue;
        }
        let Some(source) = rels_source(name) else {
            report.push("opc-rels-misplaced", Severity::Warning, Some(name), "a .rels part outside a _rels folder is not a relationships part");
            continue;
        };
        if !source.is_empty() && !present.contains(source.as_str()) {
            report.push("opc-rels-without-source", Severity::Warning, Some(name), format!("the relationships are for {source}, which is not in the package"));
        }
        let Some(bytes) = package.entry(name) else { continue };
        let Ok(text) = std::str::from_utf8(bytes) else { continue };
        let Ok(document) = Document::parse(text) else { continue };
        let mut ids = BTreeSet::new();
        for node in document.descendants().filter(|n| n.is_element() && n.tag_name().name() == "Relationship") {
            let id = node.attribute("Id").unwrap_or("");
            if id.is_empty() {
                report.push("opc-relationship-id", Severity::Error, Some(name), "a relationship has no Id");
            } else if !ids.insert(id.to_string()) {
                report.push("opc-relationship-id", Severity::Error, Some(name), format!("two relationships have the Id {id}"));
            }
            let external = node.attribute("TargetMode").is_some_and(|mode| mode.eq_ignore_ascii_case("External"));
            let target = node.attribute("Target").unwrap_or("");
            let kind = node.attribute("Type").unwrap_or("");
            if external {
                continue;
            }
            let resolved = if source.is_empty() { crate::resolve_target("x", target) } else { crate::resolve_target(&source, target) };
            match resolved {
                Ok(part) => {
                    let exists = present.contains(part.as_str());
                    if !exists {
                        report.push("opc-relationship-dangling", Severity::Warning, Some(name), format!("relationship {id} points to {part}, which is not in the package"));
                    }
                    if name == &ROOT_RELS && exists && (kind.ends_with("/officeDocument") || kind.ends_with("/relationships/document")) {
                        main_part_found = true;
                    }
                }
                Err(error) => report.push("opc-relationship-target", Severity::Error, Some(name), format!("relationship {id} has an unusable target \"{target}\": {error}")),
            }
        }
    }
    if !present.contains(ROOT_RELS) {
        report.push("opc-package-rels-missing", Severity::Error, None, "the package has no _rels/.rels, so nothing names the main part");
    } else if !main_part_found && !malformed.contains(ROOT_RELS) {
        report.push("opc-no-main-part", Severity::Error, Some(ROOT_RELS), "no relationship in _rels/.rels names an existing document part");
    }

    // what a drawing needs
    if !names.iter().any(|name| name.starts_with("visio/")) {
        report.push("vsdx-not-a-drawing", Severity::Error, None, "the package has no visio/ folder: it is not a Visio drawing or stencil");
    } else if !present.contains("visio/document.xml") {
        report.push("vsdx-document-missing", Severity::Error, None, "visio/document.xml is missing");
    }

    drawing_findings(package, &names, &malformed, &mut report);

    report.sort();
    report
}

/// The `ID` of every master that `visio/masters/masters.xml` lists, or `None` when that part is missing or cannot be read.
fn master_ids(package: &Package, malformed: &BTreeSet<String>) -> Option<BTreeSet<String>> {
    const MASTERS: &str = "visio/masters/masters.xml";
    if !package.contains(MASTERS) || malformed.contains(MASTERS) {
        return None;
    }
    let text = package.text(MASTERS).ok()?;
    let document = Document::parse(text).ok()?;
    Some(document.descendants().filter(|n| n.is_element() && n.tag_name().name() == "Master").filter_map(|n| n.attribute("ID")).map(str::to_string).collect())
}

/// The shape ID that files saved by Visio repeat on a page (0xFFFFFFFF); it is not counted as a repeated ID.
const SENTINEL_ID: &str = "4294967295";

/// Layer 3: what the shapes of a page or a master say about each other. Only parts that parse are looked at. These findings are warnings:
/// they name what a reader may have to repair; no file of the local corpus that Visio saved gave one, but whether Visio refuses a file
/// with one was not measured.
fn drawing_findings(package: &Package, names: &[&str], malformed: &BTreeSet<String>, report: &mut Report) {
    let masters = master_ids(package, malformed);
    let masters_part_unreadable = package.contains("visio/masters/masters.xml") && masters.is_none();
    for name in names {
        let is_page = crate::is_page_part(name);
        let is_master = name.starts_with("visio/masters/master") && name.ends_with(".xml") && *name != "visio/masters/masters.xml";
        if !(is_page || is_master) || malformed.contains(*name) {
            continue;
        }
        let Ok(text) = package.text(name) else { continue };
        let Ok(document) = Document::parse(text) else { continue };
        let mut ids = BTreeSet::new();
        let mut repeated = BTreeSet::new();
        let mut uses_master: Vec<(String, String)> = Vec::new();
        for shape in document.descendants().filter(|n| n.is_element() && n.tag_name().name() == "Shape") {
            if let Some(id) = shape.attribute("ID") {
                if !ids.insert(id.to_string()) && id != SENTINEL_ID {
                    repeated.insert(id.to_string());
                }
                if is_page {
                    if let Some(master) = shape.attribute("Master") {
                        uses_master.push((id.to_string(), master.to_string()));
                    }
                }
            }
        }
        for id in &repeated {
            report.push("vsdx-duplicate-shape-id", Severity::Warning, Some(name), format!("more than one shape has the ID {id}"));
        }
        for connect in document.descendants().filter(|n| n.is_element() && n.tag_name().name() == "Connect") {
            for (attribute, side) in [("FromSheet", "starts"), ("ToSheet", "ends")] {
                if let Some(sheet) = connect.attribute(attribute) {
                    if !ids.contains(sheet) {
                        report.push("vsdx-connect-dangling", Severity::Warning, Some(name), format!("a connection {side} at shape {sheet}, which is not on this page or master"));
                    }
                }
            }
        }
        if !masters_part_unreadable {
            for (shape, master) in uses_master {
                if !masters.as_ref().is_some_and(|list| list.contains(&master)) {
                    report.push("vsdx-master-missing", Severity::Warning, Some(name), format!("shape {shape} is an instance of master {master}, which the drawing does not list"));
                }
            }
        }
    }
}
