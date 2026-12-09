//! A group that draws its own outline keeps the members that are instances of a master of their own (a data graphic callout
//! inside a seat of a poker table: Visio draws it, with its text, next to the seat). Only the master's own sub-shapes are
//! not drawn again on top of the body.
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const MAIN: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn rels(kind: &str, target: &str) -> String {
    format!("<?xml version='1.0'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='{kind}' Target='{target}'/></Relationships>")
}

fn rectangle(w: f64, h: f64) -> String {
    format!(
        "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='{w}'/><Cell N='Y' V='0'/></Row>\
         <Row T='LineTo' IX='3'><Cell N='X' V='{w}'/><Cell N='Y' V='{h}'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='{h}'/></Row><Row T='LineTo' IX='5'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row></Section>"
    )
}

#[test]
fn a_member_that_is_an_instance_of_its_own_master_is_drawn_in_a_group_with_a_body() {
    let master = format!("<MasterContents {MAIN}><Shapes><Shape ID='5' Type='Shape'><Cell N='PinX' V='1'/><Cell N='PinY' V='0.5'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='0.5'/>{}</Shape></Shapes></MasterContents>", rectangle(2.0, 1.0));
    // the group has a body of its own (drawn behind its members) and holds one member of a master and one plain shape
    let group = format!(
        "<Shape ID='1' Type='Group'><Cell N='PinX' V='4'/><Cell N='PinY' V='4'/><Cell N='Width' V='2'/><Cell N='Height' V='2'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='1'/><Cell N='DisplayMode' V='1'/>{}\
         <Shapes><Shape ID='2' Type='Shape' Master='2' MasterShape='5'><Cell N='PinX' V='-3'/><Cell N='PinY' V='1'/></Shape>\
         <Shape ID='3' Type='Shape'><Cell N='PinX' V='1'/><Cell N='PinY' V='1'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.5'/>{}</Shape></Shapes></Shape>",
        rectangle(2.0, 2.0),
        rectangle(1.0, 1.0)
    );
    let parts = [
        ("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>".to_string()),
        ("_rels/.rels", "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'/>".to_string()),
        ("visio/document.xml", format!("<VisioDocument {MAIN}/>")),
        ("visio/_rels/document.xml.rels", "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/><Relationship Id='rId2' Type='http://schemas.microsoft.com/visio/2010/relationships/masters' Target='masters/masters.xml'/></Relationships>".to_string()),
        ("visio/masters/masters.xml", format!("<Masters {MAIN}><Master ID='2' NameU='Callout'><Rel r:id='rId1'/></Master></Masters>")),
        ("visio/masters/_rels/masters.xml.rels", rels("http://schemas.microsoft.com/visio/2010/relationships/master", "master1.xml")),
        ("visio/masters/master1.xml", master),
        ("visio/pages/pages.xml", format!("<Pages {MAIN}><Page ID='0' NameU='Page-1'><PageSheet><Cell N='PageWidth' V='8.5'/><Cell N='PageHeight' V='11'/></PageSheet><Rel r:id='rId1'/></Page></Pages>")),
        ("visio/pages/_rels/pages.xml.rels", rels("http://schemas.microsoft.com/visio/2010/relationships/page", "page1.xml")),
        ("visio/pages/page1.xml", format!("<PageContents {MAIN}><Shapes>{group}</Shapes></PageContents>")),
    ];
    let mut buffer = Vec::new();
    let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
    for (name, body) in &parts {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).unwrap();
    let ids: Vec<Option<&str>> = document.pages[0].shapes.iter().map(|shape| shape.visio_id.as_deref()).collect();
    assert!(ids.contains(&Some("3")), "the plain member is drawn: {ids:?}");
    assert!(ids.contains(&Some("2")), "the instance of a master of its own is drawn too: {ids:?}");
}
