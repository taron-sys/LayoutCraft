//! Mermaid `flowchart` / `graph` text to shapes and connectors on a new page (todo T2-03). The subset and what each part becomes are in
//! `docs/48-features.md`; whatever is read but not drawn is reported in `Import::losses`, never dropped silently. The text is read from memory.
//!
//! Layout: a layered drawing. A node's layer is the longest path to it from a node nobody points at (a link back to an earlier node is ignored for
//! the layers), the nodes of a layer keep the order in which the text first names them, and the layers run in the chosen direction.
use std::collections::HashMap;

use serde_json::{json, Value};

use crate::Engine;

pub(crate) const MAX_NODES: usize = 200;
pub(crate) const MAX_BYTES: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Rect,
    Round,
    Circle,
    Diamond,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) shape: Shape,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Edge {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) label: String,
}

/// The diagram read from the text.
#[derive(Debug, Clone, PartialEq)]
pub struct Flowchart {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    /// "TD", "LR", "BT" or "RL".
    direction: String,
    pub losses: Vec<String>,
}

impl Flowchart {
    /// A diagram made by another reader (the DOT reader): `direction` is TD, LR, BT or RL.
    pub(crate) fn from_parts(direction: &str, nodes: Vec<Node>, edges: Vec<Edge>, losses: Vec<String>) -> Flowchart {
        Flowchart { nodes, edges, direction: direction.to_string(), losses }
    }
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }
    /// The nodes, in the order of first mention (for the other readers that use this drawing).
    pub(crate) fn nodes(&self) -> &[Node] {
        &self.nodes
    }
    /// The edges (for the other readers that use this drawing).
    pub(crate) fn edges(&self) -> &[Edge] {
        &self.edges
    }
    pub fn direction(&self) -> &str {
        &self.direction
    }
}

/// The label text of a node: quotes taken off, `<br/>` a line break.
fn clean_label(text: &str) -> String {
    let text = text.trim();
    let text = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(text);
    let text = text.replace("<br/>", "\n").replace("<br>", "\n").replace("<br />", "\n");
    text.trim().to_string()
}

/// A node at the start of `text`: `ID`, `ID[label]`, `ID(label)`, `ID([label])`, `ID((label))`, `ID{label}`, ... Returns the node, what is left of
/// the text and a note about a shape that is drawn as a plainer one.
fn read_node(text: &str) -> Option<(Node, &str, Option<String>)> {
    let text = text.trim_start();
    // an id may hold a dash inside (A-1) but a dash that starts an arrow ends it
    let mut end = 0;
    for (at, c) in text.char_indices() {
        if c.is_alphanumeric() || c == '_' {
            end = at + c.len_utf8();
        } else if c == '-' && end == at && at > 0 && !text[at..].starts_with("--") && !text[at..].starts_with("->") {
            end = at + 1;
        } else {
            break;
        }
    }
    if end == 0 {
        return None;
    }
    let id = text[..end].trim_end_matches('-').to_string();
    let rest_after_id = &text[id.len()..];
    // opening bracket forms, longest first: (open, close, shape, note)
    const FORMS: [(&str, &str, Shape, Option<&str>); 12] = [
        ("(((", ")))", Shape::Circle, Some("a double circle is drawn as a circle")),
        ("((", "))", Shape::Circle, None),
        ("([", "])", Shape::Round, Some("a stadium is drawn as a rounded box")),
        ("[[", "]]", Shape::Rect, Some("a subroutine box is drawn as a plain box")),
        ("[(", ")]", Shape::Rect, Some("a database is drawn as a plain box")),
        ("{{", "}}", Shape::Diamond, Some("a hexagon is drawn as a diamond")),
        ("[/", "/]", Shape::Rect, Some("a parallelogram is drawn as a plain box")),
        ("[\\", "\\]", Shape::Rect, Some("a parallelogram is drawn as a plain box")),
        ("(", ")", Shape::Round, None),
        ("[", "]", Shape::Rect, None),
        ("{", "}", Shape::Diamond, None),
        (">", "]", Shape::Rect, Some("an asymmetric box is drawn as a plain box")),
    ];
    for (open, close, shape, note) in FORMS {
        if let Some(inner) = rest_after_id.strip_prefix(open) {
            // the label may hold the closing characters inside quotes
            let close_at = if inner.starts_with('"') { inner[1..].find('"').and_then(|q| inner[q + 2..].find(close).map(|c| q + 2 + c)) } else { inner.find(close) }?;
            let label = clean_label(&inner[..close_at]);
            let after = &inner[close_at + close.len()..];
            return Some((Node { id: id.clone(), label: if label.is_empty() { id } else { label }, shape }, after, note.map(str::to_string)));
        }
    }
    Some((Node { label: id.clone(), id, shape: Shape::Rect }, rest_after_id, None))
}

