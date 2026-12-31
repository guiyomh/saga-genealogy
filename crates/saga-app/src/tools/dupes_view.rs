//! The find duplicates screen (D10): the windows of gramps/plugins/tool/finddupes.py, `DuplicatePeopleTool` (the threshold, "Use soundex codes", Run) and `DuplicatePeopleToolMatches` (the pairs, "Compare" opening the merge of D11), on one screen, over `saga_usecases::merge::find_duplicates`.
//!
//! Saga additions (`port/notes.md`, M7, batch 12): the pairs sorted by score, highest first, with a summary of each person, and the "why this pair" panel that shows the two people side by side on what the score compares.

use std::collections::HashSet;
use std::ops::Range;

use gpui::{
    AnyElement, Context, EventEmitter, FontWeight, Role, ScrollStrategy, SharedString,
    UniformListScrollHandle, Window, div, prelude::*, px, rgb, uniform_list,
};
use saga_model::baseobj::Handle;
use saga_usecases::merge::{self, DuplicatePair};

use crate::i18n::tr;
use crate::tools::model::ToolId;
use crate::ui::form::{button, chip};
use crate::ui::{colors, fonts, theme};

/// What the screen asks of the workspace.
#[derive(Debug, Clone, PartialEq)]
pub enum DupesEvent {
    /// Run the search with this threshold and the soundex option.
    Run { threshold: f64, use_soundex: bool },
    /// Open the merge of the pair at this index (D11).
    Compare(usize),
    /// Back to the tools.
    Back,
}

/// The find duplicates screen.
pub struct DupesView {
    /// The index of the threshold in `merge::thresholds()`: Low, which Gramps selects (`self.menu.set_active(0)`).
    pub threshold: usize,
    pub use_soundex: bool,
    /// The pairs of the last run, `None` before the first.
    pub pairs: Option<Vec<DuplicatePair>>,
    /// The pair whose "why" is shown.
    pub selected: usize,
    /// The people merged away since the run (Gramps' `dellist`): their pairs are gone from the list.
    pub removed: HashSet<Handle>,
    /// "N people compared in X s".
    pub status: String,
    scroll: UniformListScrollHandle,
}

impl EventEmitter<DupesEvent> for DupesView {}

impl Default for DupesView {
    fn default() -> Self {
        Self::new()
    }
}

impl DupesView {
    pub fn new() -> Self {
        DupesView {
            threshold: 0,
            use_soundex: true,
            pairs: None,
            selected: 0,
            removed: HashSet::new(),
            status: String::new(),
            scroll: UniformListScrollHandle::new(),
        }
    }

    /// The threshold chosen.
    pub fn threshold_value(&self) -> f64 {
        merge::thresholds()
            .get(self.threshold)
            .map(|(v, _)| *v)
            .unwrap_or(0.25)
    }

