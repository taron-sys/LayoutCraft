//! A page's `VariationStyleIndex` picks the set of variation styles; its colour variation does not (docs/04).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

fn shape_json(style_variation: u32) -> String {
    let main = "http://schemas.microsoft.com/office/visio/2012/main";
    let rel = "http://schemas.openxmlformats.org/package/2006/relationships";
    let link = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let visio = "http://schemas.microsoft.com/office/visio/2012/theme";
    let slot = |name: &str| format!("<a:{name}><a:srgbClr val='336699'/></a:{name}>");
    let scheme: String = ["dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"].iter().map(|name| slot(name)).collect();
    let gradient = "<a:gradFill><a:gsLst><a:gs pos='0'><a:schemeClr val='phClr'><a:tint val='30000'/></a:schemeClr></a:gs><a:gs pos='100000'><a:schemeClr val='phClr'/></a:gs></a:gsLst><a:lin ang='5400000'/></a:gradFill>";
    // the first set of variation styles takes the gradient, the second the plain colour
    let sets: String = [2, 1].iter().map(|fill| format!("<vt:variationStyleScheme embellishment='0'><vt:varStyle fillIdx='{fill}' lineIdx='1' effectIdx='1' fontIdx='1'/></vt:variationStyleScheme>")).collect();
    let theme = format!("<a:theme xmlns:a='http://schemas.openxmlformats.org/drawingml/2006/main' xmlns:vt='{visio}' name='T'><a:themeElements><a:clrScheme name='C'>{scheme}</a:clrScheme>\
<a:fmtScheme name='S'><a:fillStyleLst><a:solidFill><a:schemeClr val='phClr'/></a:solidFill>{gradient}</a:fillStyleLst></a:fmtScheme></a:themeElements>\
<a:extLst><a:ext uri='x'><vt:variationStyleSchemeLst>{sets}</vt:variationStyleSchemeLst></a:ext></a:extLst></a:theme>");
    let square = "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0'/></Row>\
<Row T='LineTo' IX='3'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row></Section>";
    let parts = [
        ("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>".to_string()),
        ("_rels/.rels", format!("<Relationships xmlns='{rel}'/>")),
        ("visio/document.xml", format!("<VisioDocument xmlns='{main}'/>")),
        ("visio/_rels/document.xml.rels", format!("<Relationships xmlns='{rel}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/></Relationships>")),
        ("visio/theme/theme1.xml", theme),
        ("visio/pages/pages.xml", format!("<Pages xmlns='{main}' xmlns:r='{link}'><Page ID='1' NameU='Page-1'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/>\
<Cell N='VariationColorIndex' V='1'/><Cell N='VariationStyleIndex' V='{style_variation}'/></PageSheet><Rel r:id='rId1'/></Page></Pages>")),
        ("visio/pages/_rels/pages.xml.rels", format!("<Relationships xmlns='{rel}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/page' Target='page1.xml'/></Relationships>")),
        ("visio/pages/page1.xml", format!("<PageContents xmlns='{main}'><Shapes><Shape ID='1' Type='Shape'><Cell N='PinX' V='3'/><Cell N='PinY' V='3'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/>\
<Cell N='FillForegnd' V='Themed' F='THEMEVAL()'/><Cell N='FillPattern' V='1'/><Cell N='QuickStyleFillColor' V='2'/><Cell N='QuickStyleFillMatrix' V='100'/>{square}</Shape></Shapes></PageContents>")),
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
    serde_json::to_string(&document.pages[0].shapes[0]).unwrap()
}

#[test]
fn the_style_variation_picks_the_fill_style() {
    let first = shape_json(0);
    assert!(first.contains("\"stops\""), "the first set names the gradient: {first}");
    assert!(!shape_json(1).contains("\"stops\""), "the second set names the plain colour");
}
