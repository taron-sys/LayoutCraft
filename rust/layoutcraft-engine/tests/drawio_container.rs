//! A filled draw.io container keeps the shapes it holds in front of it, whichever order the cells are stored in.
//! The file is our own, written by hand from draw.io's public XML layout.
use layoutcraft_engine::Engine;

fn drawing(order: &str) -> String {
    let container = r#"<mxCell id="box" value="Box" style="rounded=0;whiteSpace=wrap;html=1;fillColor=#dae8fc;container=1;collapsible=0;" vertex="1" parent="1"><mxGeometry x="40" y="40" width="200" height="120" as="geometry"/></mxCell>"#;
    let child = r#"<mxCell id="kid" value="Child" style="rounded=0;whiteSpace=wrap;html=1;fillColor=#f8cecc;" vertex="1" parent="box"><mxGeometry x="30" y="30" width="80" height="40" as="geometry"/></mxCell>"#;
    let cells = if order == "container first" { format!("{container}{child}") } else { format!("{child}{container}") };
    format!(r#"<mxfile><diagram name="C"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>{cells}</root></mxGraphModel></diagram></mxfile>"#)
}

#[test]
fn a_filled_drawio_container_is_drawn_behind_the_shapes_it_holds() {
    for order in ["container first", "child first"] {
        let mut engine = Engine::default();
        engine.import_drawio(drawing(order).as_bytes()).expect("imports");
        let model: serde_json::Value = serde_json::from_str(&engine.json().unwrap()).unwrap();
        let shapes = model["pages"][0]["shapes"].as_array().unwrap();
        let at = |name: &str| shapes.iter().position(|shape| shape["label"].as_str() == Some(name)).unwrap_or_else(|| panic!("no shape {name} in {shapes:?}"));
        let (container, child) = (at("Box"), at("Child"));
        assert!(container < child, "{order}: the filled container must be behind the shape it holds (Box at {container}, Child at {child})");
    }
}
