//! The list screens of the rail (D12 to D16: events, places, sources with their citations and repositories, media, notes), as Gramps' list views show them (gramps/gui/views/listview.py, `ListView`, and the tree models of gramps/gui/views/treemodels/).
//!
//! What a list shows comes from a [`ListModel`], plain Rust built from the database without GPUI: its columns, its rows with their sort keys, its quick filters, the fields of Gramps' sidebar filter and the detail panel of the selected row. [`ListState`] keeps the sort, the filters, the expanded rows of a hierarchy and the rows shown, also without GPUI, so both are tested with plain `cargo test`. [`ListView`] draws them: a header with the title, the count, the tabs, "Columns" and "+ New", the quick filter chips, the rules and a text filter, the table with its sortable headers (or a grid of thumbnails), virtualised, and the detail panel on the right. It emits [`ListEvent`]s; the workspace, which owns the tree, opens the editors and deletes.
//!
//! Ported from gramps/gui/views/listview.py: the default sort on the first column shown (`ListView.sort_col`), a second click on a header reverses the order (`column_clicked`), and the delete questions and the removal of the references, which are in `saga_usecases::delete`. The column chooser follows gramps/gui/columnorder.py (show, hide and order the columns); the choice is kept for the session.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;

use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, ObjectFit, Role, SharedString,
    UniformListScrollHandle, Window, div, img, prelude::*, px, rgb, svg, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_calc::filters::GenericFilter;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_usecases::delete::class_label;

use crate::empty_state::{self, EmptyState};
use crate::i18n::{gramps, tr};
use crate::image_batch::BatchLine;
use crate::migration_view::{MigrationEvent, MigrationView, Shown};
use crate::osm_map::{self, TileId};
use crate::{fonts, theme};

/// The height of a list row.
pub const ROW_HEIGHT: f32 = 34.;

/// The height of a row of the thumbnail grid, and the width of a card.
pub const GRID_ROW_HEIGHT: f32 = 196.;
pub const GRID_CARD_WIDTH: f32 = 168.;

/// The most lines a section of the detail panel lists; its count says how many there are.
pub const DETAIL_LINES: usize = 50;

/// A column of a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// The header.
    pub title: String,
    /// The width in pixels; `None` shares the room left between such columns.
    pub width: Option<f32>,
    /// Shown by default (Gramps' `columns.visible`); the others are offered by "Columns".
    pub visible: bool,
}

impl Column {
    pub fn new(title: String, width: Option<f32>) -> Self {
        Column {
            title,
            width,
            visible: true,
        }
    }

    /// A column hidden by default.
    pub fn hidden(title: String, width: Option<f32>) -> Self {
        Column {
            title,
            width,
            visible: false,
        }
    }
}

/// A row of a list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    /// The object's handle.
    pub handle: Handle,
    /// One text per column.
    pub cells: Vec<String>,
    /// What the first column shows instead of its cell, when the parent row already says the rest (a source's title under its repository) or when the cell is empty (a citation without a page). The column sorts by it; a search reads the whole cell.
    pub label: Option<String>,
    /// One sort key per column, as Gramps' models sort (a date's sort value, a change time…); a missing or empty key sorts by the cell's text, by the collation of the locale (`glocale.sort_key`, as `FlatBaseModel` sorts).
    pub keys: Vec<String>,
    /// In a hierarchy: the depth (0 for the top) and the parent row's handle.
    pub depth: usize,
    pub parent: Option<Handle>,
    /// In a hierarchy: the row has children.
    pub has_children: bool,
    /// The kind of object of the row, when a list mixes kinds (the sources' hierarchy); `None` for the model's kind.
    pub kind: Option<ObjKey>,
    /// A heading that stands for no object ("No repository"): it opens and closes, it has no editor.
    pub group: bool,
    /// Bit `i` set when quick filter `i` keeps the row; filter 0 is "All" and keeps every row.
    pub flags: u64,
    /// A thumbnail to draw, for the media grid.
    pub thumb: Option<PathBuf>,
    /// What follows the first column's text, muted: who a citation's record is about.
    pub note: String,
    /// The label of a shortcut that opens the row's editor: "+ record no." where several citations have the same view.
    pub hint: Option<String>,
}

impl Row {
    /// The text column `col` shows: the label for the first one when there is one, else the cell.
    pub fn text(&self, col: usize) -> &str {
        match &self.label {
            Some(label) if col == 0 => label,
            _ => self.cells.get(col).map(String::as_str).unwrap_or_default(),
        }
    }

    /// The sort key of column `col`: the model's key, else the collation key of the text shown.
    pub fn key(&self, col: usize) -> String {
        match self.keys.get(col).filter(|k| !k.is_empty()) {
            Some(key) => key.clone(),
            None => saga_calc::sagalocale::saga_locale().sort_key(self.text(col)),
        }
    }
}

/// A line of the detail panel: a text, a secondary text, and the object a click opens.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DetailLine {
    pub text: String,
    pub note: String,
    pub target: Option<(ObjKey, Handle)>,
    /// Other objects the line names, each with its own link: the person or family of an event.
    pub links: Vec<(String, (ObjKey, Handle))>,
}

/// A section of the detail panel: a title, a count when it lists objects, and its lines.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DetailSection {
    pub title: String,
    pub count: Option<usize>,
    pub lines: Vec<DetailLine>,
}

/// The detail panel of the selected row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Detail {
    /// The kind of object ("Event") and its Gramps ID.
    pub kind: String,
    pub id: String,
    /// The title and the line under it.
    pub title: String,
    pub subtitle: String,
    /// Label and value pairs.
    pub fields: Vec<(String, String)>,
    pub sections: Vec<DetailSection>,
    /// A point to show on a map, in decimal degrees: a place's coordinates.
    pub map: Option<(f64, f64)>,
    /// Web addresses that open in the browser: a citation's record, a repository's site.
    pub links: Vec<String>,
    /// The link whose record image can be downloaded into the tree (a citation's, `crate::record_image`).
    pub download: Option<String>,
    /// An image to show in the panel, and the media object a click opens: a citation's record.
    pub image: Option<(PathBuf, Handle)>,
    /// The citation of a record: the panel puts the record first, and the rest under "Details".
    pub record: Option<RecordCard>,
}

/// What the panel of a citation shows of its record (a Saga addition).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RecordCard {
    /// The number of the record, `None` when the citation does not say it.
    pub number: Option<String>,
    /// Short facts: the view, the date, the confidence.
    pub tags: Vec<String>,
    /// Who the record is about, then its source.
    pub cards: Vec<RecordLink>,
}

/// A card of the panel: an icon, two lines, and the object a click opens.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordLink {
    pub icon: &'static str,
    pub title: String,
    pub note: String,
    pub target: (ObjKey, Handle),
}

/// A "+ New" button: its label, the kind of object it adds, and the object the new one goes in (a citation in its source).
#[derive(Debug, Clone, PartialEq)]
pub struct NewAction {
    pub label: String,
    pub key: ObjKey,
    pub parent: Option<(ObjKey, Handle)>,
}

/// A missing-thumbnail job: run on a background thread, it gives the thumbnails it made.
pub type ThumbJob = Box<dyn FnOnce() -> Vec<(Handle, PathBuf)> + Send>;

/// What a list shows: the model of one rail section, built from the database without GPUI.
pub trait ListModel {
    /// The title of the screen ("Events").
    fn title(&self) -> String;
    /// The tabs of the screen (Sources, Citations, Repositories), empty for none.
    fn tabs(&self) -> Vec<String> {
        Vec::new()
    }
    /// The tab shown.
    fn tab(&self) -> usize {
        0
    }
    /// Show another tab: the rows are loaded again.
    fn set_tab(&mut self, _tab: usize) {}
    /// The kind of object the rows of the tab shown are.
    fn key(&self) -> ObjKey;
    /// The columns of the tab shown, every column of Gramps' model in the order of its view's `columns.rank`.
    fn columns(&self) -> Vec<Column>;
    /// The labels of the quick filters; the first is "All".
    fn filters(&self) -> Vec<String> {
        Vec::new()
    }
    /// The rows of the tab shown, in the model's order (a hierarchy in depth-first order).
    fn load(&mut self, db: &DbGeneric) -> Vec<Row>;
    /// The detail panel of the object `handle`.
    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail>;
    /// The label of the button that adds an object ("+ Event"), `None` for no button.
    fn new_label(&self) -> Option<String>;
    /// What the screen says when the tree has none of these objects.
    fn empty(&self) -> EmptyState;
    /// The "+ New" buttons for the selected row (`None` for none), the first one prominent: by default one, `new_label` for the model's kind.
    fn new_actions(&self, _selected: Option<&Row>) -> Vec<NewAction> {
        self.new_label()
            .map(|label| {
                vec![NewAction {
                    label,
                    key: self.key(),
                    parent: None,
                }]
            })
            .unwrap_or_default()
    }
    /// What the header says instead of the number of rows shown ("9 repositories · 396 sources · 660 citations"); `None` for the number.
    fn summary(&self, _rows: &[Row]) -> Option<String> {
        None
    }
    /// The rows of the tab shown can be ticked, to download the images of their citations (`crate::image_batch`), or to merge, delete or move places (`crate::places_view`).
    fn checkable(&self) -> bool {
        false
    }
    /// In a hierarchy, a tick takes the row alone, not the rows under it: a place is not the places it contains.
    fn checks_alone(&self) -> bool {
        false
    }
    /// How many places "Tidy the places" would look at, for the button that opens it; `None` where there is none (`crate::places_view`).
    fn places_to_tidy(&self) -> Option<usize> {
        None
    }
    /// How many groups of places look alike, and how many were set aside as different places (`crate::alike_view`).
    fn places_alike(&self) -> (usize, usize) {
        (0, 0)
    }
    /// The rows form a hierarchy (places).
    fn hierarchy(&self) -> bool {
        false
    }
    /// The rows are drawn as a grid of thumbnails (media).
    fn grid(&self) -> bool {
        false
    }
    /// The tab shown is a map of the rows (places): the places that have coordinates, by handle; `None` for a table.
    fn map_places(&self, _db: &DbGeneric) -> Option<HashMap<Handle, crate::place_map::MapPlace>> {
        None
    }
    /// The tab shown is not of rows: where the ancestors of a person lived (places, `crate::migration_view`).
    fn shows_migrations(&self) -> bool {
        false
    }
    /// The fields of Gramps' sidebar filter of the tab shown, the choices of "+ Rule".
    fn rule_fields(&self) -> Vec<String> {
        Vec::new()
    }
    /// Gramps' sidebar filter (`get_filter`) with these fields filled: `(field, text)`.
    fn rule_filter(&self, _rules: &[(usize, String)]) -> Option<GenericFilter> {
        None
    }
    /// How many media have an image on the web, to download into the media folder (the media list).
    fn web_images(&self) -> usize {
        0
    }
    /// How many media of records have no tag "Record" yet (the media list).
    fn records_to_tag(&self) -> usize {
        0
    }
    /// "+ New" adds files (the media list) rather than opening an editor.
    fn adds_files(&self) -> bool {
        false
    }
    /// The thumbnails the last `load` found missing, to make on a background thread.
    fn missing_thumbs(&mut self) -> Option<ThumbJob> {
        None
    }
}

