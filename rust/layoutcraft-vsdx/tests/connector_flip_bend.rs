//! A connector's bend points are in its own frame: with `FlipX` (it runs from right to left) a bend near the begin point stays near the begin
//! point. We read the bend without the flip, which put it near the other end (the "slanty end" connectors of a UML drawing).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

/// (begin x, bend x, end x) in pixels of a connector from (begin, 5) to (end, 5.5) inches that bends one inch after its begin point.
fn xs(begin: f64, end: f64) -> (f64, f64, f64) {
    let width = (end - begin).abs();
    let flip = u8::from(begin > end);
    let shape = format!(
        "<Shape ID='1' NameU='Dynamic connector' Type='Shape'><Cell N='PinX' V='{}'/><Cell N='PinY' V='5.25'/><Cell N='Width' V='{width}'/><Cell N='Height' V='0.5'/><Cell N='LocPinX' V='{}'/><Cell N='LocPinY' V='0.25'/><Cell N='FlipX' V='{flip}'/><Cell N='BeginX' V='{begin}'/><Cell N='BeginY' V='5'/><Cell N='EndX' V='{end}'/><Cell N='EndY' V='5.5'/><Cell N='ObjType' V='2'/><Section N='Geometry' IX='0'><Cell N='NoFill' V='1'/><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='3'><Cell N='X' V='{width}'/><Cell N='Y' V='0.5'/></Row></Section></Shape>",
        (begin + end) / 2.0,
        width / 2.0
    );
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
    let bend = connector["waypoints"][0]["x"].as_f64().expect("one bend");
    (begin * 96.0, bend, end * 96.0)
}

#[test]
fn a_flipped_connector_keeps_its_bend_next_to_the_begin_point() {
    for (from, to) in [(2.0, 5.0), (5.0, 2.0)] {
        let (begin, bend, end) = xs(from, to);
        assert!((bend - begin).abs() < (bend - end).abs(), "from {from} to {to}: the bend {bend} is nearer {begin} than {end}");
    }
}
