//! A master child with an outer shadow of its own (ShapeShdwType 1, the box of a TOGAF component) casts a flat copy of itself moved by its
//! own offset cells; Visio draws it, we drew none.
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn frame(pin: f64, size: f64) -> String {
    format!("<Cell N='PinX' V='{pin}'/><Cell N='PinY' V='{pin}'/><Cell N='Width' V='{size}'/><Cell N='Height' V='{size}'/><Cell N='LocPinX' V='{}'/><Cell N='LocPinY' V='{}'/>", size / 2.0, size / 2.0)
}

/// The parts of the group made from a master whose only child has a shadow of the given offset (inches): (shadow part, fill part) path starts.
fn shadow_parts(offset: f64) -> Vec<(String, Option<String>)> {
    let mut buffer = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
        let options = SimpleFileOptions::default();
        let mut put = |name: &str, body: &str| {
            zip.start_file(name, options).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        };
        let rels = "http://schemas.openxmlformats.org/package/2006/relationships";
        let visio = "http://schemas.microsoft.com/visio/2010/relationships";
        put("[Content_Types].xml", "<?xml version='1.0'?><Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>");
        put("_rels/.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'/>"));
        put(
            "visio/document.xml",
            &format!("<?xml version='1.0'?><VisioDocument {NS}><StyleSheets><StyleSheet ID='3' NameU='Normal' Name='Normal'><Cell N='LeftMargin' V='0'/><Cell N='RightMargin' V='0'/></StyleSheet></StyleSheets></VisioDocument>"),
        );
        put(
            "visio/_rels/document.xml.rels",
            &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/pages' Target='pages/pages.xml'/><Relationship Id='rId2' Type='{visio}/masters' Target='masters/masters.xml'/></Relationships>"),
        );
        put("visio/masters/masters.xml", &format!("<?xml version='1.0'?><Masters {NS}><Master ID='1' NameU='Unit' Name='Unit'><Rel r:id='rId1'/></Master></Masters>"));
        put("visio/masters/_rels/masters.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/master' Target='master1.xml'/></Relationships>"));
        let child = format!(
            "<Shape ID='6' Type='Shape'>{}<Cell N='ShdwPattern' V='1'/><Cell N='ShapeShdwType' V='1'/><Cell N='ShapeShdwOffsetX' V='{offset}'/><Cell N='ShapeShdwOffsetY' V='-{offset}'/><Cell N='ShdwForegnd' V='#bfbfbf'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='3'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row></Section></Shape>",
            frame(1.0, 1.0)
        );
        put(
            "visio/masters/master1.xml",
            &format!("<?xml version='1.0'?><MasterContents {NS}><Shapes><Shape ID='5' Type='Group'>{}<Shapes>{child}</Shapes></Shape></Shapes></MasterContents>", frame(2.0, 4.0)),
        );
        put(
            "visio/pages/pages.xml",
            &format!("<?xml version='1.0'?><Pages {NS}><Page ID='0' NameU='P'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet><Rel r:id='rId1'/></Page></Pages>"),
        );
        put("visio/pages/_rels/pages.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/page' Target='page1.xml'/></Relationships>"));
        put(
            "visio/pages/page1.xml",
            &format!("<?xml version='1.0'?><PageContents {NS}><Shapes><Shape ID='1' Type='Group' Master='1'>{}</Shape></Shapes></PageContents>", frame(4.0, 4.0)),
        );
        zip.finish().unwrap();
    }
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).expect("imports");
    document.pages[0].shapes.iter().flat_map(|shape| shape.parts.iter()).map(|part| (part.d.clone(), part.fill.clone())).collect()
}

/// The first number of a path, its x.
fn start_x(path: &str) -> f64 {
    path.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == ' ').split(|c: char| c == ' ' || c == ',').next().unwrap().parse().unwrap()
}

#[test]
fn a_master_child_with_an_outer_shadow_draws_a_copy_moved_by_its_own_offset() {
    let parts = shadow_parts(0.25);
    let shadow = parts.iter().find(|(_, fill)| fill.as_deref() == Some("#bfbfbf")).expect("the shadow copy is drawn");
    let body = parts.iter().find(|(_, fill)| fill.as_deref() != Some("#bfbfbf")).expect("the child itself is drawn");
    assert!((start_x(&shadow.0) - start_x(&body.0) - 0.25 * 96.0).abs() < 1.0, "moved right by the offset: {} against {}", shadow.0, body.0);
    let none = shadow_parts(0.0);
    assert!(none.iter().any(|(_, fill)| fill.as_deref() == Some("#bfbfbf")), "a zero offset is still a copy underneath");
}
