//! `HideText` hides a page shape's own text also when the shape has no master (docs/04).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

fn label(hide: &str) -> String {
    let main = "http://schemas.microsoft.com/office/visio/2012/main";
    let rel = "http://schemas.openxmlformats.org/package/2006/relationships";
    let link = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let parts = [
        ("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>".to_string()),
        ("_rels/.rels", format!("<Relationships xmlns='{rel}'/>")),
        ("visio/document.xml", format!("<VisioDocument xmlns='{main}'/>")),
        ("visio/_rels/document.xml.rels", format!("<Relationships xmlns='{rel}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/></Relationships>")),
        ("visio/pages/pages.xml", format!("<Pages xmlns='{main}' xmlns:r='{link}'><Page ID='1' NameU='Page-1'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet><Rel r:id='rId1'/></Page></Pages>")),
        ("visio/pages/_rels/pages.xml.rels", format!("<Relationships xmlns='{rel}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/page' Target='page1.xml'/></Relationships>")),
        ("visio/pages/page1.xml", format!("<PageContents xmlns='{main}'><Shapes><Shape ID='1' Type='Shape'><Cell N='PinX' V='3'/><Cell N='PinY' V='3'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/>\
<Cell N='HideText' V='{hide}'/><Text>Caption</Text></Shape></Shapes></PageContents>")),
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
    document.pages[0].shapes[0].label.clone()
}

#[test]
fn hide_text_hides_the_text_of_a_shape_without_a_master() {
    assert_eq!(label("0").trim(), "Caption");
    assert!(label("1").is_empty());
}