/// The text of the field `field` among the rules, the last one given; empty when none.
pub fn field_text(rules: &[(usize, String)], field: usize) -> String {
    rules
        .iter()
        .rev()
        .find(|(f, _)| *f == field)
        .map(|(_, text)| text.trim().to_owned())
        .unwrap_or_default()
}

/// The sort, the filters and the rows shown of a list, without GPUI.
#[derive(Debug, Clone, Default)]
pub struct ListState {
    pub rows: Vec<Row>,
    /// The column sorted on and whether descending; `None` keeps the model's order.
    pub sort: Option<(usize, bool)>,
    /// The quick filter chosen (0: all).
    pub filter: usize,
    /// The text filter, folded as the search folds its queries (`crate::search::fold`): lower case, without accents.
    pub text: String,
    /// The rows the rules keep (Gramps' sidebar filter); `None` without rules.
    pub keep: Option<HashSet<Handle>>,
    /// In a hierarchy: the handles of the rows whose children are shown.
    pub expanded: HashSet<Handle>,
    /// In a filtered hierarchy: the rows opened because a descendant is kept.
    pub opened: HashSet<Handle>,
    /// Indexes into `rows` of the rows shown, in order.
    pub visible: Vec<usize>,
    pub hierarchy: bool,
    /// The rows ticked; in a hierarchy, only those without children, unless `checks_alone`.
    pub checked: HashSet<Handle>,
    /// A tick takes the row alone (`ListModel::checks_alone`).
    pub checks_alone: bool,
    /// In a hierarchy: how many of the rows without children under a row are ticked, and how many there are.
    marks: HashMap<Handle, (usize, usize)>,
}

impl ListState {
    /// Replace the rows, keep the sort, the filters and the expanded rows.
    pub fn set_rows(&mut self, rows: Vec<Row>, hierarchy: bool) {
        self.rows = rows;
        self.hierarchy = hierarchy;
        self.update();
    }

    /// Sort on `col`: ascending first, descending on a second click.
    pub fn sort_by(&mut self, col: usize) {
        self.sort = match self.sort {
            Some((c, false)) if c == col => Some((col, true)),
            _ => Some((col, false)),
        };
        self.update();
    }

    pub fn set_filter(&mut self, filter: usize) {
        self.filter = filter;
        self.update();
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = crate::search::fold(text.trim());
        self.update();
    }

    /// Keep only these rows (the rules' result), or every row.
    pub fn set_keep(&mut self, keep: Option<HashSet<Handle>>) {
        self.keep = keep;
        self.update();
    }

    /// Show or hide the children of `handle`.
    pub fn toggle(&mut self, handle: &str) {
        if !self.expanded.remove(handle) {
            self.expanded.insert(handle.to_owned());
        }
        self.update();
    }

    fn filtered(&self) -> bool {
        self.filter != 0 || !self.text.is_empty() || self.keep.is_some()
    }

    fn kept(&self, row: &Row) -> bool {
        (self.filter == 0 || row.flags & (1 << self.filter) != 0)
            && self.keep.as_ref().is_none_or(|k| k.contains(&row.handle))
            && (self.text.is_empty() || {
                // As the Search section reads a query: every word, in any order and in any column, accents and case aside. Gramps' search bar looks for the text as typed in one column.
                let cells: Vec<String> = row
                    .cells
                    .iter()
                    .chain([&row.note])
                    .map(|cell| crate::search::fold(cell))
                    .collect();
                self.text
                    .split_whitespace()
                    .all(|word| cells.iter().any(|cell| cell.contains(word)))
            })
    }

    /// How many rows the filters keep: in a hierarchy, those of its closed branches too, and not the rows shown only because they contain one.
    pub fn kept_count(&self) -> usize {
        if self.hierarchy {
            self.rows.iter().filter(|r| self.kept(r)).count()
        } else {
            self.visible.len()
        }
    }

    /// Compute the rows shown. A filtered hierarchy shows the rows kept with their ancestors, which are open, as Gramps' tree models add the missing parents of the nodes a filter keeps (gramps/gui/views/treemodels/treebasemodel.py, `TreeBaseModel.add_node` with `add_parent`).
    pub fn update(&mut self) {
        let filtered = self.filtered();
        let mut opened = HashSet::new();
        let flat = !self.hierarchy;
        let mut visible: Vec<usize> = if flat {
            (0..self.rows.len())
                .filter(|&i| self.kept(&self.rows[i]))
                .collect()
        } else if filtered {
            let index: HashMap<&str, usize> = self
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| (r.handle.as_str(), i))
                .collect();
            // The rows kept, with their ancestors, which are open.
            let mut keep = vec![false; self.rows.len()];
            let mut found = vec![false; self.rows.len()];
            for (i, row) in self.rows.iter().enumerate() {
                if !self.kept(row) {
                    continue;
                }
                found[i] = true;
                keep[i] = true;
                let mut parent = row.parent.as_deref();
                while let Some(&p) = parent.and_then(|h| index.get(h)) {
                    opened.insert(self.rows[p].handle.clone());
                    if keep[p] {
                        break;
                    }
                    keep[p] = true;
                    parent = self.rows[p].parent.as_deref();
                }
            }
            // A row found can still be opened: its other descendants show under it as without a filter (a Saga addition).
            let mut shown = vec![false; self.rows.len()];
            let mut below = vec![false; self.rows.len()];
            for (i, row) in self.rows.iter().enumerate() {
                let opened_by_hand = row.parent.as_deref().is_some_and(|h| {
                    index.get(h).is_some_and(|&p| {
                        shown[p] && (found[p] || below[p]) && self.expanded.contains(h)
                    })
                });
                shown[i] = keep[i] || opened_by_hand;
                below[i] = !keep[i] && opened_by_hand;
            }
            (0..self.rows.len()).filter(|&i| shown[i]).collect()
        } else {
            let mut shown = HashSet::new();
            let mut out = Vec::new();
            for (i, row) in self.rows.iter().enumerate() {
                let open = match &row.parent {
                    None => true,
                    Some(p) => shown.contains(p.as_str()) && self.expanded.contains(p),
                };
                if open {
                    shown.insert(row.handle.as_str());
                    out.push(i);
                }
            }
            out
        };
        if let Some((col, descending)) = self.sort {
            if flat {
                visible.sort_by_cached_key(|&i| self.rows[i].key(col));
                if descending {
                    visible.reverse();
                }
            } else {
                visible = self.sort_tree(&visible, col, descending);
            }
        }
        self.visible = visible;
        self.opened = opened;
    }

    /// The rows a tick on the row `i` takes: itself, or in a hierarchy the rows without children under it.
    fn leaves(&self, i: usize) -> Vec<usize> {
        let row = &self.rows[i];
        if !self.hierarchy || self.checks_alone || !row.has_children {
            return vec![i];
        }
        (i + 1..self.rows.len())
            .take_while(|&k| self.rows[k].depth > row.depth)
            .filter(|&k| !self.rows[k].has_children)
            .collect()
    }

    /// The ticks after the rows or the ticks changed: those of rows gone are dropped, and the rows with children are counted.
    pub fn sync_checks(&mut self) {
        let leaves: HashSet<&str> = self
            .rows
            .iter()
            .filter(|r| !self.hierarchy || self.checks_alone || !r.has_children)
            .map(|r| r.handle.as_str())
            .collect();
        self.checked.retain(|h| leaves.contains(h.as_str()));
        self.marks.clear();
        if !self.hierarchy || self.checks_alone {
            return;
        }
        // The rows are in depth-first order: the rows above the current one.
        let mut above: Vec<&Row> = Vec::new();
        for row in &self.rows {
            above.truncate(row.depth);
            if row.has_children {
                above.push(row);
                continue;
            }
            let on = usize::from(self.checked.contains(&row.handle));
            for parent in &above {
                let mark = self.marks.entry(parent.handle.clone()).or_default();
                mark.0 += on;
                mark.1 += 1;
            }
        }
    }

    /// Whether a row is ticked; `None` for a row with only some of its rows ticked.
    pub fn check_mark(&self, row: &Row) -> Option<bool> {
        match self.marks.get(&row.handle) {
            Some((0, _)) => Some(false),
            Some((on, all)) if on == all => Some(true),
            Some(_) => None,
            None => Some(self.checked.contains(&row.handle)),
        }
    }

    /// Tick these rows, or untick them when they all are.
    fn toggle_rows(&mut self, rows: Vec<usize>) {
        let all = rows
            .iter()
            .all(|&i| self.checked.contains(&self.rows[i].handle));
        for i in rows {
            let handle = &self.rows[i].handle;
            if all {
                self.checked.remove(handle);
            } else {
                self.checked.insert(handle.clone());
            }
        }
        self.sync_checks();
    }

    /// Tick or untick a row, with every row under it.
    pub fn toggle_check(&mut self, handle: &str) {
        if let Some(i) = self.rows.iter().position(|r| r.handle == handle) {
            self.toggle_rows(self.leaves(i));
        }
    }

    /// The rows a tick on the header takes: those the filters keep, with the rows under them; when a tick takes the row alone, those of them that are shown.
    fn all_leaves(&self) -> Vec<usize> {
        if self.checks_alone {
            return self
                .visible
                .iter()
                .copied()
                .filter(|&i| self.kept(&self.rows[i]))
                .collect();
        }
        let mut out: Vec<usize> = (0..self.rows.len())
            .filter(|&i| self.kept(&self.rows[i]))
            .flat_map(|i| self.leaves(i))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Tick every row the filters keep, or untick them when they all are.
    pub fn toggle_all_checks(&mut self) {
        self.toggle_rows(self.all_leaves());
    }

    /// Whether the children of the row `handle` are shown: opened by hand, or by a filter that keeps a descendant.
    pub fn is_open(&self, handle: &str) -> bool {
        self.opened.contains(handle) || self.expanded.contains(handle)
    }

    /// Sort the rows of a hierarchy among their siblings, each followed by its shown descendants.
    fn sort_tree(&self, shown: &[usize], col: usize, descending: bool) -> Vec<usize> {
        let mut children: HashMap<Option<&str>, Vec<usize>> = HashMap::new();
        for &i in shown {
            children
                .entry(self.rows[i].parent.as_deref())
                .or_default()
                .push(i);
        }
        for list in children.values_mut() {
            list.sort_by_cached_key(|&i| self.rows[i].key(col));
            if descending {
                list.reverse();
            }
            // A group ("No repository") stays after its siblings.
            list.sort_by_key(|&i| self.rows[i].group);
        }
        let mut out = Vec::with_capacity(shown.len());
        let mut stack: Vec<usize> = children.get(&None).cloned().unwrap_or_default();
        stack.reverse();
        while let Some(i) = stack.pop() {
            out.push(i);
            if let Some(kids) = children.get(&Some(self.rows[i].handle.as_str())) {
                stack.extend(kids.iter().rev());
            }
        }
        out
    }
}

