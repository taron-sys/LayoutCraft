//! A page is called by the name its tab shows. Drawings made here, by our writer; the two names are then made to differ.
use layoutcraft_engine::Engine;
use std::collections::BTreeMap;

fn renamed(edit: impl Fn(String) -> String) -> Engine {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Tab").unwrap();
    let package = engine.package.as_ref().unwrap();
    let part = "visio/pages/pages.xml".to_string();
    let xml = edit(package.text(&part).unwrap().to_string());
    let bytes = layoutcraft_vsdx::writer::write_package_edit(package, BTreeMap::from([(part, xml.into_bytes())]), &[]).unwrap();
    let mut read = Engine::new();
    read.open(bytes).unwrap();
    read
}

fn first_name(engine: &Engine) -> String {
    engine.document().unwrap().pages[0].name.clone()
}

#[test]
fn the_shown_name_wins_over_the_universal_one() {
    let engine = renamed(|xml| xml.replacen("NameU='Tab'", "NameU='Universal'", 1));
    assert_eq!(first_name(&engine), "Tab");
    let only_universal = renamed(|xml| xml.replacen(" Name='Tab'", "", 1).replacen("NameU='Tab'", "NameU='Universal'", 1));
    assert_eq!(first_name(&only_universal), "Universal");
}

#[test]
fn renaming_a_page_gives_it_that_name() {
    let mut engine = renamed(|xml| xml.replacen("NameU='Tab'", "NameU='Universal'", 1));
    engine.page_op(3, 0, 0, "Plan").unwrap();
    assert_eq!(first_name(&engine), "Plan");
}
