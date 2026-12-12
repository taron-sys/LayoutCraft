//! Drawing connectors: loose ends, reversing them, and adding a connected neighbour. Runs without the private corpus.
use layoutcraft_engine::Engine;

#[test]
fn connectors_can_be_drawn_with_loose_ends_and_reversed() {
    use layoutcraft_engine::EndTarget;
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let read = |engine: &Engine, id: &str| -> serde_json::Value {
        let all: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
        all.as_array().unwrap().iter().find(|c| c["id"] == id).unwrap().clone()
    };
    let near = |value: &serde_json::Value, at: f64| (value.as_f64().unwrap() - at).abs() < 1e-6;
    // both ends loose
    let loose = engine.add_connector_between(0, &EndTarget::Free(3.0, 3.0), &EndTarget::Free(5.0, 4.0)).unwrap();
    let c = read(&engine, &loose);
    assert!(c["begin"]["glue"].is_null() && c["end"]["glue"].is_null());
    assert!(near(&c["begin"]["x"], 3.0) && near(&c["end"]["y"], 4.0));
    // from the shape to nowhere: the begin is glued, the end stays where it was put
    let half = engine.add_connector_between(0, &EndTarget::Glue(a.clone(), None), &EndTarget::Free(6.0, 1.5)).unwrap();
    let c = read(&engine, &half);
    assert_eq!(c["begin"]["glue"]["sheet"], a.as_str());
    assert!(c["end"]["glue"].is_null() && near(&c["end"]["x"], 6.0));
    // reversed: the glue is at the end now, in one undo step
    let depth = engine.undo_depth();
    engine.reverse_ends(0, &half).unwrap();
    let c = read(&engine, &half);
    assert_eq!(c["end"]["glue"]["sheet"], a.as_str());
    assert!(c["begin"]["glue"].is_null() && near(&c["begin"]["x"], 6.0));
    assert_eq!(engine.undo_depth(), depth + 1);
    // too short, and an unknown shape, change nothing
    assert!(engine.add_connector_between(0, &EndTarget::Free(1.0, 1.0), &EndTarget::Free(1.0, 1.0)).is_err());
    assert!(engine.add_connector_between(0, &EndTarget::Glue("999".into(), None), &EndTarget::Free(1.0, 1.0)).is_err());
    assert_eq!(engine.undo_depth(), depth + 1);
}

#[test]
fn new_connectors_take_the_line_ends_chosen_before_drawing() {
    use layoutcraft_engine::{ConnectorEnds, EndTarget};
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let b = engine.draw(0, 0, 5.0, 1.0, 6.0, 2.0).unwrap();
    let ends = |engine: &Engine, id: &str| -> serde_json::Value { serde_json::from_str(&engine.style_info_json(0, id).unwrap()).unwrap() };
    let has = |look: &serde_json::Value, wanted: [f64; 4]| {
        [look["beginArrow"].as_f64(), look["endArrow"].as_f64(), look["beginArrowSize"].as_f64(), look["endArrowSize"].as_f64()]
            .into_iter()
            .zip(wanted)
            .all(|(got, want)| got == Some(want))
    };
    // without a choice a connector gets the file's default: no start arrowhead, a filled triangle at the end, medium
    assert_eq!(engine.connector_ends(), ConnectorEnds::default());
    let depth = engine.undo_depth();
    let plain = engine.add_connector(0, &a, None, &b, None).unwrap();
    assert!(has(&ends(&engine, &plain), [0.0, 4.0, 2.0, 2.0]));
    assert_eq!(engine.undo_depth(), depth + 1);

    // chosen before drawing, the ends reach every way of making a connector, and setting them is not an edit
    let chosen = ConnectorEnds { begin: 14, end: 27, begin_size: 4, end_size: 5 };
    engine.set_connector_ends(chosen);
    assert_eq!(engine.undo_depth(), depth + 1, "choosing the ends adds no undo step");
    let depth = engine.undo_depth();
    let glued = engine.add_connector(0, &a, None, &b, None).unwrap();
    assert!(has(&ends(&engine, &glued), [14.0, 27.0, 4.0, 5.0]));
    assert_eq!(engine.undo_depth(), depth + 1, "the connector and its ends are one step");
    let loose = engine.add_connector_between(0, &EndTarget::Free(3.0, 3.0), &EndTarget::Free(8.0, 3.0)).unwrap();
    assert!(has(&ends(&engine, &loose), [14.0, 27.0, 4.0, 5.0]));
    let neighbour = engine.connect_new_neighbour(0, &a, layoutcraft_engine::Direction::Right, None).unwrap();
    let made = engine.connectors_json(0).unwrap();
    let connector = serde_json::from_str::<serde_json::Value>(&made).unwrap();
    let id = connector.as_array().unwrap().iter().find(|c| c["end"]["glue"]["sheet"] == neighbour.as_str()).unwrap()["id"].as_str().unwrap().to_string();
    assert!(has(&ends(&engine, &id), [14.0, 27.0, 4.0, 5.0]));

    // and back to the default
    engine.set_connector_ends(ConnectorEnds::default());
    let later = engine.add_connector(0, &a, None, &b, None).unwrap();
    assert!(has(&ends(&engine, &later), [0.0, 4.0, 2.0, 2.0]));
}

