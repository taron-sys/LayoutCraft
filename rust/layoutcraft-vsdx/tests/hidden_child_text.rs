//! The first child of the actor boxes of the GIT sequence diagrams has geometry that is hidden (NoShow, unless the subject is a multi-subject) and
//! the text "Sheet"; the box that follows it is drawn over that text, and Visio's picture does not show it (ours drew it over the box's own
//! label). The text of a child with hidden geometry that nothing covers is drawn (the "Text" of a chart curve), and so is the text of a child
//! with visible geometry (the labels of a 3-D matrix lie under later faces and Visio shows them).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn rect(id: u32, no_show: u8, text: &str) -> String {
    rect_filled(id, no_show, text, "#ff0000")
}

fn rect_filled(id: u32, no_show: u8, text: &str, fill: &str) -> String {
    let body = if text.is_empty() { String::new() } else { format!("<Text>{text}</Text>") };
    format!(
        "<Shape ID='{id}' Type='Shape'><Cell N='PinX' V='1'/><Cell N='PinY' V='1'/><Cell N='Width' V='2'/><Cell N='Height' V='2'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='1'/>\
<Cell N='FillForegnd' V='{fill}'/><Cell N='FillPattern' V='1'/><Cell N='LinePattern' V='0'/>\
<Section N='Geometry' IX='0'><Cell N='NoShow' V='{no_show}'/><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2'/><Cell N='Y' V='0'/></Row>\
<Row T='LineTo' IX='3'><Cell N='X' V='2'/><Cell N='Y' V='2'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='2'/></Row><Row T='LineTo' IX='5'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row></Section>{body}</Shape>"
    )
}

/// A page with one instance of a master group whose children are `children` in drawing order.
fn package(children: &str) -> Package {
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
        put("visio/document.xml", &format!("<?xml version='1.0'?><VisioDocument {NS}/>"));
        put(
            "visio/_rels/document.xml.rels",
            &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/pages' Target='pages/pages.xml'/><Relationship Id='rId2' Type='{visio}/masters' Target='masters/masters.xml'/></Relationships>"),
        );
        put("visio/masters/masters.xml", &format!("<?xml version='1.0'?><Masters {NS}><Master ID='1' NameU='Actor' Name='Actor'><Rel r:id='rId1'/></Master></Masters>"));
        put("visio/masters/_rels/masters.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/master' Target='master1.xml'/></Relationships>"));
        put(
            "visio/masters/master1.xml",
            &format!("<?xml version='1.0'?><MasterContents {NS}><Shapes><Shape ID='5' Type='Group'><Cell N='PinX' V='1'/><Cell N='PinY' V='1'/><Cell N='Width' V='2'/><Cell N='Height' V='2'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='1'/><Shapes>{children}</Shapes></Shape></Shapes></MasterContents>"),
        );
        put(
            "visio/pages/pages.xml",
            &format!("<?xml version='1.0'?><Pages {NS}><Page ID='0' NameU='P'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet><Rel r:id='rId1'/></Page></Pages>"),
        );
        put("visio/pages/_rels/pages.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/page' Target='page1.xml'/></Relationships>"));
        put(
            "visio/pages/page1.xml",
            &format!("<?xml version='1.0'?><PageContents {NS}><Shapes><Shape ID='1' Type='Group' Master='1'><Cell N='PinX' V='4'/><Cell N='PinY' V='3'/><Cell N='Width' V='2'/><Cell N='Height' V='2'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='1'/></Shape></Shapes></PageContents>"),
        );
        zip.finish().unwrap();
    }
    Package::from_reader(Cursor::new(buffer)).unwrap()
}

fn texts_of(children: &str) -> Vec<String> {
    let document = import_document(&package(children)).expect("imports");
    document.pages[0].shapes.iter().flat_map(|shape| shape.sub_texts.iter().map(|text| text.text.clone())).collect()
}

fn shown(children: &str) -> bool {
    texts_of(children).iter().any(|text| text == "Sheet")
}

#[test]
fn hidden_geometry_loses_its_text_only_when_a_later_child_covers_it() {
    let cover = rect_filled(7, 0, "", "#f0f0f0");
    assert!(!shown(&format!("{}{}", rect(6, 1, "Sheet"), cover)), "hidden geometry under a later box: the text is not drawn");
    assert!(shown(&rect(6, 1, "Sheet")), "hidden geometry that nothing covers: the text is drawn");
    assert!(shown(&format!("{}{}", rect(6, 0, "Sheet"), cover)), "visible geometry under a later box: the text is drawn");
    assert!(shown(&format!("{}{}", cover, rect(6, 1, "Sheet"))), "hidden geometry over the box: the text is drawn");
}
