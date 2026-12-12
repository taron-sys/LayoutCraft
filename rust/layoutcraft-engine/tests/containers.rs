//! Containers and lists read from a drawing. Drawings made here, by our writer; the membership cells are written as the
//! format notes in `docs/04-visio-import.md` give them.
use layoutcraft_engine::Engine;
use layoutcraft_model::Page;
use layoutcraft_vsdx::writer::{patch_page_cells, ShapeCellPatch};

/// A drawing of a frame, two shapes in it and one outside, with the given `Relationships` formulas.
fn drawing(formulas: impl Fn(&[String]) -> Vec<(usize, String)>) -> (Engine, Vec<String>) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let ids: Vec<String> = [(1.0, 1.0, 7.0, 6.0), (2.0, 2.0, 3.0, 3.0), (4.0, 2.0, 5.0, 3.0), (8.0, 2.0, 9.0, 3.0)]
        .iter()
        .map(|(x0, y0, x1, y1)| engine.draw(0, 0, *x0, *y0, *x1, *y1).unwrap())
        .collect();
    let patches: Vec<ShapeCellPatch> = formulas(&ids).into_iter().map(|(shape, formula)| ShapeCellPatch::new(&ids[shape]).set_with_formula("Relationships", "0", formula)).collect();
    let bytes = patch_page_cells(engine.package.as_ref().unwrap(), 0, &patches).unwrap();
    let mut read = Engine::new();
    read.open(bytes).unwrap();
    (read, ids)
}

fn page(engine: &Engine) -> &Page {
    &engine.document().unwrap().pages[0]
}

fn of<'a>(page: &'a Page, id: &str) -> &'a layoutcraft_model::Shape {
    page.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).unwrap()
}

fn sheet(id: &str) -> String {
    format!("Sheet.{id}!SheetRef()")
}

#[test]
fn membership_is_read_from_either_end_and_only_for_shapes_that_exist() {
    // the container names the first member (and a shape that is gone); only the second member names the container
    let (engine, ids) = drawing(|ids| vec![(0, format!("SUM(DEPENDSON(1,{},{}))", sheet(&ids[1]), sheet("999"))), (2, format!("SUM(DEPENDSON(4,{}))", sheet(&ids[0])))]);
    let page = page(&engine);
    assert_eq!(page.containers.len(), 1, "{:?}", page.containers);
    let record = &page.containers[0];
    assert_eq!((record["visioId"].as_str(), record["kind"].as_str()), (Some(ids[0].as_str()), Some("container")));
    assert_eq!(record["members"], serde_json::json!([ids[1], ids[2]]));
    for (shape, member) in [(0, false), (1, true), (2, true), (3, false)] {
        assert_eq!(of(page, &ids[shape]).containers.contains(&ids[0]), member, "shape {shape}");
        assert!(of(page, &ids[shape]).list_of.is_empty());
    }
}

#[test]
fn a_list_keeps_its_items_apart_from_members_and_a_shape_can_belong_to_both() {
    let (engine, ids) = drawing(|ids| {
        vec![(0, format!("SUM(DEPENDSON(1,{}))", sheet(&ids[1]))), (3, format!("SUM(DEPENDSON(2,{}))", sheet(&ids[1])))]
    });
    let page = page(&engine);
    let kinds: Vec<&str> = page.containers.iter().filter_map(|record| record["kind"].as_str()).collect();
    assert!(kinds.contains(&"container") && kinds.contains(&"list"), "{kinds:?}");
    let shape = of(page, &ids[1]);
    assert_eq!((&shape.containers, &shape.list_of), (&vec![ids[0].clone()], &vec![ids[3].clone()]));
}

#[test]
fn a_drawing_without_membership_has_no_containers() {
    let (engine, _) = drawing(|_| Vec::new());
    assert!(page(&engine).containers.is_empty() && page(&engine).shapes.iter().all(|shape| shape.containers.is_empty()));
}

/// The frame holding the first two shapes (the second one also stated from its own end), the fourth shape outside.
fn framed() -> (Engine, Vec<String>) {
    drawing(|ids| {
        vec![
            (0, format!("SUM(DEPENDSON(1,{},{}))", sheet(&ids[1]), sheet(&ids[2]))),
            (1, format!("SUM(DEPENDSON(4,{}))", sheet(&ids[0]))),
            (2, format!("SUM(DEPENDSON(4,{}))", sheet(&ids[0]))),
        ]
    })
}

