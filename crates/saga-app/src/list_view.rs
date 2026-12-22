//! The list screens of the rail (D12 to D16: events, places, sources with their citations and repositories, media, notes), as Gramps' list views show them (gramps/gui/views/listview.py, `ListView`, and the tree models of gramps/gui/views/treemodels/).
//!
//! What a list shows comes from a [`ListModel`], plain Rust built from the database without GPUI: its columns, its rows with their sort keys, its quick filters and the detail panel of the selected row. [`ListState`] keeps the sort, the filters, the expanded rows of a hierarchy and the rows shown, also without GPUI, so both are tested with plain `cargo test`. [`ListView`] draws them: a header with the title, the count, the tabs and "+ New", the quick filter chips and a text filter, the table with its sortable headers, virtualised, and the detail panel on the right. It emits [`ListEvent`]s; the workspace, which owns the tree, opens the editors.

use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;

use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, Role, SharedString,
    UniformListScrollHandle, Window, div, prelude::*, px, rgb, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;

use crate::empty_state::{self, EmptyState};
use crate::i18n::tr;
use crate::{fonts, theme};

/// The height of a list row.
pub const ROW_HEIGHT: f32 = 34.;

/// A column of a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// The header.
    pub title: String,
    /// The width in pixels; `None` shares the room left between such columns.
    pub width: Option<f32>,
}

impl Column {
    pub fn new(title: String, width: Option<f32>) -> Self {
        Column { title, width }
    }
}

/// A row of a list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    /// The object's handle.
    pub handle: Handle,
    /// One text per column.
    pub cells: Vec<String>,
    /// One sort key per column, as Gramps' models sort (a date's sort value, a collation key…); a missing or empty key sorts by the cell's text, lowercased.
    pub keys: Vec<String>,
    /// In a hierarchy: the depth (0 for the top) and the parent row's handle.
    pub depth: usize,
    pub parent: Option<Handle>,
    /// In a hierarchy: the row has children.
    pub has_children: bool,
    /// Bit `i` set when quick filter `i` keeps the row; filter 0 is "All" and keeps every row.
    pub flags: u64,
    /// A thumbnail to draw, for the media grid.
    pub thumb: Option<PathBuf>,
}

impl Row {
    /// The sort key of column `col`.
    pub fn key(&self, col: usize) -> String {
        match self.keys.get(col).filter(|k| !k.is_empty()) {
            Some(key) => key.clone(),
            None => self
                .cells
                .get(col)
                .map(|c| c.to_lowercase())
                .unwrap_or_default(),
        }
    }
}

/// A line of the detail panel: a text, a secondary text, and the object a click opens.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DetailLine {
    pub text: String,
    pub note: String,
    pub target: Option<(ObjKey, Handle)>,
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
}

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
    /// The columns of the tab shown.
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
    /// The rows form a hierarchy (places).
    fn hierarchy(&self) -> bool {
        false
    }
    /// The rows are drawn as a grid of thumbnails (media).
    fn grid(&self) -> bool {
        false
    }
}

