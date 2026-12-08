//! Making stencils: a new, empty `.vssx`, and a master made from shapes of a drawing.
//!
//! A master stands on its own: a shape that is an instance of a master of the drawing is written out with everything it inherits
//! (cells, section rows, text, pictures, sub-shapes) merged into it, because the stencil has no drawing master to refer to. The new
//! master is first built inside a copy of the drawing and then moved into the stencil by `stencil::import_master`, which brings
//! the style sheets, palette colours, fonts and pictures along. A stencil that exists only gains parts; nothing in it is rewritten
//! except its master list, relationships, content types and the style sheets and fonts a new master needs.
//! Visio evidence: docs/57-stencil-writing.md.
use std::collections::BTreeMap;
use std::io::{Cursor, Write};

use crate::writer::{attr, escape_attr, num_text, write_package};
use crate::{Error, Package, Result};

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";
const MASTERS: &str = "visio/masters/masters.xml";
const CONTENT_TYPES: &str = "[Content_Types].xml";
const REL_MASTER: &str = "http://schemas.microsoft.com/visio/2010/relationships/master";
const REL_MASTERS: &str = "http://schemas.microsoft.com/visio/2010/relationships/masters";
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// The ID of a master's top shape. Visio drops a master whose top shape has ID 1 (see `builtin.rs`).
const TOP_ID: u64 = 5;

/// A stencil without masters.
pub fn new_stencil() -> Result<Vec<u8>> {
    let types = "<?xml version='1.0' encoding='UTF-8' standalone='yes'?><Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'><Default Extension='rels' ContentType='application/vnd.openxmlformats-package.relationships+xml'/><Default Extension='xml' ContentType='application/xml'/><Override PartName='/visio/document.xml' ContentType='application/vnd.ms-visio.stencil.main+xml'/><Override PartName='/visio/masters/masters.xml' ContentType='application/vnd.ms-visio.masters+xml'/><Override PartName='/visio/pages/pages.xml' ContentType='application/vnd.ms-visio.pages+xml'/><Override PartName='/visio/windows.xml' ContentType='application/vnd.ms-visio.windows+xml'/></Types>";
    let document = format!("<?xml version='1.0' encoding='utf-8' ?><VisioDocument {NS} xml:space='preserve'><DocumentSettings TopPage='0' DefaultTextStyle='3' DefaultLineStyle='3' DefaultFillStyle='3' DefaultGuideStyle='4'/>{}</VisioDocument>", crate::themegen::style_sheets_xml());
    let rels = |list: &[(&str, &str)]| {
        let rows: String = list.iter().enumerate().map(|(i, (kind, target))| format!("<Relationship Id='rId{}' Type='http://schemas.microsoft.com/visio/2010/relationships/{kind}' Target='{target}'/>", i + 1)).collect();
        format!("<?xml version='1.0' encoding='UTF-8' standalone='yes'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>{rows}</Relationships>")
    };
    // Visio refuses a stencil without a window list and without the one page, which has a page sheet but no page part
    let pages = format!("<?xml version='1.0' encoding='utf-8' ?><Pages {NS} xml:space='preserve'><Page ID='0' NameU='Page-1' Name='Page-1'><PageSheet LineStyle='0' FillStyle='0' TextStyle='0'><Cell N='PageWidth' V='8.5'/><Cell N='PageHeight' V='11'/><Cell N='PageScale' V='1' U='IN_F'/><Cell N='DrawingScale' V='1' U='IN_F'/></PageSheet></Page></Pages>");
    let windows = format!("<?xml version='1.0' encoding='utf-8' ?><Windows {NS} xml:space='preserve'/>");
    let masters = format!("<?xml version='1.0' encoding='utf-8' ?><Masters {NS} xml:space='preserve'></Masters>");
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // the zip "made by" host defaults to the build OS; pin it so the same input gives the same bytes everywhere
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).system(zip::System::Dos);
    for (name, text) in [
        (CONTENT_TYPES, types.to_string()),
        ("_rels/.rels", rels(&[("document", "visio/document.xml")])),
        ("visio/document.xml", document),
        ("visio/_rels/document.xml.rels", rels(&[("masters", "masters/masters.xml"), ("pages", "pages/pages.xml"), ("windows", "windows.xml")])),
        ("visio/pages/pages.xml", pages),
        ("visio/windows.xml", windows),
        (MASTERS, masters),
        ("visio/masters/_rels/masters.xml.rels", "<?xml version='1.0' encoding='UTF-8' standalone='yes'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'></Relationships>".to_string()),
    ] {
        writer.start_file(name, options)?;
        writer.write_all(text.as_bytes())?;
    }
    Ok(writer.finish()?.into_inner())
}

