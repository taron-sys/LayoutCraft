//! Editing a master in a view of its own. The master is opened as a drawing of one page: the stencil package with its type
//! changed, the master's shapes as the page and the master's page sheet as the page sheet, so nothing is converted and every
//! editing tool works. Saving puts the page back into the master. Shapes already placed from the master are not touched: a drawing
//! keeps its own copy, and the changed master gets a new identity, so that it is taken as new when dropped again (docs/61).
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::stencil_write::unique_id;
use crate::writer::{attr, escape_attr, set_attr, write_package_edit};
use crate::{Error, Package, Result};

const MASTERS: &str = "visio/masters/masters.xml";
const PAGES: &str = "visio/pages/pages.xml";
const PAGES_RELS: &str = "visio/pages/_rels/pages.xml.rels";
const PAGE: &str = "visio/pages/page1.xml";
const PAGE_RELS: &str = "visio/pages/_rels/page1.xml.rels";
const DOCUMENT: &str = "visio/document.xml";
const DOCUMENT_RELS: &str = "visio/_rels/document.xml.rels";
const CONTENT_TYPES: &str = "[Content_Types].xml";
const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";
const RELS_HEAD: &str = "<?xml version='1.0' encoding='UTF-8' standalone='yes'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>";

struct Master {
    /// The whole `Master` element in `masters.xml`.
    span: Range<usize>,
    sheet: Option<Range<usize>>,
    icon: Option<Range<usize>>,
    name: String,
    part: String,
}

fn master(stencil: &Package, id: &str) -> Result<(String, Master)> {
    if !stencil.contains(MASTERS) {
        return Err(Error("the stencil has no masters".to_string()));
    }
    let xml = stencil.text(MASTERS)?.to_string();
    let document = roxmltree::Document::parse(&xml).map_err(|e| Error(format!("{MASTERS}: {e}")))?;
    let node = document.root_element().children().find(|n| n.tag_name().name() == "Master" && n.attribute("ID") == Some(id)).ok_or_else(|| Error(format!("master {id} not found")))?;
    let child = |name: &str| node.children().find(|c| c.tag_name().name() == name);
    let rel = child("Rel").and_then(|c| c.attributes().find(|a| a.name() == "id")).map(|a| a.value().to_string()).unwrap_or_default();
    let part = stencil.relationships(MASTERS)?.get(&rel).map(|r| r.target.clone()).ok_or_else(|| Error("the master has no part".to_string()))?;
    let found = Master {
        span: node.range(),
        sheet: child("PageSheet").map(|c| c.range()),
        icon: child("Icon").map(|c| c.range()),
        name: node.attribute("Name").or_else(|| node.attribute("NameU")).unwrap_or("Master").to_string(),
        part,
    };
    drop(document);
    Ok((xml, found))
}

fn rels_of(part: &str) -> String {
    let (folder, file) = part.rsplit_once('/').unwrap_or(("", part));
    format!("{folder}/_rels/{file}.rels")
}

/// The XML with its root element called `to` instead of `from`.
fn rename_root(xml: &str, from: &str, to: &str) -> Result<String> {
    let open = xml.find(&format!("<{from}")).ok_or_else(|| Error(format!("not a {from} part")))?;
    let mut out = format!("{}<{to}{}", &xml[..open], &xml[open + from.len() + 1..]);
    if let Some(at) = out.rfind(&format!("</{from}>")) {
        out.replace_range(at..at + from.len() + 3, &format!("</{to}>"));
    }
    Ok(out)
}

/// The relationships of a part, with targets from the package root so that they can be used from any folder.
fn relationships(package: &Package, part: &str) -> Result<Option<String>> {
    if !package.contains(&rels_of(part)) {
        return Ok(None);
    }
    let xml = package.text(&rels_of(part))?;
    let document = roxmltree::Document::parse(xml).map_err(|e| Error(e.to_string()))?;
    let resolved = package.relationships(part)?;
    let mut out = String::from(RELS_HEAD);
    for node in document.root_element().children().filter(|n| n.is_element()) {
        let (id, kind) = (node.attribute("Id").unwrap_or(""), node.attribute("Type").unwrap_or(""));
        let external = node.attribute("TargetMode") == Some("External");
        let target = match resolved.get(id) {
            Some(relationship) if !external => format!("/{}", relationship.target),
            _ => node.attribute("Target").unwrap_or("").to_string(),
        };
        let mode = if external { " TargetMode='External'" } else { "" };
        out.push_str(&format!("<Relationship Id='{}' Type='{}' Target='{}'{mode}/>", escape_attr(id), escape_attr(kind), escape_attr(&target)));
    }
    out.push_str("</Relationships>");
    Ok(Some(out))
}

