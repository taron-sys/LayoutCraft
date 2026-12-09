//! A picture that a shape inherits from its master is named by a relationship of the master's part. The page numbers its own
//! relationships independently, so the same id there is another picture (a converted `.vsd` gives every part `rId1`).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const MAIN: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn rels(kind: &str, target: &str) -> String {
    format!("<?xml version='1.0'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='{kind}' Target='{target}'/></Relationships>")
}

#[test]
fn a_masters_picture_is_not_taken_from_the_page_under_the_same_id() {
    let image = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
    let cells = "<Cell N='PinY' V='4'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/>";
    let picture = "<ForeignData ForeignType='Bitmap' CompressionType='PNG'><Rel r:id='rId1'/></ForeignData>";
    let parts = [
        ("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>".to_string()),
        ("_rels/.rels", "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'/>".to_string()),
        ("visio/document.xml", format!("<VisioDocument {MAIN}/>")),
        ("visio/_rels/document.xml.rels", "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/><Relationship Id='rId2' Type='http://schemas.microsoft.com/visio/2010/relationships/masters' Target='masters/masters.xml'/></Relationships>".to_string()),
        ("visio/masters/masters.xml", format!("<Masters {MAIN}><Master ID='2' NameU='Server'><Rel r:id='rId1'/></Master></Masters>")),
        ("visio/masters/_rels/masters.xml.rels", rels("http://schemas.microsoft.com/visio/2010/relationships/master", "master1.xml")),
        ("visio/masters/master1.xml", format!("<MasterContents {MAIN}><Shapes><Shape ID='5' Type='Foreign'><Cell N='PinX' V='1'/>{cells}{picture}</Shape></Shapes></MasterContents>")),
        ("visio/masters/_rels/master1.xml.rels", rels(image, "../media/master.png")),
        ("visio/pages/pages.xml", format!("<Pages {MAIN}><Page ID='0' NameU='Page-1'><PageSheet><Cell N='PageWidth' V='8.5'/><Cell N='PageHeight' V='11'/></PageSheet><Rel r:id='rId1'/></Page></Pages>")),
        ("visio/pages/_rels/pages.xml.rels", rels("http://schemas.microsoft.com/visio/2010/relationships/page", "page1.xml")),
        ("visio/pages/page1.xml", format!("<PageContents {MAIN}><Shapes><Shape ID='1' Type='Foreign' Master='2' MasterShape='5'><Cell N='PinX' V='2'/>{cells}</Shape><Shape ID='2' Type='Foreign'><Cell N='PinX' V='5'/>{cells}{picture}</Shape></Shapes></PageContents>")),
        ("visio/pages/_rels/page1.xml.rels", rels(image, "../media/page.png")),
        ("visio/media/master.png", "the master's".to_string()),
        ("visio/media/page.png", "the page's".to_string()),
    ];
    let mut buffer = Vec::new();
    let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
    for (name, body) in &parts {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).unwrap();
    let part = |id: &str| {
        let shape = document.pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).expect("the shape");
        let media = shape.image.as_ref().expect("a picture").media_id.clone().expect("media");
        document.media[&media].part.clone()
    };
    assert_eq!(part("1").as_deref(), Some("visio/media/master.png"), "the instance shows its master's picture");
    assert_eq!(part("2").as_deref(), Some("visio/media/page.png"));
}
