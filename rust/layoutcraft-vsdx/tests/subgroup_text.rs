//! The text of a master child inside a sub-group sits where the sub-group carries it: the "S" of the actor icon of the GIT sequence diagrams
//! is a child of the circle group of the master, and its pins are in that group's space; ours put it at the bottom-left of the actor box
//! instead of inside the icon.
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn frame(pin: f64, size: f64) -> String {
    format!("<Cell N='PinX' V='{pin}'/><Cell N='PinY' V='{pin}'/><Cell N='Width' V='{size}'/><Cell N='Height' V='{size}'/><Cell N='LocPinX' V='{}'/><Cell N='LocPinY' V='{}'/>", size / 2.0, size / 2.0)
}

/// A page with one instance of a master: a 4 in group holding a 1 in sub-group (pinned at 3, 3) holding the child "S" (pinned at 0.5, 0.5 of the sub-group).
fn package() -> Package {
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
        let child = format!("<Shape ID='7' Type='Shape'>{}<Text>S</Text></Shape>", frame(0.5, 0.2));
        let group = format!("<Shape ID='6' Type='Group'>{}<Shapes>{child}</Shapes></Shape>", frame(3.0, 1.0));
        put(
            "visio/masters/master1.xml",
            &format!("<?xml version='1.0'?><MasterContents {NS}><Shapes><Shape ID='5' Type='Group'>{}<Shapes>{group}</Shapes></Shape></Shapes></MasterContents>", frame(2.0, 4.0)),
        );
        put(
            "visio/pages/pages.xml",
            &format!("<?xml version='1.0'?><Pages {NS}><Page ID='0' NameU='P'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet><Rel r:id='rId1'/></Page></Pages>"),
        );
        put("visio/pages/_rels/pages.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/page' Target='page1.xml'/></Relationships>"));
        put(
            "visio/pages/page1.xml",
            &format!("<?xml version='1.0'?><PageContents {NS}><Shapes><Shape ID='1' Type='Group' Master='1'>{}<Shapes><Shape ID='2' Type='Group' MasterShape='6'><Shapes><Shape ID='3' Type='Shape' MasterShape='7'/></Shapes></Shape></Shapes></Shape></Shapes></PageContents>", frame(4.0, 4.0)),
        );
        zip.finish().unwrap();
    }
    Package::from_reader(Cursor::new(buffer)).unwrap()
}

#[test]
fn the_text_of_a_child_in_a_sub_group_is_placed_by_the_sub_group() {
    let document = import_document(&package()).expect("imports");
    let shape = &document.pages[0].shapes[0];
    let text = shape.sub_texts.iter().find(|text| text.text == "S").expect("the child's text is drawn");
    // the sub-group is 1 in wide at (2.5 .. 3.5, 2.5 .. 3.5) of the 4 in group, the child's pin is its middle: 3.0 in = 288 px from the left,
    // 1.0 in = 96 px from the top; unplaced by the sub-group the block would sit at 0.5 in (48 px)
    let (cx, cy) = (text.x + text.w / 2.0, text.y + text.h / 2.0);
    assert!((cx - 288.0).abs() < 6.0 && (cy - 96.0).abs() < 6.0, "the block is centred at ({cx}, {cy}), expected (288, 96)");
}
