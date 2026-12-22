//! Port of gramps/gen/plug/docgen/graphdoc.py: the interface of graph documents (`GVDoc`) and the graph options (`GVOptions`).
//!
//! Saga does not use Graphviz: `GVDocBase` and its writers (`.dot`, `.gv`, svg, pdf and the image formats through `dot` or Ghostscript) are not ported (`port/notes.md`, M8). A graph report makes the calls of [`GVDoc`]; Saga lays out and draws the graph from them. [`RecordingGvDoc`] records those calls so that they can be compared with Gramps' (`port/tools/oracle/hourglass_fixture.py` records Gramps' calls in the same form).

use std::rc::Rc;

use saga_calc::pyvalue::PyValue;
use serde_json::{Value, json};

use crate::menu::{Menu, MenuOption, Signal};
use crate::tr;

/// `_FONTS`.
fn fonts() -> Vec<(&'static str, String)> {
    vec![
        ("serif", tr("Default")),
        ("Helvetica", tr("PostScript / Helvetica")),
        ("FreeSans", tr("TrueType / FreeSans")),
    ]
}

/// `_RANKDIR`.
fn rankdir() -> Vec<(&'static str, String)> {
    vec![
        ("TB", tr("Vertical (↓)")),
        ("BT", tr("Vertical (↑)")),
        ("LR", tr("Horizontal (→)")),
        ("RL", tr("Horizontal (←)")),
    ]
}

/// `_PAGEDIR`.
fn pagedir() -> Vec<(&'static str, String)> {
    vec![
        ("BL", tr("Bottom, left")),
        ("BR", tr("Bottom, right")),
        ("TL", tr("Top, left")),
        ("TR", tr("Top, Right")),
        ("RB", tr("Right, bottom")),
        ("RT", tr("Right, top")),
        ("LB", tr("Left, bottom")),
        ("LT", tr("Left, top")),
    ]
}

/// `_RATIO`.
fn ratio() -> Vec<(&'static str, String)> {
    vec![
        ("compress", tr("Compress to minimal size")),
        ("fill", tr("Fill the given area")),
        ("expand", tr("Expand uniformly")),
    ]
}

/// `_NOTELOC`.
fn noteloc() -> Vec<(&'static str, String)> {
    vec![("t", tr("Top")), ("b", tr("Bottom"))]
}

/// `_SPLINE`.
fn spline() -> Vec<(&'static str, String)> {
    vec![
        ("false", tr("Straight")),
        ("true", tr("Curved")),
        ("ortho", tr("Orthogonal")),
    ]
}