/// A link at the start of `text`: its label and what is left. Handles `-->`, `---`, `-.->`, `==>`, `--text-->`, `-->|text|`, `-. text .->`, `== text ==>`,
/// `<-->`, `--o`, `--x`. The notes say what of the link's look is not drawn.
fn read_link(text: &str) -> Option<(String, &str, Vec<&'static str>)> {
    let text = text.trim_start();
    let mut notes: Vec<&'static str> = Vec::new();
    let body = text.strip_prefix('<').inspect(|_| notes.push("a two-way arrow is drawn with one arrowhead")).unwrap_or(text);
    let kind = if body.starts_with("-.") {
        notes.push("a dotted link is drawn as a solid line");
        '.'
    } else if body.starts_with("==") {
        notes.push("a thick link is drawn as a normal line");
        '='
    } else if body.starts_with("--") {
        '-'
    } else {
        return None;
    };
    // text between the two halves of the arrow: `-- text -->`, `-. text .->`, `== text ==>`
    let after_open = &body[2..];
    let mut label = String::new();
    let mut rest = after_open;
    let closers: [&str; 3] = match kind {
        '.' => [".->", ".-", "-"],
        '=' => ["==>", "===", "=>"],
        _ => ["-->", "---", "--o"],
    };
    let direct = after_open.starts_with(['-', '>', '=', '.', 'o', 'x']) && !after_open.starts_with(' ');
    if !direct {
        let candidates: Vec<(usize, &str)> = closers.iter().filter_map(|closer| after_open.find(closer).map(|at| (at, *closer))).collect();
        let (at, closer) = candidates.into_iter().min_by_key(|(at, _)| *at)?;
        label = clean_label(&after_open[..at]);
        rest = &after_open[at + closer.len()..];
        if closer.ends_with('o') {
            notes.push("a circle end is drawn as an arrowhead");
        }
    } else {
        // the run of line characters and the end: `->`, `-->`, `---`, `--o`, `--x`, `.->`, `==>`
        let run = after_open.find(|c: char| !matches!(c, '-' | '=' | '.')).unwrap_or(after_open.len());
        let end = &after_open[run..];
        rest = if let Some(r) = end.strip_prefix('>') {
            r
        } else if let Some(r) = end.strip_prefix('o').or_else(|| end.strip_prefix('x')) {
            notes.push("a circle or cross end is drawn as an arrowhead");
            r
        } else {
            end
        };
    }
    // a label after the arrow: `-->|text|`
    let rest_trim = rest.trim_start();
    if let Some(inner) = rest_trim.strip_prefix('|') {
        let close = inner.find('|')?;
        label = clean_label(&inner[..close]);
        rest = &inner[close + 1..];
    }
    Some((label, rest, notes))
}

