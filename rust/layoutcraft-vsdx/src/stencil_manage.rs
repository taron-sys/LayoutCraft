//! The masters of a stencil that exists: rename, delete, duplicate and reorder. Only the master list, its relationships and the
//! content types are rewritten; every other part is copied as it is. As in Visio, the order of the masters is the order of
//! `masters.xml`, and a rename changes the shown name and the identity of the master, not its universal name (docs/60).
use std::collections::BTreeMap;
use std::ops::Range;

use crate::stencil_write::{free_name, unique_id};
use crate::writer::{set_attr, write_package_edit};
use crate::{Error, Package, Result};

const MASTERS: &str = "visio/masters/masters.xml";
const MASTERS_RELS: &str = "visio/masters/_rels/masters.xml.rels";
const CONTENT_TYPES: &str = "[Content_Types].xml";

/// One `Master` element of the list: where it stands in the text, and what leads to its part.
struct Entry {
    span: Range<usize>,
    id: String,
    hidden: bool,
    rel: String,
}

fn entries(xml: &str) -> Result<Vec<Entry>> {
    let document = roxmltree::Document::parse(xml).map_err(|e| Error(format!("{MASTERS}: {e}")))?;
    Ok(document
        .root_element()
        .children()
        .filter(|n| n.tag_name().name() == "Master")
        .map(|n| Entry {
            span: n.range(),
            id: n.attribute("ID").unwrap_or("").to_string(),
            hidden: n.attribute("Hidden") == Some("1"),
            rel: n.children().find(|c| c.tag_name().name() == "Rel").and_then(|c| c.attributes().find(|a| a.name() == "id")).map(|a| a.value().to_string()).unwrap_or_default(),
        })
        .collect())
}

fn list(stencil: &Package) -> Result<(String, Vec<Entry>)> {
    if !stencil.contains(MASTERS) {
        return Err(Error("the stencil has no masters".to_string()));
    }
    let xml = stencil.text(MASTERS)?.to_string();
    let entries = entries(&xml)?;
    Ok((xml, entries))
}

fn find<'a>(entries: &'a [Entry], id: &str) -> Result<&'a Entry> {
    entries.iter().find(|e| e.id == id).ok_or_else(|| Error(format!("master {id} not found")))
}

/// `element` (a whole `Master`) with the attribute of its start tag set.
fn with_attr(element: &str, name: &str, value: &str) -> String {
    let end = element.find('>').map_or(element.len(), |at| at + 1);
    format!("{}{}", set_attr(&element[..end], name, value), &element[end..])
}

/// The part a master's relationship leads to.
fn part_of(stencil: &Package, rel: &str) -> Result<String> {
    stencil.relationships(MASTERS)?.get(rel).map(|r| r.target.clone()).ok_or_else(|| Error("the master has no part".to_string()))
}

fn rels_of(part: &str) -> String {
    let (folder, file) = part.rsplit_once('/').unwrap_or(("", part));
    format!("{folder}/_rels/{file}.rels")
}

/// `xml` without the elements `wanted` picks.
fn without(xml: &str, wanted: impl Fn(&roxmltree::Node<'_, '_>) -> bool) -> Result<String> {
    let document = roxmltree::Document::parse(xml).map_err(|e| Error(e.to_string()))?;
    let spans: Vec<Range<usize>> = document.root_element().children().filter(|n| n.is_element() && wanted(n)).map(|n| n.range()).collect();
    let mut out = xml.to_string();
    for span in spans.into_iter().rev() {
        out.replace_range(span, "");
    }
    Ok(out)
}

/// Give master `id` the shown name `name` (numbered when another master has it). Returns the new bytes and the name it got.
pub fn rename_master(stencil: &Package, id: &str, name: &str) -> Result<(Vec<u8>, String)> {
    let (mut xml, entries) = list(stencil)?;
    let entry = find(&entries, id)?;
    let element = &xml[entry.span.clone()];
    let own = roxmltree::Document::parse(&xml).ok().and_then(|d| d.root_element().children().find(|n| n.attribute("ID") == Some(id)).and_then(|n| n.attribute("Name").map(str::to_string)));
    if name.trim().is_empty() {
        return Err(Error("a master needs a name".to_string()));
    }
    let name = if own.as_deref().is_some_and(|own| own.eq_ignore_ascii_case(name.trim())) { name.trim().to_string() } else { free_name(stencil, name)? };
    let renamed = with_attr(&with_attr(&with_attr(element, "Name", &name), "IsCustomName", "1"), "UniqueID", &unique_id(&format!("{id}\n{name}\n{element}")));
    xml.replace_range(entry.span.clone(), &renamed);
    Ok((write_package_edit(stencil, BTreeMap::from([(MASTERS.to_string(), xml.into_bytes())]), &[])?, name))
}