// --- a small element tree --------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum Item {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone, Default)]
struct Element {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Item>,
}

impl Element {
    fn get(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    fn set(&mut self, name: &str, value: impl Into<String>) {
        match self.attrs.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = value.into(),
            None => self.attrs.push((name.to_string(), value.into())),
        }
    }

    fn remove(&mut self, name: &str) {
        self.attrs.retain(|(n, _)| n != name);
    }

    fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|item| match item {
            Item::Element(e) => Some(e),
            Item::Text(_) => None,
        })
    }

    fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|e| e.name == name)
    }

    /// The shapes directly inside this one.
    fn sub_shapes(&self) -> Vec<&Element> {
        self.child("Shapes").map(|list| list.elements().filter(|e| e.name == "Shape").collect()).unwrap_or_default()
    }

    fn walk_mut(&mut self, visit: &mut dyn FnMut(&mut Element)) {
        visit(self);
        for item in &mut self.children {
            if let Item::Element(e) = item {
                e.walk_mut(visit);
            }
        }
    }

    fn write(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        for (name, value) in &self.attrs {
            out.push(' ');
            out.push_str(name);
            out.push_str("='");
            out.push_str(&escape_attr(value).replace('\n', "&#xA;"));
            out.push('\'');
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for item in &self.children {
            match item {
                Item::Element(e) => e.write(out),
                Item::Text(text) => out.push_str(&text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")),
            }
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push('>');
    }
}

fn element_of(node: roxmltree::Node<'_, '_>) -> Element {
    let mut element = Element { name: node.tag_name().name().to_string(), ..Element::default() };
    for attribute in node.attributes() {
        let name = if attribute.namespace() == Some(RELATIONSHIPS) { format!("r:{}", attribute.name()) } else if attribute.namespace().is_some() { continue } else { attribute.name().to_string() };
        element.attrs.push((name, attribute.value().to_string()));
    }
    for child in node.children() {
        if child.is_element() {
            element.children.push(Item::Element(element_of(child)));
        } else if let Some(text) = child.text().filter(|_| child.is_text()) {
            element.children.push(Item::Text(text.to_string()));
        }
    }
    element
}

/// The elements of an XML fragment (a shape as written in a page or master part).
fn fragment(xml: &str) -> Result<Element> {
    let wrapped = format!("<r {NS}>{xml}</r>");
    let document = roxmltree::Document::parse(&wrapped)?;
    document.root_element().first_element_child().map(element_of).ok_or_else(|| Error("empty shape".to_string()))
}

// --- writing out what an instance inherits ----------------------------------------------------------------------

/// A master of the drawing, as far as flattening needs it.
struct DrawingMaster {
    shapes: Vec<Element>,
    rels: BTreeMap<String, String>,
}

struct Flattener<'a> {
    drawing: &'a Package,
    page_rels: BTreeMap<String, String>,
    masters: BTreeMap<String, std::rc::Rc<DrawingMaster>>,
    next_id: u64,
    /// ID on the page -> ID in the new master.
    page_ids: BTreeMap<String, u64>,
    /// New relationship id -> the part it points to.
    media: Vec<(String, String)>,
}

impl Flattener<'_> {
    fn master(&mut self, id: &str) -> Result<std::rc::Rc<DrawingMaster>> {
        if let Some(master) = self.masters.get(id) {
            return Ok(master.clone());
        }
        let list = self.drawing.xml(MASTERS)?;
        let rel = list
            .descendants()
            .find(|n| n.tag_name().name() == "Master" && n.attribute("ID") == Some(id))
            .and_then(|n| n.children().find(|c| c.tag_name().name() == "Rel"))
            .and_then(|n| n.attribute((RELATIONSHIPS, "id")))
            .ok_or_else(|| Error(format!("the drawing has no master {id}")))?;
        let part = self.drawing.relationships(MASTERS)?.get(rel).map(|r| r.target.clone()).ok_or_else(|| Error(format!("master {id} has no part")))?;
        let document = self.drawing.xml(&part)?;
        let shapes = document
            .root_element()
            .children()
            .find(|n| n.tag_name().name() == "Shapes")
            .map(|list| list.children().filter(|n| n.tag_name().name() == "Shape").map(element_of).collect())
            .unwrap_or_default();
        let rels = self.drawing.relationships(&part)?.into_values().map(|r| (r.id, r.target)).collect();
        let master = std::rc::Rc::new(DrawingMaster { shapes, rels });
        self.masters.insert(id.to_string(), master.clone());
        Ok(master)
    }

    /// Point the picture references of `element` (not of its sub-shapes) at new relationship ids, taken from `rels`.
    fn pictures(&mut self, element: &mut Element, rels: &BTreeMap<String, String>) {
        for item in &mut element.children {
            let Item::Element(child) = item else { continue };
            if child.name != "ForeignData" {
                continue;
            }
            let media = &mut self.media;
            child.walk_mut(&mut |node| {
                let Some(target) = node.get("r:id").and_then(|id| rels.get(id)).cloned() else { return };
                let id = match media.iter().find(|(_, t)| *t == target) {
                    Some((id, _)) => id.clone(),
                    None => {
                        let id = format!("rId{}", media.len() + 1);
                        media.push((id.clone(), target));
                        id
                    }
                };
                node.set("r:id", id);
            });
        }
    }

    /// The shape `local` as written on the page (or in a master), over `base`, the shape of master `scope` it is an instance of.
    /// `scope` is the master the surrounding shape comes from, and the map of that master's shape IDs to new IDs.
    fn merge(&mut self, local: Option<&Element>, base: Option<(&Element, &std::rc::Rc<DrawingMaster>)>, top: bool, scope_ids: &mut BTreeMap<String, u64>, depth: usize) -> Result<Element> {
        if depth > 32 {
            return Err(Error("the shape is nested too deeply".to_string()));
        }
        // a shape that names a master of its own starts a new scope
        let named = local.and_then(|l| l.get("Master")).map(str::to_string);
        let master_shape = local.and_then(|l| l.get("MasterShape")).map(str::to_string);
        let own_master = match &named {
            Some(id) => Some(self.master(id)?),
            None => None,
        };
        let mut own_ids = BTreeMap::new();
        let (base, scope_ids): (Option<(Element, std::rc::Rc<DrawingMaster>)>, &mut BTreeMap<String, u64>) = match &own_master {
            Some(master) => {
                let shape = match &master_shape {
                    Some(id) => find_shape(&master.shapes, id),
                    None => master.shapes.first(),
                };
                (shape.map(|s| (s.clone(), master.clone())), &mut own_ids)
            }
            None => (base.map(|(s, m)| (s.clone(), m.clone())), scope_ids),
        };
        let id = if top { TOP_ID } else { self.next_id };
        if !top {
            self.next_id += 1;
        }
        if let Some(old) = local.and_then(|l| l.get("ID")) {
            self.page_ids.insert(old.to_string(), id);
        }
        if let Some(old) = base.as_ref().and_then(|(s, _)| s.get("ID")) {
            scope_ids.insert(old.to_string(), id);
        }

        let mut local = local.cloned().unwrap_or_else(|| Element { name: "Shape".to_string(), ..Element::default() });
        let page_rels = self.page_rels.clone();
        self.pictures(&mut local, &page_rels);
        let mut from_master = base.as_ref().map(|(s, _)| s.clone());
        if let (Some(shape), Some((_, master))) = (from_master.as_mut(), &base) {
            self.pictures(shape, &master.rels);
        }

        // the sub-shapes: the master's in its order, each under the page's own changes to it, then those only the page has
        let master_subs: Vec<Element> = base.as_ref().map(|(s, _)| s.sub_shapes().into_iter().cloned().collect()).unwrap_or_default();
        let local_subs: Vec<Element> = local.sub_shapes().into_iter().cloned().collect();
        let mut used = vec![false; local_subs.len()];
        let mut subs = Vec::new();
        for master_sub in &master_subs {
            let found = local_subs.iter().enumerate().find(|(i, s)| !used[*i] && s.get("Master").is_none() && s.get("MasterShape") == master_sub.get("ID")).map(|(i, _)| i);
            if let Some(i) = found {
                used[i] = true;
            }
            let master = &base.as_ref().ok_or_else(|| Error("a master sub-shape without a master".to_string()))?.1;
            subs.push(self.merge(found.map(|i| &local_subs[i]), Some((master_sub, master)), false, scope_ids, depth + 1)?);
        }
        for (i, local_sub) in local_subs.iter().enumerate() {
            if !used[i] {
                subs.push(self.merge(Some(local_sub), None, false, scope_ids, depth + 1)?);
            }
        }

        if let Some(shape) = from_master.as_mut() {
            shape.children.retain(|item| !matches!(item, Item::Element(e) if e.name == "Shapes"));
            // the master's formulas speak of the master's shape IDs
            let ids = scope_ids.clone();
            rewrite_references(shape, &ids);
        }
        local.children.retain(|item| !matches!(item, Item::Element(e) if e.name == "Shapes"));
        // the page's own formulas speak of page IDs; those are rewritten when every ID is known (`flatten`)
        local.walk_mut(&mut |node| {
            if node.get("F").is_some() {
                node.set("_page", "1");
            }
        });

        let mut merged = match from_master {
            Some(shape) => merge_element(shape, local),
            None => {
                let mut local = local;
                drop_deleted(&mut local);
                local
            }
        };
        merged.set("ID", id.to_string());
        merged.remove("Master");
        merged.remove("MasterShape");
        merged.remove("UniqueID");
        if merged.get("Type").is_none() {
            merged.set("Type", "Shape");
        }
        if !subs.is_empty() {
            merged.children.push(Item::Element(Element { name: "Shapes".to_string(), attrs: Vec::new(), children: subs.into_iter().map(Item::Element).collect() }));
        }
        Ok(merged)
    }
}

