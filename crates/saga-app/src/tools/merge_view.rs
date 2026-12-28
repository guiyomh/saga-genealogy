//! The merge screens of two people (D11) and two families (D11 bis): the dialogs of gramps/gui/merge/mergeperson.py (`MergePerson`) and gramps/gui/merge/mergefamily.py (`MergeFamily`) over `saga_usecases::merge`, and the "Merge with…" search that picks the other person or family, as Gramps' person and family views merge two selected rows.
//!
//! Saga additions (`port/notes.md`, M7, batch 12): the lines that differ coloured, the choice of the birth, the death and the marriage, the boxes where each item of the object that goes is taken or left, the warning when two different fathers or mothers are merged, and the "After the merge" line.

use std::path::PathBuf;

use gpui::{
    Context, Entity, EventEmitter, FontWeight, KeyDownEvent, Role, SharedString, Window, div,
    prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputState};
use saga_model::baseobj::Handle;
use saga_usecases::merge::{
    AddItem, FamilyField, FamilyMerge, Group, Keep, Line, PersonField, PersonMerge, Side,
};

use crate::i18n::tr;
use crate::records::editor::choices::matches;
use crate::tools::dupes_view::DupesView;
use crate::ui::checkbox::tick;
use crate::ui::form::{button, error_banner, link, text_input, value};
use crate::ui::{colors, fonts, theme};

/// The background of a line whose two values differ.
const DIFFER: u32 = 0xfdf3e3;

/// The width of the column of the labels.
const LABELS: f32 = 130.;

/// The merge screens the workspace holds: D10 (built for a tree, and shown or not), the merge dialog, and the "Merge with…" search.
#[derive(Default)]
pub struct Merges {
    /// The find duplicates screen and the tree it was built for.
    pub dupes: Option<(PathBuf, Entity<DupesView>)>,
    /// D10 is the screen shown.
    pub dupes_shown: bool,
    pub dialog: Option<Entity<MergeView>>,
    pub picker: Option<Entity<MergePicker>>,
}

/// What is merged.
#[derive(Debug, Clone)]
pub enum MergeModel {
    Person(Box<PersonMerge>),
    Family(Box<FamilyMerge>),
}

/// The place of the pair in D10's list, when the merge was opened from it.
#[derive(Debug, Clone, PartialEq)]
pub struct PairPos {
    pub index: usize,
    pub total: usize,
    pub rating: String,
}

/// What the dialog asks of the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeEvent {
    Cancel,
    Merge,
    /// Show the pair at this index of D10's list.
    Pair(usize),
}

/// The merge dialog.
pub struct MergeView {
    pub model: MergeModel,
    pub pair: Option<PairPos>,
    error: Option<(String, String)>,
}

impl EventEmitter<MergeEvent> for MergeView {}

impl MergeView {
    pub fn new(model: MergeModel, pair: Option<PairPos>) -> Self {
        MergeView {
            model,
            pair,
            error: None,
        }
    }

    /// The refusal of the merge, as Gramps' `ErrorDialog`.
    pub fn set_error(&mut self, title: String, text: String, cx: &mut Context<Self>) {
        self.error = Some((title, text));
        cx.notify();
    }

    pub fn error(&self) -> Option<&(String, String)> {
        self.error.as_ref()
    }

    fn base(&self) -> Side {
        match &self.model {
            MergeModel::Person(m) => m.base,
            MergeModel::Family(m) => m.base,
        }
    }

    fn set_base(&mut self, side: Side, cx: &mut Context<Self>) {
        match &mut self.model {
            MergeModel::Person(m) => m.set_base(side),
            MergeModel::Family(m) => m.set_base(side),
        }
        cx.notify();
    }

    fn choose(&mut self, line: usize, keep: Keep, cx: &mut Context<Self>) {
        match &mut self.model {
            MergeModel::Person(m) => {
                let field = match line {
                    0 => PersonField::Name,
                    1 => PersonField::Gender,
                    2 => PersonField::SagaId,
                    3 => PersonField::Birth,
                    _ => PersonField::Death,
                };
                m.choose(field, keep);
            }
            MergeModel::Family(m) => {
                let field = match line {
                    0 => FamilyField::Father,
                    1 => FamilyField::Mother,
                    2 => FamilyField::Relationship,
                    3 => FamilyField::SagaId,
                    _ => FamilyField::Marriage,
                };
                m.choose(field, keep);
            }
        }
        cx.notify();
    }