fn enumerated(label: &str, value: &str, items: Vec<(&'static str, String)>) -> MenuOption {
    let mut option = MenuOption::enumerated_list(label, PyValue::Str(value.to_owned()));
    for (value, name) in items {
        option.add_item(PyValue::Str(value.to_owned()), &name);
    }
    option
}

fn int_number(label: &str, value: i64, min: i64, max: i64) -> MenuOption {
    MenuOption::number(
        label,
        PyValue::Int(value),
        PyValue::Int(min),
        PyValue::Int(max),
        PyValue::Int(1),
    )
}

fn float_number(label: &str, value: f64, min: f64, max: f64, step: f64) -> MenuOption {
    MenuOption::number(
        label,
        PyValue::Float(value),
        PyValue::Float(min),
        PyValue::Float(max),
        PyValue::Float(step),
    )
}

/// `GVOptions`: the options of every graph report, which the report dialog and the command line add to the report's own.
#[derive(Debug, Clone, Copy, Default)]
pub struct GVOptions;

impl GVOptions {
    /// `add_menu_options(menu)`: the categories "Graphviz Layout", "Graphviz Options" and "Note".
    pub fn add_menu_options(&self, menu: &mut Menu) {
        let category = tr("Graphviz Layout");
        let mut font_family = enumerated(&tr("Font family"), "", fonts());
        font_family.set_help(&tr("Choose the font family. If international characters don't show, use FreeSans font. FreeSans is available from: http://www.nongnu.org/freefont/"));
        menu.add_option(&category, "font_family", font_family);

        let mut font_size = int_number(&tr("Font size"), 14, 8, 128);
        font_size.set_help(&tr("The font size, in points."));
        menu.add_option(&category, "font_size", font_size);

        let mut rank_dir = enumerated(&tr("Graph Direction"), "TB", rankdir());
        rank_dir.set_help(&tr(
            "Whether graph goes from top to bottom or left to right.",
        ));
        menu.add_option(&category, "rank_dir", rank_dir);

        let mut h_pages = int_number(&tr("Number of Horizontal Pages"), 1, 1, 25);
        h_pages.set_help(&tr("Graphviz can create very large graphs by spreading the graph across a rectangular array of pages. This controls the number pages in the array horizontally. Only valid for dot and pdf via Ghostscript."));
        menu.add_option(&category, "h_pages", h_pages);

        let mut v_pages = int_number(&tr("Number of Vertical Pages"), 1, 1, 25);
        v_pages.set_help(&tr("Graphviz can create very large graphs by spreading the graph across a rectangular array of pages. This controls the number pages in the array vertically. Only valid for dot and pdf via Ghostscript."));
        menu.add_option(&category, "v_pages", v_pages);

        let mut page_dir = enumerated(&tr("Paging Direction"), "BL", pagedir());
        page_dir.set_help(&tr("The order in which the graph pages are output. This option only applies if the horizontal pages or vertical pages are greater than 1."));
        menu.add_option(&category, "page_dir", page_dir);

        let mut spline_option = enumerated(&tr("Connecting lines"), "true", spline());
        spline_option.set_help(&tr("How the lines between objects will be drawn."));
        menu.add_option(&category, "spline", spline_option);

        let mut node_ports = MenuOption::boolean(&tr("Alternate line attachment"), false);
        node_ports.set_help(&tr("Whether lines attach to nodes differently"));
        menu.add_option(&category, "node_ports", node_ports);

        // The page direction only makes sense when there is more than one page: connected, not called.
        let pages_changed: Rc<dyn Fn(&mut Menu)> = Rc::new(Self::pages_changed);
        menu.connect("h_pages", Signal::ValueChanged, pages_changed.clone());
        menu.connect("v_pages", Signal::ValueChanged, pages_changed);

        let category = tr("Graphviz Options");
        let mut aspect_ratio = enumerated(&tr("Aspect ratio"), "fill", ratio());
        aspect_ratio.set_help(&tr("Affects node spacing and scaling of the graph.\nIf the graph is smaller than the print area:\n  Compress will not change the node spacing. \n  Fill will increase the node spacing to fit the print area in both width and height.\n  Expand will increase the node spacing uniformly to preserve the aspect ratio.\nIf the graph is larger than the print area:\n  Compress will shrink the graph to achieve tight packing at the expense of symmetry.\n  Fill will shrink the graph to fit the print area after first increasing the node spacing.\n  Expand will shrink the graph uniformly to fit the print area."));
        menu.add_option(&category, "ratio", aspect_ratio);

        let mut dpi = int_number(&tr("DPI"), 75, 20, 1200);
        dpi.set_help(&tr("Dots per inch.  When creating images such as .gif or .png files for the web, try numbers such as 100 or 300 DPI.  PostScript and PDF files always use 72 DPI."));
        menu.add_option(&category, "dpi", dpi);

        let mut nodesep = float_number(&tr("Node spacing"), 0.20, 0.01, 5.00, 0.01);
        nodesep.set_help(&tr("The minimum amount of free space, in inches, between individual nodes.  For vertical graphs, this corresponds to spacing between columns.  For horizontal graphs, this corresponds to spacing between rows."));
        menu.add_option(&category, "nodesep", nodesep);

        let mut ranksep = float_number(&tr("Rank spacing"), 0.20, 0.01, 5.00, 0.01);
        ranksep.set_help(&tr("The minimum amount of free space, in inches, between ranks.  For vertical graphs, this corresponds to spacing between rows.  For horizontal graphs, this corresponds to spacing between columns."));
        menu.add_option(&category, "ranksep", ranksep);

        let category = tr("Note");
        let mut note = MenuOption::text(&tr("Note to add to the graph"), &[""]);
        note.set_help(&tr("This text will be added to the graph."));
        menu.add_option(&category, "note", note);

        let mut noteloc_option = enumerated(&tr("Note location"), "t", noteloc());
        noteloc_option.set_help(&tr(
            "Whether note will appear on top or bottom of the page.",
        ));
        menu.add_option(&category, "noteloc", noteloc_option);

        let mut notesize = int_number(&tr("Note size"), 32, 8, 128);
        notesize.set_help(&tr("The size of note text, in points."));
        menu.add_option(&category, "notesize", notesize);
    }

    /// `pages_changed`: the paging direction is available only when there is more than one page horizontally or vertically.
    pub fn pages_changed(menu: &mut Menu) {
        let pages = |name: &str| {
            menu.get_option_by_name(name)
                .and_then(|o| o.get_value().as_int())
                .unwrap_or(1)
        };
        let available = pages("v_pages") > 1 || pages("h_pages") > 1;
        menu.set_available("page_dir", available);
    }
}

/// `GVDoc`: the interface of graph documents. Gramps' default arguments are explicit here.
pub trait GVDoc {
    /// `add_node(node_id, label, shape="", color="", style="", fillcolor="", url="", htmloutput=False)`.
    #[allow(clippy::too_many_arguments)]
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
    );

    /// `add_link(id1, id2, style="", head="", tail="", comment="")`.
    fn add_link(
        &mut self,
        id1: &str,
        id2: &str,
        style: &str,
        head: &str,
        tail: &str,
        comment: &str,
    );

    /// `add_comment(comment)`.
    fn add_comment(&mut self, comment: &str);

    /// `add_samerank(id1, id2)`: the two nodes on the same rank.
    fn add_samerank(&mut self, id1: &str, id2: &str);

    /// `rewrite_label(id, label)`.
    fn rewrite_label(&mut self, id: &str, label: &str);

    /// `start_subgraph(graph_id)`.
    fn start_subgraph(&mut self, graph_id: &str);

    /// `end_subgraph()`.
    fn end_subgraph(&mut self);
}

