//! The caption of a group that has no geometry of its own (measured in Visio, docs/04). Drawings made here, by our writer.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::writer::{patch_page_cells, ShapeCellPatch};

/// Two shapes grouped, the group saying "Caption", with its `DisplayMode` cell as given.
fn drawing(mode: Option<&str>) -> Engine {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let ids: Vec<String> = [1.0, 5.0].iter().map(|x| engine.draw(0, 0, *x, 3.0, x + 1.0, 4.0).unwrap()).collect();
    let group = engine.group_op(0, 0, &ids.join("
")).unwrap();
    let group: Vec<String> = serde_json::from_str(&group).unwrap_or_else(|_| vec![group.clone()]);
    engine.edit(0, 8, &format!("{}
Caption", group[0]), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    if let Some(mode) = mode {
        let bytes = patch_page_cells(engine.package.as_ref().unwrap(), 0, &[ShapeCellPatch::new(&group[0]).set("DisplayMode", mode)]).unwrap();
        engine.open(bytes).unwrap();
    }
    engine
}

fn captions(engine: &Engine) -> usize {
    engine.document().unwrap().pages[0].shapes.iter().filter(|shape| shape.label == "Caption").count()
}

#[test]
fn a_group_shows_its_caption_unless_it_is_set_to_hide_itself() {
    for (mode, shown) in [(None, 1), (Some("2"), 1), (Some("1"), 1), (Some("0"), 0)] {
        let engine = drawing(mode);
        assert_eq!(captions(&engine), shown, "DisplayMode {mode:?}");
        let svg = layoutcraft_render::to_svg(&layoutcraft_render::scene_from_document(engine.document().unwrap(), 0).unwrap());
        assert_eq!(svg.contains("Caption"), shown == 1, "DisplayMode {mode:?}");
        assert_eq!(engine.document().unwrap().pages[0].shapes.len(), 2 + shown, "the members are drawn either way");
    }
}

#[test]
fn the_caption_stands_in_front_of_the_members_or_behind_them() {
    let order = |mode: Option<&str>| {
        let engine = drawing(mode);
        let shapes = &engine.document().unwrap().pages[0].shapes;
        let at = |label: bool| shapes.iter().filter(|shape| (shape.label == "Caption") == label).map(|shape| shape.z.unwrap()).collect::<Vec<_>>();
        (at(true)[0], at(false))
    };
    let (front, members) = order(None);
    assert!(members.iter().all(|z| front > *z), "{front} {members:?}");
    let (behind, members) = order(Some("1"));
    assert!(members.iter().all(|z| behind < *z), "{behind} {members:?}");
}
