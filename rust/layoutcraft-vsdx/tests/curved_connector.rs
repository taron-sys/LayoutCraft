//! A connector Visio draws curved (`ConLineRouteExt` 2) stores its curve as a `NURBSTo` row; the page shows that curve, not an elbow route of ours.
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

fn document(route_ext: u32) -> layoutcraft_model::Document {
    let page = format!(
        "<?xml version='1.0'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes>\
<Shape ID='1' NameU='Dynamic connector.1' Name='Dynamic connector.1' Type='Shape'>\
<Cell N='PinX' V='3'/><Cell N='PinY' V='4'/><Cell N='Width' V='4'/><Cell N='Height' V='-2'/>\
<Cell N='LocPinX' V='0'/><Cell N='LocPinY' V='0'/><Cell N='ObjType' V='2'/>\
<Cell N='BeginX' V='1'/><Cell N='BeginY' V='5'/><Cell N='EndX' V='5'/><Cell N='EndY' V='3'/>\
<Cell N='ShapeRouteStyle' V='1'/><Cell N='ConLineRouteExt' V='{route_ext}'/>\
<Section N='Geometry' IX='0'>\
<Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row>\
<Row T='NURBSTo' IX='2'><Cell N='X' V='4'/><Cell N='Y' V='-2'/><Cell N='A' V='1.2'/><Cell N='B' V='1'/><Cell N='C' V='0'/><Cell N='D' V='1'/>\
<Cell N='E' V='NURBS(2.5, 3, 1, 1, 0,0,0,1, 4,0,0,1, 4,-1,0,1)' F='NURBS(2.5,3,1,1,0,0,0,1,4,0,0,1,4,-1,0,1)'/></Row>\
</Section></Shape></Shapes></PageContents>"
    );
    let mut buffer = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
        let options = SimpleFileOptions::default();
        let mut put = |name: &str, body: &str| {
            zip.start_file(name, options).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        };
        put("[Content_Types].xml", "<?xml version='1.0'?><Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>");
        put("_rels/.rels", "<?xml version='1.0'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'/>");
        put("visio/document.xml", "<?xml version='1.0'?><VisioDocument xmlns='http://schemas.microsoft.com/office/visio/2012/main'/>");
        put("visio/_rels/document.xml.rels", "<?xml version='1.0'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/></Relationships>");
        put("visio/pages/pages.xml", "<?xml version='1.0'?><Pages xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'><Page ID='1' NameU='Page-1'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet><Rel r:id='rId1'/></Page></Pages>");
        put("visio/pages/_rels/pages.xml.rels", "<?xml version='1.0'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/page' Target='page1.xml'/></Relationships>");
        put("visio/pages/page1.xml", &page);
        zip.finish().unwrap();
    }
    import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).unwrap()
}

#[test]
fn a_stored_curve_is_the_path_of_a_connector_marked_curved() {
    let curved = document(2);
    let connector = &curved.pages[0].connectors[0];
    assert_eq!(connector.route, "straight", "no route of ours over the stored curve");
    let hop = connector.hops.first().expect("the stored curve");
    assert!(hop.via.len() > 4, "the curve is sampled, not one segment");
    // a curve bends away from the straight line between its ends
    let (a, b) = (hop.from, hop.to);
    let away = hop.via.iter().map(|p| ((b[0] - a[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (b[1] - a[1])).abs() / (b[0] - a[0]).hypot(b[1] - a[1])).fold(0.0, f64::max);
    assert!(away > 5.0, "{away}");
    // the same geometry on a connector not marked curved gets no stored curve
    assert!(document(0).pages[0].connectors[0].hops.is_empty());
}