#[test]
fn a_neighbour_is_placed_beside_a_shape_and_connected_in_one_step() {
    use layoutcraft_engine::Direction;
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 4.0, 4.0, 5.0, 5.0).unwrap();
    engine.copy(0, std::slice::from_ref(&a)).unwrap();
    let clipboard = engine.clipboard.clone();
    for direction in [Direction::Right, Direction::Left, Direction::Up, Direction::Down] {
        let depth = engine.undo_depth();
        let made = engine.connect_new_neighbour(0, &a, direction, None).unwrap();
        assert_eq!(engine.undo_depth(), depth + 1);
        let shapes = &engine.document().unwrap().pages[0].shapes;
        let find = |id: &str| shapes.iter().find(|s| s.visio_id.as_deref() == Some(id)).unwrap();
        let (from, new) = (find(&a), find(&made));
        // clear of the shape, on the asked side (model y grows downward)
        let (dx, dy) = direction.step();
        let gap = if dy == 0.0 { (new.x - from.x) * dx - from.w } else { (from.y - new.y) * dy - from.h };
        assert!(gap > 0.0, "{direction:?} {gap}");
        let connectors: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
        assert!(connectors.as_array().unwrap().iter().any(|c| c["begin"]["glue"]["sheet"] == a.as_str() && c["end"]["glue"]["sheet"] == made.as_str()));
        engine.undo().unwrap();
    }
    assert_eq!(engine.clipboard, clipboard);
    let depth = engine.undo_depth();
    assert!(engine.connect_new_neighbour(0, "999", Direction::Right, None).is_err());
    assert_eq!(engine.undo_depth(), depth);
}

#[test]
fn a_connector_between_inner_points_leaves_towards_the_other_shape() {
    // as the ports of switch modules one above the other: points without a direction, inside the frame (or off a thin one)
    use layoutcraft_engine::EndTarget;
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let lower = engine.draw(0, 0, 3.0, 1.0, 7.0, 2.0).unwrap();
    let upper = engine.draw(0, 0, 3.5, 4.0, 7.5, 5.0).unwrap();
    let inner = |engine: &mut Engine, shape: &str, fx: f64| -> usize {
        engine.page_op(24, 0, 0, &format!("{shape}|{fx}|0.5")).unwrap();
        let points: serde_json::Value = serde_json::from_str(&engine.connection_points_json(0, shape).unwrap()).unwrap();
        points.as_array().unwrap().iter().map(|p| p["n"].as_u64().unwrap() as usize).max().unwrap()
    };
    let (from, to) = (inner(&mut engine, &lower, 0.3), inner(&mut engine, &upper, 0.6));
    let id = engine.add_connector_between(0, &EndTarget::Glue(lower.clone(), Some(from)), &EndTarget::Glue(upper.clone(), Some(to))).unwrap();
    let all: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
    let c = all.as_array().unwrap().iter().find(|c| c["id"] == id.as_str()).unwrap().clone();
    let at = |end: &serde_json::Value| (end["x"].as_f64().unwrap(), end["y"].as_f64().unwrap());
    let (begin, end) = (at(&c["begin"]), at(&c["end"]));
    let mut path = vec![begin];
    path.extend(c["route"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())));
    path.push(end);
    path.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-9);
    // out of the top of the lower shape, into the bottom of the upper one, and never round the side of either
    let (first, last) = ((path[0], path[1]), (path[path.len() - 2], path[path.len() - 1]));
    assert!(first.1 .1 > first.0 .1 && (first.1 .0 - first.0 .0).abs() < 1e-9, "leaves upward: {path:?}");
    assert!(last.1 .1 > last.0 .1 && (last.1 .0 - last.0 .0).abs() < 1e-9, "arrives from below: {path:?}");
    let (left, right) = (begin.0.min(end.0), begin.0.max(end.0));
    assert!(path.iter().all(|p| p.0 >= left - 1e-9 && p.0 <= right + 1e-9), "stays between the two points: {path:?}");
}