fn find_shape<'a>(shapes: &'a [Element], id: &str) -> Option<&'a Element> {
    for shape in shapes {
        if shape.get("ID") == Some(id) {
            return Some(shape);
        }
        if let Some(list) = shape.child("Shapes") {
            for item in &list.children {
                if let Item::Element(inner) = item {
                    if let Some(found) = find_shape(std::slice::from_ref(inner), id) {
                        return Some(found);
                    }
                }
            }
        }
    }
    None
}

/// `Sheet.7!` in every formula of `element` becomes the new ID of shape 7; a formula that speaks of a shape that is not part of the
/// master loses its formula (its value stays).
fn rewrite_formula(formula: &str, ids: &BTreeMap<String, u64>) -> Option<String> {
    let mut out = String::new();
    let mut rest = formula;
    while let Some(at) = rest.find("Sheet.") {
        out.push_str(&rest[..at]);
        let after = &rest[at + "Sheet.".len()..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            out.push_str("Sheet.");
            rest = after;
            continue;
        }
        let new = ids.get(&after[..digits])?;
        out.push_str(&format!("Sheet.{new}"));
        rest = &after[digits..];
    }
    out.push_str(rest);
    Some(out)
}

fn rewrite_references(element: &mut Element, ids: &BTreeMap<String, u64>) {
    element.walk_mut(&mut |node| {
        if node.get("_page").is_some() {
            return;
        }
        if let Some(formula) = node.get("F") {
            match rewrite_formula(formula, ids) {
                Some(new) => node.set("F", new),
                None => node.remove("F"),
            }
        }
    });
}

