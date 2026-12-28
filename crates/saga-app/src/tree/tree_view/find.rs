//! The search of a person on the tree screen (a Saga addition): a field in the toolbar, and under it the people found, those of the tree on show first. The index and the way it reads a query are those of the Search screen (`crate::search::model`).

use saga_model::person::Gender;
use std::ops::Range;
use std::sync::Arc;

use gpui::{
    AnyElement, Context, Entity, FontWeight, HighlightStyle, MouseButton, Role, SharedString,
    StyledText, Window, deferred, div, prelude::*, px, rgb,
};
use gpui_component::input::{Enter, Escape, Input, InputEvent, InputState, MoveDown, MoveUp};
use saga_model::baseobj::Handle;

use super::{Pending, TreeEvent, TreeView};
use crate::i18n::tr;
use crate::person::sheet::view::colors;
use crate::search::model::{Kind, SearchIndex, fold};
use crate::ui::theme;

/// The most people listed; the rest is counted.
const LIMIT: usize = 40;

/// A person found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub handle: Handle,
    pub name: String,
    pub gender: Gender,
    /// The second line: the years, then the relationship to the person at the centre, the parents, or the event that the query named.
    pub detail: String,
    /// The slot of the person in the tree on show.
    pub slot: Option<usize>,
}

/// The search field and what it found.
pub(super) struct Finder {
    pub(super) input: Entity<InputState>,
    pub(super) index: Option<Arc<SearchIndex>>,
    pub(super) found: Vec<Found>,
    /// How many people match beyond those listed.
    more: usize,
    /// The row that Enter opens.
    cursor: usize,
    pub(super) open: bool,
}

impl Finder {
    pub(super) fn new(window: &mut Window, cx: &mut Context<TreeView>) -> Self {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search for a person…")));
        cx.subscribe(&input, |this: &mut TreeView, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.find(cx);
            }
        })
        .detach();
        Finder {
            input,
            index: None,
            found: Vec::new(),
            more: 0,
            cursor: 0,
            open: false,
        }
    }
}

/// The parts of `text` that the folded `words` name, in bytes, in order and apart.
fn named(text: &str, words: &[String]) -> Vec<Range<usize>> {
    // The folded text may have more letters than the text: each one knows where it comes from.
    let mut folded = String::new();
    let mut origin = Vec::new();
    for (at, c) in text.char_indices() {
        let part = fold(&c.to_string());
        origin.extend(std::iter::repeat_n(at..at + c.len_utf8(), part.len()));
        folded.push_str(&part);
    }
    let mut marked = vec![false; folded.len()];
    for word in words {
        let word = word.trim_end_matches('*');
        if !word.is_empty() {
            for (at, _) in folded.match_indices(word) {
                marked[at..at + word.len()].fill(true);
            }
        }
    }
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (range, _) in origin.into_iter().zip(marked).filter(|(_, m)| *m) {
        match ranges.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => ranges.push(range),
        }
    }
    ranges
}

impl TreeView {
    /// Use this index to search; `None` while the tree is read.
    pub fn set_search_index(&mut self, index: Option<Arc<SearchIndex>>, cx: &mut Context<Self>) {
        self.finder.index = index;
        if self.finder.open {
            self.find(cx);
        }
    }

