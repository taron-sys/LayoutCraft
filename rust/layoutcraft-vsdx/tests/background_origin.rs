//! A background page and the page showing it share one origin, the lower left corner. When their heights differ, a shape at the
//! same height above that corner sits at the same place on both (an Azure diagram on a 1.5 inch page over a frame of 8 inches).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const MAIN: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn square(id: u32) -> String {
    format!("<Shape ID='{id}' Type='Shape'><Cell N='PinX' V='2'/><Cell N='PinY' V='1'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.5'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='3'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row></Section></Shape>")
}

#[test]
fn a_background_taller_than_its_page_is_flipped_from_the_pages_top_edge() {
    let rel = "http://schemas.microsoft.com/visio/2010/relationships/page";
    let mut buffer = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
        let mut put = |name: &str, body: String| {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        };
        put("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>".to_string());
        put("_rels/.rels", "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'/>".to_string());
        put("visio/document.xml", format!("<VisioDocument {MAIN}/>"));
        put("visio/_rels/document.xml.rels", "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/></Relationships>".to_string());
        put("visio/pages/pages.xml", format!("<Pages {MAIN}><Page ID='0' NameU='Back' Background='1'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='8'/></PageSheet><Rel r:id='rId1'/></Page><Page ID='1' NameU='Front' BackPage='0'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='2'/></PageSheet><Rel r:id='rId2'/></Page></Pages>"));
        put("visio/pages/_rels/pages.xml.rels", format!("<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='{rel}' Target='page1.xml'/><Relationship Id='rId2' Type='{rel}' Target='page2.xml'/></Relationships>"));
        put("visio/pages/page1.xml", format!("<PageContents {MAIN}><Shapes>{}</Shapes></PageContents>", square(5)));
        put("visio/pages/page2.xml", format!("<PageContents {MAIN}><Shapes>{}</Shapes></PageContents>", square(6)));
        zip.finish().unwrap();
    }
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).unwrap();
    let shapes = &document.pages[0].shapes;
    let y = |id: &str| shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).expect("the shape").y;
    assert!((y("5") - y("6")).abs() < 1e-6, "one inch above the lower left corner on both pages: {} against {}", y("5"), y("6"));
}
