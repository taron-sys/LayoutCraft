//! The built-in templates (File > New from template): each one starts a drawing with shapes and, where it makes sense, glued connectors, on US
//! Letter or A4, without an undo history.
use layoutcraft_engine::{Engine, BUILTIN_TEMPLATES};

fn counts(engine: &Engine) -> (usize, usize) {
    let page = &engine.document().unwrap().pages[0];
    (page.shapes.len(), page.connectors.len())
}

#[test]
fn every_built_in_template_makes_a_drawing_with_its_own_shapes() {
    assert!(BUILTIN_TEMPLATES.len() >= 3);
    for (id, name, _) in BUILTIN_TEMPLATES {
        let mut engine = Engine::new();
        engine.new_from_builtin(id, false).unwrap_or_else(|e| panic!("{id}: {e}"));
        let (shapes, connectors) = counts(&engine);
        assert!(shapes >= 5, "{id} has shapes ({shapes})");
        assert_eq!(engine.undo_depth(), 0, "{id}: a new drawing has nothing to undo");
        let model = serde_json::to_value(engine.document().unwrap()).unwrap();
        let labels: Vec<&str> = model["pages"][0]["shapes"].as_array().unwrap().iter().filter_map(|s| s["label"].as_str()).collect();
        assert!(labels.iter().any(|l| !l.is_empty()), "{id} ({name}) has text: {labels:?}");
        if matches!(*id, "flowchart" | "org-chart" | "network") {
            assert!(connectors >= 4, "{id} has connectors ({connectors})");
        }
        // the template survives a save and a reopen
        let bytes = engine.export().unwrap().to_vec();
        let mut again = Engine::new();
        again.open(bytes).unwrap();
        assert_eq!(counts(&again), (shapes, connectors), "{id}: saved and read again");
    }
    let mut engine = Engine::new();
    assert!(engine.new_from_builtin("no-such-template", false).is_err());
}

#[test]
fn the_page_is_a4_when_metric_and_us_letter_when_not_and_the_shapes_stay_on_it() {
    for (id, _, _) in BUILTIN_TEMPLATES {
        for (metric, width, height) in [(false, 11.0, 8.5), (true, 11.693, 8.268)] {
            let mut engine = Engine::new();
            engine.new_from_builtin(id, metric).unwrap_or_else(|e| panic!("{id}: {e}"));
            let model = serde_json::to_value(engine.document().unwrap()).unwrap();
            let shapes = model["pages"][0]["shapes"].as_array().unwrap();
            for s in shapes {
                let f = |k: &str| s[k].as_f64().unwrap();
                assert!(f("x") >= 0.0 && f("y") >= 0.0 && f("x") + f("w") <= width * 96.0 + 1.0 && f("y") + f("h") <= height * 96.0 + 1.0, "{id}: a shape inside the {width} x {height} page: {s}");
            }
        }
    }
}
