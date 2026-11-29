use layoutcraft_engine::Engine;

/// A 1 x 1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xfc, 0xff, 0xff, 0x3f, 0x03, 0x00, 0x05, 0x00, 0x01, 0xa5, 0xf6, 0x45, 0x40, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The PNG with another width and height in its header (only the header is read for the size).
fn sized(width: u32, height: u32) -> Vec<u8> {
    let mut png = PNG.to_vec();
    png[16..20].copy_from_slice(&width.to_be_bytes());
    png[20..24].copy_from_slice(&height.to_be_bytes());
    let mut crc = 0xffff_ffffu32;
    for byte in &png[12..29] {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 * (crc & 1));
        }
    }
    png[29..33].copy_from_slice(&(!crc).to_be_bytes());
    png
}

#[test]
fn a_picture_is_placed_at_its_size_and_a_large_one_is_made_to_fit() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let frame = |engine: &Engine, id: &str| {
        let shape = engine.document().unwrap().pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).unwrap();
        assert!(shape.image.is_some());
        (shape.x + shape.w / 2.0, shape.y + shape.h / 2.0, shape.w, shape.h)
    };
    // 192 x 96 pixels: 2 x 1 inches, round the point asked for
    let small = engine.place_picture(0, &sized(192, 96), 4.0, 5.0).unwrap();
    let (x, y, w, h) = frame(&engine, &small);
    assert!((x - 4.0 * 96.0).abs() < 0.5 && (y - 3.5 * 96.0).abs() < 0.5 && (w - 192.0).abs() < 0.5 && (h - 96.0).abs() < 0.5, "{x} {y} {w} {h}");
    // far wider than the page: narrower than the page, with its shape kept
    let large = engine.place_picture(0, &sized(8000, 2000), 5.5, 4.25).unwrap();
    let (.., w, h) = frame(&engine, &large);
    assert!(w < 11.0 * 96.0 && (w / h - 4.0).abs() < 0.01, "{w} x {h}");
    let depth = engine.undo_depth();
    assert!(engine.place_picture(0, b"not a picture", 1.0, 1.0).is_err());
    assert_eq!(engine.undo_depth(), depth);
}