/// What makes two children of a shape, section or row "the same one".
fn key(element: &Element) -> (String, String) {
    let id = match element.name.as_str() {
        "Cell" => element.get("N").unwrap_or("").to_string(),
        "Section" => format!("{}/{}", element.get("N").unwrap_or(""), element.get("IX").unwrap_or("")),
        "Row" => element.get("N").or_else(|| element.get("IX")).unwrap_or("").to_string(),
        _ => String::new(),
    };
    (element.name.clone(), id)
}

fn drop_deleted(element: &mut Element) {
    element.children.retain(|item| !matches!(item, Item::Element(e) if matches!(e.name.as_str(), "Section" | "Row") && e.get("Del") == Some("1")));
    for item in &mut element.children {
        if let Item::Element(e) = item {
            drop_deleted(e);
        }
    }
}

/// `local` laid over `base` (a shape, a section or a row of the same kind).
fn merge_element(mut base: Element, local: Element) -> Element {
    for (name, value) in local.attrs {
        base.set(&name, value);
    }
    for item in local.children {
        let Item::Element(mut child) = item else { continue };
        let wanted = key(&child);
        let found = base.children.iter().position(|b| matches!(b, Item::Element(e) if key(e) == wanted));
        if child.get("Del") == Some("1") && matches!(child.name.as_str(), "Section" | "Row") {
            if let Some(at) = found {
                base.children.remove(at);
            }
            continue;
        }
        let Some(at) = found else {
            drop_deleted(&mut child);
            base.children.push(Item::Element(child));
            continue;
        };
        let Item::Element(old) = std::mem::replace(&mut base.children[at], Item::Text(String::new())) else { continue };
        base.children[at] = Item::Element(match child.name.as_str() {
            "Cell" => {
                // `F='Inh'`: the value is the instance's cache, the formula still the master's
                if child.get("F") == Some("Inh") {
                    match old.get("F") {
                        Some(formula) => child.set("F", formula.to_string()),
                        None => child.remove("F"),
                    }
                    child.remove("_page");
                }
                child
            }
            // a row of another type is a new row, not a change of the old one
            "Row" if child.get("T").is_some() && child.get("T") != old.get("T") => child,
            "Section" | "Row" => merge_element(old, child),
            _ => child,
        });
    }
    base
}

