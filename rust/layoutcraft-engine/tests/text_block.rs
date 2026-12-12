//! The Text Block tool: a shape's text block moves inside it, keeping its size, in one undo step.
use layoutcraft_engine::Engine;

fn block(engine: &Engine, id: &str) -> (f64, f64, f64, f64) {
    let shape = engine.document().unwrap().pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).unwrap();
    let block = shape.text_box.as_ref().expect("a text block");
    let value = |key: &str| block.get(key).and_then(serde_json::Value::as_f64).unwrap();
    (value("x"), value("y"), value("w"), value("h"))
}

#[test]
fn a_shapes_text_block_moves_and_keeps_its_size_in_one_step() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let shape = engine.draw(0, 0, 2.0, 2.0, 5.0, 4.0).unwrap();
    engine.edit(0, 8, &format!("{shape}\nA label"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let before = block(&engine, &shape);
    let depth = engine.undo_depth();
    // half an inch right and a quarter inch up: scene y runs down, so the block's y falls by a quarter inch
    engine.page_op(41, 0, 0, &format!("{shape}|0.5|0.25")).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let after = block(&engine, &shape);
    let near = |got: f64, want: f64| (got - want).abs() < 1.0;
    assert!(near(after.0 - before.0, 48.0) && near(after.1 - before.1, -24.0), "{before:?} -> {after:?}");
    assert!(near(after.2, before.2) && near(after.3, before.3), "the block keeps its size: {before:?} -> {after:?}");
    // a second move works on the block the first one wrote
    engine.page_op(41, 0, 0, &format!("{shape}|-0.25|0")).unwrap();
    let moved = block(&engine, &shape);
    assert!(near(moved.0 - after.0, -24.0) && near(moved.1, after.1), "{after:?} -> {moved:?}");
    // undo takes the second move back, then the first
    engine.undo().unwrap();
    assert_eq!(block(&engine, &shape), after);
    engine.undo().unwrap();
    assert_eq!(block(&engine, &shape), before);
}
