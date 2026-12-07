//! A stencil master that holds a picture can be dropped on a page: the picture comes into the drawing with the master and is drawn. Many
//! vendor stencils are made of such masters. The stencil here is our own: the built-in one with its first master replaced by a picture.
use std::collections::BTreeMap;

use layoutcraft_engine::Engine;
use layoutcraft_vsdx::writer::write_package_edit;
use layoutcraft_vsdx::{write_blank_document, BlankOptions, Package};

/// A 1 x 1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xfc, 0xff, 0xff, 0x3f, 0x03, 0x00, 0x05, 0x00, 0x01, 0xa5, 0xf6, 0x45, 0x40, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn picture_stencil() -> Vec<u8> {
    let package = Package::from_bytes(&layoutcraft_vsdx::builtin::builtin_stencil().expect("built-in stencil")).expect("opens");
    let master = format!(
        "<?xml version='1.0' encoding='utf-8' ?><MasterContents {NS} xml:space='preserve'><Shapes><Shape ID='5' Type='Foreign'>\
         <Cell N='PinX' V='1'/><Cell N='PinY' V='0.5'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='0.5'/>\
         <Cell N='ImgOffsetX' V='0'/><Cell N='ImgOffsetY' V='0'/><Cell N='ImgWidth' V='2'/><Cell N='ImgHeight' V='1'/>\
         <ForeignData ForeignType='Bitmap' CompressionType='PNG'><Rel r:id='rId1'/></ForeignData></Shape></Shapes></MasterContents>"
    );
    let rels = "<?xml version='1.0' encoding='UTF-8' standalone='yes'?><Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>\
                <Relationship Id='rId1' Type='http://schemas.openxmlformats.org/officeDocument/2006/relationships/image' Target='../media/picture.png'/></Relationships>";
    let types = package.text("[Content_Types].xml").expect("types").replace("</Types>", "<Default Extension='png' ContentType='image/png'/></Types>");
    let parts: BTreeMap<String, Vec<u8>> = [
        ("[Content_Types].xml", types.into_bytes()),
        ("visio/masters/master1.xml", master.into_bytes()),
        ("visio/masters/_rels/master1.xml.rels", rels.as_bytes().to_vec()),
        ("visio/media/picture.png", PNG.to_vec()),
    ]
    .into_iter()
    .map(|(name, bytes)| (name.to_string(), bytes))
    .collect();
    write_package_edit(&package, parts, &[]).expect("stencil")
}

#[test]
fn a_dropped_picture_master_brings_its_picture_into_the_drawing() {
    let mut engine = Engine::new();
    engine.open(write_blank_document(&BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() }).expect("blank")).expect("opens");
    let answer: serde_json::Value = serde_json::from_str(&engine.stencil_open(picture_stencil()).expect("stencil")).expect("json");
    let index = answer["index"].as_u64().expect("index") as usize;
    let shape = engine.stencil_drop(0, index, "1", 4.0, 4.0).expect("drops");

    let saved = Package::from_bytes(&engine.export().expect("saves")).expect("opens");
    assert!(saved.names().any(|name| name.starts_with("visio/media/") && saved.entry(name) == Some(PNG)), "the picture is in the saved drawing");
    let document = layoutcraft_vsdx::import_document(&saved).expect("imports");
    let dropped = document.pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(shape.as_str())).expect("the shape");
    let picture = dropped.image.as_ref().expect("it is drawn with its picture");
    assert!(dropped.w > dropped.h, "the master is wider than high: {} x {} ({picture:?})", dropped.w, dropped.h);
}
