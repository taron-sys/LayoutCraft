//! GraphML XML to shapes and connectors on a new page (todo T4-07). Written from the public GraphML format description
//! (graphml.graphdrawing.org): `graphml`, `key`, `default`, `graph`, `node`, `edge`, `data`, `port`, `desc`, `hyperedge`. No GraphML
//! library or tool code is used; the XML is parsed with `roxmltree`, bounded to `MAX_BYTES` and refusing a DTD. A subset is drawn: nodes
//! with the text of their `label` or `name` key (else the node id) and an optional `shape` key, edges with the text of their `label` or
//! `name` key. GraphML has no layout, so the drawing is the layered one of the Mermaid reader (`Engine::draw_flowchart`), top to bottom.
//! Whatever is read but not drawn is reported in `Import::losses`.
use std::collections::{BTreeMap, BTreeSet};

use crate::mermaid::{Edge, Flowchart, Import, Node, Shape, MAX_BYTES, MAX_NODES};
use crate::Engine;

const GRAPHML_NS: &str = "http://graphml.graphdrawing.org/xmlns";
/// The most XML nodes the reader accepts (the text is at most `MAX_BYTES`).
const MAX_XML_NODES: u32 = 200_000;

fn is_standard(node: roxmltree::Node, local: &str) -> bool {
    node.is_element() && node.tag_name().name() == local && matches!(node.tag_name().namespace(), Some(GRAPHML_NS) | None)
}

#[derive(Debug, Clone)]
struct Key {
    domain: String,
    name: Option<String>,
    default_value: Option<String>,
}

struct Reader {
    keys: BTreeMap<String, Key>,
    node_label_keys: Vec<String>,
    node_shape_keys: Vec<String>,
    edge_label_keys: Vec<String>,
    nodes: Vec<Node>,
    index: BTreeMap<String, usize>,
    edges: Vec<Edge>,
    pending: Vec<(String, String, String)>,
    losses: Vec<String>,
    ignored_data: BTreeSet<String>,
    unknown_keys: BTreeSet<String>,
    extensions: BTreeSet<String>,
    graphs: usize,
    nested: bool,
    ports: bool,
    undirected: bool,
    descriptions: bool,
    hyperedges: bool,
}

impl Reader {
    fn new() -> Self {
        Self {
            keys: BTreeMap::new(),
            node_label_keys: Vec::new(),
            node_shape_keys: Vec::new(),
            edge_label_keys: Vec::new(),
            nodes: Vec::new(),
            index: BTreeMap::new(),
            edges: Vec::new(),
            pending: Vec::new(),
            losses: Vec::new(),
            ignored_data: BTreeSet::new(),
            unknown_keys: BTreeSet::new(),
            extensions: BTreeSet::new(),
            graphs: 0,
            nested: false,
            ports: false,
            undirected: false,
            descriptions: false,
            hyperedges: false,
        }
    }

    fn lose(&mut self, text: String) {
        if !self.losses.contains(&text) {
            self.losses.push(text);
        }
    }

    fn note_extension(&mut self, node: roxmltree::Node) {
        if node.is_element() && !matches!(node.tag_name().namespace(), Some(GRAPHML_NS) | None) {
            self.extensions.insert(node.tag_name().name().to_string());
        }
    }

    /// The direct text of an element (comments and entities do not split a value here).
    fn direct_text(node: roxmltree::Node) -> String {
        let mut text = String::new();
        for child in node.children() {
            if child.is_text() {
                if let Some(part) = child.text() {
                    text.push_str(part);
                }
            }
        }
        text.trim().to_string()
    }

    /// Reads the `<data>` children of `element`. `domain` is "node", "edge" or "graph".
    fn data(&mut self, element: roxmltree::Node, domain: &str, used: &[String]) -> BTreeMap<String, String> {
        let mut values = BTreeMap::new();
        for child in element.children().filter(|c| is_standard(*c, "data")) {
            let Some(key_id) = child.attribute("key") else {
                self.lose("a <data> has no key and is ignored".to_string());
                continue;
            };
            let Some(key) = self.keys.get(key_id).cloned() else {
                self.unknown_keys.insert(key_id.to_string());
                continue;
            };
            if !(key.domain == "all" || key.domain == domain) {
                self.lose(format!("data key {key_id} is for {}, not for {domain}, and is ignored", key.domain));
                continue;
            }
            for inner in child.children().filter(|c| c.is_element()) {
                if !matches!(inner.tag_name().namespace(), Some(GRAPHML_NS) | None) {
                    self.note_extension(inner);
                }
            }
            if !used.iter().any(|id| id == key_id) {
                self.ignored_data.insert(key.name.clone().unwrap_or_else(|| key_id.to_string()));
            }
            values.insert(key_id.to_string(), Self::direct_text(child));
        }
        values
    }