/// Remove master `id` with its part and the pictures nothing else uses.
pub fn delete_master(stencil: &Package, id: &str) -> Result<Vec<u8>> {
    let (mut xml, entries) = list(stencil)?;
    let entry = find(&entries, id)?;
    let part = part_of(stencil, &entry.rel)?;
    let rels = rels_of(&part);
    let used: Vec<String> = if stencil.contains(&rels) { stencil.relationships(&part)?.into_values().map(|r| r.target).collect() } else { Vec::new() };
    xml.replace_range(entry.span.clone(), "");

    let mut extras = BTreeMap::new();
    let rel = entry.rel.clone();
    extras.insert(MASTERS_RELS.to_string(), without(stencil.text(MASTERS_RELS)?, |n| n.attribute("Id") == Some(rel.as_str()))?.into_bytes());
    let name = format!("/{part}");
    extras.insert(CONTENT_TYPES.to_string(), without(stencil.text(CONTENT_TYPES)?, |n| n.attribute("PartName") == Some(name.as_str()))?.into_bytes());
    extras.insert(MASTERS.to_string(), xml.into_bytes());

    let mut remove = vec![part.clone(), rels.clone()];
    // pictures and objects of this master that no other part points at
    for target in used.into_iter().filter(|t| t.starts_with("visio/media/") || t.starts_with("visio/embeddings/")) {
        let file = target.rsplit('/').next().unwrap_or("").to_string();
        let elsewhere = stencil
            .names()
            .filter(|n| n.ends_with(".rels") && *n != rels)
            .any(|n| stencil.text(n).is_ok_and(|text| text.contains(&format!("{file}'")) || text.contains(&format!("{file}\""))));
        if !elsewhere {
            remove.push(target);
        }
    }
    write_package_edit(stencil, extras, &remove)
}

/// A copy of master `id` behind it, under a free name. Returns the new bytes, the copy's ID and its name.
pub fn duplicate_master(stencil: &Package, id: &str) -> Result<(Vec<u8>, String, String)> {
    let (mut xml, entries) = list(stencil)?;
    let entry = find(&entries, id)?;
    let part = part_of(stencil, &entry.rel)?;
    let element = xml[entry.span.clone()].to_string();
    let document = roxmltree::Document::parse(&xml).map_err(|e| Error(e.to_string()))?;
    let own = document.root_element().children().find(|n| n.attribute("ID") == Some(id));
    let name = own.and_then(|n| n.attribute("Name").or_else(|| n.attribute("NameU"))).unwrap_or("Master").to_string();
    // masters and their shortcuts share one run of IDs
    let new_id = document.root_element().children().filter_map(|n| n.attribute("ID").and_then(|v| v.parse::<u64>().ok())).max().unwrap_or(1) + 1;
    drop(document);
    let name = free_name(stencil, &name)?;

    let number = (1..).find(|n| !stencil.contains(&format!("visio/masters/master{n}.xml"))).unwrap_or(1);
    let new_part = format!("visio/masters/master{number}.xml");
    let rel = (1..).map(|n| format!("rId{n}")).find(|r| !entries.iter().any(|e| &e.rel == r) && !stencil.text(MASTERS_RELS).is_ok_and(|t| t.contains(&format!("'{r}'")) || t.contains(&format!("\"{r}\"")))).unwrap_or_default();

    let mut copy = with_attr(&element, "ID", &new_id.to_string());
    for (attr, value) in [("Name", name.clone()), ("NameU", name.clone()), ("IsCustomName", "1".to_string()), ("IsCustomNameU", "1".to_string())] {
        copy = with_attr(&copy, attr, &value);
    }
    copy = with_attr(&copy, "UniqueID", &unique_id(&format!("{new_id}\n{name}\n{element}")));
    copy = with_attr(&copy, "BaseID", &unique_id(&format!("base\n{new_id}\n{name}\n{element}")));
    // the copy's Rel leads to its own part
    let old_rel = [format!("r:id='{}'", entry.rel), format!("r:id=\"{}\"", entry.rel)];
    let found = old_rel.iter().find(|o| copy.contains(o.as_str())).ok_or_else(|| Error("the master has no relationship".to_string()))?;
    copy = copy.replacen(found.as_str(), &format!("r:id='{rel}'"), 1);
    xml.insert_str(entry.span.end, &copy);

    let mut extras = BTreeMap::new();
    let mut rels_text = stencil.text(MASTERS_RELS)?.to_string();
    let at = rels_text.rfind("</Relationships>").ok_or_else(|| Error("bad masters relationships".to_string()))?;
    rels_text.insert_str(at, &format!("<Relationship Id='{rel}' Type='http://schemas.microsoft.com/visio/2010/relationships/master' Target='master{number}.xml'/>"));
    let mut types = stencil.text(CONTENT_TYPES)?.to_string();
    let at = types.rfind("</Types>").ok_or_else(|| Error("bad [Content_Types].xml".to_string()))?;
    types.insert_str(at, &format!("<Override PartName='/{new_part}' ContentType='application/vnd.ms-visio.master+xml'/>"));
    extras.insert(new_part.clone(), stencil.entry(&part).ok_or_else(|| Error("the master part is missing".to_string()))?.to_vec());
    if let Some(rels) = stencil.entry(&rels_of(&part)) {
        extras.insert(rels_of(&new_part), rels.to_vec());
    }
    extras.insert(MASTERS_RELS.to_string(), rels_text.into_bytes());
    extras.insert(CONTENT_TYPES.to_string(), types.into_bytes());
    extras.insert(MASTERS.to_string(), xml.into_bytes());
    Ok((write_package_edit(stencil, extras, &[])?, new_id.to_string(), name))
}

/// Move master `id` to place `to` (0 = first) among the masters that are shown.
pub fn move_master(stencil: &Package, id: &str, to: usize) -> Result<Vec<u8>> {
    let (mut xml, all) = list(stencil)?;
    let entry = find(&all, id)?;
    let element = xml[entry.span.clone()].to_string();
    xml.replace_range(entry.span.clone(), "");
    let rest = entries(&xml)?;
    let shown: Vec<&Entry> = rest.iter().filter(|e| !e.hidden).collect();
    let at = match shown.get(to) {
        Some(next) => next.span.start,
        None => shown.last().map(|last| last.span.end).ok_or_else(|| Error("there is nothing to move it among".to_string()))?,
    };
    xml.insert_str(at, &element);
    write_package_edit(stencil, BTreeMap::from([(MASTERS.to_string(), xml.into_bytes())]), &[])
}