/// The kind of object of a Gramps class name.
pub fn obj_key(class: &str) -> Option<ObjKey> {
    ObjKey::from_class_name(class)
}

/// A card drawn, without what a click on it does.
pub(crate) fn record_card(id: String, card: &RecordLink) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id)
        .role(Role::Link)
        .aria_label(format!("{}, {}", card.title, card.note))
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .rounded(px(10.))
        .bg(rgb(theme::BG))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
        .child(
            svg()
                .path(crate::assets::icon(card.icon))
                .size(px(18.))
                .flex_none()
                .text_color(rgb(theme::ACCENT)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(card.title.clone()),
                )
                .when(!card.note.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(card.note.clone()),
                    )
                }),
        )
}

// ---- Detail helpers ------------------------------------------------------

/// The lines of the objects that refer to `handle` (Gramps' backlinks gramplets, gramps/plugins/gramplet/backlinks.py): the object's navigation label and its kind, at most [`DETAIL_LINES`], with the count of all. `classes` limits them to these classes.
pub fn backlink_section(
    db: &DbGeneric,
    title: String,
    handle: &str,
    classes: Option<&[&str]>,
) -> DetailSection {
    let mut links = db.find_backlink_handles(handle, classes);
    links.sort();
    links.dedup();
    let count = links.len();
    let lines = links
        .into_iter()
        .take(DETAIL_LINES)
        .map(|(class, h)| object_line(db, &class, &h))
        .collect();
    DetailSection {
        title,
        count: Some(count),
        lines,
    }
}

/// A line naming an object: its navigation label (gramps/gen/utils/db.py, `navigation_label`), its translated kind, and a link to it.
pub fn object_line(db: &DbGeneric, class: &str, handle: &str) -> DetailLine {
    let text = saga_calc::utils_db::navigation_label(db, class, handle)
        .ok()
        .flatten()
        .unwrap_or_else(|| handle.to_owned());
    let key = obj_key(class);
    // An event names the people and families it belongs to: each gets a link to its sheet.
    let links = if class == "Event" {
        let mut owners = db.find_backlink_handles(handle, Some(&["Person", "Family"]));
        owners.sort();
        owners.dedup();
        owners
            .into_iter()
            .filter_map(|(class, owner)| {
                let key = obj_key(&class)?;
                let label = saga_calc::utils_db::navigation_label(db, &class, &owner)
                    .ok()
                    .flatten()?;
                Some((label, (key, owner)))
            })
            .collect()
    } else {
        Vec::new()
    };
    DetailLine {
        links,
        text,
        note: key.map(class_label).unwrap_or_default(),
        target: key.map(|k| (k, handle.to_owned())),
    }
}

/// The lines of a list of notes: the first words of each.
pub fn note_section(db: &DbGeneric, notes: &[Handle]) -> Option<DetailSection> {
    if notes.is_empty() {
        return None;
    }
    let lines = notes
        .iter()
        .filter_map(|h| db.get_note_from_handle(h).ok())
        .map(|note| DetailLine {
            links: Vec::new(),
            text: crate::note_list::preview(&note.get()),
            note: note.r#type.to_string(),
            target: note.handle.clone().map(|h| (ObjKey::Note, h)),
        })
        .collect();
    Some(DetailSection {
        title: gramps("Notes"),
        count: Some(notes.len()),
        lines,
    })
}

/// The lines of a list of citations: the source's title and the volume or page.
pub fn citation_section(db: &DbGeneric, citations: &[Handle]) -> Option<DetailSection> {
    if citations.is_empty() {
        return None;
    }
    let lines = citations
        .iter()
        .filter_map(|h| db.get_citation_from_handle(h).ok())
        .map(|citation| {
            let source = citation
                .source_handle
                .as_deref()
                .and_then(|h| db.get_source_from_handle(h).ok())
                .map(|s| s.title.clone())
                .unwrap_or_default();
            DetailLine {
                links: Vec::new(),
                text: source,
                note: citation.page.clone(),
                target: citation.handle.clone().map(|h| (ObjKey::Citation, h)),
            }
        })
        .collect();
    Some(DetailSection {
        title: gramps("Citations"),
        count: Some(citations.len()),
        lines,
    })
}