/// Master `id` of `stencil` as a drawing of one page, to be edited.
pub fn master_drawing(stencil: &Package, id: &str) -> Result<Vec<u8>> {
    let (list, found) = master(stencil, id)?;
    let sheet = found.sheet.clone().map_or_else(
        || "<PageSheet LineStyle='0' FillStyle='0' TextStyle='0'><Cell N='PageWidth' V='4'/><Cell N='PageHeight' V='4'/></PageSheet>".to_string(),
        |span| list[span].to_string(),
    );
    let content = rename_root(stencil.text(&found.part)?, "MasterContents", "PageContents")?;
    let name = escape_attr(&found.name);

    let mut extras: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    extras.insert(PAGES.into(), format!("<?xml version='1.0' encoding='utf-8' ?><Pages {NS} xml:space='preserve'><Page ID='0' NameU='{name}' Name='{name}'>{sheet}<Rel r:id='rId1'/></Page></Pages>").into_bytes());
    extras.insert(PAGES_RELS.into(), format!("{RELS_HEAD}<Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/page' Target='page1.xml'/></Relationships>").into_bytes());
    extras.insert(PAGE.into(), content.into_bytes());
    let mut remove = Vec::new();
    match relationships(stencil, &found.part)? {
        Some(rels) => {
            extras.insert(PAGE_RELS.into(), rels.into_bytes());
        }
        None => remove.push(PAGE_RELS.to_string()),
    }

    let mut types = stencil.text(CONTENT_TYPES)?.replace("ms-visio.stencil.main+xml", "ms-visio.drawing.main+xml").replace("ms-visio.stencil.macroEnabled.main+xml", "ms-visio.drawing.macroEnabled.main+xml");
    for (part, kind) in [(PAGES, "application/vnd.ms-visio.pages+xml"), (PAGE, "application/vnd.ms-visio.page+xml")] {
        if !types.contains(&format!("/{part}\"")) && !types.contains(&format!("/{part}'")) {
            let at = types.rfind("</Types>").ok_or_else(|| Error("bad [Content_Types].xml".to_string()))?;
            types.insert_str(at, &format!("<Override PartName='/{part}' ContentType='{kind}'/>"));
        }
    }
    extras.insert(CONTENT_TYPES.into(), types.into_bytes());
    let rels = stencil.text(DOCUMENT_RELS)?;
    if !rels.contains("relationships/pages") {
        let mut rels = rels.to_string();
        let at = rels.rfind("</Relationships>").ok_or_else(|| Error("bad document relationships".to_string()))?;
        rels.insert_str(at, "<Relationship Id='rIdLcPages' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/>");
        extras.insert(DOCUMENT_RELS.into(), rels.into_bytes());
    }
    write_package_edit(stencil, extras, &remove)
}

/// The IDs of the shapes that stand on the page itself.
fn top_shapes(xml: &str) -> Result<Vec<String>> {
    let document = roxmltree::Document::parse(xml).map_err(|e| Error(e.to_string()))?;
    let shapes = document.root_element().children().find(|n| n.tag_name().name() == "Shapes");
    Ok(shapes.into_iter().flat_map(|s| s.children()).filter_map(|n| n.attribute("ID").map(str::to_string)).collect())
}

/// The master IDs that shapes of `xml` refer to.
fn master_references(xml: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = xml;
    while let Some(at) = rest.find("<Shape ") {
        let end = rest[at..].find('>').map_or(rest.len(), |e| at + e + 1);
        found.extend(attr(&rest[at..end], "Master"));
        rest = &rest[end..];
    }
    found
}

