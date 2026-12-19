//! A GraphML graph drawn on a new page (docs/48-features.md): nodes, glued connectors, one undo step.
//! The GraphML text below is hand-written from the public element names of the GraphML format; it is our own test data.
use layoutcraft_engine::Engine;

const GRAPH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <key id="d0" for="node" attr.name="label" attr.type="string"/>
  <key id="d1" for="node" attr.name="shape" attr.type="string"/>
  <key id="d2" for="edge" attr.name="label" attr.type="string"/>
  <key id="d3" for="node" attr.name="colour" attr.type="string"/>
  <graph id="G" edgedefault="directed">
    <node id="n0"><data key="d0">Start</data></node>
    <node id="n1"><data key="d0">Check</data><data key="d1">diamond</data><data key="d3">red</data></node>
    <node id="n2"><data key="d0">Done</data></node>
    <edge id="e0" source="n0" target="n1"/>
    <edge id="e1" source="n1" target="n2"><data key="d2">yes</data></edge>
  </graph>
</graphml>"#;

#[test]
fn a_graphml_graph_becomes_a_page_of_shapes_and_connectors_in_one_undo_step() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let depth = engine.undo_depth();
    let done = engine.import_graphml(GRAPH, "Flow").unwrap();
    assert_eq!((done.nodes, done.connectors), (3, 2));
    assert!(done.losses.iter().any(|l| l.contains("colour")), "the extra node data is reported: {:?}", done.losses);
    assert_eq!(engine.undo_depth(), depth + 1);
    let model = serde_json::to_value(engine.document().unwrap()).unwrap();
    let page = &model["pages"][done.page];
    assert_eq!(page["name"], "Flow");
    let texts: Vec<String> = page["shapes"].as_array().unwrap().iter().map(|s| s["label"].as_str().unwrap_or("").to_string()).collect();
    for wanted in ["Start", "Check", "Done"] {
        assert!(texts.iter().any(|t| t == wanted), "{texts:?}");
    }
    assert!(page["connectors"].as_array().unwrap().iter().all(|c| c["from"]["shapeId"].is_string() && c["to"]["shapeId"].is_string()), "every connector is glued");
    assert!(engine.import_graphml("<svg xmlns=\"http://www.w3.org/2000/svg\"/>", "Bad").is_err());
    assert_eq!(engine.undo_depth(), depth + 1, "a refused text changes nothing");
    engine.undo().unwrap();
    assert_eq!(engine.page_count(), Some(1));
}
