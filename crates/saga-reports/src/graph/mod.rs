//! The graph reports of gramps/plugins/graph/: their content, as the calls they make on a [`GVDoc`](crate::docgen::graphdoc::GVDoc). Saga draws the graphs without Graphviz (`port/notes.md`, M8).

pub mod hourglass;

use std::collections::HashMap;

use crate::docgen::graphdoc::GVDoc;

/// A node of a graph, as `add_node` gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    /// Graphviz's label: lines separated by `\n`, quotes escaped, names and dates HTML-escaped.
    pub label: String,
    pub shape: String,
}

impl Node {
    /// The lines of the label, unescaped.
    pub fn lines(&self) -> Vec<String> {
        self.label
            .split("\\n")
            .map(|line| html_unescape(&line.replace("\\\"", "\"")).trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect()
    }
}

/// A link, as `add_link` gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub style: String,
}

/// A `GVDoc` that keeps the graph a report makes, for Saga to lay out and draw: the nodes in the order they are added (a relabelled node keeps its place), the links and the comments.
#[derive(Debug, Clone, Default)]
pub struct GraphCollector {
    pub nodes: Vec<Node>,
    pub index: HashMap<String, usize>,
    pub edges: Vec<Edge>,
}

impl GVDoc for GraphCollector {
    fn add_node(
        &mut self,
        node_id: &str,
        label: &str,
        shape: &str,
        _color: &str,
        _style: &str,
        _fillcolor: &str,
        _url: &str,
        _htmloutput: bool,
    ) {
        let node = Node {
            id: node_id.to_owned(),
            label: label.to_owned(),
            shape: shape.to_owned(),
        };
        match self.index.get(node_id) {
            Some(i) => self.nodes[*i] = node,
            None => {
                self.index.insert(node_id.to_owned(), self.nodes.len());
                self.nodes.push(node);
            }
        }
    }

    fn add_link(
        &mut self,
        id1: &str,
        id2: &str,
        style: &str,
        _head: &str,
        _tail: &str,
        _comment: &str,
    ) {
        self.edges.push(Edge {
            from: id1.to_owned(),
            to: id2.to_owned(),
            style: style.to_owned(),
        });
    }

    fn add_comment(&mut self, _comment: &str) {}

    fn add_samerank(&mut self, _id1: &str, _id2: &str) {}

    fn rewrite_label(&mut self, id: &str, label: &str) {
        if let Some(i) = self.index.get(id) {
            self.nodes[*i].label = label.to_owned();
        }
    }

    fn start_subgraph(&mut self, _graph_id: &str) {}

    fn end_subgraph(&mut self) {}
}

/// Undo `html.escape`.
fn html_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}