/// Put page 1 of `drawing` (made by `master_drawing` and edited) back as master `id` of `stencil`.
pub fn save_master_drawing(stencil: &Package, id: &str, drawing: &Package) -> Result<Vec<u8>> {
    let (mut list, found) = master(stencil, id)?;
    let page = drawing.pages()?.first().map(|p| p.part.clone()).ok_or_else(|| Error("the master view has no page".to_string()))?;
    // a master that was one shape stays one: shapes added next to it are grouped with it, or only the first would be placed
    let grouped;
    let tops = top_shapes(drawing.text(&page)?)?;
    let drawing = if tops.len() > 1 && top_shapes(&rename_root(stencil.text(&found.part)?, "MasterContents", "PageContents")?)?.len() == 1 {
        grouped = Package::from_bytes(&crate::groupedit::group_shapes(drawing, 0, &tops)?.0)?;
        &grouped
    } else {
        drawing
    };
    let xml = drawing.text(&page)?;
    if !xml.contains("<Shape ") {
        return Err(Error("a master needs at least one shape; delete the master instead".to_string()));
    }
    // a shape taken from a stencil would point at a master the stencil does not have
    let known = master_references(stencil.text(&found.part)?);
    if master_references(xml).iter().any(|m| !known.contains(m)) {
        return Err(Error("shapes placed from a stencil, and connectors of the connector tool, cannot be added to a master yet: remove them".to_string()));
    }

    let mut extras: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    extras.insert(found.part.clone(), rename_root(xml, "PageContents", "MasterContents")?.into_bytes());
    let mut remove = Vec::new();
    match relationships(drawing, &page)? {
        Some(rels) => {
            extras.insert(rels_of(&found.part), rels.into_bytes());
        }
        None => remove.push(rels_of(&found.part)),
    }
    // pictures added in the view, and style sheets, fonts and colours that editing added
    let mut types = stencil.text(CONTENT_TYPES)?.to_string();
    for name in drawing.names().filter(|n| (n.starts_with("visio/media/") || n.starts_with("visio/embeddings/")) && !stencil.contains(n)) {
        extras.insert(name.to_string(), drawing.entry(name).unwrap_or_default().to_vec());
        let ending = name.rsplit_once('.').map_or("", |(_, e)| e);
        if !types.to_ascii_lowercase().contains(&format!("extension='{}'", ending.to_ascii_lowercase())) && !types.to_ascii_lowercase().contains(&format!("extension=\"{}\"", ending.to_ascii_lowercase())) {
            let at = types.rfind("</Types>").ok_or_else(|| Error("bad [Content_Types].xml".to_string()))?;
            let kind = if ending == "svg" { "image/svg+xml".to_string() } else if ending == "bin" { "application/vnd.openxmlformats-officedocument.oleObject".to_string() } else { format!("image/{ending}") };
            types.insert_str(at, &format!("<Default Extension='{ending}' ContentType='{kind}'/>"));
            extras.insert(CONTENT_TYPES.into(), types.clone().into_bytes());
        }
    }
    if let Some(document) = drawing.entry(DOCUMENT) {
        if stencil.entry(DOCUMENT) != Some(document) {
            extras.insert(DOCUMENT.into(), document.to_vec());
        }
    }

    // the master element: its page sheet from the view, no old icon, a new identity
    let pages = drawing.text(PAGES)?;
    let view = roxmltree::Document::parse(pages).map_err(|e| Error(e.to_string()))?;
    let sheet = view.descendants().find(|n| n.tag_name().name() == "PageSheet").map(|n| pages[n.range()].to_string());
    drop(view);
    let mut element = list[found.span.clone()].to_string();
    let start = found.span.start;
    // the later ranges first, so that the earlier ones stay valid
    let mut changes: Vec<(Range<usize>, String)> = Vec::new();
    if let Some(icon) = &found.icon {
        changes.push((icon.start - start..icon.end - start, String::new()));
    }
    if let (Some(old), Some(new)) = (&found.sheet, sheet) {
        changes.push((old.start - start..old.end - start, new));
    }
    changes.sort_by_key(|(range, _)| range.start);
    for (range, with) in changes.into_iter().rev() {
        element.replace_range(range, &with);
    }
    let open = element.find('>').map_or(element.len(), |at| at + 1);
    let identity = unique_id(&format!("{id}\n{xml}\n{element}"));
    element = format!("{}{}", set_attr(&set_attr(&element[..open], "UniqueID", &identity), "IconUpdate", "1"), &element[open..]);
    list.replace_range(found.span, &element);
    extras.insert(MASTERS.into(), list.into_bytes());
    write_package_edit(stencil, extras, &remove)
}
