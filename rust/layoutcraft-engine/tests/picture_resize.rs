//! A picture follows its box: resizing the shape of an inserted picture scales the picture with it (issue 229: the box grew, the picture
//! stayed). The box here is resized through the same edit the app's resize handles use.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::{write_blank_document, BlankOptions};

/// A 1 x 1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xfc, 0xff, 0xff, 0x3f, 0x03, 0x00, 0x05, 0x00, 0x01, 0xa5, 0xf6, 0x45, 0x40, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44,
    0xae, 0x42, 0x60, 0x82,
];

#[test]
fn an_inserted_picture_is_resized_with_its_box() {
    let mut engine = Engine::new();
    engine.open(write_blank_document(&BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() }).expect("blank")).expect("opens");
    let id = engine.insert_picture(0, PNG, 2.0, 2.0, 4.0, 3.0).expect("inserted");
    let picture_of = |engine: &Engine| {
        let document = engine.document().expect("document");
        let shape = document.pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id.as_str())).expect("the picture").clone();
        (shape.w, shape.h, shape.image.expect("a picture"))
    };
    let (w0, h0, image0) = picture_of(&engine);
    assert!((image0.scale_x - 1.0).abs() < 1e-6 && (image0.scale_y - 1.0).abs() < 1e-6, "inserted to fill its box: {image0:?}");
    // the box becomes 3 x 2.5 inches, its top left corner staying where it is
    engine.edit(0, 3, &id, 3.0, 2.5, 0.0, 1.0, 0).expect("resized");
    let (w1, h1, image1) = picture_of(&engine);
    assert!(w1 > w0 * 1.4 && h1 > h0 * 2.0, "the box grew: {w0} x {h0} to {w1} x {h1}");
    assert!((image1.scale_x - 1.0).abs() < 1e-6 && (image1.scale_y - 1.0).abs() < 1e-6, "the picture still fills the box: {image1:?}");
}