    /// The run's result.
    pub fn set_pairs(&mut self, pairs: Vec<DuplicatePair>, status: String, cx: &mut Context<Self>) {
        self.pairs = Some(pairs);
        self.selected = 0;
        self.status = status;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// `DuplicatePeopleToolMatches.on_update` and `person_delete`: a person merged away leaves the list with their pairs.
    pub fn remove_person(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.removed.insert(handle.to_owned());
        if let Some(pairs) = &mut self.pairs {
            pairs.retain(|p| p.first.handle != handle && p.second.handle != handle);
            self.selected = self.selected.min(pairs.len().saturating_sub(1));
        }
        cx.notify();
    }

    /// Ask for a run with the options shown.
    pub fn run(&mut self, cx: &mut Context<Self>) {
        self.removed.clear();
        cx.emit(DupesEvent::Run {
            threshold: self.threshold_value(),
            use_soundex: self.use_soundex,
        });
    }

    fn render_options(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut thresholds = div().flex().items_center().gap_2().child(
            div()
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .child(tr("Match Threshold")),
        );
        for (i, (_, label)) in merge::thresholds().into_iter().enumerate() {
            thresholds = thresholds.child(
                chip(format!("dupes-threshold-{i}"), label, self.threshold == i).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.threshold = i;
                        cx.notify();
                    }),
                ),
            );
        }
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_5()
            .p_4()
            .rounded(px(14.))
            .bg(rgb(theme::PANEL))
            .child(thresholds)
            .child(
                chip(
                    "dupes-soundex",
                    format!(
                        "{} {}",
                        if self.use_soundex { "☑" } else { "☐" },
                        tr("Use soundex codes")
                    ),
                    self.use_soundex,
                )
                .role(Role::CheckBox)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.use_soundex = !this.use_soundex;
                    cx.notify();
                })),
            )
            .child(div().flex_1())
            .child(
                button("dupes-run", tr("Run the search"), true)
                    .on_click(cx.listener(|this, _, _, cx| this.run(cx))),
            )
    }

    /// Each text stays on one line: the list gives every row the height of the first. The panel beside it shows the names in full.
    fn render_person(c: &merge::Candidate, selector: String) -> impl IntoElement {
        div()
            .debug_selector(move || selector)
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .truncate()
                    .child(c.name.clone()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(colors::MUTED_2))
                    .truncate()
                    .child(
                        [c.summary.clone(), c.saga_id.clone()]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · "),
                    ),
            )
    }

    /// The pairs in sight: a search can find thousands of them.
    fn render_pair_rows(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let pairs = self.pairs.as_deref().unwrap_or_default();
        let shown = pairs.iter().enumerate().take(range.end).skip(range.start);
        shown
            .map(|(i, pair)| self.render_pair(i, pair, cx))
            .collect()
    }

    fn render_pair(&self, i: usize, pair: &DuplicatePair, cx: &mut Context<Self>) -> AnyElement {
        let selected = i == self.selected;
        div()
            .id(SharedString::from(format!("dupes-pair-{i}")))
            .role(Role::ListItem)
            .aria_label(format!("{} – {}", pair.first.name, pair.second.name))
            .w_full()
            .flex()
            .items_center()
            .gap_4()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(rgb(colors::RULE))
            .cursor_pointer()
            .when(selected, |d| d.bg(rgb(theme::ACCENT_TINT)))
            .when(!selected, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected = i;
                cx.notify();
            }))
            .child(
                div()
                    .w(px(56.))
                    .flex_none()
                    .font_family(fonts::TITLE)
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ACCENT))
                    .child(pair.rating()),
            )
            .child(Self::render_person(&pair.first, format!("dupes-first-{i}")))
            .child(Self::render_person(
                &pair.second,
                format!("dupes-second-{i}"),
            ))
            .child(
                crate::ui::form::link(format!("dupes-compare-{i}"), tr("Compare and merge…"))
                    .debug_selector(move || format!("dupes-compare-{i}"))
                    .flex_none()
                    .whitespace_nowrap()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = i;
                        cx.emit(DupesEvent::Compare(i));
                    })),
            )
            .into_any_element()
    }

    fn render_pairs(&self, pairs: &[DuplicatePair], cx: &mut Context<Self>) -> impl IntoElement {
        let list = div()
            .id("dupes-pairs")
            .role(Role::List)
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col();
        let list = if pairs.is_empty() {
            list.child(
                div()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("No matches found")),
                    )
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(tr("No potential duplicate people were found")),
                    ),
            )
        } else {
            let rows = cx.processor(|this, range, _window, cx| this.render_pair_rows(range, cx));
            list.child(
                uniform_list("dupes-rows", pairs.len(), rows)
                    .track_scroll(&self.scroll)
                    .flex_1(),
            )
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .rounded(px(14.))
            .bg(rgb(theme::PANEL))
            .overflow_hidden()
            .child(
                div()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{} · {}", tr("Pairs to examine"), pairs.len())),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("Sorted by rating, highest first")),
                    ),
            )
            .child(list)
    }

    fn render_why(&self, pair: &DuplicatePair, cx: &mut Context<Self>) -> impl IntoElement {
        let mut lines = div().flex().flex_col().gap_3();
        for line in &pair.why {
            let (mark, bg, fg) = if line.same {
                ("=", theme::ACCENT_TINT, theme::ACCENT)
            } else {
                ("≠", 0xfdf0e1, colors::NONE_TEXT)
            };
            lines = lines.child(
                div()
                    .flex()
                    .gap_2p5()
                    .items_start()
                    .child(
                        div()
                            .size(px(18.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(bg))
                            .text_color(rgb(fg))
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(mark),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().text_size(px(13.)).child(line.what.clone()))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(colors::MUTED_2))
                                    .child(format!(
                                        "{} / {}",
                                        if line.first.is_empty() {
                                            "—"
                                        } else {
                                            &line.first
                                        },
                                        if line.second.is_empty() {
                                            "—"
                                        } else {
                                            &line.second
                                        },
                                    )),
                            ),
                    ),
            );
        }
        let index = self.selected;
        div()
            .id("dupes-why")
            .role(Role::Region)
            .aria_label(tr("Why this pair"))
            .w(px(340.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .rounded(px(14.))
            .bg(rgb(theme::PANEL))
            .child(
                div()
                    .font_family(fonts::TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!(
                        "{} · {} {}",
                        tr("Why this pair"),
                        tr("Rating"),
                        pair.rating()
                    )),
            )
            .child(lines)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("The rating adds up how alike the names, the birth and death dates and places, the parents and the spouses are. A strong contradiction, such as two birth dates too far apart, or one person being the other's ancestor, rules the pair out.")),
            )
            .child(
                button("dupes-why-compare", tr("Compare and merge…"), true)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(DupesEvent::Compare(index)))),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("Nothing is merged without your agreement, pair by pair.")),
            )
    }
}

impl Render for DupesView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .text_size(px(13.))
                    .child(
                        crate::ui::form::link("dupes-back", tr("Tools"))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DupesEvent::Back))),
                    )
                    .child(div().text_color(rgb(theme::MUTED)).child(format!(
                        "› {}",
                        crate::tools::model::Category::Duplicates.label()
                    ))),
            )
            .child(
                div()
                    .id("dupes-title")
                    .role(Role::Heading)
                    .font_family(fonts::TITLE)
                    .text_size(px(26.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .child(ToolId::FindDuplicates.name()),
            )
            .when(!self.status.is_empty(), |d| {
                d.child(
                    div()
                        .id("dupes-status")
                        .role(Role::Status)
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(self.status.clone()),
                )
            });
        let mut body = div().flex_1().min_h_0().flex().gap_5();
        if let Some(pairs) = &self.pairs {
            body = body.child(self.render_pairs(pairs, cx));
            if let Some(pair) = pairs.get(self.selected) {
                body = body.child(self.render_why(pair, cx));
            }
        }
        div()
            .id("dupes")
            .role(Role::Main)
            .aria_label(ToolId::FindDuplicates.name())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap_4()
            .px_7()
            .py_5()
            .child(header)
            .child(self.render_options(cx))
            .child(body)
    }
}
