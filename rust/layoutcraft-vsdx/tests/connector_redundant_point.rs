//! A connector whose stored path is a straight line with a redundant point halfway, and whose BeginX/EndX are stale, is drawn along the stored
//! path as Visio draws it (apache-poi github260: a kinked connector became straight).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

/// (from x, to x, number of bends) of a connector whose stored path runs straight up from (2, 5) to (2, 6) through its middle, while EndX says 3.
fn drawn() -> (f64, f64, usize) {
    let shape = "<Shape ID='1' NameU='Dynamic connector' Type='Shape'><Cell N='PinX' V='2'/><Cell N='PinY' V='5'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0'/><Cell N='LocPinY' V='0'/><Cell N='BeginX' V='2'/><Cell N='BeginY' V='5'/><Cell N='EndX' V='3'/><Cell N='EndY' V='6'/><Cell N='ObjType' V='2'/><Section N='Geometry' IX='0'><Cell N='NoFill' V='1'/><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='0'/><Cell N='Y' V='0.5'/></Row><Row T='LineTo' IX='3'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row></Section></Shape>";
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
    let connector = serde_json::to_value(&document.pages[0].connectors[0]).unwrap();
    let x = |end: &str| connector[end]["point"]["x"].as_f64().expect("a point");
    (x("from"), x("to"), connector["waypoints"].as_array().map_or(0, Vec::len))
}

#[test]
fn a_straight_stored_path_with_a_redundant_point_is_drawn_straight() {
    let (from, to, bends) = drawn();
    assert!((from - to).abs() < 1.0, "along the stored vertical path, not to the stale EndX: {from} -> {to}");
    assert_eq!(bends, 0, "the redundant point is no bend");
}