/// The sort, the filters and the rows shown of a list, without GPUI.
#[derive(Debug, Clone, Default)]
pub struct ListState {
    pub rows: Vec<Row>,
    /// The column sorted on and whether descending; `None` keeps the model's order.
    pub sort: Option<(usize, bool)>,
    /// The quick filter chosen (0: all).
    pub filter: usize,
    /// The text filter, lowercased.
    pub text: String,
    /// In a hierarchy: the handles of the rows whose children are shown.
    pub expanded: HashSet<Handle>,
    /// Indexes into `rows` of the rows shown, in order.
    pub visible: Vec<usize>,
    pub hierarchy: bool,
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
        self.text = text.trim().to_lowercase();
        self.update();
    }

    /// Show or hide the children of `handle`.
    pub fn toggle(&mut self, handle: &str) {
        if !self.expanded.remove(handle) {
            self.expanded.insert(handle.to_owned());
        }
        self.update();
    }

    fn kept(&self, row: &Row) -> bool {
        (self.filter == 0 || row.flags & (1 << self.filter) != 0)
            && (self.text.is_empty()
                || row
                    .cells
                    .iter()
                    .any(|c| c.to_lowercase().contains(&self.text)))
    }

    /// Compute the rows shown. A filtered hierarchy shows the rows kept with their ancestors, all open, as Gramps' tree models add the missing parents of the nodes a filter keeps (gramps/gui/views/treemodels/treebasemodel.py, `TreeBaseModel.add_node` with `add_parent`).
    pub fn update(&mut self) {
        let filtered = self.filter != 0 || !self.text.is_empty();
        let flat = !self.hierarchy;
        let mut visible: Vec<usize> = if flat {
            (0..self.rows.len())
                .filter(|&i| self.kept(&self.rows[i]))
                .collect()
        } else if filtered {
            let index: std::collections::HashMap<&str, usize> = self
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| (r.handle.as_str(), i))
                .collect();
            let mut keep = vec![false; self.rows.len()];
            for (i, row) in self.rows.iter().enumerate() {
                if keep[i] || !self.kept(row) {
                    continue;
                }
                keep[i] = true;
                let mut parent = row.parent.as_deref();
                while let Some(&p) = parent.and_then(|h| index.get(h)) {
                    if keep[p] {
                        break;
                    }
                    keep[p] = true;
                    parent = self.rows[p].parent.as_deref();
                }
            }
            (0..self.rows.len()).filter(|&i| keep[i]).collect()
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
    }

    /// Sort the rows of a hierarchy among their siblings, each followed by its shown descendants.
    fn sort_tree(&self, shown: &[usize], col: usize, descending: bool) -> Vec<usize> {
        let mut children: std::collections::HashMap<Option<&str>, Vec<usize>> =
            std::collections::HashMap::new();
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

/// What a list asks of the workspace.
#[derive(Debug, Clone, PartialEq)]
pub enum ListEvent {
    /// A row was selected: the workspace builds its detail (`ListView::set_detail`).
    Selected(ObjKey, Handle),
    /// Open the object's editor (double click, or Edit in the detail panel).
    Open(ObjKey, Handle),
    /// Add an object of this kind.
    New(ObjKey),
    /// The empty state's import shortcut.
    Import,
}

/// A list screen.
pub struct ListView {
    model: Box<dyn ListModel>,
    pub state: ListState,
    filter: Entity<InputState>,
    scroll: UniformListScrollHandle,
    selected: Option<Handle>,
    detail: Option<Detail>,
    /// The tree can be written: "+ New" and Edit are shown.
    writable: bool,
    /// The rows were loaded since the tree last changed.
    loaded: bool,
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
        ListView {
            model,
            state: ListState::default(),
            filter,
            scroll: UniformListScrollHandle::new(),
            selected: None,
            detail: None,
            writable: false,
            loaded: false,
        }
    }

    pub fn model(&self) -> &dyn ListModel {
        self.model.as_ref()
    }

    /// The tree changed, or another was opened: the rows are loaded again when the list is shown.
    pub fn invalidate(&mut self) {
        self.loaded = false;
    }

    /// Load the rows from `db` if the tree changed since the last load, and the detail of the selected row.
    pub fn load(&mut self, db: &DbGeneric, writable: bool, cx: &mut Context<Self>) {
        self.writable = writable;
        if !self.loaded {
            let started = std::time::Instant::now();
            let rows = self.model.load(db);
            log::debug!(
                "{} rows of {} loaded in {} ms",
                rows.len(),
                self.model.title(),
                started.elapsed().as_millis()
            );
            self.state.set_rows(rows, self.model.hierarchy());
            self.loaded = true;
            if self
                .selected
                .as_ref()
                .is_some_and(|h| !self.state.rows.iter().any(|r| &r.handle == h))
            {
                self.selected = None;
            }
        }
        self.detail = self
            .selected
            .as_ref()
            .and_then(|h| self.model.detail(db, h));
        cx.notify();
    }

    /// Forget the rows: the tree was closed.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.state.set_rows(Vec::new(), self.model.hierarchy());
        self.selected = None;
        self.detail = None;
        self.loaded = false;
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
        cx.emit(ListEvent::Selected(self.model.key(), handle.to_owned()));
        cx.notify();
    }

    pub fn set_detail(&mut self, detail: Option<Detail>, cx: &mut Context<Self>) {
        self.detail = detail;
        cx.notify();
    }

    /// Show another tab: its rows are loaded by the next `load`.
    pub fn set_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.model.set_tab(tab);
        self.state = ListState::default();
        self.selected = None;
        self.detail = None;
        self.loaded = false;
        cx.emit(ListEvent::Selected(self.model.key(), String::new()));
        cx.notify();
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let key = self.model.key();
        let tabs = self.model.tabs();
        let current = self.model.tab();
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
                    .child(
                        div()
                            .id("list-count")
                            .text_size(px(14.))
                            .text_color(rgb(theme::MUTED))
                            .child(self.state.visible.len().to_string()),
                    )
                    .child(div().flex_1())
                    .when_some(
                        self.model.new_label().filter(|_| self.writable),
                        |d, label| {
                            d.child(
                                div()
                                    .id("list-new")
                                    .role(Role::Button)
                                    .aria_label(label.clone())
                                    .px_4()
                                    .py_1p5()
                                    .rounded(px(10.))
                                    .bg(rgb(theme::ACCENT))
                                    .text_color(rgb(theme::PANEL))
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .cursor_pointer()
                                    .on_click(
                                        cx.listener(move |_, _, _, cx| {
                                            cx.emit(ListEvent::New(key))
                                        }),
                                    )
                                    .child(label),
                            )
                        },
                    ),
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
            .child(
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
                                    label.clone(),
                                    self.state.filter == i,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.set_filter(i);
                                    cx.notify();
                                }))
                                .child(label)
                            }),
                    )
                    .child(div().flex_1())
                    .child(
                        div().w(px(240.)).child(
                            Input::new(&self.filter)
                                .prefix(div().text_color(rgb(theme::MUTED)).child("⌕")),
                        ),
                    ),
            )
    }

    fn render_table(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = self.model.columns();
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
            .children(columns.iter().enumerate().map(|(i, col)| {
                let arrow = match sort {
                    Some((c, false)) if c == i => " ↑",
                    Some((c, true)) if c == i => " ↓",
                    _ => "",
                };
                cell(col.width)
                    .id(("list-head", i))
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
        let key = self.model.key();
        let tree = self.state.hierarchy;
        let filtered = self.state.filter != 0 || !self.state.text.is_empty();
        range
            .map(|ix| {
                let row = &self.state.rows[self.state.visible[ix]];
                let handle = row.handle.clone();
                let selected = self.selected.as_deref() == Some(handle.as_str());
                let open = filtered || self.state.expanded.contains(&handle);
                let toggle_handle = handle.clone();
                div()
                    .id(("list-row", ix))
                    .role(Role::Row)
                    .aria_label(row.cells.join(", "))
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
                        if event.click_count() > 1 {
                            cx.emit(ListEvent::Open(key, handle.clone()));
                        } else {
                            this.select(&handle, cx);
                        }
                    }))
                    .children(columns.iter().enumerate().map(|(i, col)| {
                        let text = row.cells.get(i).cloned().unwrap_or_default();
                        let mut c = cell(col.width).whitespace_nowrap().overflow_hidden();
                        if i == 0 && tree {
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
                                        .when(row.has_children && !filtered, |d| {
                                            d.child(if open { "▾" } else { "▸" }).on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.state.toggle(&toggle_handle);
                                                    cx.notify();
                                                }),
                                            )
                                        }),
                                );
                        }
                        c.child(text)
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn render_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(detail) = &self.detail else {
            return div().into_any_element();
        };
        let key = self.model.key();
        let handle = self.selected.clone().unwrap_or_default();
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
                    .child(format!("{} · {}", detail.kind.to_uppercase(), detail.id)),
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
        for (s, section) in detail.sections.iter().enumerate() {
            let title = match section.count {
                Some(n) => format!("{} · {n}", section.title),
                None => section.title.clone(),
            };
            panel = panel.child(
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
                        div()
                            .id(SharedString::from(format!("detail-{s}-{l}")))
                            .flex()
                            .gap_1()
                            .text_size(px(13.))
                            .child(
                                div()
                                    .text_color(rgb(if target.is_some() {
                                        theme::ACCENT
                                    } else {
                                        theme::INK
                                    }))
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
                            })
                    })),
            );
        }
        if self.writable && !handle.is_empty() {
            panel =
                panel.child(
                    div()
                        .id("detail-edit")
                        .role(Role::Button)
                        .aria_label(tr("Edit"))
                        .px_4()
                        .py_1p5()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .text_size(px(13.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ListEvent::Open(key, handle.clone()))
                        }))
                        .child(tr("Edit")),
                );
        }
        panel.into_any_element()
    }
}

/// A table cell of the given width, or sharing the room left.
fn cell(width: Option<f32>) -> gpui::Div {
    let c = div().pr_3().min_w_0();
    match width {
        Some(w) => c.w(px(w)).flex_none(),
        None => c.flex_1(),
    }
}

impl Render for ListView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let empty = self.loaded && self.state.rows.is_empty();
        let body = if empty {
            let state = self.model.empty();
            let key = self.model.key();
            let writable = self.writable;
            empty_state::render(
                &state,
                writable.then(|| {
                    Box::new(cx.listener(move |_, _, _, cx| cx.emit(ListEvent::New(key))))
                        as empty_state::Action
                }),
                writable.then(|| {
                    Box::new(cx.listener(|_, _, _, cx| cx.emit(ListEvent::Import)))
                        as empty_state::Action
                }),
            )
            .into_any_element()
        } else {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(self.render_header(cx))
                .child(self.render_table(cx))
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
            .when(!empty, |d| d.child(self.render_detail(cx)))
    }
}
