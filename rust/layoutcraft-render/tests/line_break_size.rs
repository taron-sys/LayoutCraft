//! A line is as high as its largest character, the line break that ends it included (measured in Visio with TEXTHEIGHT: a poster
//! title whose second line ends in a large break sat on top of the first).
use std::io::{Cursor, Write};

use layoutcraft_render::{scene_from_document, to_svg};
use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

/// The baselines of a two-line, top-aligned text with line spacing 1 whose second line ends in a break of the given size (inches).
fn baselines(last_break: f64) -> Vec<f64> {
    let row = |ix: u8, size: f64| format!("<Row IX='{ix}'><Cell N='Size' V='{size}'/></Row>");
    let shape = format!("<Shape ID='1' Type='Shape'><Cell N='PinX' V='4'/><Cell N='PinY' V='5'/><Cell N='Width' V='6'/><Cell N='Height' V='4'/><Cell N='LocPinX' V='3'/><Cell N='LocPinY' V='2'/><Cell N='VerticalAlign' V='0'/><Section N='Character'>{}{}</Section><Section N='Paragraph'><Row IX='0'><Cell N='SpLine' V='-1'/></Row></Section><Text><cp IX='0'/><pp IX='0'/>first\nsecond<cp IX='1'/>\n</Text></Shape>", row(0, 0.2), row(1, last_break));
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
    svg.split("<text ").skip(1).map(|part| part.split(" y=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap()).collect()
}

#[test]
fn a_larger_line_break_makes_its_line_higher() {
    let (plain, raised) = (baselines(0.2), baselines(0.6));
    assert_eq!((plain.len(), raised.len()), (2, 2));
    assert!(raised[1] - raised[0] > 2.0 * (plain[1] - plain[0]), "{plain:?} {raised:?}");
}
