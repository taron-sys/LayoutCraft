//! Print Preview gets the page as it prints: an opaque picture of the drawing on white paper.
use layoutcraft_engine::Engine;

#[test]
fn a_page_previews_as_an_opaque_picture_of_the_drawing() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine.draw(0, 0, 1.0, 1.0, 4.0, 3.0).unwrap();
    let (width, height, rgba) = engine.print_page_rgba(0, 0.5).unwrap();
    assert!(width > 10 && height > 10, "{width} x {height}");
    assert_eq!(rgba.len(), width as usize * height as usize * 4);
    assert!(rgba.chunks_exact(4).all(|pixel| pixel[3] == 255), "the paper is opaque");
    assert!(rgba.chunks_exact(4).any(|pixel| pixel[..3] != [255, 255, 255]), "the shape is drawn");
    assert!(engine.print_page_rgba(9, 1.0).is_err());
}
