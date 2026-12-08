//! A page can take its colours from one theme and its format styles from another; Visio then writes theme parts that pair
//! the two numbers crosswise. Every page still follows its own numbers (docs/04).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const MAIN: &str = "http://schemas.microsoft.com/office/visio/2012/main";
const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const LINK: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A theme part with the colour scheme numbered `colours` (every accent `accent`) and the format scheme numbered `formats`.
fn theme(colours: u32, accent: &str, formats: u32, line_emu: u32) -> String {
    let number = |value: u32| format!("<a:extLst><a:ext uri='x'><vt:schemeID xmlns:vt='http://schemas.microsoft.com/office/visio/2012/theme' schemeEnum='{value}'/></a:ext></a:extLst>");
    let slot = |name: &str, hex: &str| format!("<a:{name}><a:srgbClr val='{hex}'/></a:{name}>");
    let mut scheme = format!("{}{}{}{}", slot("dk1", "000000"), slot("lt1", "FFFFFF"), slot("dk2", "000000"), slot("lt2", "FFFFFF"));
    for name in ["accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"] {
        scheme.push_str(&slot(name, accent));
    }
    format!("<a:theme xmlns:a='http://schemas.openxmlformats.org/drawingml/2006/main' name='T{formats}'><a:themeElements><a:clrScheme name='C'>{scheme}{}</a:clrScheme>\
<a:fontScheme name='F'>{}</a:fontScheme><a:fmtScheme name='S'><a:fillStyleLst><a:solidFill><a:schemeClr val='phClr'/></a:solidFill></a:fillStyleLst>\
<a:lnStyleLst><a:ln w='{line_emu}'><a:solidFill><a:schemeClr val='phClr'/></a:solidFill></a:ln></a:lnStyleLst></a:fmtScheme></a:themeElements></a:theme>", number(colours), number(formats))
}

fn pages() -> (String, String) {
    let square = "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0'/></Row>\
<Row T='LineTo' IX='3'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row></Section>";
    let page = format!("<PageContents xmlns='{MAIN}'><Shapes><Shape ID='1' Type='Shape'><Cell N='PinX' V='3'/><Cell N='PinY' V='3'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/>\
<Cell N='FillForegnd' V='Themed' F='THEMEVAL()'/><Cell N='FillPattern' V='1'/><Cell N='LineWeight' V='Themed' F='THEMEVAL()'/><Cell N='LineColor' V='Themed' F='THEMEVAL()'/>\
<Cell N='QuickStyleFillColor' V='2'/><Cell N='QuickStyleFillMatrix' V='1'/><Cell N='QuickStyleLineColor' V='2'/><Cell N='QuickStyleLineMatrix' V='1'/>{square}</Shape></Shapes></PageContents>");
    let entry = |id: u32, cells: &str| format!("<Page ID='{id}' NameU='Page-{id}'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/>{cells}</PageSheet><Rel r:id='rId{id}'/></Page>");
    let parts = [
        ("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>".to_string()),
        ("_rels/.rels", format!("<Relationships xmlns='{REL}'/>")),
        ("visio/document.xml", format!("<VisioDocument xmlns='{MAIN}'/>")),
        ("visio/_rels/document.xml.rels", format!("<Relationships xmlns='{REL}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/></Relationships>")),
        ("visio/theme/theme1.xml", theme(10, "112233", 20, 12700)),
        ("visio/theme/theme2.xml", theme(20, "445566", 10, 76200)),
        ("visio/pages/pages.xml", format!("<Pages xmlns='{MAIN}' xmlns:r='{LINK}'>{}{}</Pages>", entry(1, ""), entry(2, "<Cell N='ColorSchemeIndex' V='10'/><Cell N='ThemeIndex' V='10'/>"))),
        ("visio/pages/_rels/pages.xml.rels", format!("<Relationships xmlns='{REL}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/page' Target='page1.xml'/>\
<Relationship Id='rId2' Type='http://schemas.microsoft.com/visio/2010/relationships/page' Target='page2.xml'/></Relationships>")),
        ("visio/pages/page1.xml", page.clone()),
        ("visio/pages/page2.xml", page),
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
    let json = |page: usize| serde_json::to_string(&document.pages[page].shapes[0]).unwrap().to_ascii_lowercase();
    (json(0), json(1))
}

#[test]
fn each_page_follows_its_own_colours_and_formats() {
    let (unthemed, themed) = pages();
    assert!(themed.contains("#112233"), "the colours of scheme 10: {themed}");
    assert!(!themed.contains("#445566"), "not the colours of the part that holds the formats: {themed}");
    assert!(!unthemed.contains("#112233") && !unthemed.contains("#445566"), "a page without a theme takes none: {unthemed}");
    let width = |json: &str| json.split("\"strokewidth\":").nth(1).and_then(|rest| rest.split([',', '}']).next()?.parse::<f64>().ok());
    assert!(width(&themed).is_some_and(|width| width > 4.0), "the 6 pt line of format scheme 10: {themed}");
}
