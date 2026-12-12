//! A page that names no theme does not read the drawing's theme: a formula with its own fallback keeps the colour Visio saved, and an
//! unfilled label is black (measured in Visio). Drawings made here.
use std::collections::BTreeMap;

use layoutcraft_vsdx::pageops::apply_theme;
use layoutcraft_vsdx::themes;
use layoutcraft_vsdx::writer::write_package_edit;
use layoutcraft_vsdx::{import_document, write_blank_document, BlankOptions, Package};

/// A plain shape (style 3) with text and `shape_cells` on a page of a themed drawing; `page_names_theme` keeps or drops the PageSheet's theme cells.
fn shape(page_names_theme: bool, shape_cells: &str) -> layoutcraft_model::Shape {
    let options = BlankOptions { width_in: 8.0, height_in: 6.0, metric: false, name: "Page-1".into() };
    let blank = Package::from_bytes(&write_blank_document(&options).unwrap()).unwrap();
    let themed = apply_theme(&blank, themes::all()[0].0).unwrap();
    let package = Package::from_bytes(&themed).unwrap();
    let mut extras = BTreeMap::new();
    if !page_names_theme {
        let pages = package.text("visio/pages/pages.xml").unwrap().to_string();
        let mut out = String::new();
        let mut rest = pages.as_str();
        while let Some(at) = rest.find("<Cell N='") {
            out.push_str(&rest[..at]);
            let end = rest[at..].find("/>").map(|n| at + n + 2).unwrap();
            let cell = &rest[at..end];
            if !(cell.contains("N='ThemeIndex'") || cell.contains("N='ColorSchemeIndex'") || cell.contains("N='VariationColorIndex'")) {
                out.push_str(cell);
            }
            rest = &rest[end..];
        }
        out.push_str(rest);
        extras.insert("visio/pages/pages.xml".to_string(), out.into_bytes());
    }
    let part = package.pages().unwrap()[0].part.clone();
    let rows = "<Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='3'><Cell N='X' V='2'/><Cell N='Y' V='1'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row><Row T='LineTo' IX='5'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row>";
    let page = format!(
        "<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes><Shape ID='1' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'><Cell N='PinX' V='3'/><Cell N='PinY' V='2'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='0.5'/>{shape_cells}<Section N='Geometry' IX='0'>{rows}</Section><Text>label</Text></Shape></Shapes></PageContents>"
    );
    extras.insert(part, page.into_bytes());
    let bytes = write_package_edit(&package, extras, &[]).unwrap();
    let document = import_document(&Package::from_bytes(&bytes).unwrap()).unwrap();
    document.pages[0].shapes[0].clone()
}

#[test]
fn a_formula_with_its_own_fallback_keeps_the_saved_colour() {
    let cells = "<Cell N='FillForegnd' V='15' F='THEMEVAL(\"FillColor\",15)'/><Cell N='FillPattern' V='1'/>";
    let saved = "<Cell N='FillForegnd' V='15'/><Cell N='FillPattern' V='1'/>";
    assert_eq!(shape(false, cells).fill, shape(false, saved).fill);
    assert_ne!(shape(true, cells).fill, shape(false, cells).fill, "a themed page reads the theme");
}

#[test]
fn an_unfilled_label_is_black_on_a_page_without_a_theme() {
    let unfilled = "<Cell N='FillPattern' V='0'/>";
    assert_eq!(shape(false, unfilled).text_color.as_deref(), Some("#000000"));
    assert_ne!(shape(true, unfilled).text_color, shape(false, unfilled).text_color);
}
