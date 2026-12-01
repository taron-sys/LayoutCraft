//! A container whose instance writes no members of its own is drawn from its master (a stencil's preview is such an
//! instance). Drawings made here, by our writer; the container is written into the master's part.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::writer::write_package_edit;

#[test]
fn a_container_without_written_members_shows_what_its_master_holds() {
    let mut engine = Engine::new();
    engine.new_blank(4.0, 3.0, false, "Page-1").unwrap();
    let stencil: serde_json::Value = serde_json::from_str(&engine.stencil_builtin().unwrap()).unwrap();
    engine.stencil_drop(0, stencil["index"].as_u64().unwrap() as usize, "1", 2.0, 1.5).unwrap();
    let package = engine.package.as_ref().unwrap();
    let page = package.pages().unwrap()[0].part.clone();
    let master = "visio/masters/master1.xml".to_string();
    let master_xml = package.text(&master).unwrap().to_string();
    // the master's rectangle becomes the one member of a group that says it is a container
    let from = master_xml.find("<Shape ID='5'").unwrap();
    let to = from + master_xml[from..].find("</Shape>").unwrap() + "</Shape>".len();
    let member = master_xml[from..to].replacen("ID='5'", "ID='6'", 1);
    let cells: String = [("PinX", 1.0), ("PinY", 0.5), ("Width", 2.0), ("Height", 1.0), ("LocPinX", 1.0), ("LocPinY", 0.5)].iter().map(|(name, value)| format!("<Cell N='{name}' V='{value}'/>")).collect();
    let group = format!("<Shape ID='5' Type='Group'>{cells}<Section N='User'><Row N='msvShapeCategories'><Cell N='Value' V='Container' U='STR'/></Row></Section><Shapes>{member}</Shapes></Shape>");
    let master_xml = format!("{}{group}{}", &master_xml[..from], &master_xml[to..]);
    let instance = format!("<Shapes><Shape ID='1' Type='Group' Master='1'>{cells}</Shape></Shapes>");
    let xml = package.text(&page).unwrap().to_string();
    let (from, to) = (xml.find("<Shapes>").unwrap(), xml.rfind("</Shapes>").unwrap() + "</Shapes>".len());
    let page_xml = format!("{}{instance}{}", &xml[..from], &xml[to..]);
    let parts = [(page, page_xml.into_bytes()), (master, master_xml.into_bytes())].into();
    let bytes = write_package_edit(package, parts, &[]).unwrap();
    let mut read = Engine::new();
    read.open(bytes).unwrap();
    let shapes = &read.document().unwrap().pages[0].shapes;
    assert!(shapes.iter().any(|shape| !shape.parts.is_empty() && shape.w > 100.0), "{:?}", shapes.iter().map(|s| (s.w, s.h, s.parts.len())).collect::<Vec<_>>());
}