/// The shape `xml` of page `page_index` as a shape of its own: everything it inherits written into it, its IDs renumbered from the
/// top shape (5), and the pictures it uses as (relationship id, part of the drawing).
fn flatten(drawing: &Package, page_index: usize, xml: &str) -> Result<(Element, Vec<(String, String)>, BTreeMap<String, u64>)> {
    let page = drawing.pages()?.get(page_index).map(|p| p.part.clone()).ok_or_else(|| Error(format!("page {page_index} is out of range")))?;
    let page_rels = drawing.relationships(&page)?.into_values().map(|r| (r.id, r.target)).collect();
    let mut flattener = Flattener { drawing, page_rels, masters: BTreeMap::new(), next_id: TOP_ID + 1, page_ids: BTreeMap::new(), media: Vec::new() };
    let mut shape = flattener.merge(Some(&fragment(xml)?), None, true, &mut BTreeMap::new(), 0)?;
    let ids = flattener.page_ids.clone();
    shape.walk_mut(&mut |node| {
        if node.get("_page").is_some() {
            node.remove("_page");
            if let Some(formula) = node.get("F") {
                match rewrite_formula(formula, &ids) {
                    Some(new) if new != "Inh" => node.set("F", new),
                    _ => node.remove("F"),
                }
            }
        }
        // layers belong to the page the shape came from
        if node.name == "Shape" {
            node.children.retain(|item| !matches!(item, Item::Element(e) if e.name == "Cell" && e.get("N") == Some("LayerMember")));
        }
    });
    Ok((shape, flattener.media, ids))
}

// --- the master ----------------------------------------------------------------------------------------------

fn cell_value(shape: &Element, name: &str) -> Option<f64> {
    shape.elements().find(|e| e.name == "Cell" && e.get("N") == Some(name))?.get("V")?.parse().ok()
}

