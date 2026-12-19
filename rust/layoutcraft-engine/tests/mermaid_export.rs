//! A page written as Mermaid flowchart text (docs/48-features.md): nodes, links and text, and the text reads back to the same chart.
use layoutcraft_engine::mermaid::parse;
use layoutcraft_engine::{EndTarget, Engine};

const TEXT: &str = "flowchart TD\n  A[Start] --> B{Ok?}\n  B -->|yes| C[Go]\n  B -->|no| D[Stop]\n  C --> E((End))\n  D --> E";

#[test]
fn an_imported_chart_is_written_as_mermaid_text_that_reads_back() {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let imported = engine.import_mermaid(TEXT, "Flow").unwrap();
    let made = engine.export_mermaid(imported.page).unwrap();
    assert_eq!((made.nodes, made.links), (5, 5));
    assert!(made.text.starts_with("flowchart TD"), "{}", made.text);
    let read = parse(&made.text).unwrap();
    assert_eq!((read.node_count(), read.edge_count(), read.direction()), (5, 5, "TD"));
    // the text imports again to the same labels and link texts
    let mut again = Engine::default();
    again.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let second = again.import_mermaid(&made.text, "Again").unwrap();
    assert_eq!((second.nodes, second.connectors), (5, 5));
    let page = &again.document().unwrap().pages[second.page];
    for wanted in ["Start", "Ok?", "Go", "Stop", "End"] {
        assert!(page.shapes.iter().any(|s| s.label == wanted), "{wanted} is in the drawing again");
    }
    let link_labels: Vec<&str> = page.connectors.iter().map(|c| c.label.as_str()).collect();
    assert!(link_labels.contains(&"yes") && link_labels.contains(&"no"), "{link_labels:?}");
    assert!(made.notes.iter().any(|n| n.contains("positions")), "{:?}", made.notes);
}

#[test]
fn a_left_to_right_chart_keeps_its_direction_and_a_loose_connector_is_reported() {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let imported = engine.import_mermaid("graph LR\nA --> B --> C", "Across").unwrap();
    let made = engine.export_mermaid(imported.page).unwrap();
    assert!(made.text.starts_with("flowchart LR"), "{}", made.text);
    assert!(parse(&made.text).unwrap().direction() == "LR");

    // a triangle is not a node; a connector whose end is loose cannot be a link
    let mut other = Engine::default();
    other.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let a = other.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    other.draw(0, 4, 1.0, 4.0, 3.0, 5.0).unwrap();
    let loose = other.add_connector_between(0, &EndTarget::Glue(a.clone(), None), &EndTarget::Free(5.0, 4.0)).unwrap();
    assert!(!loose.is_empty());
    let made = other.export_mermaid(0).unwrap();
    assert_eq!((made.nodes, made.links), (1, 0));
    let said = made.notes.join(" | ");
    assert!(said.contains("not a plain box") && said.contains("without two glued shape ends"), "{said}");
}
