//! A shape the instance deleted from its master is not drawn, wherever it is written (docs/04). Drawings made here.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::{writer::write_package_edit, Package};

#[test]
fn a_deleted_group_member_is_not_drawn() {
    let mut blank = Engine::new();
    blank.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let package = Package::from_bytes(blank.export().unwrap()).unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let cells = |x: f64, y: f64, w: f64| -> String {
        [("PinX", x), ("PinY", y), ("Width", w), ("Height", 1.0), ("LocPinX", w / 2.0), ("LocPinY", 0.5)].iter().map(|(n, v)| format!("<Cell N='{n}' V='{v}'/>")).collect()
    };
    let member = |id: &str, extra: &str, text: &str| format!("<Shape ID='{id}' Type='Shape'{extra}>{}<Text>{text}</Text></Shape>", cells(1.5, 0.5, 2.0));
    let page = format!(
        "<?xml version='1.0' encoding='utf-8'?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes><Shape ID='1' Type='Group'>{}<Shapes>{}{}</Shapes></Shape>{}</Shapes></PageContents>",
        cells(4.0, 3.0, 4.0),
        member("2", "", "kept"),
        member("4294967295", " Del='1'", "deleted"),
        member("4294967295", " Del='1'", "deleted on the page"),
    );
    let bytes = write_package_edit(&package, [(part, page.into_bytes())].into(), &[]).unwrap();
    let mut engine = Engine::new();
    engine.open(bytes).unwrap();
    let labels: Vec<&str> = engine.document().unwrap().pages[0].shapes.iter().map(|shape| shape.label.as_str()).filter(|label| !label.is_empty()).collect();
    assert_eq!(labels, ["kept"]);
}

#[test]
fn what_an_instance_deleted_from_its_master_leaves_no_text_behind() {
    let mut engine = Engine::new();
    engine.new_blank(4.0, 3.0, false, "Page-1").unwrap();
    let stencil: serde_json::Value = serde_json::from_str(&engine.stencil_builtin().unwrap()).unwrap();
    engine.stencil_drop(0, stencil["index"].as_u64().unwrap() as usize, "1", 2.0, 1.5).unwrap();
    let package = engine.package.as_ref().unwrap();
    let page = package.pages().unwrap()[0].part.clone();
    let master = "visio/masters/master1.xml".to_string();
    // the rectangle master gets a second shape with text of its own, which the instance on the page deletes
    let master_xml = package.text(&master).unwrap().to_string();
    let from = master_xml.find("<Shape ID='5'").unwrap();
    let to = from + master_xml[from..].find("</Shape>").unwrap() + "</Shape>".len();
    let rectangle = &master_xml[from..to];
    let second = rectangle.replacen("ID='5'", "ID='9'", 1).replace("</Shape>", "<Text>from the master</Text></Shape>");
    let master_xml = master_xml.replacen(rectangle, &format!("{rectangle}{second}"), 1);
    let group = "<Shapes><Shape ID='1' Type='Group' Master='1'><Cell N='PinX' V='2'/><Cell N='PinY' V='1.5'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.5'/><Shapes><Shape ID='3' Type='Shape' MasterShape='5'/><Shape Del='1' MasterShape='9' ID='4294967295'/></Shapes></Shape></Shapes>";
    let xml = package.text(&page).unwrap().to_string();
    let (from, to) = (xml.find("<Shapes>").unwrap(), xml.rfind("</Shapes>").unwrap() + "</Shapes>".len());
    let page_xml = format!("{}{group}{}", &xml[..from], &xml[to..]);
    let parts = [(page, page_xml.into_bytes()), (master, master_xml.into_bytes())].into();
    let bytes = write_package_edit(package, parts, &[]).unwrap();
    let mut read = Engine::new();
    read.open(bytes).unwrap();
    let svg = read.svg(0, false).unwrap().unwrap();
    assert!(!svg.contains("master"), "{svg}");
}