/// Read the text of a Mermaid flowchart.
pub fn parse(text: &str) -> Result<Flowchart, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("the text is larger than {} KB", MAX_BYTES / 1000));
    }
    let mut direction = String::from("TD");
    let mut seen_header = false;
    let mut chart = Flowchart { nodes: Vec::new(), edges: Vec::new(), direction: direction.clone(), losses: Vec::new() };
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut note = |chart: &mut Flowchart, message: String| {
        if !chart.losses.contains(&message) {
            chart.losses.push(message);
        }
    };
    let mut subgraph_depth = 0usize;
    let text = text.strip_prefix("```mermaid").unwrap_or(text);
    for (number, raw) in text.lines().enumerate() {
        let line = raw.split("%%").next().unwrap_or("").trim().trim_end_matches("```").trim();
        if line.is_empty() {
            continue;
        }
        if !seen_header {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("flowchart") | Some("flowchart-v2") | Some("graph") => {
                    if let Some(word) = words.next() {
                        let word = word.trim_end_matches(';');
                        if matches!(word, "TD" | "TB" | "BT" | "LR" | "RL") {
                            direction = if word == "TB" { "TD".to_string() } else { word.to_string() };
                        } else {
                            return Err(format!("line {}: the direction \"{word}\" is not one of TD, TB, BT, LR, RL", number + 1));
                        }
                    }
                    seen_header = true;
                    continue;
                }
                Some(other) => return Err(format!("line {}: this reads flowcharts only; \"{other}\" is another kind of diagram (use flowchart or graph)", number + 1)),
                None => continue,
            }
        }
        // statements may be joined with `;`
        for statement in line.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let first = statement.split_whitespace().next().unwrap_or("");
            match first {
                "subgraph" => {
                    subgraph_depth += 1;
                    note(&mut chart, "subgraphs are not drawn as frames: their nodes are drawn without the frame".to_string());
                    continue;
                }
                "end" => {
                    subgraph_depth = subgraph_depth.saturating_sub(1);
                    continue;
                }
                "direction" => {
                    note(&mut chart, "a direction inside a subgraph is ignored".to_string());
                    continue;
                }
                "style" | "classDef" | "class" | "linkStyle" | "click" | "accTitle" | "accDescr" => {
                    note(&mut chart, format!("`{first}` lines (colours, classes, links) are ignored"));
                    continue;
                }
                _ => {}
            }
            // a chain: NODE [& NODE]... LINK NODE [& NODE]... LINK ...
            let mut groups: Vec<Vec<usize>> = Vec::new();
            let mut links: Vec<String> = Vec::new();
            let mut rest = statement;
            loop {
                let mut group = Vec::new();
                loop {
                    let Some((node, after, shape_note)) = read_node(rest) else {
                        return Err(format!("line {}: cannot read \"{}\"", number + 1, rest.trim().chars().take(40).collect::<String>()));
                    };
                    if let Some(message) = shape_note {
                        note(&mut chart, message);
                    }
                    let at = match index.get(&node.id) {
                        Some(&at) => {
                            // a later mention with a label names the node
                            if node.label != node.id && chart.nodes[at].label == chart.nodes[at].id {
                                chart.nodes[at].label = node.label.clone();
                                chart.nodes[at].shape = node.shape;
                            }
                            at
                        }
                        None => {
                            if chart.nodes.len() >= MAX_NODES {
                                return Err(format!("more than {MAX_NODES} nodes: cut the diagram down first"));
                            }
                            index.insert(node.id.clone(), chart.nodes.len());
                            chart.nodes.push(node);
                            chart.nodes.len() - 1
                        }
                    };
                    group.push(at);
                    rest = after.trim_start();
                    match rest.strip_prefix('&') {
                        Some(more) => rest = more,
                        None => break,
                    }
                }
                groups.push(group);
                if rest.is_empty() {
                    break;
                }
                let Some((label, after, notes)) = read_link(rest) else {
                    return Err(format!("line {}: cannot read the link at \"{}\"", number + 1, rest.chars().take(40).collect::<String>()));
                };
                for message in notes {
                    note(&mut chart, message.to_string());
                }
                links.push(label);
                rest = after.trim_start();
                if rest.is_empty() {
                    return Err(format!("line {}: a link without a node after it", number + 1));
                }
            }
            for (at, label) in links.iter().enumerate() {
                for &from in &groups[at] {
                    for &to in &groups[at + 1] {
                        chart.edges.push(Edge { from, to, label: label.clone() });
                    }
                }
            }
        }
    }
    if !seen_header {
        return Err("no `flowchart` or `graph` line: start the text with, for example, `flowchart TD`".to_string());
    }
    if chart.nodes.is_empty() {
        return Err("the diagram has no nodes".to_string());
    }
    if subgraph_depth > 0 {
        note(&mut chart, "a subgraph is not closed with `end`".to_string());
    }
    chart.direction = direction;
    Ok(chart)
}

const BOX: (f64, f64) = (1.6, 0.7);
const GAP: (f64, f64) = (0.5, 0.8);
const MARGIN: f64 = 0.5;