    /// Write the query, as typing would.
    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.finder
            .input
            .update(cx, |q, cx| q.set_value(text.to_owned(), window, cx));
        self.find(cx);
    }

    /// The people the query found, those of the tree on show first.
    pub fn found(&self) -> &[Found] {
        &self.finder.found
    }

    /// Whether the list of the people found is open.
    pub fn finding(&self) -> bool {
        self.finder.open
    }

    /// Run the query.
    fn find(&mut self, cx: &mut Context<Self>) {
        let text = self.finder.input.read(cx).value().to_string();
        self.finder.cursor = 0;
        self.finder.found.clear();
        self.finder.more = 0;
        self.finder.open = !text.trim().is_empty();
        let (true, Some(index)) = (self.finder.open, self.finder.index.clone()) else {
            cx.notify();
            return;
        };
        let results = index.search(&text, &[Kind::Person], false, usize::MAX);
        let mut near = Vec::new();
        let mut far = Vec::new();
        for hit in results.groups.into_iter().flat_map(|g| g.hits) {
            match self.slot_of(&index.entries[hit.entry].handle) {
                Some(slot) => near.push((slot, hit)),
                None => far.push(hit),
            }
        }
        near.sort_by_key(|(slot, _)| *slot);
        // The people whose name matches before those of whom only an event does.
        far.sort_by_key(|hit| !hit.why.is_empty());
        self.finder.more = (near.len() + far.len()).saturating_sub(LIMIT);
        let hits = near
            .into_iter()
            .map(|(slot, hit)| (Some(slot), hit))
            .chain(far.into_iter().map(|hit| (None, hit)))
            .take(LIMIT);
        self.finder.found = hits
            .map(|(slot, hit)| {
                let entry = &index.entries[hit.entry];
                let parents = index.parents_of(&entry.handle);
                let second = match slot.zip(self.pedigree.as_ref()) {
                    _ if !hit.why.is_empty() => hit.why.clone(),
                    Some((0, _)) => tr("at the centre"),
                    Some((slot, pedigree)) => pedigree.relationship(slot),
                    None if parents.is_empty() => String::new(),
                    None => tr("child of %s").replace("%s", parents),
                };
                Found {
                    handle: entry.handle.clone(),
                    name: entry.label.clone(),
                    gender: entry.gender,
                    detail: [entry.detail.as_str(), second.as_str()]
                        .into_iter()
                        .filter(|t| !t.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · "),
                    slot,
                }
            })
            .collect();
        cx.notify();
    }

    /// Go to a person found: the view slides to them when the tree shows them, and the tree is centred on them otherwise.
    pub fn go_to(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.finder.open = false;
        self.settings_open = false;
        match self.slot_of(handle) {
            Some(slot) => {
                self.marked = Some(handle.to_owned());
                cx.emit(TreeEvent::Preview(Some(handle.to_owned())));
                self.pending = Some(Pending::Show(slot));
            }
            None => cx.emit(TreeEvent::Activate(handle.to_owned())),
        }
        cx.notify();
    }

    fn move_cursor(&mut self, forward: bool, cx: &mut Context<Self>) {
        let len = self.finder.found.len();
        if len > 0 {
            self.finder.cursor = (self.finder.cursor + if forward { 1 } else { len - 1 }) % len;
            cx.notify();
        }
    }

    /// The search field, with the people found under it.
    pub(super) fn render_finder(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("tree-search")
            .debug_selector(|| "tree-search".to_owned())
            .role(Role::Search)
            .aria_label(tr("Search for a person"))
            .relative()
            .flex_1()
            .min_w(px(130.))
            .max_w(px(270.))
            .mr_2()
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if this.finder.open {
                    this.move_cursor(true, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                if this.finder.open {
                    this.move_cursor(false, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.finder.open || this.marked.is_some() {
                    this.marked = None;
                    this.set_query("", window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Enter, _, cx| {
                if let Some(found) = this.finder.found.get(this.finder.cursor)
                    && this.finder.open
                {
                    let handle = found.handle.clone();
                    this.go_to(&handle, cx);
                    cx.stop_propagation();
                }
            }))
            // A click in the field opens the list again.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if !this.finder.open {
                        this.find(cx);
                    }
                }),
            )
            .child(
                Input::new(&self.finder.input)
                    .prefix(div().text_color(rgb(theme::MUTED)).child("⌕")),
            )
            .children(self.render_found(cx))
    }

    fn render_found(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.finder.open {
            return None;
        }
        let words: Vec<String> = fold(&self.finder.input.read(cx).value())
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let note = |text: String| {
            div()
                .px_2p5()
                .py_1p5()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let title = |text: String| {
            div()
                .px_2p5()
                .pt_2()
                .pb_1()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let mut list = div()
            .id("tree-found")
            .debug_selector(|| "tree-found".to_owned())
            .role(Role::ListBox)
            .aria_label(tr("People found"))
            .w(px(400.))
            .max_h(px(440.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .p_1p5()
            .rounded(px(12.))
            .bg(rgb(theme::PANEL))
            .border_1()
            .border_color(rgb(theme::LINE))
            .shadow_lg()
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.finder.open = false;
                cx.notify();
            }));
        if self.finder.index.is_none() {
            list = list.child(note(tr("Indexing the tree…")));
        } else if self.finder.found.is_empty() {
            list = list.child(note(tr("No result")));
        }
        for (row, found) in self.finder.found.iter().enumerate() {
            let first = row == 0;
            let shown = found.slot.is_some();
            if first && shown {
                list = list.child(title(tr("In the tree on show")));
            } else if !shown && (first || self.finder.found[row - 1].slot.is_some()) {
                list = list.child(title(tr("Elsewhere in your data")));
            }
            let handle = found.handle.clone();
            let centre = found.handle.clone();
            let marks = named(&found.name, &words).into_iter().map(|range| {
                (
                    range,
                    HighlightStyle {
                        background_color: Some(rgb(0xf7e3b4).into()),
                        ..HighlightStyle::default()
                    },
                )
            });
            list =
                list.child(
                    div()
                        .id(SharedString::from(format!("tree-found-{row}")))
                        .debug_selector(move || format!("tree-found-{row}"))
                        .role(Role::ListBoxOption)
                        .aria_label(format!("{} {}", found.name, found.detail))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_2()
                        .px_2p5()
                        .py_1()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .when(row == self.finder.cursor, |d| d.bg(rgb(theme::ACCENT_TINT)))
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| this.go_to(&handle, cx)))
                        .child(
                            div()
                                .w(px(3.))
                                .h(px(30.))
                                .flex_none()
                                .rounded(px(2.))
                                .bg(rgb(theme::gender_color(found.gender))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_color(rgb(theme::INK)).child(
                                    StyledText::new(found.name.clone()).with_highlights(marks),
                                ))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(colors::MUTED_2))
                                        .child(found.detail.clone()),
                                ),
                        )
                        // The people on show can also become the centre; the others always do.
                        .when(shown && found.slot != Some(0), |d| {
                            d.child(
                                div()
                                    .id(SharedString::from(format!("tree-found-centre-{row}")))
                                    .debug_selector(move || format!("tree-found-centre-{row}"))
                                    .role(Role::Button)
                                    .aria_label(tr("Centre the tree on this person"))
                                    .flex_none()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(8.))
                                    .border_1()
                                    .border_color(rgb(0xd5dadf))
                                    .bg(rgb(theme::PANEL))
                                    .text_size(px(12.))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.finder.open = false;
                                        cx.emit(TreeEvent::Activate(centre.clone()));
                                        cx.notify();
                                    }))
                                    .child(tr("Centre")),
                            )
                        }),
                );
        }
        if self.finder.more > 0 {
            list = list.child(note(
                tr("%d more: write more of the name").replace("%d", &self.finder.more.to_string()),
            ));
        }
        Some(
            deferred(div().absolute().top(px(38.)).left_0().child(list))
                .with_priority(1)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_the_query_are_marked_in_the_name() {
        let words =
            |q: &str| -> Vec<String> { fold(q).split_whitespace().map(str::to_owned).collect() };
        let marked = |text: &str, q: &str| -> Vec<String> {
            named(text, &words(q))
                .into_iter()
                .map(|r| text[r].to_owned())
                .collect()
        };
        assert_eq!(marked("Lefèvre, Désiré", "desire lef"), ["Lef", "Désiré"]);
        // One letter that folds to two is marked whole.
        assert_eq!(marked("Lœtitia", "loe"), ["Lœ"]);
        assert_eq!(marked("Moreau, Anne", "18* anne"), ["Anne"]);
        assert!(marked("Moreau", "x").is_empty());
    }
}