    /// Take or leave the item at `i` of the items to take or leave.
    pub fn set_add(&mut self, i: usize, add: bool, cx: &mut Context<Self>) {
        match &mut self.model {
            MergeModel::Person(m) => m.set_add(i, add),
            MergeModel::Family(m) => m.set_add(i, add),
        }
        cx.notify();
    }

    fn titles(&self) -> [String; 2] {
        match &self.model {
            MergeModel::Person(m) => [m.title(Side::First), m.title(Side::Second)],
            MergeModel::Family(m) => [m.title(Side::First), m.title(Side::Second)],
        }
    }

    fn lines(&self) -> Vec<Line> {
        match &self.model {
            MergeModel::Person(m) => m.lines(),
            MergeModel::Family(m) => m.lines(),
        }
    }

    fn kept(&self) -> &[(Group, Vec<String>)] {
        match &self.model {
            MergeModel::Person(m) => m.kept(),
            MergeModel::Family(m) => m.kept(),
        }
    }

    fn items(&self) -> &[AddItem] {
        match &self.model {
            MergeModel::Person(m) => m.items(),
            MergeModel::Family(m) => m.items(),
        }
    }

    /// "After the merge": the name and ID, the birth and death or the marriage, and what is counted.
    fn after(&self) -> [String; 3] {
        let count = |n: usize, one: &str, many: &str| {
            if n == 1 {
                tr(one)
            } else {
                tr(many).replace("{n}", &n.to_string())
            }
        };
        let (title, events, counts) = match &self.model {
            MergeModel::Person(m) => {
                let p = m.preview();
                let names = saga_calc::display_name::displayer();
                let title = format!(
                    "{} [{}]",
                    names.display(&p).unwrap_or_default(),
                    p.saga_id.clone().unwrap_or_default()
                );
                let mut counts = vec![
                    count(p.event_ref_list.len(), "1 event", "{n} events"),
                    count(p.citation_list.len(), "1 source", "{n} sources"),
                    count(p.media_list.len(), "1 media", "{n} media"),
                ];
                match p.alternate_names.as_slice() {
                    [] => {}
                    [name] => counts.push(tr("alternate name: {name}").replace(
                        "{name}",
                        &names.display_name(Some(name)).unwrap_or_default(),
                    )),
                    several => counts.push(count(
                        several.len(),
                        "1 alternate name",
                        "{n} alternate names",
                    )),
                }
                (title, m.events_after(), counts)
            }
            MergeModel::Family(m) => {
                let f = m.preview();
                let counts = vec![
                    f.r#type.to_string(),
                    count(f.event_ref_list.len(), "1 event", "{n} events"),
                    count(f.citation_list.len(), "1 source", "{n} sources"),
                    count(f.media_list.len(), "1 media", "{n} media"),
                    count(f.child_ref_list.len(), "1 child", "{n} children"),
                ];
                (m.title_after(), m.events_after(), counts)
            }
        };
        let events: Vec<String> = events
            .into_iter()
            .map(|(what, text)| {
                tr("{what}: {text}")
                    .replace("{what}", &what)
                    .replace("{text}", &text)
            })
            .collect();
        [title, events.join(" · "), counts.join(" · ")]
    }