    fn value_of(&self, values: &BTreeMap<String, String>, keys: &[String]) -> Option<String> {
        for id in keys {
            let value = values.get(id).cloned().or_else(|| self.keys.get(id).and_then(|k| k.default_value.clone()));
            if let Some(value) = value {
                let text = value.trim();
                if !text.is_empty() {
                    return Some(text.to_string());
                }
            }
        }
        None
    }

    fn shape_of(&mut self, values: &BTreeMap<String, String>) -> Shape {
        let Some(raw) = self.value_of(values, &self.node_shape_keys) else { return Shape::Rect };
        let lower = raw.to_ascii_lowercase();
        match lower.as_str() {
            "box" | "rect" | "rectangle" | "square" | "plaintext" | "plain" | "none" | "note" | "tab" | "folder" | "box3d" | "component" => Shape::Rect,
            "round" | "rounded" | "roundedbox" | "roundrectangle" | "round-rectangle" | "stadium" => Shape::Round,
            "ellipse" | "oval" | "circle" | "doublecircle" | "egg" | "point" => Shape::Circle,
            "diamond" | "mdiamond" | "hexagon" => Shape::Diamond,
            _ => {
                self.lose(format!("the shape {raw} is drawn as a box"));
                Shape::Rect
            }
        }
    }

    fn read_node(&mut self, node: roxmltree::Node) -> Result<(), String> {
        let Some(id) = node.attribute("id").map(str::trim).filter(|id| !id.is_empty()) else {
            self.lose("a <node> has no id and is left out".to_string());
            return Ok(());
        };
        if self.index.contains_key(id) {
            self.lose(format!("the node id {id} is used twice; the later node is left out"));
            return Ok(());
        }
        if self.nodes.len() >= MAX_NODES {
            return Err(format!("more than {MAX_NODES} nodes: draw a smaller part"));
        }
        let used: Vec<String> = self.node_label_keys.iter().chain(self.node_shape_keys.iter()).cloned().collect();
        let values = self.data(node, "node", &used);
        let label = self.value_of(&values, &self.node_label_keys).unwrap_or_else(|| id.to_string());
        let shape = self.shape_of(&values);
        self.nodes.push(Node { id: id.to_string(), label, shape });
        self.index.insert(id.to_string(), self.nodes.len() - 1);
        for child in node.children().filter(|c| c.is_element()) {
            if is_standard(child, "port") {
                self.ports = true;
            } else if is_standard(child, "graph") {
                self.walk_graph(child, false)?;
            } else if is_standard(child, "desc") {
                self.descriptions = true;
            } else if is_standard(child, "data") {
                // already read
            } else {
                self.note_extension(child);
            }
        }
        Ok(())
    }

    fn read_edge(&mut self, edge: roxmltree::Node, default_directed: bool) {
        let directed = match edge.attribute("directed") {
            Some("true") => true,
            Some("false") => false,
            Some(other) => {
                self.lose(format!("a directed value {other} is not true or false; the graph's default is used"));
                default_directed
            }
            None => default_directed,
        };
        if !directed {
            self.undirected = true;
        }
        if edge.attribute("sourceport").is_some() || edge.attribute("targetport").is_some() {
            self.ports = true;
        }
        let (Some(source), Some(target)) = (edge.attribute("source").map(str::trim), edge.attribute("target").map(str::trim)) else {
            self.lose("an <edge> has no source or target and is left out".to_string());
            return;
        };
        let used = self.edge_label_keys.clone();
        let values = self.data(edge, "edge", &used);
        let label = self.value_of(&values, &self.edge_label_keys).unwrap_or_default();
        self.pending.push((source.to_string(), target.to_string(), label));
        for child in edge.children().filter(|c| c.is_element()) {
            if is_standard(child, "desc") {
                self.descriptions = true;
            } else if is_standard(child, "data") || is_standard(child, "graph") {
                // data was read; an edge holds no graph
            } else {
                self.note_extension(child);
            }
        }
    }

