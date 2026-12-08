//! A turned 1-D line stays turned: its stored path is in the shape's own frame (docs/04).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

#[test]
fn a_vertical_line_made_by_turning_stays_vertical() {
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
        ("visio/pages/page1.xml", format!("<PageContents xmlns='{main}'><Shapes><Shape ID='1' Type='Shape'><Cell N='PinX' V='3'/><Cell N='PinY' V='3'/><Cell N='Width' V='2'/><Cell N='Height' V='0'/>\
<Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='0'/><Cell N='Angle' V='1.5707963267948966'/><Cell N='BeginX' V='3'/><Cell N='BeginY' V='2'/><Cell N='EndX' V='3'/><Cell N='EndY' V='4'/><Cell N='ObjType' V='2'/>\
<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2'/><Cell N='Y' V='0'/></Row></Section></Shape></Shapes></PageContents>")),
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
    let line = &document.pages[0].connectors[0];
    let at = |end: &layoutcraft_model::Endpoint, axis: &str| end.point.as_ref().and_then(|point| point[axis].as_f64()).unwrap();
    assert!((at(&line.from, "x") - at(&line.to, "x")).abs() < 0.5);
    assert!((at(&line.from, "y") - at(&line.to, "y")).abs() > 100.0);
}
