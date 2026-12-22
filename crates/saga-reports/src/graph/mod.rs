//! The graph reports of gramps/plugins/graph/: their content, as the calls they make on a [`GVDoc`](crate::docgen::graphdoc::GVDoc). Saga draws the graphs without Graphviz (`port/notes.md`, M8).

pub mod familylines;
pub mod hourglass;
pub mod relgraph;

use std::collections::HashMap;

use saga_chart::graph::{GraphChart, GraphEdge, GraphNode, ImagePlace, NodeKind};
use saga_chart::scene::Color;
use saga_chart::style::{Accent, Direction, LineKind, TextRole};

use crate::docgen::graphdoc::GVDoc;

/// A node of a graph, as `add_node` gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    /// Graphviz's label: lines separated by `\n`, quotes escaped, names and dates HTML-escaped; or, when `html`, a Graphviz HTML label.
    pub label: String,
    pub shape: String,
    pub color: String,
    pub style: String,
    pub fillcolor: String,
    pub url: String,
    pub html: bool,
    /// The subgraph the node was added in (Gramps' `usesubgraphs`), if any.
    pub subgraph: Option<String>,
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
    pub head: String,
    pub tail: String,
}

/// A `GVDoc` that keeps the graph a report makes, for Saga to lay out and draw: the nodes in the order they are added (a relabelled node keeps its place), the links and the comments.
#[derive(Debug, Clone, Default)]
pub struct GraphCollector {
    pub nodes: Vec<Node>,
    pub index: HashMap<String, usize>,
    pub edges: Vec<Edge>,
    /// The subgraphs open, innermost last.
    pub open: Vec<String>,
}

impl GVDoc for GraphCollector {
    fn add_node(
        &mut self,
        node_id: &str,
        label: &str,
        shape: &str,
        color: &str,
        style: &str,
        fillcolor: &str,
        url: &str,
        htmloutput: bool,
    ) {
        let node = Node {
            id: node_id.to_owned(),
            label: label.to_owned(),
            shape: shape.to_owned(),
            color: color.to_owned(),
            style: style.to_owned(),
            fillcolor: fillcolor.to_owned(),
            url: url.to_owned(),
            html: htmloutput,
            subgraph: self.open.last().cloned(),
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
        head: &str,
        tail: &str,
        _comment: &str,
    ) {
        self.edges.push(Edge {
            from: id1.to_owned(),
            to: id2.to_owned(),
            style: style.to_owned(),
            head: head.to_owned(),
            tail: tail.to_owned(),
        });
    }

    fn add_comment(&mut self, _comment: &str) {}

    fn add_samerank(&mut self, _id1: &str, _id2: &str) {}

    fn rewrite_label(&mut self, id: &str, label: &str) {
        if let Some(i) = self.index.get(id) {
            self.nodes[*i].label = label.to_owned();
        }
    }

    fn start_subgraph(&mut self, graph_id: &str) {
        self.open.push(graph_id.to_owned());
    }

    fn end_subgraph(&mut self) {
        self.open.pop();
    }
}

/// Undo `html.escape`.
fn html_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

/// The parts of a Graphviz HTML label as Gramps' graph reports write it: its lines (`<BR/>` breaks, other tags dropped, entities undone), and the source of its image with where it stands (a table of two rows puts it above the text, a row of two cells beside it).
pub fn html_label(label: &str) -> (Vec<String>, Option<(String, ImagePlace)>) {
    let mut text = label.to_owned();
    let mut image = None;
    if let Some(start) = label.find("<IMG SRC=\"") {
        let rest = &label[start + 10..];
        if let Some(end) = rest.find('"') {
            let place = if label.contains("</TR><TR>") {
                ImagePlace::Above
            } else {
                ImagePlace::Beside
            };
            image = Some((html_unescape(&rest[..end]), place));
        }
        // The text is what follows the image's cell.
        if let Some(close) = label[start..].find("</TD>") {
            text = label[start + close + 5..].to_owned();
        }
    }
    let text = text
        .replace("<BR/>", "\n")
        .replace("<br/>", "\n")
        .replace("<BR>", "\n");
    let mut plain = String::new();
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => plain.push(c),
            _ => {}
        }
    }
    let lines = html_unescape(&plain)
        .lines()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect();
    (lines, image)
}

/// `#rrggbb` as a colour.
fn hex_color(s: &str) -> Option<Color> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some(Color {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    })
}