fn set_cell(shape: &mut Element, name: &str, value: f64) {
    for item in &mut shape.children {
        if let Item::Element(e) = item {
            if e.name == "Cell" && e.get("N") == Some(name) {
                e.set("V", num_text(value));
                e.remove("F");
                return;
            }
        }
    }
    shape.children.insert(0, Item::Element(Element { name: "Cell".to_string(), attrs: vec![("N".to_string(), name.to_string()), ("V".to_string(), num_text(value))], children: Vec::new() }));
}

/// Move the top shape so that its own box starts at the origin of the master's page.
fn to_origin(shape: &mut Element) {
    let (Some(pin_x), Some(pin_y)) = (cell_value(shape, "PinX"), cell_value(shape, "PinY")) else { return };
    let loc_x = cell_value(shape, "LocPinX").unwrap_or_else(|| cell_value(shape, "Width").unwrap_or(0.0) / 2.0);
    let loc_y = cell_value(shape, "LocPinY").unwrap_or_else(|| cell_value(shape, "Height").unwrap_or(0.0) / 2.0);
    let (dx, dy) = (loc_x - pin_x, loc_y - pin_y);
    if ["BeginX", "BeginY", "EndX", "EndY"].iter().all(|name| cell_value(shape, name).is_some()) {
        // a line: its ends move, and its pin keeps following them
        for (name, shift) in [("BeginX", dx), ("BeginY", dy), ("EndX", dx), ("EndY", dy), ("PinX", dx), ("PinY", dy)] {
            let value = cell_value(shape, name).unwrap_or(0.0) + shift;
            let formula = shape.elements().find(|e| e.name == "Cell" && e.get("N") == Some(name)).and_then(|e| e.get("F")).filter(|_| name.starts_with("Pin")).map(str::to_string);
            set_cell(shape, name, value);
            if let Some(formula) = formula {
                for item in &mut shape.children {
                    if let Item::Element(e) = item {
                        if e.name == "Cell" && e.get("N") == Some(name) {
                            e.set("F", formula.clone());
                        }
                    }
                }
            }
        }
    } else {
        set_cell(shape, "PinX", loc_x);
        set_cell(shape, "PinY", loc_y);
    }
}

/// A GUID made from what the master holds: the same shapes under the same name are the same master.
pub(crate) fn unique_id(content: &str) -> String {
    let hash = |seed: u64| content.bytes().fold(seed, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3));
    let (a, b) = (hash(0xCBF2_9CE4_8422_2325), hash(0x8422_2325_CBF2_9CE4));
    format!("{{{:08X}-{:04X}-4{:03X}-8{:03X}-{:012X}}}", (a >> 32) as u32, (a >> 16) as u16, a & 0xFFF, (b >> 48) & 0xFFF, b & 0xFFFF_FFFF_FFFF)
}

fn master_names(package: &Package) -> Result<Vec<String>> {
    if !package.contains(MASTERS) {
        return Ok(Vec::new());
    }
    Ok(package.xml(MASTERS)?.descendants().filter(|n| n.tag_name().name() == "Master").flat_map(|n| [n.attribute("NameU"), n.attribute("Name")]).flatten().map(str::to_lowercase).collect())
}

/// `name`, or `name.2`, `name.3`, ... when the stencil has a master of that name.
pub(crate) fn free_name(stencil: &Package, name: &str) -> Result<String> {
    let name: String = name.chars().filter(|c| !c.is_control()).take(120).collect();
    let name = name.trim();
    let name = if name.is_empty() { "Master" } else { name };
    let taken = master_names(stencil)?;
    let mut candidate = name.to_string();
    let mut n = 1;
    while taken.contains(&candidate.to_lowercase()) {
        n += 1;
        candidate = format!("{name}.{n}");
    }
    Ok(candidate)
}

