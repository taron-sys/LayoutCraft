//! A package with two theme parts for one colour scheme: colours, fills and widths come from the last part, and so do the line styles. Those
//! of the first part stayed in the list in front of them, so the first part's lines won.
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{Package, Theme};
use zip::write::SimpleFileOptions;

#[test]
fn the_line_styles_of_an_earlier_theme_part_are_dropped() {
    let theme = |colour: &str| {
        format!("<a:theme xmlns:a='http://schemas.openxmlformats.org/drawingml/2006/main'><a:themeElements><a:clrScheme name='C'><a:dk1><a:srgbClr val='000000'/></a:dk1></a:clrScheme>\
<a:fmtScheme name='S'><a:lnStyleLst><a:ln w='12700'><a:solidFill><a:srgbClr val='{colour}'/></a:solidFill></a:ln></a:lnStyleLst></a:fmtScheme></a:themeElements><!-- bkgnd: the mark of a theme part Visio wrote --></a:theme>")
    };
    let parts = [
        ("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>".to_string()),
        ("visio/document.xml", "<VisioDocument xmlns='http://schemas.microsoft.com/office/visio/2012/main'/>".to_string()),
        ("visio/theme/theme1.xml", theme("aa0000")),
        ("visio/theme/theme2.xml", theme("00bb00")),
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
    let loaded = Theme::load(&Package::from_reader(Cursor::new(buffer)).unwrap()).unwrap();
    let colours: Vec<String> = loaded.line_styles.iter().map(|style| style.color.to_ascii_lowercase()).collect();
    assert_eq!(colours, ["#00bb00"], "only the last part's line style");
}
