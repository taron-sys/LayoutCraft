//! A page written as Mermaid flowchart text (todo T2-03: export as Mermaid). The subset is the one the Mermaid reader of
//! `mermaid.rs` draws: shapes as nodes (rectangles, rounded boxes, ellipses, diamonds), glued connectors as arrows with their
//! text. Whatever cannot be said in that subset is reported in `notes`, never dropped silently.
use serde_json::{json, Value};

use crate::excalidraw_export::{classify, Kind};
use crate::Engine;

/// The result of `Engine::export_mermaid`: the text and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct MermaidExport {
    pub text: String,
    pub nodes: usize,
    pub links: usize,
    pub notes: Vec<String>,
}

impl MermaidExport {
    pub fn to_json(&self) -> Value {
        json!({"text": self.text, "nodes": self.nodes, "links": self.links, "notes": self.notes})
    }
}

fn text_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn id_string(v: &Value) -> String {
    match v.get("visioId") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => match v.get("id") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => "undefined".to_string(),
        },
    }
}

fn end_id(e: Option<&Value>) -> String {
    let raw = match e.and_then(|e| e.get("shapeId")) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    raw.replacen("shape:visio:", "", 1)
}

/// The label in a Mermaid node: quotes become Mermaid's `#quot;`, line breaks `<br/>`.
fn node_text(label: &str) -> String {
    label.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "<br/>").replace('"', "#quot;").trim().to_string()
}

fn note(notes: &mut Vec<String>, text: String) {
    if !notes.contains(&text) {
        notes.push(text);
    }
}

/// The kind of a node, or None for a shape that is not a plain closed outline.
fn node_kind(shape: &Value) -> Option<Kind> {
    match text_of(shape, "type") {
        "rect" => Some(Kind::Rectangle),
        "custom" => {
            let parts = shape.get("parts").and_then(Value::as_array)?;
            if parts.is_empty() {
                return None;
            }
            let w = shape.get("w").and_then(Value::as_f64).unwrap_or(0.0);
            let h = shape.get("h").and_then(Value::as_f64).unwrap_or(0.0);
            match classify(parts, w, h).0 {
                Kind::Polyline => None,
                kind => Some(kind),
            }
        }
        _ => None,
    }
}