    fn render_bases(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let titles = self.titles();
        let base = self.base();
        let mut row = columns(tr("Record kept"));
        for side in [Side::First, Side::Second] {
            let on = base == side;
            row = row.child(
                div()
                    .id(SharedString::from(format!(
                        "merge-base-{}",
                        side.index() + 1
                    )))
                    .debug_selector(move || format!("merge-base-{}", side.index() + 1))
                    .role(Role::RadioButton)
                    .aria_label(titles[side.index()].clone())
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap_2()
                    .px_2()
                    .py_2()
                    .rounded(px(10.))
                    .border_1()
                    .cursor_pointer()
                    .when(on, |d| {
                        d.border_color(rgb(theme::ACCENT))
                            .bg(rgb(theme::ACCENT_TINT))
                    })
                    .when(!on, |d| {
                        d.border_color(rgb(theme::LINE))
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.set_base(side, cx)))
                    .child(radio(on))
                    .child(
                        wrapped(titles[side.index()].clone())
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            );
        }
        row
    }

    fn render_lines(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut table = div().flex().flex_col();
        for (i, line) in self.lines().into_iter().enumerate() {
            let choice = line.choice;
            let cell = |side: Side, text: &str| {
                let chosen = choice == Some(Keep::One(side));
                let id = format!("merge-line-{i}-{}", side.index() + 1);
                let text = if text.is_empty() { "—" } else { text }.to_owned();
                div()
                    .id(SharedString::from(id.clone()))
                    .debug_selector(move || id.clone())
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_size(px(13.))
                    .when(choice.is_some(), |d| {
                        d.role(Role::RadioButton)
                            .aria_label(text.clone())
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .child(radio(chosen))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.choose(i, Keep::One(side), cx);
                            }))
                            .when(!chosen && choice != Some(Keep::Both), |d| {
                                d.text_color(rgb(theme::MUTED))
                            })
                    })
                    .when(chosen, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .child(wrapped(text))
            };
            let both = line.hint.clone().map(|hint| {
                let on = choice == Some(Keep::Both);
                let label = tr("Keep both");
                columns(String::new())
                    .text_size(px(12.))
                    .child(wrapped(hint).px_2().text_color(rgb(theme::MUTED)))
                    .child(
                        div()
                            .id(SharedString::from(format!("merge-both-{i}")))
                            .debug_selector(move || format!("merge-both-{i}"))
                            .role(Role::RadioButton)
                            .aria_label(label.clone())
                            .flex_none()
                            .flex()
                            .gap_2()
                            .px_2()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.choose(i, Keep::Both, cx);
                            }))
                            .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
                            .child(radio(on))
                            .child(label),
                    )
            });
            table = table.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .py_1p5()
                    .border_b_1()
                    .border_color(rgb(colors::RULE))
                    .when(line.differ, |d| d.bg(rgb(DIFFER)))
                    .child(
                        columns(line.what.clone())
                            .child(cell(Side::First, &line.first))
                            .child(cell(Side::Second, &line.second)),
                    )
                    .children(both),
            );
        }
        let note = match &self.model {
            MergeModel::Person(_) => tr(
                "The name not kept becomes an alternate name of the person. Families are always reattached.",
            ),
            MergeModel::Family(_) => tr("Children are always combined."),
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(table)
            .child(small(note))
    }

    /// The other items, each in the column of its record: those of the base, kept, and those of the other, to take or leave.
    fn render_add(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let items: Vec<(usize, &AddItem)> = self
            .items()
            .iter()
            .enumerate()
            .filter(|(_, item)| !item.on_its_line)
            .collect();
        let mut rows = div().flex().flex_col();
        for (group, kept) in self.kept() {
            let others: Vec<&(usize, &AddItem)> = items
                .iter()
                .filter(|(_, item)| item.kind.group() == *group)
                .collect();
            if kept.is_empty() && others.is_empty() {
                continue;
            }
            let mut mine = column();
            for text in kept {
                mine = mine.child(
                    item_line()
                        .child(tick(true).mt(px(2.)).opacity(0.4))
                        .child(wrapped(text.clone())),
                );
            }
            let mut theirs = column();
            for (i, item) in others.iter().copied() {
                theirs = theirs.child(self.render_item(*i, item, cx));
            }
            let nothing = || small(tr("Nothing")).px_2();
            if kept.is_empty() {
                mine = mine.child(nothing());
            }
            if others.is_empty() {
                theirs = theirs.child(nothing());
            }
            let (first, second) = match self.base() {
                Side::First => (mine, theirs),
                Side::Second => (theirs, mine),
            };
            rows = rows.child(
                columns(group.label())
                    .py_1p5()
                    .border_b_1()
                    .border_color(rgb(colors::RULE))
                    .child(first)
                    .child(second),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("The other information")),
            )
            .child(small(tr(
                "All that is ticked will be on the record kept. Untick what you do not want to take from the other one.",
            )))
            .child(rows)
            .child(small(tr(
                "An event, a source, a media or a note left out is not deleted: the tool \"Remove unused items\" will find it.",
            )))
    }

    fn render_item(&self, i: usize, item: &AddItem, cx: &mut Context<Self>) -> impl IntoElement {
        let add = item.add;
        let mut line = item_line().id(SharedString::from(format!("merge-item-{i}")));
        if item.counted_once {
            return line
                .text_color(rgb(theme::MUTED))
                .child(wrapped(item.label.clone()))
                .child(small(tr("on both records, counted once")).flex_none());
        }
        line = line
            .debug_selector(move || format!("merge-add-{i}"))
            .role(Role::CheckBox)
            .aria_label(item.label.clone())
            .rounded_md()
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| this.set_add(i, !add, cx)))
            .child(tick(add).mt(px(2.)))
            .child(wrapped(item.label.clone()).when(!add, |d| d.text_color(rgb(theme::MUTED))));
        if item.maybe_duplicate {
            line = line.child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(rgb(colors::NONE_TEXT))
                    .child(tr("duplicate?")),
            );
        }
        line
    }
}