/// The names of the tags of an object, sorted (the models' `column_tags`).
pub fn tag_names(tags: &HashMap<Handle, String>, list: &[Handle]) -> String {
    let mut names: Vec<&String> = list.iter().filter_map(|h| tags.get(h)).collect();
    let locale = saga_calc::sagalocale::saga_locale();
    names.sort_by_cached_key(|n| locale.sort_key(n));
    names
        .into_iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The tag names of the tree, by handle.
pub fn tag_map(db: &DbGeneric) -> HashMap<Handle, String> {
    db.iter_tags()
        .filter_map(Result::ok)
        .filter_map(|t| Some((t.handle.clone()?, t.name.clone())))
        .collect()
}

/// The texts of Gramps types (event, place, note types…), translated once per value: translating each row's type costs more than the rest of the row.
#[derive(Default)]
pub struct TypeTexts(HashMap<(i32, String), String>);

impl TypeTexts {
    /// `str(type)`.
    pub fn get<T: saga_model::sagatype::SagaType + std::fmt::Display>(&mut self, t: &T) -> String {
        self.0
            .entry((t.value(), t.custom_string().to_owned()))
            .or_insert_with(|| t.to_string())
            .clone()
    }
}

/// The models' `sort_change`: `"%012x" % change`.
pub fn change_key(change: i64) -> String {
    format!("{change:012x}")
}

/// The models' `column_change`: `format_time(change)`.
pub fn change_text(change: i64) -> String {
    saga_date::datehandler::format_time(change)
}

/// The models' `column_private`: Gramps draws a lock; Saga writes a padlock.
pub fn private_text(private: bool) -> String {
    if private {
        "🔒".to_owned()
    } else {
        String::new()
    }
}

/// The text and the sort key of a date column (`EventModel.column_date` and `sort_date`, `CitationBaseModel.citation_date` and `citation_sort_date`): the date as displayed and `"%09d"` of its sort value (an empty date too, as Gramps' raw date is always there); an invalid date's key in `INVALID_DATE_FORMAT` (`<b>%s</b>`). Saga draws no markup: an invalid date's text is plain.
pub fn date_cells(date: &saga_date::date::Date) -> (String, String) {
    let text = saga_date::datehandler::display(date);
    let key = format!("{:09}", date.get_sort_value());
    if date.get_valid() {
        (text, key)
    } else {
        (text, format!("<b>{key}</b>"))
    }
}

/// The quick filter flag bits of the filters whose test is true; bit 0 ("All") is always set.
pub fn flags(tests: &[bool]) -> u64 {
    tests.iter().enumerate().fold(
        1,
        |acc, (i, &on)| if on { acc | (1 << (i + 1)) } else { acc },
    )
}

/// What a list asks of the workspace.
#[derive(Debug, Clone, PartialEq)]
pub enum ListEvent {
    /// A row was selected: the workspace builds its detail (`ListView::set_detail`).
    Selected(ObjKey, Handle),
    /// Open the object's editor (double click, or Edit in the detail panel).
    Open(ObjKey, Handle),
    /// Look at a media object in the image viewer (double click, or a click on its image in the detail panel); Edit in the detail panel opens its editor.
    View(Handle),
    /// Add an object of this kind.
    New(ObjKey),
    /// Add an object of this kind in another one: a citation in a source, a source in a repository.
    NewIn(ObjKey, (ObjKey, Handle)),
    /// The empty state's import shortcut.
    Import,
    /// The rules changed: the workspace loads the list again (`ListView::load`), which applies them.
    Reload,
    /// Delete the object, after Gramps' questions (`saga_usecases::delete`).
    Delete(ObjKey, Handle),
    /// Download the image of the record of a link and attach it to the citation `0` (`crate::record_image`).
    DownloadImage(Handle, String),
    /// The rows ticked changed: the workspace counts what can be done with them (`ListView::count_checked`).
    Checked,
    /// Download the images of the citations ticked (`crate::image_batch`).
    DownloadImages,
    /// Download the images of the media at a URL into the media folder (`crate::web_media`).
    DownloadWebImages,
    /// Give the tag "Record" to the media of records without it (`saga_usecases::record_image::tag_records`).
    TagRecords,
    /// Stop the batch of images after the one under way.
    StopImages,
    /// Take off the summary of the batch.
    CloseImages,
    /// Read the handwriting of this media object's image (`crate::reading`).
    ReadImage(Handle),
    /// Give the citation this record number (`saga_usecases::edit::save_record_number`).
    SetRecordNumber(Handle, String),
    /// Open the tool "Tidy the places" (`crate::places_view`).
    TidyPlaces,
    /// Open the page of the places that look alike (`crate::alike_view`).
    AlikePlaces,
    /// Merge the places ticked, delete those that nothing uses, or put them in another place, after a dialog (`crate::places_view`).
    Places(crate::places_view::Action),
    /// "+ Add files" of the media list: choose files, one media object each (`saga_usecases::media::add_files`).
    AddFiles,
}

/// A list screen.
pub struct ListView {
    model: Box<dyn ListModel>,
    pub state: ListState,
    filter: Entity<InputState>,
    rule_input: Entity<InputState>,
    scroll: UniformListScrollHandle,
    selected: Option<Handle>,
    /// A record image being downloaded for the selected citation.
    pub downloading: bool,
    /// The images a batch would download for the rows ticked.
    pub images_ready: usize,
    /// What can be done with the places ticked.
    pub places_choice: saga_usecases::places::Choice,
    /// The batch of images running, or its summary.
    pub batch: Option<BatchLine>,
    detail: Option<Detail>,
    /// The record number being typed in a citation's panel, and whether its field is shown.
    pub number_input: Entity<InputState>,
    pub number_open: bool,
    /// "Details" of a citation's panel is open; it stays so from one citation to the next.
    pub details_open: bool,
    /// The tree can be written: "+ New", Edit and Delete are shown.
    writable: bool,
    /// The rows were loaded since the tree last changed.
    loaded: bool,
    /// The columns of each tab, in order, each shown or not; a tab not here has the model's.
    layouts: HashMap<usize, Vec<(usize, bool)>>,
    /// The column chooser is open.
    chooser: bool,
    /// The "+ Rule" form is open, on this field.
    rule_form: Option<usize>,
    /// The rules of the tab shown: `(field, text)`, one per field.
    rules: Vec<(usize, String)>,
    /// The rules changed since they were applied.
    rules_dirty: bool,
    /// The cards per row of the grid, from the last drawing.
    grid_columns: usize,
    /// Counts the loads, so that a late thumbnail job does not touch newer rows.
    generation: usize,
    /// The zoom of the place's map.
    pub map_zoom: u8,
    /// The map tiles at hand, and those asked for.
    map_tiles: HashMap<TileId, PathBuf>,
    map_asked: HashSet<TileId>,
    /// Where the map tiles are kept: `osm_map::default_cache()`; a test puts its own.
    pub map_cache: PathBuf,
    /// Map tiles are downloaded; a test takes only those of its cache.
    pub map_download: bool,
    /// The map of the tab, when it is one, and the places it may show.
    map: Option<Entity<crate::place_map::PlaceMap>>,
    map_places: Option<HashMap<Handle, crate::place_map::MapPlace>>,
    /// The tab of the migrations, once shown, and the person chosen there; the home person otherwise.
    migrations: Option<Entity<MigrationView>>,
    migrations_of: Option<Handle>,
}

impl EventEmitter<ListEvent> for ListView {}

impl ListView {
    pub fn new(model: Box<dyn ListModel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Filter")));
        cx.subscribe_in(&filter, window, |this, state, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                let text = state.read(cx).value().to_string();
                this.state.set_text(&text);
                cx.notify();
            }
        })
        .detach();
        let rule_input = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(
            &rule_input,
            window,
            |this, state, event: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let text = state.read(cx).value().to_string();
                    if let Some(field) = this.rule_form {
                        this.add_rule(field, &text, cx);
                    }
                }
            },
        )
        .detach();
        let number_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr("Record number")));
        cx.subscribe_in(
            &number_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.save_number(cx);
                }
            },
        )
        .detach();
        ListView {
            model,
            number_input,
            number_open: false,
            details_open: false,
            state: ListState::default(),
            filter,
            rule_input,
            scroll: UniformListScrollHandle::new(),
            selected: None,
            downloading: false,
            images_ready: 0,
            places_choice: Default::default(),
            batch: None,
            detail: None,
            writable: false,
            loaded: false,
            layouts: HashMap::new(),
            chooser: false,
            rule_form: None,
            rules: Vec::new(),
            rules_dirty: false,
            grid_columns: 4,
            generation: 0,
            map_zoom: osm_map::ZOOM,
            map_tiles: HashMap::new(),
            map_asked: HashSet::new(),
            map_cache: osm_map::default_cache(),
            map_download: true,
            map: None,
            map_places: None,
            migrations: None,
            migrations_of: None,
        }
    }

    pub fn model(&self) -> &dyn ListModel {
        self.model.as_ref()
    }

    /// The tree changed, or another was opened: the rows are loaded again when the list is shown.
    pub fn invalidate(&mut self) {
        self.loaded = false;
    }

    /// Load the rows from `db` if the tree changed since the last load, apply the rules if they changed, and build the detail of the selected row. The first load sorts on the first column shown, as Gramps' views open (`ListView.sort_col`).
    pub fn load(&mut self, db: &DbGeneric, writable: bool, cx: &mut Context<Self>) {
        self.writable = writable;
        let reloaded = !self.loaded;
        if reloaded {
            let started = std::time::Instant::now();
            let rows = self.model.load(db);
            log::info!(
                "{} rows of {} loaded in {} ms",
                rows.len(),
                self.model.title(),
                started.elapsed().as_millis()
            );
            if self.state.sort.is_none() {
                self.state.sort = self.shown_columns().first().map(|&c| (c, false));
            }
            self.state.rows = rows;
            self.state.hierarchy = self.model.hierarchy();
            self.state.checks_alone = self.model.checks_alone();
            self.map_places = self.model.map_places(db);
            self.load_migrations(db, cx);
            self.loaded = true;
            self.generation += 1;
            self.make_thumbnails(cx);
        }
        if reloaded || self.rules_dirty {
            self.rules_dirty = false;
            self.state.keep = self.apply_rules(db);
            self.state.update();
        }
        if reloaded && self.model.checkable() {
            self.state.sync_checks();
            self.count_checked(db);
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|h| !self.state.rows.iter().any(|r| &r.handle == h))
        {
            self.selected = None;
        }
        self.detail = self
            .selected
            .as_ref()
            .and_then(|h| self.model.detail(db, h));
        if reloaded {
            // A download ends with a change of the tree: its button comes back.
            self.downloading = false;
        }
        cx.notify();
    }

    /// The objects of the rows ticked.
    pub fn checked_objects(&self) -> Vec<(ObjKey, Handle)> {
        let key = self.model.key();
        self.state
            .rows
            .iter()
            .filter(|r| self.state.checked.contains(&r.handle))
            .map(|r| (r.kind.unwrap_or(key), r.handle.clone()))
            .collect()
    }

    /// The rows ticked, in the order of the list.
    pub fn checked_handles(&self) -> Vec<Handle> {
        self.checked_objects().into_iter().map(|(_, h)| h).collect()
    }

    /// Untick every row.
    pub fn clear_checks(&mut self, cx: &mut Context<Self>) {
        self.state.checked.clear();
        self.state.sync_checks();
        cx.emit(ListEvent::Checked);
        cx.notify();
    }

    /// Count what can be done with the rows ticked: the images a batch would download, or the places to merge or delete.
    pub fn count_checked(&mut self, db: &DbGeneric) {
        if self.model.key() == ObjKey::Place {
            let handles = self.checked_handles();
            self.places_choice = saga_usecases::places::Choice::of(db, &handles);
            return;
        }
        self.images_ready = if self.state.checked.is_empty() {
            0
        } else {
            crate::image_batch::selection(db, &self.checked_objects())
                .wanted
                .len()
        };
    }

    /// The rows the rules keep: Gramps' sidebar filter of the fields given, applied to the tree.
    fn apply_rules(&self, db: &DbGeneric) -> Option<HashSet<Handle>> {
        if self.rules.is_empty() {
            return None;
        }
        let filter = self.model.rule_filter(&self.rules)?;
        match filter.apply(db, None, false) {
            Ok(handles) => Some(handles.into_iter().collect()),
            Err(error) => {
                log::warn!("list rules: {error:?}");
                Some(HashSet::new())
            }
        }
    }

    /// Make the missing thumbnails on a background thread, then draw them.
    fn make_thumbnails(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.model.missing_thumbs() else {
            return;
        };
        let generation = self.generation;
        let task = cx.background_executor().spawn(async move { job() });
        cx.spawn(async move |this, cx| {
            let made = task.await;
            if made.is_empty() {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                let made: HashMap<Handle, PathBuf> = made.into_iter().collect();
                for row in &mut this.state.rows {
                    if let Some(path) = made.get(&row.handle) {
                        row.thumb = Some(path.clone());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The map tiles of the selected place: those not at hand are fetched on a background thread, one at a time, then drawn.
    fn ensure_tiles(&mut self, cx: &mut Context<Self>) {
        let Some((lat, long)) = self.detail.as_ref().and_then(|d| d.map) else {
            return;
        };
        let missing: Vec<TileId> =
            osm_map::tiles(lat, long, self.map_zoom, osm_map::WIDTH, osm_map::HEIGHT)
                .into_iter()
                .map(|p| p.id)
                .filter(|id| !self.map_tiles.contains_key(id) && self.map_asked.insert(*id))
                .collect();
        if missing.is_empty() {
            return;
        }
        let cache = self.map_cache.clone();
        let download = self.map_download;
        let task = cx.background_executor().spawn(async move {
            missing
                .into_iter()
                .filter_map(|id| osm_map::fetch_with(&cache, id, download).map(|path| (id, path)))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            if found.is_empty() {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                this.map_tiles.extend(found);
                cx.notify();
            });
        })
        .detach();
    }

    /// Give the tab of the migrations the ancestors of its person, when it is the one shown.
    fn load_migrations(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
        if !self.model.shows_migrations() {
            if let Some(view) = &self.migrations {
                view.update(cx, |view, cx| view.pause(cx));
            }
            return;
        }
        let person = self
            .migrations_of
            .clone()
            .filter(|h| db.has_handle(ObjKey::Person, h))
            .or_else(|| db.get_default_handle())
            .and_then(|h| db.get_person_from_handle(&h).ok());
        let shown = Shown {
            name: person
                .as_ref()
                .and_then(|p| saga_calc::display_name::displayer().display(p).ok())
                .unwrap_or_default(),
            data: person
                .as_ref()
                .and_then(|p| p.handle.as_deref())
                .map(|h| saga_calc::migrations::collect(db, h))
                .unwrap_or_default(),
            person: person.and_then(|p| p.handle).unwrap_or_default(),
            people: saga_usecases::merge::people_choices(db, ""),
        };
        let view = match &self.migrations {
            Some(view) => view.clone(),
            None => {
                let (cache, download) = (self.map_cache.clone(), self.map_download);
                let view = cx.new(|cx| MigrationView::new(cache, download, cx));
                cx.subscribe(&view, |this, _, event: &MigrationEvent, cx| {
                    let MigrationEvent::Choose(person) = event;
                    this.migrations_of = Some(person.clone());
                    this.invalidate();
                    cx.emit(ListEvent::Reload);
                })
                .detach();
                self.migrations = Some(view.clone());
                view
            }
        };
        view.update(cx, |view, cx| view.show(shown, cx));
    }

    /// The tab of the migrations, once shown.
    pub fn migrations(&self) -> Option<&Entity<MigrationView>> {
        self.migrations.as_ref()
    }

    /// The map of the tab, when it is one: made the first time, given the places of the rows kept, in their order.
    fn sync_map(&mut self, cx: &mut Context<Self>) -> Option<Entity<crate::place_map::PlaceMap>> {
        let all = self.map_places.as_ref()?;
        let map = match &self.map {
            Some(map) => map.clone(),
            None => {
                let cache = self.map_cache.clone();
                let download = self.map_download;
                let map = cx.new(|_| {
                    let mut map = crate::place_map::PlaceMap::new();
                    map.cache = cache;
                    map.download = download;
                    map
                });
                cx.subscribe(&map, |this, _, event: &crate::place_map::MapEvent, cx| {
                    if let crate::place_map::MapEvent::Selected(handle) = event {
                        this.select(handle, cx);
                    }
                })
                .detach();
                self.map = Some(map.clone());
                map
            }
        };
        let places: Vec<crate::place_map::MapPlace> = self
            .state
            .visible
            .iter()
            .filter_map(|&i| all.get(&self.state.rows[i].handle).cloned())
            .collect();
        let selected = self.selected.clone();
        let changed = map.read(cx).places() != places.as_slice();
        if changed {
            map.update(cx, |map, cx| map.set_places(places, selected, cx));
        } else {
            map.update(cx, |map, cx| map.set_places_selected(selected, cx));
        }
        Some(map)
    }

    /// The map of the tab, when it is one.
    pub fn map(&self) -> Option<&Entity<crate::place_map::PlaceMap>> {
        self.map.as_ref()
    }

    /// Whether a map tile is at hand, to draw.
    pub fn has_tile(&self, id: TileId) -> bool {
        self.map_tiles.contains_key(&id)
    }

    fn render_map(&self, lat: f64, long: f64, title: &str, cx: &mut Context<Self>) -> AnyElement {
        let zoom = self.map_zoom;
        let tiles = osm_map::tiles(lat, long, zoom, osm_map::WIDTH, osm_map::HEIGHT);
        let button = |id: &'static str, label: &'static str, help: String, step: i8| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(help)
                .w(px(24.))
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_sm()
                .bg(rgb(theme::PANEL))
                .border_1()
                .border_color(rgb(theme::LINE))
                .text_size(px(14.))
                .text_color(rgb(theme::INK))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::LINE)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.map_zoom = this
                        .map_zoom
                        .saturating_add_signed(step)
                        .clamp(osm_map::MIN_ZOOM, osm_map::MAX_ZOOM);
                    cx.notify();
                }))
        };
        let marker = 14.;
        let link = osm_map::osm_url(lat, long, zoom);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .id("place-map")
                    .role(Role::Image)
                    .aria_label(tr("Map of %s").replace("%s", title))
                    .relative()
                    .w(px(osm_map::WIDTH as f32))
                    .h(px(osm_map::HEIGHT as f32))
                    .flex_none()
                    .overflow_hidden()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(0xece8df))
                    .children(tiles.into_iter().filter_map(|t| {
                        let path = self.map_tiles.get(&t.id)?;
                        Some(
                            img(path.clone())
                                .absolute()
                                .left(px(t.left as f32))
                                .top(px(t.top as f32))
                                .w(px(osm_map::TILE as f32))
                                .h(px(osm_map::TILE as f32)),
                        )
                    }))
                    .child(
                        div()
                            .absolute()
                            .left(px(((osm_map::WIDTH - marker) / 2.) as f32))
                            .top(px(((osm_map::HEIGHT - marker) / 2.) as f32))
                            .w(px(marker as f32))
                            .h(px(marker as f32))
                            .rounded_full()
                            .bg(rgb(0xd1432f))
                            .border_2()
                            .border_color(rgb(0xffffff)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(6.))
                            .right(px(6.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(button("place-map-zoom-in", "+", tr("Zoom in"), 1))
                            .child(button("place-map-zoom-out", "−", tr("Zoom out"), -1)),
                    )
                    .child(
                        div()
                            .id("place-map-attribution")
                            .debug_selector(|| "place-map-attribution".to_owned())
                            .absolute()
                            .bottom_0()
                            .right_0()
                            .px_1()
                            .bg(gpui::rgba(0xffffffcc))
                            .text_size(px(10.))
                            .text_color(rgb(theme::INK))
                            .cursor_pointer()
                            .child(tr(osm_map::ATTRIBUTION))
                            .on_click(|_, _, cx| cx.open_url(osm_map::COPYRIGHT_URL)),
                    ),
            )
            .child(
                div()
                    .id("place-map-open")
                    .debug_selector(|| "place-map-open".to_owned())
                    .role(Role::Link)
                    .text_size(px(12.))
                    .text_color(rgb(theme::ACCENT))
                    .cursor_pointer()
                    .hover(|d| d.underline())
                    .child(tr("Open in OpenStreetMap"))
                    .on_click(move |_, _, cx| cx.open_url(&link)),
            )
            .into_any_element()
    }

    /// Forget the rows: the tree was closed.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.state.set_rows(Vec::new(), self.model.hierarchy());
        self.state.sync_checks();
        self.images_ready = 0;
        self.selected = None;
        self.detail = None;
        self.migrations = None;
        self.migrations_of = None;
        self.loaded = false;
        self.rules.clear();
        self.state.keep = None;
        cx.notify();
    }

    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn detail(&self) -> Option<&Detail> {
        self.detail.as_ref()
    }

    /// Select a row; the workspace answers with its detail.
    pub fn select(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.selected = Some(handle.to_owned());
        self.number_open = false;
        cx.emit(ListEvent::Selected(self.row_key(handle), handle.to_owned()));
        cx.notify();
    }

    /// Show the field of the record's number, with the number it has.
    pub fn edit_number(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let number = self
            .detail
            .as_ref()
            .and_then(|d| d.record.as_ref())
            .and_then(|r| r.number.clone())
            .unwrap_or_default();
        self.number_input.update(cx, |state, cx| {
            state.set_value(number, window, cx);
            state.focus(window, cx);
        });
        self.number_open = true;
        cx.notify();
    }

    /// Ask to save the number typed.
    pub fn save_number(&mut self, cx: &mut Context<Self>) {
        if !self.number_open {
            return;
        }
        self.number_open = false;
        if let Some(handle) = self.selected.clone() {
            let number = self.number_input.read(cx).value().trim().to_owned();
            cx.emit(ListEvent::SetRecordNumber(handle, number));
        }
        cx.notify();
    }

    pub fn set_detail(&mut self, detail: Option<Detail>, cx: &mut Context<Self>) {
        self.detail = detail;
        self.downloading = false;
        cx.notify();
    }

    /// Show another tab: its rows are loaded by the next `load`; the rules, which are the fields of another sidebar filter, are dropped.
    pub fn set_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.model.set_tab(tab);
        self.state = ListState::default();
        self.images_ready = 0;
        self.selected = None;
        self.detail = None;
        self.loaded = false;
        self.rules.clear();
        self.rule_form = None;
        self.chooser = false;
        cx.emit(ListEvent::Selected(self.model.key(), String::new()));
        cx.notify();
    }

    // ---- Columns (gramps/gui/columnorder.py) ----

    /// The columns of the tab shown, in order, each shown or not.
    pub fn layout(&self) -> Vec<(usize, bool)> {
        if let Some(layout) = self.layouts.get(&self.model.tab()) {
            return layout.clone();
        }
        self.model
            .columns()
            .iter()
            .enumerate()
            .map(|(i, c)| (i, c.visible))
            .collect()
    }

    /// The model indexes of the columns shown, in order.
    pub fn shown_columns(&self) -> Vec<usize> {
        self.layout()
            .into_iter()
            .filter(|&(_, on)| on)
            .map(|(i, _)| i)
            .collect()
    }

    /// Show or hide a column; the last one shown stays.
    pub fn toggle_column(&mut self, col: usize, cx: &mut Context<Self>) {
        let mut layout = self.layout();
        let shown = layout.iter().filter(|&&(_, on)| on).count();
        if let Some(entry) = layout.iter_mut().find(|(i, _)| *i == col)
            && !(entry.1 && shown == 1)
        {
            entry.1 = !entry.1;
        }
        self.layouts.insert(self.model.tab(), layout);
        cx.notify();
    }

    /// Move a column one place up (towards the left) or down.
    pub fn move_column(&mut self, col: usize, up: bool, cx: &mut Context<Self>) {
        let mut layout = self.layout();
        if let Some(pos) = layout.iter().position(|(i, _)| *i == col) {
            let other = if up {
                pos.checked_sub(1)
            } else {
                Some(pos + 1)
            };
            if let Some(other) = other.filter(|&o| o < layout.len()) {
                layout.swap(pos, other);
            }
        }
        self.layouts.insert(self.model.tab(), layout);
        cx.notify();
    }

    // ---- Rules (Gramps' sidebar filters) ----

    /// The rules of the tab shown.
    pub fn rules(&self) -> &[(usize, String)] {
        &self.rules
    }

    /// Fill a field of the sidebar filter: it replaces the field's earlier text; an empty text removes it.
    pub fn add_rule(&mut self, field: usize, text: &str, cx: &mut Context<Self>) {
        self.rules.retain(|(f, _)| *f != field);
        let text = text.trim();
        if !text.is_empty() {
            self.rules.push((field, text.to_owned()));
        }
        self.rule_form = None;
        self.rules_dirty = true;
        cx.emit(ListEvent::Reload);
        cx.notify();
    }

    /// Remove the rule at `index`.
    pub fn remove_rule(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.rules.len() {
            self.rules.remove(index);
            self.rules_dirty = true;
            cx.emit(ListEvent::Reload);
            cx.notify();
        }
    }

    fn open_rule_form(&mut self, field: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.rule_form = Some(field);
        let text = field_text(&self.rules, field);
        self.rule_input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn new_event(&self) -> ListEvent {
        if self.model.adds_files() {
            ListEvent::AddFiles
        } else {
            ListEvent::New(self.model.key())
        }
    }

    /// The row selected, if it is loaded.
    fn selected_row(&self) -> Option<&Row> {
        let handle = self.selected.as_deref()?;
        self.state.rows.iter().find(|r| r.handle == handle)
    }

    /// The kind of object of the row `handle`: its own, else the model's.
    pub fn row_key(&self, handle: &str) -> ObjKey {
        self.state
            .rows
            .iter()
            .find(|r| r.handle == handle)
            .and_then(|r| r.kind)
            .unwrap_or_else(|| self.model.key())
    }

    /// The event of a "+ New" button.
    fn action_event(&self, action: &NewAction) -> ListEvent {
        match &action.parent {
            _ if self.model.adds_files() => ListEvent::AddFiles,
            Some(parent) => ListEvent::NewIn(action.key, parent.clone()),
            None => ListEvent::New(action.key),
        }
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = self.model.tabs();
        let current = self.model.tab();
        // The migrations are not rows: nothing to add, filter or count.
        let rows = !self.model.shows_migrations();
        let actions: Vec<(String, ListEvent)> = if self.writable && rows {
            self.model
                .new_actions(self.selected_row())
                .iter()
                .map(|a| (a.label.clone(), self.action_event(a)))
                .collect()
        } else {
            Vec::new()
        };
        let count = self
            .model
            .summary(&self.state.rows)
            .unwrap_or_else(|| self.state.kept_count().to_string());
        div()
            .flex()
            .flex_col()
            .gap_3()
            .px_6()
            .pt_5()
            .pb_3()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_3()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::INK))
                            .child(self.model.title()),
                    )
                    .when(rows, |d| {
                        d.child(
                            div()
                                .id("list-count")
                                .text_size(px(14.))
                                .text_color(rgb(theme::MUTED))
                                .child(count),
                        )
                    })
                    .child(div().flex_1())
                    .children(self.render_tidy_places(cx))
                    .when(!self.model.grid() && rows, |d| {
                        d.child(
                            div()
                                .id("list-columns")
                                .debug_selector(|| "list-columns".to_owned())
                                .role(Role::Button)
                                .aria_label(tr("Columns"))
                                .px_3()
                                .py_1p5()
                                .rounded(px(10.))
                                .border_1()
                                .border_color(rgb(theme::LINE))
                                .text_size(px(13.))
                                .cursor_pointer()
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.chooser = !this.chooser;
                                    cx.notify();
                                }))
                                .child(tr("Columns")),
                        )
                    })
                    .children(actions.into_iter().enumerate().map(|(k, (label, event))| {
                        let id = if k == 0 {
                            "list-new".to_owned()
                        } else {
                            format!("list-new-{k}")
                        };
                        let selector = id.clone();
                        div()
                            .id(SharedString::from(id))
                            .debug_selector(move || selector.clone())
                            .role(Role::Button)
                            .aria_label(label.clone())
                            .px_4()
                            .py_1p5()
                            .rounded(px(10.))
                            .when(k == 0, |d| {
                                d.bg(rgb(theme::ACCENT))
                                    .text_color(rgb(theme::PANEL))
                                    .font_weight(FontWeight::MEDIUM)
                            })
                            .when(k > 0, |d| {
                                d.border_1()
                                    .border_color(rgb(theme::LINE))
                                    .hover(|d| d.bg(rgb(theme::HOVER)))
                            })
                            .text_size(px(13.))
                            .cursor_pointer()
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
                            .child(label)
                    })),
            )
            .when(!tabs.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .gap_1()
                        .children(tabs.into_iter().enumerate().map(|(i, label)| {
                            let on = i == current;
                            div()
                                .id(("list-tab", i))
                                .role(Role::Tab)
                                .aria_label(label.clone())
                                .px_3()
                                .py_1()
                                .text_size(px(13.))
                                .border_b_2()
                                .cursor_pointer()
                                .when(on, |d| {
                                    d.border_color(rgb(theme::ACCENT))
                                        .text_color(rgb(theme::ACCENT))
                                        .font_weight(FontWeight::SEMIBOLD)
                                })
                                .when(!on, |d| {
                                    d.border_color(gpui::transparent_black())
                                        .text_color(rgb(theme::MUTED))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| this.set_tab(i, cx)))
                                .child(label)
                        })),
                )
            })
            .when(rows, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_wrap()
                        .children(
                            self.model
                                .filters()
                                .into_iter()
                                .enumerate()
                                .map(|(i, label)| {
                                    crate::editor::chip(
                                        SharedString::from(format!("list-filter-{i}")),
                                        label,
                                        self.state.filter == i,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.state.set_filter(i);
                                            cx.notify();
                                        },
                                    ))
                                }),
                        )
                        .children(self.render_rules(cx))
                        // Among the filters, which wrap: the first line has no room beside the detail panel.
                        .children(self.render_download_images(cx))
                        .children(self.render_tag_records(cx))
                        .child(div().flex_1())
                        .child(
                            div().w(px(240.)).child(
                                Input::new(&self.filter)
                                    .prefix(div().text_color(rgb(theme::MUTED)).child("⌕")),
                            ),
                        ),
                )
            })
    }

    /// "Download the images (12)", when rows ticked have images to download and no batch runs; "Download the web images (149)" in the media list.
    fn render_download_images(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let running = self.batch.as_ref().is_some_and(|b| b.running);
        if !self.writable || running {
            return None;
        }
        let web = self.model.web_images();
        if web > 0 {
            let text = tr("Download the web images (%d)").replace("%d", &web.to_string());
            return Some(
                crate::editor::button("list-download-web", text, false)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::DownloadWebImages)))
                    .into_any_element(),
            );
        }
        if self.images_ready == 0 {
            return None;
        }
        let text = tr("Download the images (%d)").replace("%d", &self.images_ready.to_string());
        Some(
            crate::editor::button("list-download-images", text, false)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::DownloadImages)))
                .into_any_element(),
        )
    }

    /// "Tag the images of records (12)", in the media list, when some have no tag.
    fn render_tag_records(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = self.model.records_to_tag();
        if !self.writable || count == 0 {
            return None;
        }
        let text = tr("Tag the images of records (%d)").replace("%d", &count.to_string());
        Some(
            crate::editor::button("list-tag-records", text, false)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::TagRecords)))
                .into_any_element(),
        )
    }

    /// The batch of images: its progress with "Stop", then its summary with the citations, or the media, that failed, a click opening each.
    fn render_batch(&self, batch: &BatchLine, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = match self.model.key() {
            ObjKey::Media => ObjKey::Media,
            _ => ObjKey::Citation,
        };
        let action = if batch.stopping {
            None
        } else if batch.running {
            Some(("list-batch-stop", tr("Stop"), ListEvent::StopImages))
        } else {
            Some(("list-batch-close", tr("Close"), ListEvent::CloseImages))
        };
        div()
            .id("list-batch")
            .mx_6()
            .mb_3()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .child(batch.title.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(theme::MUTED))
                            .child(batch.note.clone()),
                    )
                    .children(action.map(|(id, text, event)| {
                        crate::editor::button(id, text, false)
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
                    })),
            )
            .when(batch.running, |d| {
                d.child(
                    div()
                        .id("list-batch-progress")
                        .role(Role::ProgressIndicator)
                        .aria_label(batch.title.clone())
                        .h(px(4.))
                        .rounded_full()
                        .bg(rgb(theme::LINE))
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(rgb(theme::ACCENT))
                                .w(gpui::relative(batch.share)),
                        ),
                )
            })
            .children(batch.hint.clone().map(|hint| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(hint)
            }))
            .when(!batch.problems.is_empty(), |d| {
                d.child(
                    div()
                        .id("list-batch-problems")
                        .max_h(px(120.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .children(batch.problems.iter().enumerate().map(|(i, problem)| {
                            let object = problem.object.clone();
                            div()
                                .id(("list-batch-problem", i))
                                .role(Role::Link)
                                .aria_label(problem.label.clone())
                                .cursor_pointer()
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(ListEvent::Open(kind, object.clone()))
                                }))
                                .child(format!("{} · {}", problem.label, problem.reason))
                        })),
                )
            })
    }

    /// A box to tick rows: "☑", "☐", or "▣" for some of the rows under it.
    fn check_box(
        id: (&'static str, usize),
        mark: Option<bool>,
        label: String,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .debug_selector(move || format!("{}-{}", id.0, id.1))
            .role(Role::CheckBox)
            .aria_label(label)
            .flex_none()
            .w(px(24.))
            .text_size(px(14.))
            .text_color(rgb(theme::MUTED))
            .cursor_pointer()
            .child(match mark {
                Some(true) => "☑",
                Some(false) => "☐",
                None => "▣",
            })
    }

    /// Whether the rows have a box to tick.
    pub(crate) fn has_checks(&self) -> bool {
        self.writable && self.model.checkable()
    }

    /// The rules as chips ("Place: Lanvézec ×") and "+ Rule".
    fn render_rules(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let fields = self.model.rule_fields();
        if fields.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<AnyElement> = self
            .rules
            .iter()
            .enumerate()
            .map(|(i, (field, text))| {
                let label = format!(
                    "{} : {text}",
                    fields.get(*field).cloned().unwrap_or_default()
                );
                div()
                    .id(("list-rule", i))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(rgb(theme::ACCENT_TINT))
                    .text_color(rgb(theme::ACCENT))
                    .text_size(px(13.))
                    .child(label.clone())
                    .child(
                        div()
                            .id(("list-rule-remove", i))
                            .role(Role::Button)
                            .aria_label(format!("{} {label}", tr("Remove")))
                            .cursor_pointer()
                            .child("×")
                            .on_click(cx.listener(move |this, _, _, cx| this.remove_rule(i, cx))),
                    )
                    .into_any_element()
            })
            .collect();
        out.push(
            div()
                .id("list-add-rule")
                .debug_selector(|| "list-add-rule".to_owned())
                .role(Role::Button)
                .aria_label(tr("+ Rule"))
                .px_3()
                .py_1()
                .rounded_full()
                .border_1()
                .border_dashed()
                .border_color(rgb(theme::LINE))
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.rule_form.is_some() {
                        this.rule_form = None;
                        cx.notify();
                    } else {
                        this.open_rule_form(0, window, cx);
                    }
                }))
                .child(tr("+ Rule"))
                .into_any_element(),
        );
        out
    }

    /// The "+ Rule" form: the fields of the sidebar filter, the text, and Add.
    fn render_rule_form(&self, field: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = self.model.rule_fields();
        div()
            .id("list-rule-form")
            .occlude()
            .absolute()
            .top(px(130.))
            .left(px(24.))
            .w(px(420.))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(fields.into_iter().enumerate().map(|(i, label)| {
                        crate::editor::chip(
                            SharedString::from(format!("list-rule-field-{i}")),
                            label,
                            i == field,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| this.open_rule_form(i, window, cx),
                        ))
                    })),
            )
            .child(Input::new(&self.rule_input))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        crate::editor::button("list-rule-cancel", tr("Cancel"), false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.rule_form = None;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        crate::editor::button("list-rule-add", tr("Add"), true).on_click(
                            cx.listener(move |this, _, _, cx| {
                                let text = this.rule_input.read(cx).value().to_string();
                                this.add_rule(field, &text, cx);
                            }),
                        ),
                    ),
            )
    }

    /// The column chooser (gramps/gui/columnorder.py): each column with its box, and arrows to move it.
    fn render_chooser(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = self.model.columns();
        div()
            .id("list-chooser")
            .occlude()
            .absolute()
            .top(px(56.))
            .right(px(24.))
            .w(px(280.))
            .max_h(px(420.))
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_lg()
            .child(crate::editor::label(tr("Columns")))
            .children(self.layout().into_iter().map(|(col, on)| {
                let title = columns
                    .get(col)
                    .map(|c| c.title.clone())
                    .unwrap_or_default();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(13.))
                    .child(
                        div()
                            .id(("list-chooser-col", col))
                            .role(Role::CheckBox)
                            .aria_label(title.clone())
                            .flex_1()
                            .flex()
                            .gap_2()
                            .cursor_pointer()
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.toggle_column(col, cx)),
                            )
                            .child(if on { "☑" } else { "☐" })
                            .child(title),
                    )
                    .child(
                        div()
                            .id(("list-chooser-up", col))
                            .role(Role::Button)
                            .aria_label(tr("Move up"))
                            .px_1()
                            .cursor_pointer()
                            .text_color(rgb(theme::MUTED))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.move_column(col, true, cx)),
                            )
                            .child("↑"),
                    )
                    .child(
                        div()
                            .id(("list-chooser-down", col))
                            .role(Role::Button)
                            .aria_label(tr("Move down"))
                            .px_1()
                            .cursor_pointer()
                            .text_color(rgb(theme::MUTED))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.move_column(col, false, cx)),
                            )
                            .child("↓"),
                    )
            }))
    }

    fn render_table(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = self.model.columns();
        let shown = self.shown_columns();
        let sort = self.state.sort;
        let header = div()
            .flex()
            .h(px(30.))
            .items_center()
            .px_3()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::MUTED))
            .when(self.has_checks(), |d| {
                let all = self.state.all_leaves();
                let on = all
                    .iter()
                    .filter(|&&i| self.state.checked.contains(&self.state.rows[i].handle))
                    .count();
                let mark = match on {
                    0 => Some(false),
                    on if on == all.len() => Some(true),
                    _ => None,
                };
                d.child(
                    Self::check_box(("list-check-all", 0), mark, tr("Tick all")).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.state.toggle_all_checks();
                            cx.emit(ListEvent::Checked);
                            cx.notify();
                        }),
                    ),
                )
            })
            .children(shown.iter().map(|&i| {
                let col = &columns[i];
                let arrow = match sort {
                    Some((c, false)) if c == i => " ↑",
                    Some((c, true)) if c == i => " ↓",
                    _ => "",
                };
                cell(col.width)
                    .id(("list-head", i))
                    .debug_selector(move || format!("list-head-{i}"))
                    .role(Role::ColumnHeader)
                    .aria_label(col.title.clone())
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.sort_by(i);
                        cx.notify();
                    }))
                    .child(format!("{}{arrow}", col.title))
            }));
        div()
            .id("list-table")
            .role(Role::Table)
            .aria_label(self.model.title())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .mx_6()
            .mb_4()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .overflow_hidden()
            .child(header)
            .child(
                uniform_list(
                    "list-rows",
                    self.state.visible.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_rows(range, cx)
                    }),
                )
                .track_scroll(&self.scroll)
                .flex_1(),
            )
    }

    fn render_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let columns = self.model.columns();
        let shown = self.shown_columns();
        let model_key = self.model.key();
        let tree = self.state.hierarchy;
        range
            .map(|ix| {
                let row = &self.state.rows[self.state.visible[ix]];
                let handle = row.handle.clone();
                let key = row.kind.unwrap_or(model_key);
                let group = row.group;
                let selected = self.selected.as_deref() == Some(handle.as_str());
                let open = self.state.is_open(&handle);
                let toggle_handle = handle.clone();
                let hint_handle = handle.clone();
                div()
                    .id(("list-row", ix))
                    .role(Role::Row)
                    .aria_label(
                        (0..row.cells.len())
                            .map(|i| row.text(i))
                            .chain((!row.note.is_empty()).then_some(row.note.as_str()))
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                    // As wide as the table, so that each cell has its column's width and not its text's.
                    .w_full()
                    .h(px(ROW_HEIGHT))
                    .px_3()
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .border_b_1()
                    .border_color(rgb(0xeef0ec))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(rgb(theme::ACCENT_TINT)))
                    .when(!selected, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                    .text_color(rgb(theme::INK))
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                        if event.click_count() > 1 && group {
                            this.state.toggle(&handle);
                            cx.notify();
                        } else if event.click_count() > 1 && key == ObjKey::Media {
                            cx.emit(ListEvent::View(handle.clone()));
                        } else if event.click_count() > 1 {
                            cx.emit(ListEvent::Open(key, handle.clone()));
                        } else {
                            this.select(&handle, cx);
                        }
                    }))
                    .when(self.has_checks(), |d| {
                        let handle = row.handle.clone();
                        let mark = self.state.check_mark(row);
                        d.child(
                            Self::check_box(("list-check", ix), mark, row.text(0).to_owned())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.state.toggle_check(&handle);
                                    cx.emit(ListEvent::Checked);
                                    cx.notify();
                                })),
                        )
                    })
                    .children(shown.iter().enumerate().map(|(pos, &i)| {
                        let text = row.text(i).to_owned();
                        let mut c = cell(columns[i].width);
                        if pos == 0 && tree {
                            let toggle_handle = toggle_handle.clone();
                            c = c
                                .flex()
                                .items_center()
                                .pl(px(row.depth as f32 * 18.))
                                .child(
                                    div()
                                        .id(("list-toggle", ix))
                                        .w(px(18.))
                                        .flex_none()
                                        .text_color(rgb(theme::MUTED))
                                        .when(row.has_children, |d| {
                                            d.child(if open { "▾" } else { "▸" }).on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.state.toggle(&toggle_handle);
                                                    cx.notify();
                                                }),
                                            )
                                        }),
                                );
                            // In a flex cell the text needs a box that can shrink, or it is cut without an ellipsis.
                            return c
                                .child(
                                    div()
                                        .debug_selector(|| format!("list-tree-text-{ix}"))
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .when(row.note.is_empty(), |d| d.child(text.clone()))
                                        .when(!row.note.is_empty(), |d| {
                                            d.child(
                                                gpui::StyledText::new(format!(
                                                    "{text}  {}",
                                                    row.note
                                                ))
                                                .with_highlights([(
                                                    text.len()..text.len() + 2 + row.note.len(),
                                                    gpui::HighlightStyle::color(
                                                        rgb(theme::MUTED).into(),
                                                    ),
                                                )]),
                                            )
                                        }),
                                )
                                .when_some(
                                    row.hint.clone().filter(|_| self.writable),
                                    |d, hint| {
                                        let handle = hint_handle.clone();
                                        d.child(
                                            div()
                                                .id(("list-hint", ix))
                                                .debug_selector(move || format!("list-hint-{ix}"))
                                                .role(Role::Button)
                                                .aria_label(hint.clone())
                                                .flex_none()
                                                .ml_2()
                                                .px_2()
                                                .rounded_full()
                                                .border_1()
                                                .border_color(rgb(theme::LINE))
                                                .text_size(px(12.))
                                                .text_color(rgb(theme::ACCENT))
                                                .hover(|d| d.bg(rgb(theme::PANEL)))
                                                .child(hint)
                                                .on_click(cx.listener(move |_, _, _, cx| {
                                                    cx.stop_propagation();
                                                    cx.emit(ListEvent::Open(key, handle.clone()));
                                                })),
                                        )
                                    },
                                );
                        }
                        c.child(text)
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// The grid of thumbnails (D15): cards of the media's title, type and ID, as many per line as fit.
    fn render_grid(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width) - 340. - 260.;
        self.grid_columns = ((width / (GRID_CARD_WIDTH + 12.)).floor() as usize).max(1);
        let lines = self.state.visible.len().div_ceil(self.grid_columns);
        div()
            .id("list-grid")
            .role(Role::Grid)
            .aria_label(self.model.title())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .mx_6()
            .mb_4()
            .child(
                uniform_list(
                    "list-grid-rows",
                    lines,
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_grid_lines(range, cx)
                    }),
                )
                .track_scroll(&self.scroll)
                .flex_1(),
            )
    }

    fn render_grid_lines(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let per = self.grid_columns.max(1);
        let key = self.model.key();
        range
            .map(|line| {
                let start = line * per;
                let end = (start + per).min(self.state.visible.len());
                div()
                    .id(("list-grid-line", line))
                    .h(px(GRID_ROW_HEIGHT))
                    .flex()
                    .gap_3()
                    .children((start..end).map(|ix| {
                        let row = &self.state.rows[self.state.visible[ix]];
                        let handle = row.handle.clone();
                        let selected = self.selected.as_deref() == Some(handle.as_str());
                        let picture = div()
                            .h(px(120.))
                            .w_full()
                            .rounded(px(10.))
                            .overflow_hidden()
                            .bg(rgb(0xe8ebe6))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(theme::MUTED))
                            .map(|d| match &row.thumb {
                                Some(path) => d.child(
                                    img(path.clone()).size_full().object_fit(ObjectFit::Cover),
                                ),
                                None => d.child("▢"),
                            });
                        div()
                            .id(("list-card", ix))
                            .role(Role::GridCell)
                            .aria_label(row.cells.first().cloned().unwrap_or_default())
                            .w(px(GRID_CARD_WIDTH))
                            .h(px(GRID_ROW_HEIGHT - 12.))
                            .p_2()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .rounded(px(12.))
                            .border_1()
                            .cursor_pointer()
                            .when(selected, |d| {
                                d.border_color(rgb(theme::ACCENT))
                                    .bg(rgb(theme::ACCENT_TINT))
                            })
                            .when(!selected, |d| {
                                d.border_color(rgb(theme::LINE))
                                    .bg(rgb(theme::PANEL))
                                    .hover(|d| d.bg(rgb(theme::HOVER)))
                            })
                            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                                if event.click_count() > 1 && key == ObjKey::Media {
                                    cx.emit(ListEvent::View(handle.clone()));
                                } else if event.click_count() > 1 {
                                    cx.emit(ListEvent::Open(key, handle.clone()));
                                } else {
                                    this.select(&handle, cx);
                                }
                            }))
                            .child(picture)
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(theme::INK))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(row.cells.first().cloned().unwrap_or_default()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme::MUTED))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(format!(
                                        "{} · {}",
                                        row.cells.get(2).cloned().unwrap_or_default(),
                                        row.cells.get(1).cloned().unwrap_or_default()
                                    )),
                            )
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn render_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(detail) = &self.detail else {
            return div().into_any_element();
        };
        let handle = self.selected.clone().unwrap_or_default();
        if let Some(record) = &detail.record {
            return self.render_record(detail, record, &handle, cx);
        }
        let mut panel = div()
            .id("list-detail")
            .role(Role::Complementary)
            .aria_label(detail.title.clone())
            .w(px(340.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .overflow_y_scroll()
            .bg(rgb(theme::PANEL))
            .border_l_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ACCENT))
                    .child(if detail.id.is_empty() {
                        detail.kind.to_uppercase()
                    } else {
                        format!("{} · {}", detail.kind.to_uppercase(), detail.id)
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::INK))
                            .child(detail.title.clone()),
                    )
                    .when(!detail.subtitle.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(theme::MUTED))
                                .child(detail.subtitle.clone()),
                        )
                    }),
            );
        for (label, value) in &detail.fields {
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(theme::MUTED))
                            .child(label.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::INK))
                            .child(value.clone()),
                    ),
            );
        }
        panel = panel.children(self.render_image(detail, cx));
        panel = panel.children(self.render_download(detail, cx));
        panel = panel.children(self.render_links(detail));
        if let Some((lat, long)) = detail.map {
            panel = panel.child(self.render_map(lat, long, &detail.title, cx));
        }
        panel = panel.children(self.render_sections(detail, cx));
        panel = panel.children(self.render_actions(&handle, cx));
        panel.into_any_element()
    }

    /// The image of the detail, which opens its media object.
    fn render_image(&self, detail: &Detail, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some((path, media)) = detail.image.clone() {
            return Some(
                div()
                    .id("detail-image")
                    .debug_selector(|| "detail-image".to_owned())
                    .role(Role::Button)
                    .aria_label(detail.title.clone())
                    .w_full()
                    .h(px(380.))
                    .flex_none()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(theme::HOVER))
                    .cursor_pointer()
                    .child(img(path).size_full().object_fit(ObjectFit::Contain))
                    .on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(ListEvent::View(media.clone()))),
                    )
                    .into_any_element(),
            );
        }
        None
    }

    /// "Download the record's image".
    fn render_download(&self, detail: &Detail, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(link) = detail.download.clone().filter(|_| self.writable) {
            let citation = self.selected.clone().unwrap_or_default();
            let busy = self.downloading;
            return Some(
                crate::editor::button(
                    "detail-download",
                    if busy {
                        tr("Downloading…")
                    } else {
                        tr("Download the record's image")
                    },
                    false,
                )
                .when(!busy, |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| {
                        this.downloading = true;
                        cx.emit(ListEvent::DownloadImage(citation.clone(), link.clone()));
                        cx.notify();
                    }))
                })
                .into_any_element(),
            );
        }
        None
    }

    /// The web links of the detail.
    fn render_links(&self, detail: &Detail) -> Vec<AnyElement> {
        let mut found = Vec::new();
        for (k, link) in detail.links.iter().enumerate() {
            let url = link.clone();
            let selector = format!("detail-link-{k}");
            found.push(
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .role(Role::Link)
                    .aria_label(link.clone())
                    .text_size(px(13.))
                    .text_color(rgb(theme::ACCENT))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|d| d.underline())
                    .child(format!("↗ {link}"))
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .into_any_element(),
            );
        }
        found
    }

    /// The sections of the detail, each with its lines.
    fn render_sections(&self, detail: &Detail, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut found = Vec::new();
        for (s, section) in detail.sections.iter().enumerate() {
            let title = match section.count {
                Some(n) => format!("{} · {n}", section.title),
                None => section.title.clone(),
            };
            found.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::MUTED))
                            .child(title.to_uppercase()),
                    )
                    .children(section.lines.iter().enumerate().map(|(l, line)| {
                        let target = line.target.clone();
                        let row = div()
                            .id(SharedString::from(format!("detail-{s}-{l}")))
                            .debug_selector(move || format!("detail-{s}-{l}"))
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .text_size(px(13.))
                            .child(
                                div()
                                    .text_color(rgb(if target.is_some() {
                                        theme::ACCENT
                                    } else {
                                        theme::INK
                                    }))
                                    .when(target.is_some(), |d| d.hover(|d| d.underline()))
                                    .child(line.text.clone()),
                            )
                            .when(!line.note.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_color(rgb(theme::MUTED))
                                        .child(format!("· {}", line.note)),
                                )
                            })
                            .when_some(target, |d, (key, handle)| {
                                d.cursor_pointer().on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(ListEvent::Open(key, handle.clone()))
                                }))
                            });
                        div().flex().flex_col().child(row).children(
                            line.links
                                .iter()
                                .enumerate()
                                .map(|(k, (label, (key, handle)))| {
                                    let (key, handle) = (*key, handle.clone());
                                    let selector = format!("detail-{s}-{l}-link-{k}");
                                    div()
                                        .id(SharedString::from(selector.clone()))
                                        .debug_selector(move || selector.clone())
                                        .role(Role::Link)
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .pl_3()
                                        .text_size(px(12.))
                                        .text_color(rgb(theme::ACCENT))
                                        .cursor_pointer()
                                        .hover(|d| d.underline())
                                        .child(
                                            svg()
                                                .path(crate::assets::icon(
                                                    if key == ObjKey::Family {
                                                        "family"
                                                    } else {
                                                        "person"
                                                    },
                                                ))
                                                .size(px(12.))
                                                .flex_none()
                                                .text_color(rgb(theme::MUTED)),
                                        )
                                        .child(label.clone())
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.emit(ListEvent::Open(key, handle.clone()))
                                        }))
                                }),
                        )
                    }))
                    .into_any_element(),
            );
        }
        found
    }

    /// Edit and Delete.
    fn render_actions(&self, handle: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let handle = handle.to_owned();
        let key = self.row_key(&handle);
        let group = self.selected_row().is_some_and(|r| r.group);
        if self.writable && !handle.is_empty() && !group {
            let delete = handle.clone();
            return Some(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        crate::editor::button("detail-edit", tr("Edit"), false).on_click(
                            cx.listener(move |_, _, _, cx| {
                                cx.emit(ListEvent::Open(key, handle.clone()))
                            }),
                        ),
                    )
                    .child(
                        crate::editor::button("detail-delete", tr("Delete"), false).on_click(
                            cx.listener(move |_, _, _, cx| {
                                cx.emit(ListEvent::Delete(key, delete.clone()))
                            }),
                        ),
                    )
                    .into_any_element(),
            );
        }
        None
    }

    /// The panel of a citation: the image of the record, what it is about, its number and view, the archive's page, who it concerns and its source; the rest is folded under "Details" (a Saga addition).
    fn render_record(
        &self,
        detail: &Detail,
        record: &RecordCard,
        handle: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tag = |text: String| {
            div()
                .px_3()
                .py_1()
                .rounded_full()
                .border_1()
                .border_color(rgb(theme::LINE))
                .text_size(px(12.))
                .text_color(rgb(theme::INK))
                .child(text)
        };
        let writable = self.writable;
        let number_text = match &record.number {
            Some(number) => saga_usecases::labels::record_number(number),
            None => tr("+ record no."),
        };
        let number = tag(number_text.clone())
            .id("record-number")
            .debug_selector(|| "record-number".to_owned())
            .role(Role::Button)
            .aria_label(number_text)
            .border_color(rgb(theme::ACCENT))
            .text_color(rgb(theme::ACCENT))
            .when(record.number.is_some(), |d| {
                d.bg(rgb(theme::ACCENT_TINT))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(record.number.is_none(), |d| d.border_dashed())
            .when(writable, |d| {
                d.cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| this.edit_number(window, cx)))
            });
        let mut tags = div().flex().flex_wrap().gap_2();
        if record.number.is_some() || writable {
            tags = tags.child(number);
        }
        tags = tags.children(record.tags.iter().cloned().map(tag));
        let mut panel = div()
            .id("list-detail")
            .role(Role::Complementary)
            .aria_label(detail.title.clone())
            .w(px(340.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .overflow_y_scroll()
            .bg(rgb(theme::PANEL))
            .border_l_1()
            .border_color(rgb(theme::LINE))
            .children(self.render_image(detail, cx))
            .child(
                div()
                    .font_family(fonts::TITLE)
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .child(detail.title.clone()),
            )
            .child(tags);
        if self.number_open {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.number_input)),
                    )
                    .child(
                        crate::editor::button("record-number-save", tr("Save"), true)
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| this.save_number(cx))),
                    ),
            );
        }
        if let Some(link) = detail.links.first() {
            let url = link.clone();
            panel = panel.child(
                crate::editor::button(
                    "record-open",
                    format!("{} ↗", tr("See at the archives")),
                    false,
                )
                .on_click(move |_, _, cx| cx.open_url(&url)),
            );
        }
        match detail.image.clone().filter(|_| self.writable) {
            Some((_, media)) => {
                panel = panel.child(
                    div().flex().child(
                        crate::editor::button("detail-read", tr("Read the handwriting"), false)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(ListEvent::ReadImage(media.clone()))
                            })),
                    ),
                );
            }
            None if detail.image.is_none() => {
                panel = panel.children(self.render_download(detail, cx));
            }
            None => {}
        }
        for (index, card) in record.cards.iter().enumerate() {
            let (key, target) = card.target.clone();
            panel = panel.child(record_card(format!("record-card-{index}"), card).on_click(
                cx.listener(move |_, _, _, cx| cx.emit(ListEvent::Open(key, target.clone()))),
            ));
        }
        let open = self.details_open;
        panel = panel.child(
            div()
                .id("record-details")
                .debug_selector(|| "record-details".to_owned())
                .role(Role::Button)
                .aria_label(tr("Details"))
                .flex()
                .justify_between()
                .pt_3()
                .border_t_1()
                .border_color(rgb(theme::LINE))
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .cursor_pointer()
                .child(format!("{} · {}", tr("Details"), detail.id))
                .child(if open { "▾" } else { "▸" })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.details_open = !this.details_open;
                    cx.notify();
                })),
        );
        if open {
            panel = panel
                .children(self.render_sections(detail, cx))
                .children(self.render_links(detail));
            if detail.image.is_some() {
                panel = panel.children(self.render_download(detail, cx));
            }
        }
        panel
            .children(self.render_actions(handle, cx))
            .into_any_element()
    }
}

