//! A master edited in a view of its own: the view is an ordinary drawing, saving puts it back into the stencil, and shapes
//! placed before stay as they were.
use layoutcraft_engine::Engine;

fn blank() -> Engine {
    let mut engine = Engine::default();
    engine.new_blank(8.5, 11.0, false, "Page-1").unwrap();
    engine
}

fn healthy(bytes: &[u8]) {
    let report = layoutcraft_vsdx::validate::validate_bytes(bytes);
    assert!(!report.has_errors(), "{report:#?}");
}

#[test]
fn an_edited_master_is_saved_back_and_placed_shapes_stay() {
    let mut engine = blank();
    let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    let b = engine.draw(0, 2, 3.5, 1.0, 4.5, 2.0).unwrap();
    let made: serde_json::Value = serde_json::from_str(&engine.stencil_new().unwrap()).unwrap();
    let stencil = made["index"].as_u64().unwrap() as usize;
    // a rectangle alone, and the two shapes as a group
    for (ids, name) in [(vec![a.clone()], "Box"), (vec![a.clone(), b], "Pair")] {
        let added: serde_json::Value = serde_json::from_str(&engine.stencil_add_master(stencil, 0, &ids, name).unwrap()).unwrap();
        let id = added["id"].as_str().unwrap().to_string();
        engine.stencil_drop(0, stencil, &id, 2.0, 8.0).unwrap();
        let placed = engine.svg(0, false).unwrap().unwrap();

        let view_bytes = engine.stencil_master_drawing(stencil, &id).unwrap();
        healthy(&view_bytes);
        let mut view = Engine::default();
        view.open(view_bytes).unwrap();
        let shapes = &view.document().unwrap().pages[0].shapes;
        assert!(!shapes.is_empty(), "{name}: the view shows the master");
        let (drawn, size) = (shapes.len(), view.svg(0, false).unwrap().unwrap().len());
        assert!(size > 0 && drawn > 0);
        // every ordinary tool works there: a text, a colour, a connection point, and one more shape
        let top = view.shape_names_json(0).unwrap();
        let top: serde_json::Value = serde_json::from_str(&top).unwrap();
        let first = top.as_object().unwrap().keys().min_by_key(|k| k.parse::<u64>().unwrap_or(u64::MAX)).unwrap().clone();
        view.edit(0, 8, &format!("{first}\nEDITED"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        view.edit(0, 10, &format!("{first}\n{{\"fill\":\"#aa3300\"}}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        view.page_op(24, 0, 0, &format!("{first}|0.5|1")).unwrap();
        let extra = view.draw(0, 0, 0.1, 0.1, 0.4, 0.4).unwrap();
        view.edit(0, 10, &format!("{extra}
{{\"fill\":\"#00aa55\"}}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        engine.stencil_save_master(stencil, &id, view.export().unwrap()).unwrap();
        healthy(&engine.stencil_export(stencil).unwrap());

        assert_eq!(engine.svg(0, false).unwrap().unwrap(), placed, "{name}: the placed shape is as it was");
        let mut other = blank();
        let reopened: serde_json::Value = serde_json::from_str(&other.stencil_open(engine.stencil_export(stencil).unwrap()).unwrap()).unwrap();
        other.stencil_drop(0, reopened["index"].as_u64().unwrap() as usize, &id, 4.0, 4.0).unwrap();
        let page = other.svg(0, false).unwrap().unwrap();
        assert!(page.contains("EDITED") && page.contains("#aa3300"), "{name}: {page}");
        assert!(page.contains("#00aa55"), "{name}: the shape added in the view is part of the master");
        healthy(other.export().unwrap());
        // dropped into the first drawing again it is the new version, not the old copy
        engine.stencil_drop(0, stencil, &id, 6.0, 8.0).unwrap();
        assert!(engine.svg(0, false).unwrap().unwrap().contains("EDITED"), "{name}");
        engine.stencil_undo(stencil, false).unwrap();
    }
}

#[test]
fn the_drawing_is_put_aside_while_a_master_is_edited_and_comes_back_with_its_undo_steps() {
    let mut engine = blank();
    let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    let made: serde_json::Value = serde_json::from_str(&engine.stencil_new().unwrap()).unwrap();
    let stencil = made["index"].as_u64().unwrap() as usize;
    let added: serde_json::Value = serde_json::from_str(&engine.stencil_add_master(stencil, 0, &[a], "Box").unwrap()).unwrap();
    let id = added["id"].as_str().unwrap();
    let (drawing, steps, kept) = (engine.json(), engine.history.len(), engine.stencil_export(stencil).unwrap());
    engine.begin_master_edit(stencil, id).unwrap();
    assert_eq!(engine.master_edit(), Some(stencil));
    assert!(engine.history.is_empty(), "the view has its own undo steps");
    assert!(engine.new_blank(8.5, 11.0, false, "Other").is_err(), "another drawing waits");
    assert!(engine.begin_master_edit(stencil, id).is_err());
    engine.draw(0, 2, 0.2, 0.2, 0.8, 0.8).unwrap();
    engine.end_master_edit(false).unwrap();
    assert!(engine.json() == drawing && engine.history.len() == steps && engine.stencil_export(stencil).unwrap() == kept, "left unchanged");
    engine.begin_master_edit(stencil, id).unwrap();
    engine.draw(0, 2, 0.2, 0.2, 0.8, 0.8).unwrap();
    engine.end_master_edit(true).unwrap();
    assert!(engine.json() == drawing && engine.master_edit().is_none() && engine.stencil_export(stencil).unwrap() != kept, "saved");
}

#[test]
fn a_master_cannot_be_saved_empty() {
    let mut engine = blank();
    let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    let made: serde_json::Value = serde_json::from_str(&engine.stencil_new().unwrap()).unwrap();
    let stencil = made["index"].as_u64().unwrap() as usize;
    let added: serde_json::Value = serde_json::from_str(&engine.stencil_add_master(stencil, 0, &[a], "Box").unwrap()).unwrap();
    let id = added["id"].as_str().unwrap();
    let empty = blank();
    assert!(engine.stencil_save_master(stencil, id, empty.export().unwrap()).is_err());
}