    fn walk_graph(&mut self, graph: roxmltree::Node, top: bool) -> Result<(), String> {
        if !top {
            self.nested = true;
        }
        let default_directed = match graph.attribute("edgedefault") {
            Some("directed") | None => true,
            Some("undirected") => {
                self.undirected = true;
                false
            }
            Some(other) => {
                self.lose(format!("the edgedefault {other} is not directed or undirected; arrows are drawn from source to target"));
                true
            }
        };
        for child in graph.children().filter(|c| c.is_element()) {
            if is_standard(child, "node") {
                self.read_node(child)?;
            } else if is_standard(child, "edge") {
                self.read_edge(child, default_directed);
            } else if is_standard(child, "graph") {
                self.walk_graph(child, false)?;
            } else if is_standard(child, "data") {
                let values = self.data(child, "graph", &[]);
                let _ = values;
            } else if is_standard(child, "desc") {
                self.descriptions = true;
            } else if is_standard(child, "hyperedge") {
                self.hyperedges = true;
            } else {
                self.note_extension(child);
            }
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Flowchart, String> {
        if self.nodes.is_empty() {
            return Err("the graph has no nodes".to_string());
        }
        for (source, target, label) in std::mem::take(&mut self.pending) {
            match (self.index.get(&source).copied(), self.index.get(&target).copied()) {
                (Some(from), Some(to)) => self.edges.push(Edge { from, to, label }),
                _ => self.lose(format!("an edge from {source} to {target} names a node that is not in the file, and is left out")),
            }
        }
        if self.graphs > 1 {
            self.lose(format!("the file has {} graphs; they are drawn together on one page", self.graphs));
        }
        if self.nested {
            self.lose("nested graphs (subgraphs) are drawn flat; group frames are not".to_string());
        }
        if self.undirected {
            self.lose("an undirected graph or edge is drawn with arrows from the source node to the target".to_string());
        }
        if self.ports {
            self.lose("ports are not read; the whole node is joined".to_string());
        }
        if self.descriptions {
            self.lose("descriptions (<desc>) are not drawn".to_string());
        }
        if self.hyperedges {
            self.lose("hyperedges are not read".to_string());
        }
        if !self.ignored_data.is_empty() {
            let names: Vec<&str> = self.ignored_data.iter().map(String::as_str).collect();
            self.lose(format!("data not shown: {}", names.join(", ")));
        }
        if !self.unknown_keys.is_empty() {
            let names: Vec<&str> = self.unknown_keys.iter().map(String::as_str).collect();
            self.lose(format!("data entries name unknown keys: {}", names.join(", ")));
        }
        if !self.extensions.is_empty() {
            let names: Vec<&str> = self.extensions.iter().map(String::as_str).collect();
            self.lose(format!("other vocabularies inside data are not read: {}", names.join(", ")));
        }
        Ok(Flowchart::from_parts("TD", self.nodes, self.edges, self.losses))
    }
}

/// Read GraphML text into a diagram. GraphML has no layout, so the direction is top to bottom.
pub fn parse(text: &str) -> Result<Flowchart, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("the text is larger than {} KB", MAX_BYTES / 1000));
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let options = roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: MAX_XML_NODES, ..roxmltree::ParsingOptions::default() };
    let doc = roxmltree::Document::parse_with_options(text, options).map_err(|e| format!("the text is not XML that can be read (a DTD is refused): {e}"))?;
    let root = doc.root_element();
    if !is_standard(root, "graphml") {
        return Err("the file is not GraphML: the root element is not <graphml> in the GraphML namespace".to_string());
    }
    let mut reader = Reader::new();
    for child in root.children().filter(|c| is_standard(*c, "key")) {
        let Some(id) = child.attribute("id").map(str::trim).filter(|id| !id.is_empty()) else {
            reader.lose("a <key> has no id and is ignored".to_string());
            continue;
        };
        let domain = child.attribute("for").unwrap_or("all").to_string();
        let name = child.attribute("attr.name").map(str::to_string);
        let default_value = child
            .children()
            .find(|c| is_standard(*c, "default"))
            .map(Reader::direct_text);
        if child.children().any(|c| c.is_element() && !is_standard(c, "default") && !is_standard(c, "desc")) {
            for inner in child.children().filter(|c| c.is_element()) {
                reader.note_extension(inner);
            }
        }
        reader.keys.insert(id.to_string(), Key { domain, name, default_value });
    }
    let is_node_key = |domain: &str, name: &Option<String>, wanted: &str| (domain == "all" || domain == "node") && name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(wanted));
    reader.node_label_keys = reader.keys.iter().filter(|(_, k)| is_node_key(&k.domain, &k.name, "label") || is_node_key(&k.domain, &k.name, "name")).map(|(id, _)| id.clone()).collect();
    reader.node_shape_keys = reader.keys.iter().filter(|(_, k)| is_node_key(&k.domain, &k.name, "shape")).map(|(id, _)| id.clone()).collect();
    let is_edge_label = |domain: &str, name: &Option<String>| (domain == "all" || domain == "edge") && name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("label") || n.eq_ignore_ascii_case("name"));
    reader.edge_label_keys = reader.keys.iter().filter(|(_, k)| is_edge_label(&k.domain, &k.name)).map(|(id, _)| id.clone()).collect();
    for child in root.children().filter(|c| c.is_element()) {
        if is_standard(child, "graph") {
            reader.graphs += 1;
            reader.walk_graph(child, true)?;
        } else if is_standard(child, "data") {
            let values = reader.data(child, "graph", &[]);
            let _ = values;
        } else if is_standard(child, "desc") {
            reader.descriptions = true;
        } else if is_standard(child, "key") {
            // already read
        } else if is_standard(child, "default") {
            // belongs to a key; ignored here
        } else {
            reader.note_extension(child);
        }
    }
    reader.finish()
}

