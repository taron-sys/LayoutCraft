//! Changing the masters of a stencil in a session, and taking the changes back.
use layoutcraft_engine::Engine;

fn names(json: &str) -> Vec<String> {
    let value: serde_json::Value = serde_json::from_str(json).unwrap();
    value["masters"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn changes_to_a_stencil_can_be_taken_back_and_done_again() {
    let mut engine = Engine::default();
    engine.new_blank(8.5, 11.0, false, "Page-1").unwrap();
    let shape = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let made: serde_json::Value = serde_json::from_str(&engine.stencil_new().unwrap()).unwrap();
    let stencil = made["index"].as_u64().unwrap() as usize;
    assert!(engine.stencil_undo(stencil, false).is_err());
    let first: serde_json::Value = serde_json::from_str(&engine.stencil_add_master(stencil, 0, &[shape.clone()], "One").unwrap()).unwrap();
    engine.stencil_add_master(stencil, 0, &[shape], "Two").unwrap();
    let id = first["id"].as_str().unwrap();
    assert_eq!(names(&engine.stencil_rename_master(stencil, id, "First").unwrap()), ["First", "Two"]);
    assert_eq!(names(&engine.stencil_move_master(stencil, id, 1).unwrap()), ["Two", "First"]);
    assert_eq!(names(&engine.stencil_delete_master(stencil, id).unwrap()), ["Two"]);

    assert_eq!(names(&engine.stencil_undo(stencil, false).unwrap()), ["Two", "First"]);
    assert_eq!(names(&engine.stencil_undo(stencil, false).unwrap()), ["First", "Two"]);
    assert_eq!(names(&engine.stencil_undo(stencil, true).unwrap()), ["Two", "First"]);
    assert_eq!(engine.stencil_can_undo_redo(stencil), (true, true));
    // a new change ends what could be done again, and the drawing's own undo is untouched
    engine.stencil_duplicate_master(stencil, id).unwrap();
    assert_eq!(engine.stencil_can_undo_redo(stencil), (true, false));
    assert!(engine.stencil_close(stencil) && engine.stencil_can_undo_redo(stencil) == (false, false));
}
