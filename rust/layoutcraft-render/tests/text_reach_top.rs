//! Visio's picture of a text-only shape reaches one natural line height above the first baseline, which for large, tightly spaced
//! titles is far above the box (measured on PNG exports; posters were cut 1-2 % short at the top).
use std::io::{Cursor, Write};

use layoutcraft_render::{scene_from_document, to_svg};
use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

/// The top of the picture of a 120 pt, top-aligned Segoe UI title with line spacing 0.7 in a box whose top is 3 in below the page's top.
fn picture_top() -> f64 {
    let shape = "<Shape ID='1' Type='Shape'><Cell N='PinX' V='4'/><Cell N='PinY' V='5'/><Cell N='Width' V='6'/><Cell N='Height' V='4'/><Cell N='LocPinX' V='3'/><Cell N='LocPinY' V='2'/><Cell N='VerticalAlign' V='0'/><Cell N='LinePattern' V='0'/><Cell N='FillPattern' V='0'/><Section N='Character'><Row IX='0'><Cell N='Font' V='Segoe UI'/><Cell N='Size' V='1.6667'/></Row></Section><Section N='Paragraph'><Row IX='0'><Cell N='SpLine' V='-0.7'/></Row></Section><Text><cp IX='0'/><pp IX='0'/>Title</Text></Shape>";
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
        put("visio/_rels/document.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/pages' Target='pages/pages.xml'/></Relationships>"));
        put("visio/pages/pages.xml", &format!("<?xml version='1.0'?><Pages {NS}><Page ID='0' NameU='P'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='10'/></PageSheet><Rel r:id='rId1'/></Page></Pages>"));
        put("visio/pages/_rels/pages.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/page' Target='page1.xml'/></Relationships>"));
        put("visio/pages/page1.xml", &format!("<?xml version='1.0'?><PageContents {NS}><Shapes>{shape}</Shapes></PageContents>"));
        zip.finish().unwrap();
    }
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).expect("imports");
    let svg = to_svg(&scene_from_document(&document, 0).unwrap());
    svg.split("viewBox=\"").nth(1).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap()
}

#[test]
fn a_tight_title_makes_the_picture_reach_well_above_its_box() {
    let (box_top, em) = (3.0 * 96.0, 160.0);
    assert!(picture_top() < box_top - 0.5 * em, "{}", picture_top());
}