/// The least width of a column that shares the room left: when the table is too narrow (the detail panel is open), the columns of a set width give some of theirs, each in proportion.
const SHARED_MIN_WIDTH: f32 = 180.;

/// A table cell of the given width, or sharing the room left; its text stays on one line.
fn cell(width: Option<f32>) -> gpui::Div {
    let c = div()
        .pr_3()
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis();
    match width {
        Some(w) => c.min_w_0().w(px(w)).flex_shrink(1.),
        None => c.flex_1().min_w(px(SHARED_MIN_WIDTH)),
    }
}

impl Render for ListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_tiles(cx);
        let empty = self.loaded && self.state.rows.is_empty();
        let migrations = self
            .migrations
            .clone()
            .filter(|_| self.model.shows_migrations());
        let detail = !empty && migrations.is_none();
        let body = if empty {
            let state = self.model.empty();
            let writable = self.writable;
            let new_event = self.new_event();
            empty_state::render(
                &state,
                writable.then(|| {
                    Box::new(cx.listener(move |_, _, _, cx| cx.emit(new_event.clone())))
                        as empty_state::Action
                }),
                writable.then(|| {
                    Box::new(cx.listener(|_, _, _, cx| cx.emit(ListEvent::Import)))
                        as empty_state::Action
                }),
            )
            .into_any_element()
        } else {
            let grid = self.model.grid();
            let map = self.sync_map(cx);
            let content = if let Some(view) = migrations {
                view.into_any_element()
            } else if let Some(map) = map {
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .mx_6()
                    .mb_4()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .overflow_hidden()
                    .child(map)
                    .into_any_element()
            } else if self.state.visible.is_empty() {
                // The filter, the quick filter or the rules leave nothing: say so, where an empty table read as a list still loading.
                div()
                    .id("list-no-result")
                    .debug_selector(|| "list-no-result".to_owned())
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .pt_16()
                    .gap_2()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(20.))
                            .child(tr("No result")),
                    )
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(tr("Nothing in this list matches the filter.")),
                    )
                    .into_any_element()
            } else if grid {
                self.render_grid(window, cx).into_any_element()
            } else {
                self.render_table(cx).into_any_element()
            };
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(self.render_header(cx))
                .children(self.batch.as_ref().map(|b| self.render_batch(b, cx)))
                .children(self.render_alike_line(cx))
                .child(content)
                // Under the rows: over them, it would move them away from the pointer at the first tick.
                .children(self.render_places_bar(cx))
                .when(self.chooser && !grid, |d| d.child(self.render_chooser(cx)))
                .when_some(self.rule_form, |d, field| {
                    d.child(self.render_rule_form(field, cx))
                })
                .into_any_element()
        };
        div()
            .id("list-view")
            .role(Role::Main)
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(body)
            .when(detail, |d| d.child(self.render_detail(cx)))
    }
}
