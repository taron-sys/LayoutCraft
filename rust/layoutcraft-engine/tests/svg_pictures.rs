//! An SVG file as a picture: it survives save and reopen, draw.io and Excalidraw get it, and bring it back. The SVG is hand written.
use layoutcraft_engine::Engine;

const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='192' height='96'><rect x='4' y='4' width='88' height='88' fill='#2f6fb5'/><circle cx='140' cy='48' r='40' fill='#ffcc00'/><script>alert(1)</script></svg>";

fn blank() -> Engine {
    let mut engine = Engine::default();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine
}

/// The media type of the picture on page 0, and whether the page's SVG output shows it as SVG.
fn shown(engine: &Engine) -> (String, bool) {
    let document = engine.document().unwrap();
    let shape = document.pages[0].shapes.iter().find(|s| s.image.is_some()).expect("a picture");
    let media = shape.image.as_ref().unwrap().media_type.clone().unwrap_or_default();
    let page = engine.svg(0, false).unwrap().unwrap();
    (media, page.contains("href=\"data:image/svg+xml;base64,"))
}

#[test]
fn an_svg_picture_survives_saving_and_goes_to_drawio_and_excalidraw_and_back() {
    let mut engine = blank();
    engine.place_picture(0, SVG.as_bytes(), 4.0, 4.0).unwrap();
    assert!(engine.take_picture_notice().is_some_and(|notice| notice.contains("Scripts")));
    assert_eq!(shown(&engine), ("image/svg+xml".to_string(), true));

    let saved = engine.export().unwrap().to_vec();
    let package = layoutcraft_vsdx::Package::from_bytes(&saved).unwrap();
    assert!(package.names().any(|n| n.starts_with("visio/media/") && n.ends_with(".png")), "other programs show the PNG");
    assert!(!layoutcraft_vsdx::validate::validate_bytes(&saved).has_errors());
    let mut reopened = Engine::default();
    reopened.open(saved).unwrap();
    assert_eq!(shown(&reopened), ("image/svg+xml".to_string(), true));

    let drawio = reopened.export_drawio().unwrap();
    assert!(drawio.contains("image=data:image/svg+xml,"));
    let excalidraw = reopened.export_excalidraw(0).unwrap().to_string();
    assert!(excalidraw.contains("data:image/svg+xml;base64,"));

    let mut from_drawio = blank();
    from_drawio.import_drawio(drawio.as_bytes()).unwrap();
    assert_eq!(shown(&from_drawio).0, "image/svg+xml");
    let mut from_excalidraw = blank();
    from_excalidraw.import_excalidraw(&excalidraw).unwrap();
    assert_eq!(shown(&from_excalidraw).0, "image/svg+xml");
}

#[test]
fn a_png_picture_stays_a_png_next_to_an_svg_one() {
    let mut engine = blank();
    engine.place_picture(0, SVG.as_bytes(), 3.0, 4.0).unwrap();
    let png = layoutcraft_render::svgfile::load(SVG.as_bytes()).unwrap().png;
    let second = engine.insert_picture(0, &png, 6.0, 3.0, 8.0, 4.0).unwrap();
    let document = engine.document().unwrap();
    let shape = document.pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(second.as_str())).unwrap();
    assert_eq!(shape.image.as_ref().unwrap().media_type.as_deref(), Some("image/png"));
}
