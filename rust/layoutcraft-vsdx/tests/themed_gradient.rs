//! A themed shape of a saved drawing keeps the evaluated colour in `FillForegnd`; with `FillGradientEnabled` 1 the theme's
//! gradient is painted all the same (docs/04).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

/// `saved` is the `FillForegnd` cell's colour and formula; the quick style names a quick colour of its own.
fn shape_json(gradient_enabled: &str, saved: (&str, &str)) -> String {
    let (base, formula) = saved;
    let main = "http://schemas.microsoft.com/office/visio/2012/main";
    let rel = "http://schemas.openxmlformats.org/package/2006/relationships";
    let link = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let drawing = "http://schemas.openxmlformats.org/drawingml/2006/main";
    let colour = |name: &str, hex: &str| format!("<a:{name}><a:srgbClr val='{hex}'/></a:{name}>");
    let scheme: String = [("dk1", "000000"), ("lt1", "FFFFFF"), ("dk2", "333333"), ("lt2", "EEEEEE"), ("accent1", "728653"), ("accent2", "AA0000"),
        ("accent3", "00AA00"), ("accent4", "0000AA"), ("accent5", "AAAA00"), ("accent6", "00AAAA"), ("hlink", "0000FF"), ("folHlink", "800080")]
        .iter()
        .map(|(name, hex)| colour(name, hex))
        .collect();
    let gradient = "<a:gradFill><a:gsLst><a:gs pos='0'><a:schemeClr val='phClr'><a:tint val='26000'/></a:schemeClr></a:gs>\
<a:gs pos='100000'><a:schemeClr val='phClr'><a:tint val='74000'/></a:schemeClr></a:gs></a:gsLst><a:lin ang='5400000'/></a:gradFill>";
    let theme = format!("<a:theme xmlns:a='{drawing}' name='Test'><a:themeElements><a:clrScheme name='Test'>{scheme}</a:clrScheme>\
<a:fmtScheme name='Test'><a:fillStyleLst><a:solidFill><a:schemeClr val='phClr'/></a:solidFill>{gradient}</a:fillStyleLst></a:fmtScheme></a:themeElements></a:theme>");
    let square = "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0'/></Row>\
<Row T='LineTo' IX='3'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row></Section>";
    let parts = [
        ("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>".to_string()),
        ("_rels/.rels", format!("<Relationships xmlns='{rel}'/>")),
        ("visio/document.xml", format!("<VisioDocument xmlns='{main}'/>")),
        ("visio/_rels/document.xml.rels", format!("<Relationships xmlns='{rel}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/pages' Target='pages/pages.xml'/>\
<Relationship Id='rId2' Type='{link}/theme' Target='theme/theme1.xml'/></Relationships>")),
        ("visio/theme/theme1.xml", theme),
        ("visio/pages/pages.xml", format!("<Pages xmlns='{main}' xmlns:r='{link}'><Page ID='1' NameU='Page-1'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet>\
<Rel r:id='rId1'/></Page></Pages>")),
        ("visio/pages/_rels/pages.xml.rels", format!("<Relationships xmlns='{rel}'><Relationship Id='rId1' Type='http://schemas.microsoft.com/visio/2010/relationships/page' Target='page1.xml'/></Relationships>")),
        ("visio/pages/page1.xml", format!("<PageContents xmlns='{main}'><Shapes><Shape ID='1' Type='Shape'><Cell N='PinX' V='3'/><Cell N='PinY' V='3'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/>\
<Cell N='FillForegnd' V='{base}' F='{formula}'/><Cell N='FillPattern' V='1'/><Cell N='FillGradientEnabled' V='{gradient_enabled}' F='Inh'/>\
<Cell N='QuickStyleFillColor' V='2'/><Cell N='QuickStyleFillMatrix' V='2'/>{square}</Shape></Shapes></PageContents>")),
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
fn the_theme_gradient_is_painted_over_the_saved_colour() {
    let themed = shape_json("1", ("#728653", "Inh"));
    assert!(themed.contains("\"stops\""), "a gradient from the theme: {themed}");
    assert!(!shape_json("0", ("#728653", "Inh")).contains("\"stops\""), "switched off, the saved colour stays flat");
}

/// The stop colours of the shape's gradient.
fn stops(json: &str) -> String {
    json.split("\"stops\"").nth(1).and_then(|rest| rest.split(']').next()).expect("a gradient").to_string()
}

#[test]
fn the_gradient_is_built_on_the_inherited_colour_only() {
    // an inherited colour is the base of the gradient; a colour set on the shape is not
    let inherited = |colour: &str| stops(&shape_json("1", (colour, "Inh")));
    let own = |colour: &str| stops(&shape_json("1", (colour, "THEMEGUARD(RGB(1,2,3))")));
    assert_ne!(inherited("#204060"), inherited("#806040"));
    assert_eq!(own("#204060"), own("#806040"));
}
