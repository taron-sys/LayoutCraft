//! A master child that hides its label with a formula we cannot evaluate keeps Visio's cached answer: the picture of the APC UPS stencils
//! hides the "Equipment Label" with `HideText = NOT(Sheet.5!Actions.Row_1.Action)`, a toggle on the group's action rows. Ours showed the
//! label under every picture because the unresolved formula counted as "not hidden".
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn frame(pin: f64, size: f64) -> String {
    format!("<Cell N='PinX' V='{pin}'/><Cell N='PinY' V='{pin}'/><Cell N='Width' V='{size}'/><Cell N='Height' V='{size}'/><Cell N='LocPinX' V='{}'/><Cell N='LocPinY' V='{}'/>", size / 2.0, size / 2.0)
}

/// A page with one instance of a master: a group whose child carries the text "Rack unit 7", hidden or not as its cached `HideText` says.
fn package(cached_hide: u32) -> Package {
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
        put(
            "visio/_rels/document.xml.rels",
            &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/pages' Target='pages/pages.xml'/><Relationship Id='rId2' Type='{visio}/masters' Target='masters/masters.xml'/></Relationships>"),
        );
        put("visio/masters/masters.xml", &format!("<?xml version='1.0'?><Masters {NS}><Master ID='1' NameU='Unit' Name='Unit'><Rel r:id='rId1'/></Master></Masters>"));
        put("visio/masters/_rels/masters.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/master' Target='master1.xml'/></Relationships>"));
        let child = format!(
            "<Shape ID='6' Type='Shape'>{}<Cell N='HideText' V='{cached_hide}' F='NOT(Sheet.5!Actions.Row_1.Action)'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row></Section><Text>Rack unit 7</Text></Shape>",
            frame(1.0, 1.0)
        );
        let actions = "<Section N='Actions'><Row N='Row_1'><Cell N='Action' V='0' F='NOT(\"Actions.Action[1]\")'/></Row></Section>";
        put(
            "visio/masters/master1.xml",
            &format!("<?xml version='1.0'?><MasterContents {NS}><Shapes><Shape ID='5' Type='Group'>{}{actions}<Shapes>{child}</Shapes></Shape></Shapes></MasterContents>", frame(2.0, 4.0)),
        );
        put(
            "visio/pages/pages.xml",
            &format!("<?xml version='1.0'?><Pages {NS}><Page ID='0' NameU='P'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet><Rel r:id='rId1'/></Page></Pages>"),
        );
        put("visio/pages/_rels/pages.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/page' Target='page1.xml'/></Relationships>"));
        put(
            "visio/pages/page1.xml",
            &format!("<?xml version='1.0'?><PageContents {NS}><Shapes><Shape ID='1' Type='Group' Master='1'>{}</Shape></Shapes></PageContents>", frame(4.0, 4.0)),
        );
        zip.finish().unwrap();
    }
    Package::from_reader(Cursor::new(buffer)).unwrap()
}

fn shows_label(cached_hide: u32) -> bool {
    let document = import_document(&package(cached_hide)).expect("imports");
    document.pages[0].shapes.iter().any(|shape| shape.sub_texts.iter().any(|text| text.text == "Rack unit 7"))
}

#[test]
fn a_label_hidden_by_a_formula_we_cannot_evaluate_stays_hidden_and_a_shown_one_stays_shown() {
    assert!(!shows_label(1), "the cached answer says hidden");
    assert!(shows_label(0), "the cached answer says shown: the control that the label is drawn at all");
}