/// A row of the window: the label, then what is added to it, a column for each record.
fn columns(label: String) -> gpui::Div {
    div().flex().items_start().gap_3().child(
        div()
            .w(px(LABELS))
            .flex_none()
            .px_2()
            .pt_1()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::MUTED))
            .child(label),
    )
}

/// The column of a record.
fn column() -> gpui::Div {
    div().flex_1().min_w_0().flex().flex_col()
}

fn item_line() -> gpui::Div {
    div().flex().gap_2().px_2().py_1().text_size(px(13.))
}

/// A text that goes to the next line rather than out of its column.
fn wrapped(text: String) -> gpui::Div {
    div().flex_1().min_w_0().child(text)
}

fn small(text: String) -> gpui::Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// The round button of a choice.
fn radio(on: bool) -> gpui::Div {
    div()
        .size(px(16.))
        .mt(px(2.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .bg(rgb(theme::PANEL))
        .border_color(rgb(if on { theme::ACCENT } else { theme::MUTED }))
        .when(on, |d| {
            d.child(div().size(px(8.)).rounded_full().bg(rgb(theme::ACCENT)))
        })
}

impl Render for MergeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match &self.model {
            MergeModel::Person(_) => tr("Merge People"),
            MergeModel::Family(_) => tr("Merge Families"),
        };
        let mut subtitle = tr("The two records differ on the coloured lines: tick what you keep.");
        if let Some(pair) = &self.pair {
            subtitle = format!(
                "{} · {} {} · {subtitle}",
                tr("Pair {i} of {n}")
                    .replace("{i}", &(pair.index + 1).to_string())
                    .replace("{n}", &pair.total.to_string()),
                tr("Rating"),
                pair.rating
            );
        }
        let pager = self.pair.clone().map(|pair| {
            let prev = pair.index.checked_sub(1);
            let next = (pair.index + 1 < pair.total).then_some(pair.index + 1);
            let nav = |id: &'static str, glyph: &'static str, to: Option<usize>| {
                div()
                    .id(id)
                    .role(Role::Button)
                    .aria_label(id)
                    .px_3()
                    .py_1()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .text_color(rgb(if to.is_some() {
                        theme::INK
                    } else {
                        theme::LINE
                    }))
                    .when_some(to, |d, to| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(MergeEvent::Pair(to))))
                    })
                    .child(glyph)
            };
            div()
                .flex()
                .gap_1()
                .child(nav("merge-previous", "‹", prev))
                .child(nav("merge-next", "›", next))
        });
        let warning = match &self.model {
            MergeModel::Family(m) => m.parents_warning(),
            MergeModel::Person(_) => None,
        };
        let body = div()
            .flex()
            .flex_col()
            .gap_5()
            .children(error_banner(&self.error))
            .child(self.render_bases(cx))
            .child(self.render_lines(cx))
            .child(self.render_add(cx))
            .children(warning.map(|text| {
                div()
                    .id("merge-warning")
                    .role(Role::Alert)
                    .aria_label(text.clone())
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0xfdf0e1))
                    .text_color(rgb(colors::NONE_TEXT))
                    .text_sm()
                    .child(text)
            }));
        let [title_after, events_after, counts_after] = self.after();
        let footer = div()
            .flex()
            .items_center()
            .gap_2()
            .px_6()
            .py_3()
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(colors::SUBTLE))
            .rounded_b(px(14.))
            .child(
                div()
                    .id("merge-after")
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::ACCENT))
                            .child(tr("After the merge")),
                    )
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title_after))
                    .when(!events_after.is_empty(), |d| {
                        d.child(div().child(events_after))
                    })
                    .child(small(counts_after)),
            )
            .child(small(tr("Undoable with ⌘Z")).flex_none())
            .child(
                button("merge-cancel", tr("Cancel"), false)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(MergeEvent::Cancel))),
            )
            .child(
                button("merge-ok", tr("Merge"), true)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(MergeEvent::Merge))),
            );
        div()
            .id("merge-scrim")
            .absolute()
            .inset_0()
            // Modal: a click on the dialog, or beside it, must not reach the window under it.
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x1d252166))
            .child(
                div()
                    .id("merge")
                    .role(Role::Dialog)
                    .aria_label(title.clone())
                    .w(px(980.))
                    .max_h(px(780.))
                    .flex()
                    .flex_col()
                    .rounded(px(14.))
                    .bg(rgb(theme::PANEL))
                    .shadow_lg()
                    .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape" {
                            cx.emit(MergeEvent::Cancel);
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .px_6()
                            .py_4()
                            .border_b_1()
                            .border_color(rgb(theme::LINE))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_family(fonts::TITLE)
                                            .text_xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme::INK))
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .text_color(rgb(theme::MUTED))
                                            .child(subtitle),
                                    ),
                            )
                            .children(pager),
                    )
                    .child(
                        div()
                            .id("merge-body")
                            .flex_1()
                            .overflow_y_scroll()
                            .px_6()
                            .py_4()
                            .child(body),
                    )
                    .child(footer),
            )
    }
}

