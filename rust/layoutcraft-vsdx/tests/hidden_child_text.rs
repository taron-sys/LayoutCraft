//! A nested shape without a master that hides its text shows none (docs/04).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

#[test]
fn a_plain_group_member_with_hide_text_shows_no_label() {
    let main = "http://schemas.microsoft.com/office/visio/2012/main";
    let rel = "http://schemas.openxmlformats.org/package/2006/relationships";
    let link = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let member = |id: u32, x: f64, hide: u32| {
        format!("<Shape ID='{id}' Type='Shape'><Cell N='PinX' V='{x}'/><Cell N='PinY' V='0.5'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.5'/>\
<Cell N='HideText' V='{hide}'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row></Section><Text>label{id}</Text></Shape>")
    };
    let page = format!("<PageContents xmlns='{main}'><Shapes><Shape ID='1' Type='Group'><Cell N='PinX' V='3'/><Cell N='PinY' V='3'/><Cell N='Width' V='3'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='1.5'/><Cell N='LocPinY' V='0.5'/><Shapes>{}{}</Shapes></Shape></Shapes></PageContents>", member(2, 0.5, 1), member(3, 2.5, 0));
    let parts = [
        ("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>".to_string()),
        ("_rels/.rels", format!("<Relationships xmlns='{rel}'/>")),
        ("visio/document.xml", format!("<VisioDocument xmlns='{main}'/>")),
        ("visio/_rels/document.xml.rels", format!("<Relationships xmlns='{rel}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/></Relationships>")),
        ("visio/pages/pages.xml", format!("<Pages xmlns='{main}' xmlns:r='{link}'><Page ID='1' NameU='Page-1'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet><Rel r:id='rId1'/></Page></Pages>")),
        ("visio/pages/_rels/pages.xml.rels", format!("<Relationships xmlns='{rel}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/page' Target='page1.xml'/></Relationships>")),
        ("visio/pages/page1.xml", page),
    ];
    let mut buffer = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
        for (name, body) in parts {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).unwrap();
    let text = serde_json::to_string(&document.pages[0]).unwrap();
    assert!(!text.contains("label2"), "the hidden one");
    assert!(text.contains("label3"), "its neighbour");
}