impl Engine {
    /// Page `page` as Mermaid `flowchart` text: shapes as nodes, glued connectors between them as links. What is not written is in
    /// `notes`.
    pub fn export_mermaid(&self, page: usize) -> Result<MermaidExport, String> {
        let document = self.document().ok_or("no document")?;
        let model = serde_json::to_value(document).map_err(|e| e.to_string())?;
        let page_value = model["pages"].get(page).ok_or("There is no such page to export")?;
        let shapes: &[Value] = page_value["shapes"].as_array().map_or(&[], Vec::as_slice);

        struct Node {
            mermaid_id: String,
            text: String,
            open: &'static str,
            close: &'static str,
            cx: f64,
            cy: f64,
        }
        let mut nodes: Vec<Node> = Vec::new();
        let mut by_shape: std::collections::HashMap<String, usize> = Default::default();
        let mut notes: Vec<String> = Vec::new();
        let mut skipped_shapes = 0usize;
        let mut empty_labels = 0usize;
        for shape in shapes {
            if shape.get("layerHidden").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let Some(kind) = node_kind(shape) else {
                skipped_shapes += 1;
                continue;
            };
            let id = id_string(shape);
            if by_shape.contains_key(&id) {
                continue;
            }
            let mermaid_id = format!("n{}", nodes.len() + 1);
            let label = node_text(text_of(shape, "label"));
            if label.is_empty() {
                empty_labels += 1;
            }
            let rounded = shape.get("rounding").and_then(Value::as_f64).unwrap_or(0.0) > 0.0;
            let (open, close) = match kind {
                Kind::Ellipse => ("((", "))"),
                Kind::Diamond => ("{", "}"),
                Kind::Rectangle if rounded => ("(", ")"),
                _ => ("[", "]"),
            };
            let (x, y, w, h) = (
                shape.get("x").and_then(Value::as_f64).unwrap_or(0.0),
                shape.get("y").and_then(Value::as_f64).unwrap_or(0.0),
                shape.get("w").and_then(Value::as_f64).unwrap_or(0.0),
                shape.get("h").and_then(Value::as_f64).unwrap_or(0.0),
            );
            by_shape.insert(id, nodes.len());
            nodes.push(Node { mermaid_id, text: label, open, close, cx: x + w / 2.0, cy: y + h / 2.0 });
        }
        if nodes.is_empty() {
            return Err("the page has no shapes that can be written as Mermaid nodes".to_string());
        }
        if skipped_shapes > 0 {
            note(&mut notes, format!("{skipped_shapes} shape(s) that are not a plain box, ellipse or diamond are not written"));
        }
        if empty_labels > 0 {
            note(&mut notes, "a shape without text comes back with its node id as text".to_string());
        }

        // the direction follows the spread of the nodes: left to right when they lie wider than tall
        let (min_x, max_x) = nodes.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), n| (a.min(n.cx), b.max(n.cx)));
        let (min_y, max_y) = nodes.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), n| (a.min(n.cy), b.max(n.cy)));
        let direction = if (max_x - min_x) > (max_y - min_y) * 1.2 { "LR" } else { "TD" };

        let mut text = format!("flowchart {direction}\n");
        for n in &nodes {
            let lines = format!("  {}{}\"{}\"{}\n", n.mermaid_id, n.open, n.text, n.close);
            text.push_str(&lines);
        }
        let mut links = 0usize;
        let mut loose = 0usize;
        for c in page_value["connectors"].as_array().map_or(&[][..], Vec::as_slice) {
            let (from_key, to_key) = (end_id(c.get("from")), end_id(c.get("to")));
            let (Some(&from), Some(&to)) = (by_shape.get(&from_key), by_shape.get(&to_key)) else {
                loose += 1;
                continue;
            };
            let mut label = node_text(text_of(c, "label"));
            if label.contains('|') {
                label = label.replace('|', "/");
                note(&mut notes, "a | in a link's text is written as /".to_string());
            }
            if label.is_empty() {
                text.push_str(&format!("  {} --> {}\n", nodes[from].mermaid_id, nodes[to].mermaid_id));
            } else {
                text.push_str(&format!("  {} -->|{}| {}\n", nodes[from].mermaid_id, label, nodes[to].mermaid_id));
            }
            links += 1;
        }
        if loose > 0 {
            note(&mut notes, format!("{loose} connector(s) without two glued shape ends are not written"));
        }
        note(&mut notes, "positions, colours and styles are not written: Mermaid stores no layout".to_string());
        Ok(MermaidExport { text, nodes: nodes.len(), links, notes })
    }
}

#[cfg(test)]
mod tests {
    use crate::Engine;

    #[test]
    fn a_page_writes_nodes_links_and_dirties_into_mermaid_text() {
        let mut engine = Engine::default();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 1, 1.0, 1.0, 3.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{a}\nStart"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let b = engine.draw(0, 3, 5.0, 1.0, 7.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{b}\n\"Yes\"?"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let c = engine.add_connector(0, &a, None, &b, None).unwrap();
        engine.edit(0, 8, &format!("{c}\nyes"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let made = engine.export_mermaid(0).unwrap();
        assert_eq!((made.nodes, made.links), (2, 1));
        assert!(made.text.starts_with("flowchart LR"), "{}", made.text);
        assert!(made.text.contains("n1(\"Start\")"), "{}", made.text);
        assert!(made.text.contains("n2{\"#quot;Yes#quot;?\"}"), "{}", made.text);
        assert!(made.text.contains("n1 -->|yes| n2"), "{}", made.text);
        assert!(made.notes.iter().any(|n| n.contains("positions")), "{:?}", made.notes);
        assert!(engine.export_mermaid(9).is_err());
        let mut empty = Engine::default();
        empty.new_blank(8.0, 6.0, false, "P").unwrap();
        assert!(empty.export_mermaid(0).is_err());
    }
}