/// The copy of the drawing with one more master, made of the page-level shape `xml` (with `connects` among its parts).
fn with_drawing_master(drawing: &Package, page_index: usize, xml: &str, connects: &[String], name: &str) -> Result<(Vec<u8>, String)> {
    let (mut shape, media, ids) = flatten(drawing, page_index, xml)?;
    to_origin(&mut shape);
    let mut body = String::new();
    shape.write(&mut body);
    let mut rows = String::new();
    for row in connects {
        let mut tag = row.clone();
        let mapped = ["FromSheet", "ToSheet"].iter().all(|name| match attr(&tag, name).and_then(|old| ids.get(&old).copied()) {
            Some(new) => {
                tag = crate::writer::set_attr(&tag, name, &new.to_string());
                true
            }
            None => false,
        });
        if mapped {
            rows.push_str(&tag);
        }
    }
    let connects = if rows.is_empty() { String::new() } else { format!("<Connects>{rows}</Connects>") };
    let contents = format!("<?xml version='1.0' encoding='utf-8' ?><MasterContents {NS} xml:space='preserve'><Shapes>{body}</Shapes>{connects}</MasterContents>");

    let pages = drawing.pages()?;
    let page = &pages[page_index];
    let (width, height) = (cell_value(&shape, "Width").unwrap_or(1.0).abs(), cell_value(&shape, "Height").unwrap_or(1.0).abs());
    // a drawing at a scale keeps it: the master's page sheet says so, and a drop on a page of another scale follows it
    let ratio = page.scale.filter(|r| r.is_finite() && *r > 0.0).unwrap_or(1.0);
    let sheet = format!(
        "<PageSheet LineStyle='0' FillStyle='0' TextStyle='0'><Cell N='PageWidth' V='{}'/><Cell N='PageHeight' V='{}'/><Cell N='PageScale' V='{}' U='IN'/><Cell N='DrawingScale' V='1' U='IN_F'/></PageSheet>",
        num_text(width.max(0.25)),
        num_text(height.max(0.25)),
        num_text(ratio),
    );

    let mut extras: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let number = (1..).find(|n| !drawing.contains(&format!("visio/masters/master{n}.xml"))).unwrap_or(1);
    let part = format!("visio/masters/master{number}.xml");
    let have = drawing.contains(MASTERS);
    let mut list = if have { drawing.text(MASTERS)?.to_string() } else { format!("<?xml version='1.0' encoding='utf-8' ?><Masters {NS} xml:space='preserve'></Masters>") };
    if list.trim_end().ends_with("/>") && list.matches("<Masters").count() == 1 && !list.contains("</Masters>") {
        let at = list.rfind("/>").unwrap_or(list.len());
        list.replace_range(at.., "></Masters>");
    }
    let rels = if have { drawing.relationships(MASTERS)? } else { BTreeMap::new() };
    let rel = (1..).map(|n| format!("rId{n}")).find(|id| !rels.contains_key(id)).unwrap_or_else(|| "rId1".to_string());
    let master_id = (1..).find(|n| !list.contains(&format!("<Master ID='{n}'")) && !list.contains(&format!("<Master ID=\"{n}\""))).unwrap_or(1u64).to_string();
    let unique = unique_id(&format!("{name}\n{body}"));
    let escaped = escape_attr(name);
    let element = format!(
        "<Master ID='{master_id}' NameU='{escaped}' IsCustomNameU='1' Name='{escaped}' IsCustomName='1' Prompt='' IconSize='1' AlignName='2' MatchByName='0' IconUpdate='1' UniqueID='{unique}' BaseID='{unique}' PatternFlags='0' Hidden='0' MasterType='2'>{sheet}<Rel xmlns:r='{RELATIONSHIPS}' r:id='{rel}'/></Master>"
    );
    let at = list.rfind("</Masters>").ok_or_else(|| Error("masters.xml has no end".to_string()))?;
    list.insert_str(at, &element);
    extras.insert(MASTERS.to_string(), list.into_bytes());

    let rels_part = "visio/masters/_rels/masters.xml.rels";
    let mut rels_text = if drawing.contains(rels_part) { drawing.text(rels_part)?.to_string() } else { "<?xml version='1.0' encoding='UTF-8' standalone='yes'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'></Relationships>".to_string() };
    let at = rels_text.rfind("</Relationships>").ok_or_else(|| Error("bad masters relationships".to_string()))?;
    rels_text.insert_str(at, &format!("<Relationship Id='{rel}' Type='{REL_MASTER}' Target='master{number}.xml'/>"));
    extras.insert(rels_part.to_string(), rels_text.into_bytes());
    if !media.is_empty() {
        let mut master_rels = String::from("<?xml version='1.0' encoding='UTF-8' standalone='yes'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>");
        for (id, target) in &media {
            let kind = if target.contains("/embeddings/") { "oleObject" } else { "image" };
            master_rels.push_str(&format!("<Relationship Id='{id}' Type='{RELATIONSHIPS}/{kind}' Target='/{}'/>", escape_attr(target)));
        }
        master_rels.push_str("</Relationships>");
        extras.insert(format!("visio/masters/_rels/master{number}.xml.rels"), master_rels.into_bytes());
    }
    extras.insert(part.clone(), contents.into_bytes());

    let mut types = drawing.text(CONTENT_TYPES)?.to_string();
    let at = types.rfind("</Types>").ok_or_else(|| Error("bad [Content_Types].xml".to_string()))?;
    let mut add = format!("<Override PartName='/{part}' ContentType='application/vnd.ms-visio.master+xml'/>");
    if !have {
        add.push_str("<Override PartName='/visio/masters/masters.xml' ContentType='application/vnd.ms-visio.masters+xml'/>");
        let rels_part = "visio/_rels/document.xml.rels";
        let mut text = drawing.text(rels_part)?.to_string();
        let at = text.rfind("</Relationships>").ok_or_else(|| Error("bad document relationships".to_string()))?;
        text.insert_str(at, &format!("<Relationship Id='rIdLcMasters' Type='{REL_MASTERS}' Target='masters/masters.xml'/>"));
        extras.insert(rels_part.to_string(), text.into_bytes());
    }
    types.insert_str(at, &add);
    extras.insert(CONTENT_TYPES.to_string(), types.into_bytes());
    Ok((write_package(drawing, extras)?, master_id))
}

