//! A list row (database attribute) gets a band in its `User.BackFillColor`. When the row fills nothing itself and that colour is
//! only its own fill colour (a list that gives no row colour), there is no band: the list shows behind the row (docs/04).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

/// The fill colours painted for a blue row whose geometry has `NoFill`, with `band` as its `User.BackFillColor`.
fn fills(band: &str) -> String {
    let page = format!(
        "<?xml version='1.0'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes>\
<Shape ID='1' NameU='Attribute' Type='Shape'>\
<Cell N='PinX' V='3'/><Cell N='PinY' V='3'/><Cell N='Width' V='4'/><Cell N='Height' V='1'/>\
<Cell N='LocPinX' V='2'/><Cell N='LocPinY' V='0.5'/><Cell N='FillForegnd' V='#1ba1e2'/><Cell N='FillPattern' V='1'/>\
<Section N='User'><Row N='AttributeName'><Cell N='Value' V='Name'/></Row><Row N='BackFillColor'><Cell N='Value' V='{band}'/></Row></Section>\
<Section N='Geometry' IX='0'><Cell N='NoFill' V='1'/><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='4'/><Cell N='Y' V='0'/></Row>\
<Row T='LineTo' IX='3'><Cell N='X' V='4'/><Cell N='Y' V='1'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row></Section>\
</Shape></Shapes></PageContents>"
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
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).unwrap();
    let shape = &document.pages[0].shapes[0];
    serde_json::to_string(shape).unwrap()
}

#[test]
fn a_row_without_a_row_colour_paints_no_band() {
    let own = fills("#1ba1e2");
    assert!(!own.contains("\"fill\":\"#1ba1e2\",\"fillOpacity\":1.0,\"stroke\":\"none\""), "{own}");
    let grey = fills("#f2f2f2");
    assert!(grey.contains("#f2f2f2"), "a row colour of its own is painted: {grey}");
}