/// A `GVDoc` that records its calls in `calls`, each a JSON list: the method name, then every argument.
#[derive(Debug, Clone, Default)]
pub struct RecordingGvDoc {
    pub calls: Vec<Value>,
}

impl RecordingGvDoc {
    pub fn new() -> Self {
        Self::default()
    }
}

impl GVDoc for RecordingGvDoc {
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
        self.calls.push(json!([
            "add_node", node_id, label, shape, color, style, fillcolor, url, htmloutput
        ]));
    }
    fn add_link(
        &mut self,
        id1: &str,
        id2: &str,
        style: &str,
        head: &str,
        tail: &str,
        comment: &str,
    ) {
        self.calls
            .push(json!(["add_link", id1, id2, style, head, tail, comment]));
    }
    fn add_comment(&mut self, comment: &str) {
        self.calls.push(json!(["add_comment", comment]));
    }
    fn add_samerank(&mut self, id1: &str, id2: &str) {
        self.calls.push(json!(["add_samerank", id1, id2]));
    }
    fn rewrite_label(&mut self, id: &str, label: &str) {
        self.calls.push(json!(["rewrite_label", id, label]));
    }
    fn start_subgraph(&mut self, graph_id: &str) {
        self.calls.push(json!(["start_subgraph", graph_id]));
    }
    fn end_subgraph(&mut self) {
        self.calls.push(json!(["end_subgraph"]));
    }
}
