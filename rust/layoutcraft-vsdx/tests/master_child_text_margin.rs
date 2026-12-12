//! A master child that states no text margin of its own takes the one of its text style: the pin labels of the TTL to MECL stencils
//! ("AIN (5)", left aligned in boxes whose TextStyle is Normal, 4 pt margins) start a margin inside the box in Visio, ours started at its edge.
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn frame(pin: f64, size: f64) -> String {
    format!("<Cell N='PinX' V='{pin}'/><Cell N='PinY' V='{pin}'/><Cell N='Width' V='{size}'/><Cell N='Height' V='{size}'/><Cell N='LocPinX' V='{}'/><Cell N='LocPinY' V='{}'/>", size / 2.0, size / 2.0)
}

/// The x (pixels) of the text "Pin label" of a master child whose text style (ID 3) has the given left margin in inches.
fn text_x(style_margin: f64) -> f64 {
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
            &format!("<?xml version='1.0'?><VisioDocument {NS}><StyleSheets><StyleSheet ID='3' NameU='Normal' Name='Normal'><Cell N='LeftMargin' V='{style_margin}'/><Cell N='RightMargin' V='0'/></StyleSheet></StyleSheets></VisioDocument>"),
        );
        put(
            "visio/_rels/document.xml.rels",
            &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/pages' Target='pages/pages.xml'/><Relationship Id='rId2' Type='{visio}/masters' Target='masters/masters.xml'/></Relationships>"),
        );
        put("visio/masters/masters.xml", &format!("<?xml version='1.0'?><Masters {NS}><Master ID='1' NameU='Unit' Name='Unit'><Rel r:id='rId1'/></Master></Masters>"));
        put("visio/masters/_rels/masters.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/master' Target='master1.xml'/></Relationships>"));
        let child = format!(
            "<Shape ID='6' Type='Shape' TextStyle='3'>{}<Section N='Paragraph'><Row IX='0'><Cell N='HorzAlign' V='0'/></Row></Section><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row></Section><Text>Pin label</Text></Shape>",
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
    document.pages[0].shapes.iter().flat_map(|shape| shape.sub_texts.iter()).find(|text| text.text == "Pin label").expect("the child's text is drawn").x
}

#[test]
fn a_master_child_without_a_margin_of_its_own_starts_its_text_a_style_margin_inside() {
    let flush = text_x(0.0);
    let inset = text_x(0.25);
    assert!((inset - flush - 0.25 * 96.0).abs() < 1.0, "a 0.25 in style margin moves the text 24 px: {flush} -> {inset}");
}
