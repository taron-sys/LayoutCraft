//! The Shape Styles gallery: each quick style is one undo step and gives the shape its fill, line, text and shadow.
use layoutcraft_engine::{Engine, QUICK_STYLES};

fn shape(engine: &Engine, id: &str) -> layoutcraft_model::Shape {
    engine.document().unwrap().pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).unwrap().clone()
}

#[test]
fn a_quick_style_gives_a_shape_its_look_in_one_step() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    let b = engine.draw(0, 0, 5.0, 1.0, 7.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{a}\nStyled"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let listed: serde_json::Value = serde_json::from_str(&engine.quick_styles_json()).unwrap();
    assert_eq!(listed.as_array().map(Vec::len), Some(QUICK_STYLES.len()));
    assert!(listed.as_array().unwrap().iter().all(|style| style["name"].as_str().is_some() && style["fill"].as_str().is_some()));

    // one style, one step
    let depth = engine.undo_depth();
    engine.apply_quick_style(0, std::slice::from_ref(&a), 2).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    let styled = shape(&engine, &a);
    assert_eq!((styled.fill.as_deref(), styled.stroke.as_deref(), styled.text_color.as_deref(), styled.shadow.is_some()), (Some("#dbeafe"), Some("#1d4ed8"), Some("#1e3a8a"), false));
    // a style with a shadow, on another shape
    engine.apply_quick_style(0, std::slice::from_ref(&b), 5).unwrap();
    assert!(shape(&engine, &b).shadow.is_some());
    assert!(shape(&engine, &a).shadow.is_none(), "only the shape given the style");
    // undo puts the earlier look back
    engine.undo().unwrap();
    assert!(shape(&engine, &b).shadow.is_none());
    // nothing to style and no such style are refused
    assert!(engine.apply_quick_style(0, &[], 0).is_err());
    assert!(engine.apply_quick_style(0, &[a], QUICK_STYLES.len()).is_err());
}