// ---- "Merge with…" -----------------------------------------------------

/// What the search looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerKind {
    Person,
    Family,
}

/// What the search asks of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerEvent {
    Cancel,
    /// The other person or family chosen.
    Chosen(Handle),
}

/// The "Merge with…" search: the other person (from the person sheet) or family (from the family view).
pub struct MergePicker {
    pub kind: PickerKind,
    /// The person or family the merge starts from.
    pub from: Handle,
    choices: Vec<(Handle, String)>,
    pub query: Entity<InputState>,
}

impl EventEmitter<PickerEvent> for MergePicker {}

impl MergePicker {
    pub fn new(
        kind: PickerKind,
        from: Handle,
        choices: Vec<(Handle, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = text_input(window, cx, "", tr("Name or ID"));
        MergePicker {
            kind,
            from,
            choices,
            query,
        }
    }

    /// The choices matching the query.
    pub fn found(&self, cx: &gpui::App) -> Vec<(Handle, String)> {
        matches(&self.choices, &value(&self.query, cx), 12)
            .into_iter()
            .cloned()
            .collect()
    }
}

impl Render for MergePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match self.kind {
            PickerKind::Person => tr("Merge with another person"),
            PickerKind::Family => tr("Merge with another family"),
        };
        let mut list = div().flex().flex_col();
        for (i, (handle, text)) in self.found(cx).into_iter().enumerate() {
            list =
                list.child(
                    div()
                        .id(SharedString::from(format!("merge-match-{i}")))
                        .debug_selector(move || format!("merge-match-{i}"))
                        .role(Role::ListBoxOption)
                        .aria_label(text.clone())
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .text_sm()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(PickerEvent::Chosen(handle.clone()))
                        }))
                        .child(text),
                );
        }
        div()
            .id("merge-picker-scrim")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x1d252166))
            .child(
                div()
                    .id("merge-picker")
                    .role(Role::Dialog)
                    .aria_label(title.clone())
                    .w(px(520.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_6()
                    .rounded(px(14.))
                    .bg(rgb(theme::PANEL))
                    .shadow_lg()
                    .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape" {
                            cx.emit(PickerEvent::Cancel);
                        }
                    }))
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(Input::new(&self.query))
                    .child(list)
                    .child(
                        div().flex().justify_end().child(
                            link("merge-picker-cancel", tr("Cancel"))
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(PickerEvent::Cancel))),
                        ),
                    ),
            )
    }
}