fn present(engine: &Engine) -> Vec<String> {
    page(engine).shapes.iter().filter_map(|shape| shape.visio_id.clone()).collect()
}

fn xml(engine: &Engine) -> String {
    let package = engine.package.as_ref().unwrap();
    package.text(&package.pages().unwrap()[0].part).unwrap().to_string()
}

#[test]
fn deleting_a_member_takes_its_reference_out_of_the_container() {
    let (mut engine, ids) = framed();
    engine.edit(0, 4, &ids[1], 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert!(!xml(&engine).contains(&sheet(&ids[1])), "no cell names the deleted shape");
    assert_eq!(page(&engine).containers[0]["members"], serde_json::json!([ids[2]]));
    // the last member: the term stays, empty, and the container has no record
    engine.edit(0, 4, &ids[2], 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert!(page(&engine).containers.is_empty() && xml(&engine).contains("DEPENDSON(1)"));
    assert!(present(&engine).contains(&ids[0]), "the container stays");
}

#[test]
fn deleting_a_container_deletes_what_it_holds_in_one_step() {
    let (mut engine, ids) = framed();
    let before = (present(&engine), engine.undo_depth());
    engine.edit(0, 4, &ids[0], 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(present(&engine), [ids[3].clone()]);
    assert_eq!(engine.undo_depth(), before.1 + 1);
    engine.undo().unwrap();
    assert_eq!(present(&engine), before.0);
    assert_eq!(page(&engine).containers.len(), 1);
}

#[test]
fn a_pasted_container_brings_its_members_and_holds_the_copies() {
    let (mut engine, ids) = framed();
    assert_eq!(engine.copy(0, &[ids[0].clone()]).unwrap(), 3);
    let made = engine.paste(0, 0.5, -0.5).unwrap();
    assert_eq!(made.len(), 3);
    let page = page(&engine);
    assert_eq!(page.containers.len(), 2, "{:?}", page.containers);
    let copy = page.containers.iter().find(|record| record["visioId"].as_str() == Some(made[0].as_str())).expect("the copy is a container");
    assert_eq!(copy["members"], serde_json::json!(made[1..]));
    let original = page.containers.iter().find(|record| record["visioId"].as_str() == Some(ids[0].as_str())).unwrap();
    assert_eq!(original["members"], serde_json::json!([ids[1], ids[2]]), "the originals are unchanged");
}

#[test]
fn a_member_copied_alone_is_not_in_the_container() {
    let (mut engine, ids) = framed();
    engine.copy(0, &[ids[1].clone()]).unwrap();
    let made = engine.paste(0, 0.5, -0.5).unwrap();
    assert!(of(page(&engine), &made[0]).containers.is_empty(), "{:?}", page(&engine).containers);
    assert_eq!(page(&engine).containers[0]["members"], serde_json::json!([ids[1], ids[2]]));
}

#[test]
fn nested_containers_go_with_the_outer_one() {
    let (engine, ids) = drawing(|ids| vec![(0, format!("SUM(DEPENDSON(1,{}))", sheet(&ids[1]))), (1, format!("SUM(DEPENDSON(1,{}))", sheet(&ids[2])))]);
    assert_eq!(engine.with_contents(0, &[ids[0].clone()]), ids[..3]);
    assert_eq!(engine.with_contents(0, &[ids[3].clone(), ids[3].clone()]), [ids[3].clone()]);
}

/// Where each shape of the first page is, by sheet ID.
fn places(engine: &Engine) -> std::collections::BTreeMap<String, (f64, f64)> {
    page(engine).shapes.iter().filter_map(|shape| shape.visio_id.clone().map(|id| (id, (shape.x, shape.y)))).collect()
}

/// How far shape `id` went between two states, in scene pixels.
fn went(before: &std::collections::BTreeMap<String, (f64, f64)>, engine: &Engine, id: &str) -> (i64, i64) {
    let now = places(engine)[id];
    ((now.0 - before[id].0).round() as i64, (now.1 - before[id].1).round() as i64)
}

#[test]
fn moving_a_container_moves_what_it_holds_by_the_same_way_in_one_step() {
    let (mut engine, ids) = framed();
    let (before, depth) = (places(&engine), engine.undo_depth());
    engine.edit(0, 2, &ids[0], 1.0, -0.5, 0.0, 0.0, 0).unwrap();
    let frame = went(&before, &engine, &ids[0]);
    assert!(frame.0 > 0 && frame.1 > 0, "right and down on the screen: {frame:?}");
    assert_eq!((went(&before, &engine, &ids[1]), went(&before, &engine, &ids[2])), (frame, frame));
    assert_eq!(went(&before, &engine, &ids[3]), (0, 0), "a shape outside stays");
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(page(&engine).containers[0]["members"], serde_json::json!([ids[1], ids[2]]));
}

#[test]
fn a_selection_with_a_container_and_its_member_moves_each_once() {
    let (mut engine, ids) = framed();
    let before = places(&engine);
    engine.edit(0, 5, &format!("{}\n{}\n{}", ids[1], ids[0], ids[3]), 1.0, 0.0, 0.0, 0.0, 0).unwrap();
    let frame = went(&before, &engine, &ids[0]);
    for id in &ids[1..] {
        assert_eq!(went(&before, &engine, id), frame, "{id}");
    }
}

#[test]
fn moving_a_member_leaves_the_container_where_it_is() {
    let (mut engine, ids) = framed();
    let before = places(&engine);
    engine.edit(0, 2, &ids[1], 0.25, 0.0, 0.0, 0.0, 0).unwrap();
    assert!(went(&before, &engine, &ids[1]).0 > 0);
    assert_eq!((went(&before, &engine, &ids[0]), went(&before, &engine, &ids[2])), ((0, 0), (0, 0)));
}

#[test]
fn a_connector_leaving_a_container_follows_while_the_move_is_previewed() {
    let (mut engine, ids) = framed();
    let line = engine.add_connector(0, &ids[1], None, &ids[3], None).unwrap();
    // dragging the frame moves the glued member, so its connector has a new route
    let routes: serde_json::Value = serde_json::from_str(&engine.preview_move(0, &[ids[0].clone()], (0.0, 1.0)).unwrap()).unwrap();
    assert!(routes.as_array().unwrap().iter().any(|route| route["id"].as_str() == Some(line.as_str())), "{routes}");
}

fn members(engine: &Engine) -> Vec<String> {
    let mut all: Vec<String> = page(engine).containers.iter().filter_map(|record| record["members"].as_array()).flatten().filter_map(|id| id.as_str().map(str::to_string)).collect();
    all.sort();
    all
}

#[test]
fn a_shape_moved_out_leaves_its_container_and_one_moved_in_joins_it() {
    let (mut engine, ids) = framed();
    let both = members(&engine);
    // a small move inside changes nothing
    engine.edit(0, 2, &ids[1], 0.25, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(members(&engine), both);
    let depth = engine.undo_depth();
    // far out to the right
    engine.edit(0, 2, &ids[1], 8.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(members(&engine), [ids[2].clone()]);
    assert!(of(page(&engine), &ids[1]).containers.is_empty() && !xml(&engine).contains(&format!("DEPENDSON(1,{},", sheet(&ids[1]))));
    assert_eq!(engine.undo_depth(), depth + 1, "one step with the move");
    engine.undo().unwrap();
    assert_eq!(members(&engine), both, "undo brings both back");
    // the shape outside is brought wholly inside: both ends say so
    engine.edit(0, 2, &ids[3], -5.0, 1.5, 0.0, 0.0, 0).unwrap();
    assert!(members(&engine).contains(&ids[3]), "{:?}", page(&engine).containers);
    assert_eq!(of(page(&engine), &ids[3]).containers, [ids[0].clone()]);
    assert!(xml(&engine).matches(&sheet(&ids[0])).count() >= 3);
}

#[test]
fn a_shape_only_partly_over_a_container_does_not_join_and_the_containers_own_move_changes_nothing() {
    let (mut engine, ids) = framed();
    let both = members(&engine);
    engine.edit(0, 2, &ids[3], -1.5, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(members(&engine), both, "across the edge");
    engine.edit(0, 2, &ids[0], 20.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(members(&engine), both, "the frame takes its members and gains nothing it passes");
}

#[test]
fn a_new_container_holds_the_shapes_lies_behind_them_and_moves_them() {
    let (mut engine, ids) = drawing(|_| Vec::new());
    let held = [ids[1].clone(), ids[2].clone()];
    let depth = engine.undo_depth();
    let made = engine.insert_container(0, &held).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(engine.container_members(0, &made).map(|mut m| { m.sort(); m }), Some(held.to_vec()));
    let shown = page(&engine);
    let frame = of(shown, &made);
    assert_eq!(frame.label, "Container");
    for id in &held {
        let member = of(shown, id);
        assert_eq!(member.containers, [made.clone()]);
        assert!(member.x > frame.x && member.y > frame.y && member.x + member.w < frame.x + frame.w && member.y + member.h < frame.y + frame.h, "inside");
        assert!(member.z > frame.z, "in front of the container");
    }
    // room for the heading above the topmost member
    assert!(of(shown, &held[0]).y - frame.y > 20.0);
    let before = places(&engine);
    engine.edit(0, 2, &made, 1.0, -1.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(went(&before, &engine, &held[0]), went(&before, &engine, &made));
    // written to the file: it reads back the same
    let mut again = Engine::new();
    again.open(engine.export().unwrap().to_vec()).unwrap();
    assert_eq!(again.container_members(0, &made).map(|m| m.len()), Some(2));
    engine.undo().unwrap();
    engine.undo().unwrap();
    assert!(page(&engine).containers.is_empty() && !present(&engine).contains(&made));
    assert!(engine.insert_container(0, &[]).is_err() && engine.insert_container(0, &["999".to_string()]).is_err());
}

#[test]
fn a_container_grows_to_hold_a_shape_dropped_near_its_edge() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 2.0, 2.0, 3.0, 3.0).unwrap();
    let b = engine.draw(0, 0, 5.0, 2.0, 6.0, 3.0).unwrap();
    let made = engine.insert_container(0, &[a.clone(), b.clone()]).unwrap();
    let outside = engine.draw(0, 0, 9.0, 7.0, 10.0, 8.0).unwrap();
    let frame = |engine: &Engine, id: &str| {
        let shape = of(page(engine), id);
        (shape.x, shape.y, shape.w, shape.h)
    };
    let before = frame(&engine, &made);
    let loose = frame(&engine, &outside);
    // put the outside shape wholly inside the frame, just clear of the left edge and below the heading
    let target = (before.0 + 2.0, before.1 + 40.0);
    let depth = engine.undo_depth();
    engine.edit(0, 2, &outside, (target.0 - loose.0) / 96.0, -(target.1 - loose.1) / 96.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "the move and the growth are one undo step");
    assert!(engine.container_members(0, &made).unwrap().contains(&outside));
    let after = frame(&engine, &made);
    assert!(after.0 < before.0 - 5.0, "the container grew left: {before:?} -> {after:?}");
    // its margin is kept between the new member and the container's edge
    let margin = layoutcraft_vsdx::containers::MARGIN * 96.0;
    assert!((frame(&engine, &outside).0 - after.0 - margin).abs() < 1.0, "{:?} in {after:?}", frame(&engine, &outside));
    // undo takes the membership and the growth with it
    engine.undo().unwrap();
    assert_eq!(frame(&engine, &made), before);
    assert!(!engine.container_members(0, &made).unwrap().contains(&outside));
}

#[test]
fn a_containers_margin_and_resize_setting_are_read_and_changed_in_one_step() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 2.0, 2.0, 3.0, 3.0).unwrap();
    let outside = engine.draw(0, 0, 9.0, 7.0, 10.0, 8.0).unwrap();
    let made = engine.insert_container(0, std::slice::from_ref(&a)).unwrap();
    let settings = engine.container_settings(0, &made).expect("a container");
    assert!((settings.0 - layoutcraft_vsdx::containers::MARGIN).abs() < 1e-9 && settings.1);
    let depth = engine.undo_depth();
    engine.set_container_margin(0, &made, 0.25).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert!((engine.container_settings(0, &made).unwrap().0 - 0.25).abs() < 1e-9);
    engine.set_container_resize(0, &made, false).unwrap();
    assert_eq!(engine.undo_depth(), depth + 2);
    assert!(!engine.container_settings(0, &made).unwrap().1);
    // with growing off a joining shape leaves the frame as it was
    let frame = |engine: &Engine| {
        let shape = of(page(engine), &made);
        (shape.x, shape.y, shape.w, shape.h)
    };
    let loose = frame(&engine);
    let target = (loose.0 + 2.0, loose.1 + 40.0);
    let dropped = of(page(&engine), &outside);
    engine.edit(0, 2, &outside, (target.0 - dropped.x) / 96.0, -(target.1 - dropped.y) / 96.0, 0.0, 0.0, 0).unwrap();
    assert!(engine.container_members(0, &made).unwrap().contains(&outside));
    assert_eq!(frame(&engine), loose, "the frame does not grow when that setting is off");
    // undo the move, then the setting
    engine.undo().unwrap();
    engine.undo().unwrap();
    assert!(engine.container_settings(0, &made).unwrap().1);
    // what is not a container has no settings and cannot be changed
    assert!(engine.container_settings(0, &a).is_none());
    assert!(engine.set_container_margin(0, &a, 0.2).is_err() && engine.set_container_resize(0, &a, true).is_err());
    assert!(engine.set_container_margin(0, &made, -1.0).is_err());
}

#[test]
fn fitting_a_container_puts_its_edges_a_margin_and_a_heading_room_from_its_members() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    let b = engine.draw(0, 0, 5.0, 1.0, 7.0, 3.0).unwrap();
    let made = engine.insert_container(0, &[a.clone(), b.clone()]).unwrap();
    let frame = |engine: &Engine, id: &str| {
        let shape = of(page(engine), id);
        (shape.x, shape.y, shape.w, shape.h)
    };
    // a container much larger than what it holds, so fitting has something to do
    let (_, _, width, height) = frame(&engine, &made);
    engine.edit(0, 1, &made, width * 2.0, height * 2.0, 0.5, 0.5, 0).unwrap();
    let enlarged = frame(&engine, &made);
    let depth = engine.undo_depth();
    engine.fit_container(0, &made).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let (x, y, w, h) = frame(&engine, &made);
    let (first, second) = (frame(&engine, &a), frame(&engine, &b));
    let union = (first.0.min(second.0), first.1.min(second.1), (first.0 + first.2).max(second.0 + second.2), (first.1 + first.3).max(second.1 + second.3));
    let margin = layoutcraft_vsdx::containers::MARGIN * 96.0;
    let heading = layoutcraft_vsdx::containers::HEADING * 96.0;
    let near = |got: f64, want: f64| (got - want).abs() < 1.0;
    assert!(near(x, union.0 - margin), "left: {x} against {union:?}");
    assert!(near(x + w, union.2 + margin), "right: {}", x + w);
    assert!(near(y, union.1 - margin - heading), "top keeps the heading room: {y} against {union:?}");
    assert!(near(y + h, union.3 + margin), "bottom: {}", y + h);
    // the members stay where they were
    assert_eq!((frame(&engine, &a), frame(&engine, &b)), (first, second));
    // undo puts the loose frame back
    engine.undo().unwrap();
    assert_eq!(frame(&engine, &made), enlarged);
    // and what is not a container is refused
    assert!(engine.fit_container(0, &a).is_err());
}

#[test]
fn a_new_containers_heading_room_stays_at_its_top_when_it_is_resized() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 2.0, 4.0, 3.0, 5.0).unwrap();
    let made = engine.insert_container(0, &[a.clone()]).unwrap();
    // the container and the member that holds the room for its heading: (top, width, height)
    let frames = |engine: &Engine| {
        let page = &engine.document().unwrap().pages[0];
        let of = |shape: &layoutcraft_model::Shape| (shape.y, shape.w, shape.h);
        let container = page.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(made.as_str())).map(of).unwrap();
        let heading = page.shapes.iter().find(|shape| shape.visio_id.as_deref() != Some(made.as_str()) && shape.group.is_some()).map(of).unwrap();
        (container, heading)
    };
    let (container, heading) = frames(&engine);
    assert!((heading.0 - container.0).abs() < 0.5 && (heading.1 - container.1).abs() < 0.5 && heading.2 < container.2, "{container:?} {heading:?}");
    engine.edit(0, 1, &made, container.1 / 96.0 * 1.5, container.2 / 96.0 * 2.0, 0.0, 0.0, 0).unwrap();
    let (larger, kept) = frames(&engine);
    assert!(larger.1 > container.1 * 1.4 && larger.2 > container.2 * 1.9, "{larger:?}");
    assert!((kept.0 - larger.0).abs() < 0.5 && (kept.1 - larger.1).abs() < 0.5 && (kept.2 - heading.2).abs() < 0.5, "{larger:?} {kept:?}");
}