/// Layers: the longest path from a root, ignoring links that go back (found by a depth first walk).
fn layers(chart: &Flowchart) -> Vec<usize> {
    let n = chart.nodes.len();
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for edge in &chart.edges {
        out[edge.from].push(edge.to);
    }
    // forward edges only: drop an edge that closes a loop in a depth first walk
    let (mut state, mut keep) = (vec![0u8; n], vec![Vec::new(); n]);
    for start in 0..n {
        if state[start] != 0 {
            continue;
        }
        let mut stack = vec![(start, 0usize)];
        state[start] = 1;
        while let Some((node, at)) = stack.pop() {
            if at < out[node].len() {
                stack.push((node, at + 1));
                let next = out[node][at];
                match state[next] {
                    0 => {
                        keep[node].push(next);
                        state[next] = 1;
                        stack.push((next, 0));
                    }
                    2 => keep[node].push(next),
                    _ => {} // a link back into the walk: ignored for the layers
                }
            } else {
                state[node] = 2;
            }
        }
    }
    let mut layer = vec![0usize; n];
    // relax: n passes are enough for a graph without loops
    for _ in 0..n {
        let mut moved = false;
        for from in 0..n {
            for &to in &keep[from] {
                if layer[to] < layer[from] + 1 {
                    layer[to] = layer[from] + 1;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
    layer
}

/// What an import made.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub page: usize,
    pub nodes: usize,
    pub connectors: usize,
    pub losses: Vec<String>,
}

impl Import {
    pub fn to_json(&self) -> Value {
        json!({"page": self.page, "nodes": self.nodes, "connectors": self.connectors, "losses": self.losses})
    }
}

impl Engine {
    /// Draw the flowchart `text` on a NEW page called `name` (one undo step); what was read but not drawn is in the answer's `losses`.
    pub fn import_mermaid(&mut self, text: &str, name: &str) -> Result<Import, String> {
        let chart = parse(text)?;
        self.draw_flowchart(&chart, name)
    }

    /// Draw a read diagram on a NEW page called `name` (one undo step), in layers.
    pub(crate) fn draw_flowchart(&mut self, chart: &Flowchart, name: &str) -> Result<Import, String> {
        let layer = layers(chart);
        let n = chart.nodes.len();
        let depth_count = layer.iter().copied().max().unwrap_or(0) + 1;
        // the place in its layer: the order of first mention
        let mut count = vec![0usize; depth_count];
        let mut slot = vec![0usize; n];
        for at in 0..n {
            slot[at] = count[layer[at]];
            count[layer[at]] += 1;
        }
        let widest = count.iter().copied().max().unwrap_or(1);
        let horizontal = matches!(chart.direction.as_str(), "LR" | "RL");
        // across (within a layer) and along (the layers), in inches
        let across_step = if horizontal { BOX.1 + GAP.0 } else { BOX.0 + GAP.0 };
        let along_step = if horizontal { BOX.0 + GAP.1 + 0.4 } else { BOX.1 + GAP.1 };
        let across_size = widest as f64 * across_step - GAP.0;
        let along_size = depth_count as f64 * along_step - if horizontal { GAP.1 + 0.4 } else { GAP.1 };
        let (width, height) = if horizontal { (along_size, across_size) } else { (across_size, along_size) };
        let (page_w, page_h) = ((width + 2.0 * MARGIN).ceil().max(8.0), (height + 2.0 * MARGIN).ceil().max(6.0));
        let depth = self.undo_depth();
        let pages_before = self.page_count().unwrap_or(0);
        let result = (|| -> Result<Import, String> {
            self.page_op(1, 0, 0, name)?;
            let page = self.page_count().ok_or("no document")?.saturating_sub(1);
            if page < pages_before {
                return Err("the page was not added".to_string());
            }
            self.page_op(6, page, 0, &format!("{page_w},{page_h}"))?;
            let mut shapes = Vec::with_capacity(n);
            for (at, node) in chart.nodes.iter().enumerate() {
                // centre the layer across the widest one
                let offset = (widest - count[layer[at]]) as f64 * across_step / 2.0;
                let across = MARGIN + offset + slot[at] as f64 * across_step;
                let along = MARGIN + layer[at] as f64 * along_step;
                let (mut x, mut y) = if horizontal { (along, across) } else { (across, along) };
                if chart.direction == "BT" {
                    y = page_h - y - BOX.1;
                }
                if chart.direction == "RL" {
                    x = page_w - x - BOX.0;
                }
                let kind = match node.shape {
                    Shape::Rect => 0,
                    Shape::Round => 1,
                    Shape::Circle => 2,
                    Shape::Diamond => 3,
                };
                let top = page_h - y;
                let id = self.draw(page, kind, x, top - BOX.1, x + BOX.0, top)?;
                self.edit(page, 8, &format!("{id}\n{}", node.label), 0.0, 0.0, 0.0, 0.0, 0)?;
                shapes.push(id);
            }
            let mut connectors = 0;
            for edge in &chart.edges {
                let id = self.add_connector(page, &shapes[edge.from], None, &shapes[edge.to], None)?;
                if !edge.label.is_empty() {
                    self.edit(page, 8, &format!("{id}\n{}", edge.label), 0.0, 0.0, 0.0, 0.0, 0)?;
                }
                connectors += 1;
            }
            Ok(Import { page, nodes: n, connectors, losses: chart.losses.clone() })
        })();
        match result {
            Ok(done) => {
                self.collapse_history(depth);
                Ok(done)
            }
            Err(error) => {
                while self.undo_depth() > depth {
                    let _ = self.undo();
                }
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(chart: &Flowchart) -> Vec<&str> {
        chart.nodes.iter().map(|n| n.label.as_str()).collect()
    }

    #[test]
    fn nodes_links_and_labels_are_read() {
        let chart = parse("flowchart LR\n  A[Start] --> B{Is it?}\n  B -->|yes| C((Done))\n  B -- no --> D(Retry)\n  D -.-> A").unwrap();
        assert_eq!(chart.direction(), "LR");
        assert_eq!(labels(&chart), ["Start", "Is it?", "Done", "Retry"]);
        assert_eq!(chart.nodes.iter().map(|n| n.shape).collect::<Vec<_>>(), [Shape::Rect, Shape::Diamond, Shape::Circle, Shape::Round]);
        assert_eq!(chart.edges.iter().map(|e| (e.from, e.to, e.label.as_str())).collect::<Vec<_>>(), [(0, 1, ""), (1, 2, "yes"), (1, 3, "no"), (3, 0, "")]);
        assert!(chart.losses.iter().any(|l| l.contains("dotted")), "{:?}", chart.losses);
    }

    #[test]
    fn chains_groups_and_a_later_label_are_read() {
        let chart = parse("graph TD;\nA & B --> C --> D\nC[Joined]\n%% a comment\nE ==> F; F --- G").unwrap();
        assert_eq!(chart.direction(), "TD");
        assert_eq!(labels(&chart), ["A", "B", "Joined", "D", "E", "F", "G"], "a later mention with a label names the node");
        assert_eq!(chart.edge_count(), 2 + 1 + 1 + 1, "A and B both point at C, then C-D, E-F, F-G");
        assert!(chart.losses.iter().any(|l| l.contains("thick")));
    }

    #[test]
    fn quoted_labels_with_brackets_and_line_breaks_are_read() {
        let chart = parse("flowchart TB\nA[\"a (b) c<br/>two\"] --> B").unwrap();
        assert_eq!(chart.nodes[0].label, "a (b) c\ntwo");
        assert_eq!(chart.direction(), "TD", "TB is TD");
    }

    #[test]
    fn what_is_not_drawn_is_reported() {
        let chart = parse("flowchart TD\nsubgraph One\nA --> B\nend\nclassDef x fill:#f00\nstyle A fill:#fff\nA{{hex}} --> C[(db)]\nA <--> C").unwrap();
        let said = chart.losses.join(" | ");
        for wanted in ["subgraphs", "classDef", "hexagon", "database", "two-way"] {
            assert!(said.contains(wanted), "{wanted}: {said}");
        }
    }

    #[test]
    fn other_diagrams_and_bad_text_are_refused_with_the_line() {
        assert!(parse("sequenceDiagram\nA->>B: hi").unwrap_err().contains("another kind of diagram"));
        assert!(parse("A --> B").unwrap_err().contains("flowchart"), "no header");
        assert!(parse("flowchart XX\nA-->B").unwrap_err().contains("direction"));
        assert!(parse("flowchart TD\nA --> ").unwrap_err().contains("line 2"));
        assert!(parse("flowchart TD\n").unwrap_err().contains("no nodes"));
        let many: String = std::iter::once("flowchart TD\n".to_string()).chain((0..MAX_NODES + 1).map(|n| format!("n{n}\n"))).collect();
        assert!(parse(&many).unwrap_err().contains("nodes"));
    }

    #[test]
    fn layers_follow_the_longest_path_and_ignore_a_link_back() {
        let chart = parse("flowchart TD\nA --> B --> C\nA --> C\nC --> A").unwrap();
        assert_eq!(layers(&chart), [0, 1, 2], "C is below B although A points at it too, and the link back to A changes nothing");
    }
}