/// The graph a report made, as a layered chart: a node per Gramps node (an ellipse is a family, any other shape a person, whose accent `accent` gives from the node's id), its text from its label, its photograph from the label's image source (`image` reads it), its fill Gramps' colour when the node is filled; a link per Gramps link, oriented from the older generation to the younger (`younger_first`: the report's links point the other way), dashed when Gramps draws it dotted or dashed; and the parents of each family as a couple. Invisible links, which only order Graphviz's ranks, are left out.
pub fn layered(
    graph: &GraphCollector,
    direction: Direction,
    younger_first: bool,
    accent: &dyn Fn(&str) -> Accent,
    image: &dyn Fn(&str) -> Option<saga_chart::scene::Image>,
) -> GraphChart {
    let nodes: Vec<GraphNode> = graph
        .nodes
        .iter()
        .map(|node| {
            // `GVDocBase.add_node` takes a label that starts with `<` as HTML, whatever `htmloutput` says (gvrelgraph.py passes its HTML labels with it off).
            let (lines, source) = if node.html || node.label.starts_with('<') {
                html_label(&node.label)
            } else {
                (node.lines(), None)
            };
            let family = node.shape == "ellipse";
            let lines = lines
                .into_iter()
                .enumerate()
                .map(|(i, l)| {
                    let role = if i == 0 && !family {
                        TextRole::Name
                    } else {
                        TextRole::Detail
                    };
                    (role, l)
                })
                .collect();
            let fill = node
                .style
                .contains("filled")
                .then(|| hex_color(&node.fillcolor))
                .flatten();
            GraphNode {
                id: node.id.clone(),
                kind: if family {
                    NodeKind::Family
                } else {
                    NodeKind::Person(accent(&node.id))
                },
                lines,
                fill,
                image: source.and_then(|(src, place)| image(&src).map(|i| (i, place))),
            }
        })
        .collect();
    let edges: Vec<GraphEdge> = graph
        .edges
        .iter()
        .filter(|e| e.style != "invis")
        .filter_map(|e| {
            let (a, b) = (*graph.index.get(&e.from)?, *graph.index.get(&e.to)?);
            let (from, to) = if younger_first { (b, a) } else { (a, b) };
            let kind = if e.style.contains("dotted") || e.style.contains("dashed") {
                LineKind::Other
            } else {
                LineKind::Birth
            };
            Some(GraphEdge { from, to, kind })
        })
        .collect();
    let mut parents: HashMap<usize, Vec<usize>> = HashMap::new();
    for e in &edges {
        if nodes[e.to].kind == NodeKind::Family
            && nodes[e.from].kind != NodeKind::Family
            && !parents.entry(e.to).or_default().contains(&e.from)
        {
            parents.entry(e.to).or_default().push(e.from);
        }
    }
    let mut families: Vec<usize> = parents.keys().copied().collect();
    families.sort_unstable();
    let groups = families
        .into_iter()
        .map(|f| parents[&f].clone())
        .filter(|g| g.len() > 1)
        .collect();
    GraphChart {
        nodes,
        edges,
        groups,
        direction,
        title: None,
        note: None,
    }
}

/// The note of a graph (`GVOptions`' `note` and `noteloc`), if it has text.
pub fn note_of(menu: &crate::menu::Menu) -> Option<(Vec<String>, bool)> {
    use saga_calc::pyvalue::PyValue;
    let value = |name: &str| {
        menu.get_option_by_name(name)
            .map(|o| o.get_value().clone())
            .unwrap_or(PyValue::None)
    };
    let lines: Vec<String> = match value("note") {
        PyValue::List(items) | PyValue::Tuple(items) => items.iter().map(PyValue::py_str).collect(),
        PyValue::Str(s) => vec![s],
        _ => Vec::new(),
    };
    lines
        .iter()
        .any(|l| !l.trim().is_empty())
        .then(|| (lines, value("noteloc").py_str() == "b"))
}

/// The direction of a graph (`rank_dir`): from the top down unless Gramps' option says otherwise.
pub fn direction_of(menu: &crate::menu::Menu) -> Direction {
    match menu
        .get_option_by_name("rank_dir")
        .map(|o| o.get_value().py_str())
        .as_deref()
    {
        Some("BT") => Direction::Up,
        Some("LR") => Direction::Right,
        Some("RL") => Direction::Left,
        _ => Direction::Down,
    }
}

/// The image of a file, if it is one Saga draws (PNG, JPEG, GIF, WebP).
pub fn image_file(path: &str) -> Option<saga_chart::scene::Image> {
    std::fs::read(path)
        .ok()
        .and_then(saga_chart::scene::Image::new)
}

/// The accent of the person with Gramps id `id`: by gender.
pub fn gender_accent(database: &dyn saga_calc::dbread::ReadDb, id: &str) -> Accent {
    let gender = database
        .get_person_from_gramps_id(id)
        .ok()
        .flatten()
        .map(|p| p.gender);
    match gender {
        Some(saga_model::person::Person::MALE) => Accent::Male,
        Some(saga_model::person::Person::FEMALE) => Accent::Female,
        _ => Accent::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_labels_give_their_lines_and_image() {
        let (lines, image) = html_label(
            "<TABLE BORDER=\"0\"><TR><TD><IMG SRC=\"/a/b.jpg\"/></TD></TR><TR><TD>Garner, Eugene<BR/>* 1895 &amp; more</TD></TR></TABLE>",
        );
        assert_eq!(lines, ["Garner, Eugene", "* 1895 & more"]);
        assert_eq!(image, Some(("/a/b.jpg".to_owned(), ImagePlace::Above)));
        let (_, image) =
            html_label("<TABLE><TR><TD><IMG SRC=\"x.png\"/></TD><TD>Name</TD></TR></TABLE>");
        assert_eq!(image, Some(("x.png".to_owned(), ImagePlace::Beside)));
        let (lines, image) = html_label("<B>Garner</B>, Kathryn<BR/>* 1952");
        assert_eq!(lines, ["Garner, Kathryn", "* 1952"]);
        assert!(image.is_none());
    }
}