impl Engine {
    /// Draw the GraphML graph `text` on a NEW page called `name` (one undo step); what was read but not drawn is in the answer's `losses`.
    pub fn import_graphml(&mut self, text: &str, name: &str) -> Result<Import, String> {
        let chart = parse(text)?;
        self.draw_flowchart(&chart, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAPH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <key id="dl" for="node" attr.name="label" attr.type="string"/>
  <key id="ds" for="node" attr.name="shape" attr.type="string"/>
  <key id="de" for="edge" attr.name="label" attr.type="string"/>
  <key id="dc" for="node" attr.name="colour" attr.type="string"/>
  <graph id="G" edgedefault="directed">
    <node id="n0"><data key="dl">Start</data><data key="dc">red</data></node>
    <node id="n1"><data key="dl">Check</data><data key="ds">diamond</data></node>
    <node id="n2"><data key="ds">ellipse</data></node>
    <edge id="e0" source="n0" target="n1"><data key="de">yes</data></edge>
    <edge id="e1" source="n1" target="n2"/>
  </graph>
</graphml>"#;

    #[test]
    fn nodes_edges_labels_shapes_and_defaults_are_read() {
        let chart = parse(GRAPH).unwrap();
        assert_eq!((chart.direction(), chart.node_count(), chart.edge_count()), ("TD", 3, 2));
        assert_eq!(chart.nodes()[0].label, "Start");
        assert_eq!(chart.nodes()[1].shape, Shape::Diamond);
        assert_eq!(chart.nodes()[2].label, "n2", "a node with no label data keeps its id");
        assert_eq!(chart.nodes()[2].shape, Shape::Circle);
        assert_eq!(chart.edges()[0].label, "yes");
        let said = chart.losses.join(" | ");
        assert!(said.contains("colour"), "the extra data is reported: {said}");
    }

    #[test]
    fn nested_graphs_ports_unknown_nodes_and_extensions_are_reported() {
        let text = r#"<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <key id="d0" for="node" attr.name="label"/>
  <graph id="G" edgedefault="undirected">
    <node id="a"><data key="d0">A</data><port name="p"/><graph id="G:a" edgedefault="directed"><node id="b"><data key="d0">B</data></node></graph></node>
    <node id="c"/>
    <edge id="e0" source="a" target="missing"/>
    <edge id="e1" source="a" target="b"/>
    <node id="d"><data key="d9">unknown</data></node>
    <node id="e"><data key="d0"><y:ShapeNode xmlns:y="http://www.yworks.com/xml/graphml"/></data></node>
    <hyperedge id="h0"><endpoint node="a"/></hyperedge>
  </graph>
</graphml>"#;
        let chart = parse(text).unwrap();
        assert_eq!((chart.node_count(), chart.edge_count()), (5, 1));
        let said = chart.losses.join(" | ");
        for wanted in ["subgraphs", "undirected", "ports", "names a node that is not in the file", "unknown keys", "ShapeNode", "hyperedges"] {
            assert!(said.contains(wanted), "{wanted}: {said}");
        }
    }

    #[test]
    fn bad_input_is_refused_in_plain_words() {
        assert!(parse("digraph { a -> b }").unwrap_err().contains("not XML"));
        assert!(parse("<graphml><graph/></graphml>").unwrap_err().contains("no nodes"));
        assert!(parse("<svg xmlns='http://www.w3.org/2000/svg'/>").unwrap_err().contains("not GraphML"));
        let dtd = r#"<!DOCTYPE graphml [ <!ENTITY x "y"> ]><graphml xmlns="http://graphml.graphdrawing.org/xmlns"><graph edgedefault="directed"><node id="a"/></graph></graphml>"#;
        assert!(parse(dtd).is_err(), "a DTD is refused");
        let huge = format!("<graphml>{}</graphml>", " ".repeat(MAX_BYTES));
        assert!(parse(&huge).unwrap_err().contains("larger than"));
    }
}