#[test]
fn moving_a_shape_that_nothing_is_glued_to_keeps_the_routes_elsewhere() {
    // issue #106: R1 and R2 in a row with O1 between them, a connector glued R1 to R2 that goes around below O1 (a stored route that is not
    // the straight one the router would pick), and a label far away. Moving the label must not touch the connector; moving R2 must.
    use layoutcraft_vsdx::writer::{patch_page_cells, GeometryRow, ShapeCellPatch};
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let r1 = engine.draw(0, 0, 1.0, 7.625, 2.0, 8.375).unwrap();
    engine.draw(0, 0, 3.5, 7.5, 4.5, 8.5).unwrap();
    let r2 = engine.draw(0, 0, 6.0, 7.625, 7.0, 8.375).unwrap();
    let label = engine.draw(0, 0, 1.0, 1.85, 2.0, 2.15).unwrap();
    let connector = engine.add_connector(0, &r1, None, &r2, None).unwrap();
    let route = |engine: &Engine| -> Vec<(f64, f64)> {
        let all: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
        let one = all.as_array().unwrap().iter().find(|c| c["id"] == connector.as_str()).unwrap().clone();
        one["route"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect()
    };
    // the detour below O1, in the connector's own coordinates (its begin is its origin)
    let detour = [(0.0, 0.0), (0.0, -0.6875), (4.0, -0.6875), (4.0, 0.0)];
    let rows = detour.iter().enumerate().map(|(i, p)| GeometryRow::new(if i == 0 { "MoveTo" } else { "LineTo" }, (i + 1).to_string()).set("X", p.0.to_string()).set("Y", p.1.to_string())).collect();
    let package = layoutcraft_vsdx::Package::from_bytes(engine.export().unwrap()).unwrap();
    let bytes = patch_page_cells(&package, 0, &[ShapeCellPatch::new(connector.clone()).geometry_rows("0", rows)]).unwrap();
    engine.open(bytes).unwrap();
    let stored = route(&engine);
    assert_eq!(stored.len(), 4, "{stored:?}");

    engine.edit(0, 2, &label, 0.5, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(route(&engine), stored, "a move of the unglued label kept the connector's route");
    engine.edit(0, 5, &label, 0.0, 0.5, 0.0, 0.0, 0).unwrap();
    assert_eq!(route(&engine), stored, "so did a move of it as a selection");

    // the connector follows a shape it is glued to
    engine.edit(0, 2, &r2, 0.0, -1.0, 0.0, 0.0, 0).unwrap();
    let followed = route(&engine);
    assert_ne!(followed, stored);
    let end = followed[followed.len() - 1];
    assert!(end.1 < 7.625, "the end moved down with R2: {followed:?}");
}

#[test]
fn a_reroute_keeps_the_stored_hops_of_connectors_it_does_not_cross() {
    // issue #106: a connector that really is rerouted must not make the page redraw the line jumps of a crossing pair elsewhere, whose
    // stored hop has another size than ours (as Visio's have)
    use layoutcraft_vsdx::writer::{patch_page_cells, GeometryRow, ShapeCellPatch};
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let r1 = engine.draw(0, 0, 1.0, 7.6, 2.0, 8.4).unwrap();
    let r2 = engine.draw(0, 0, 4.0, 7.6, 5.0, 8.4).unwrap();
    engine.add_connector(0, &r1, None, &r2, None).unwrap();
    // the pair: H from P1 to P2 at y = 5, W from Q1 to Q2 at x = 8, crossing H
    let p1 = engine.draw(0, 0, 6.0, 4.6, 7.0, 5.4).unwrap();
    let p2 = engine.draw(0, 0, 9.0, 4.6, 10.0, 5.4).unwrap();
    let q1 = engine.draw(0, 0, 7.6, 2.0, 8.4, 3.0).unwrap();
    let q2 = engine.draw(0, 0, 7.6, 7.0, 8.4, 7.4).unwrap();
    let h = engine.add_connector(0, &p1, None, &p2, None).unwrap();
    engine.add_connector(0, &q1, None, &q2, None).unwrap();
    // H's stored hop over W: 0.2 in wide (in H's own coordinates, its begin at (7, 5))
    let rows = vec![
        GeometryRow::new("MoveTo", "1").set("X", "0").set("Y", "0"),
        GeometryRow::new("LineTo", "2").set("X", "0.9").set("Y", "0"),
        GeometryRow::new("ArcTo", "3").set("X", "1.1").set("Y", "0").set("A", "0.1"),
        GeometryRow::new("LineTo", "4").set("X", "2").set("Y", "0"),
    ];
    let package = layoutcraft_vsdx::Package::from_bytes(engine.export().unwrap()).unwrap();
    let bytes = patch_page_cells(&package, 0, &[ShapeCellPatch::new(h.clone()).geometry_rows("0", rows)]).unwrap();
    engine.open(bytes).unwrap();
    let geometry_of = |engine: &Engine, id: &str| -> String {
        let package = layoutcraft_vsdx::Package::from_bytes(engine.export().unwrap()).unwrap();
        let part = package.pages().unwrap()[0].part.clone();
        let page = package.text(&part).unwrap().to_string();
        let shape = &page[page.find(&format!("ID='{id}'")).unwrap()..];
        let section = &shape[shape.find("<Section N='Geometry'").unwrap()..];
        section[..section.find("</Section>").unwrap()].to_string()
    };
    let stored = geometry_of(&engine, &h);
    assert!(stored.contains("ArcTo"), "{stored}");

    let routes_before = engine.connectors_json(0).unwrap();
    engine.edit(0, 2, &r2, 0.0, -0.5, 0.0, 0.0, 0).unwrap();
    assert_ne!(engine.connectors_json(0).unwrap(), routes_before, "the connector glued to R2 was rerouted");
    assert_eq!(geometry_of(&engine, &h), stored, "H's hop stays as stored");
}

#[test]
fn a_connector_follows_a_moved_shape_it_is_glued_to_and_stays_when_another_shape_moves() {
    use layoutcraft_engine::EndTarget;
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let b = engine.draw(0, 0, 5.0, 1.0, 6.0, 2.0).unwrap();
    let other = engine.draw(0, 0, 8.0, 5.0, 9.0, 6.0).unwrap();
    let c = engine.add_connector_between(0, &EndTarget::Glue(a.clone(), None), &EndTarget::Glue(b.clone(), None)).unwrap();
    let route = |engine: &Engine| -> String {
        let all: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
        all.as_array().unwrap().iter().find(|one| one["id"] == c.as_str()).unwrap().to_string()
    };
    let before = route(&engine);
    // a shape nothing is glued to: the connector is as it was
    engine.edit(0, 2, &other, 40.0, 40.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(route(&engine), before);
    // a shape the connector is glued to: the connector follows it
    engine.edit(0, 2, &b, 0.0, 192.0, 0.0, 0.0, 0).unwrap();
    assert_ne!(route(&engine), before);
}