/// Add the shapes `ids` of page `page_index` of `drawing` to `stencil` as one master called `name` (several shapes become a group).
/// Returns the new stencil bytes, the master's ID there and the name it got.
pub fn add_master_from_shapes(stencil: &Package, drawing: &Package, page_index: usize, ids: &[String], name: &str) -> Result<(Vec<u8>, String, String)> {
    if ids.is_empty() {
        return Err(Error("select the shapes the master is made of".to_string()));
    }
    let (copied, rows) = crate::groupedit::copy_shapes(drawing, page_index, ids)?;
    let (source, xml, rows) = if copied.len() == 1 {
        (None, copied[0].clone(), rows)
    } else {
        // paste copies into a copy of the drawing and group them there, so that the master has one top shape
        let (bytes, pasted) = crate::writer::paste_shapes_with_connects(drawing, page_index, &copied, &rows, 0.0, 0.0)?;
        let scratch = Package::from_bytes(&bytes)?;
        let (bytes, group) = crate::groupedit::group_shapes(&scratch, page_index, &pasted)?;
        let scratch = Package::from_bytes(&bytes)?;
        let xml = crate::writer::shape_xml(&scratch, page_index, &group)?;
        let part = scratch.pages()?[page_index].part.clone();
        let rows = scratch
            .connects(&part)?
            .into_iter()
            .map(|c| format!("<Connect FromSheet='{}' FromCell='{}' ToSheet='{}' ToCell='{}'/>", escape_attr(&c.from_sheet), escape_attr(&c.from_cell), escape_attr(&c.to_sheet), escape_attr(&c.to_cell)))
            .collect();
        (Some(scratch), xml, rows)
    };
    let drawing = source.as_ref().unwrap_or(drawing);
    let name = free_name(stencil, name)?;
    let (bytes, id) = with_drawing_master(drawing, page_index, &xml, &rows, &name)?;
    let holder = Package::from_bytes(&bytes)?;
    let (bytes, new_id) = crate::stencil::import_master(stencil, &holder, &id)?;
    Ok((bytes, new_id, name))
}
