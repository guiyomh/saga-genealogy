//! The search screen of the D2 mockup: the query field with the count and time of the results, the types to keep with their counts and "Sounds like" on the left, the results grouped by type in the middle, the preview of the chosen result on the right. ⌘K opens it from anywhere. The rule bar of the mockup waits for Gramps' filter rules (`port/plans/etape-7.md`, batch 5).

use std::sync::Arc;

use gpui::{
    AnyElement, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent,
    Role, SharedString, Window, div, prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::records::editor::{button, chip, label};
use std::collections::HashSet;

use crate::records::editor::text_input;
use crate::search::model::{Kind, Results, RuleKind, SearchIndex, SearchRule};
use crate::ui::theme;

/// What the search asks of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchEvent {
    /// Show this result in the preview.
    Preview(Kind, Handle),
    /// Open this result: the sheet, the family view or the editor.
    Open(Kind, Handle),
    /// Centre the tree on this person.
    InTree(Handle),
    /// Find the people the rules keep (in the background).
    ApplyRules(Vec<SearchRule>),
    /// Save the rules as a custom person filter of this name.
    SaveFilter(String, Vec<SearchRule>),
}

/// The preview of a result, filled by the workspace.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Preview {
    pub kind: Option<Kind>,
    pub handle: Handle,
    pub caption: String,
    pub title: String,
    pub subtitle: String,
    pub rows: Vec<(String, String)>,
}

/// The search screen.
pub struct SearchPanel {
    query: Entity<InputState>,
    index: Option<Arc<SearchIndex>>,
    /// Indexing is under way.
    indexing: bool,
    pub kinds: Vec<Kind>,
    pub sounds_like: bool,
    pub results: Results,
    /// The kinds' counts with every kind kept, for the type list.
    counts: Results,
    pub selected: Option<(Kind, Handle)>,
    preview: Option<Preview>,
    focus: FocusHandle,
    /// The rules of the rule bar, all of which a person must match.
    pub rules: Vec<SearchRule>,
    /// The people the rules keep; `None` while they are being found.
    rule_matches: Option<Arc<HashSet<Handle>>>,
    /// The rule being added, with its fields.
    pub adding: Option<RuleKind>,
    rule_value: Entity<InputState>,
    rule_value2: Entity<InputState>,
    /// "Save as filter" is open, with the name field.
    pub saving: bool,
    filter_name: Entity<InputState>,
    /// What the last save said.
    pub save_message: String,
}

impl EventEmitter<SearchEvent> for SearchPanel {}

impl Focusable for SearchPanel {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The most results shown per type.
pub const LIMIT: usize = 50;

fn empty() -> Results {
    Results {
        id: None,
        groups: Vec::new(),
        took: std::time::Duration::ZERO,
    }
}

impl SearchPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "Search people, events, places, sources, notes, or an ID",
            ))
        });
        cx.subscribe(
            &query,
            |this: &mut Self, _, event: &InputEvent, cx| match event {
                InputEvent::Change => this.run(cx),
                InputEvent::PressEnter { .. } => this.open_first(cx),
                _ => {}
            },
        )
        .detach();
        SearchPanel {
            query,
            index: None,
            indexing: false,
            kinds: Kind::ALL.to_vec(),
            sounds_like: false,
            results: empty(),
            counts: empty(),
            selected: None,
            preview: None,
            focus: cx.focus_handle(),
            rules: Vec::new(),
            rule_matches: None,
            adding: None,
            rule_value: text_input(window, cx, "", String::new()),
            rule_value2: text_input(window, cx, "", String::new()),
            saving: false,
            filter_name: text_input(window, cx, "", tr("Filter name")),
            save_message: String::new(),
        }
    }

    /// "+ Rule", then a kind: the fields of that rule.
    pub fn start_rule(&mut self, kind: RuleKind, window: &mut Window, cx: &mut Context<Self>) {
        self.adding = Some(kind);
        for state in [&self.rule_value, &self.rule_value2] {
            state.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }
        let (first, second) = match kind {
            RuleKind::Name => (tr("Name"), String::new()),
            RuleKind::Place => (gramps("Place"), String::new()),
            RuleKind::Dates => (tr("From year"), tr("To year")),
        };
        self.rule_value
            .update(cx, |s, cx| s.set_placeholder(first, window, cx));
        self.rule_value2
            .update(cx, |s, cx| s.set_placeholder(second, window, cx));
        cx.notify();
    }

    /// Fill the fields of the rule being added, as typing would.
    pub fn set_rule_fields(
        &mut self,
        value: &str,
        value2: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rule_value
            .update(cx, |s, cx| s.set_value(value.to_owned(), window, cx));
        self.rule_value2
            .update(cx, |s, cx| s.set_value(value2.to_owned(), window, cx));
    }

    /// Add the rule of the form, when it is complete.
    pub fn confirm_rule(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.adding else {
            return;
        };
        let rule = SearchRule::new(
            kind,
            &self.rule_value.read(cx).value(),
            &self.rule_value2.read(cx).value(),
        );
        if rule.is_complete() {
            self.adding = None;
            self.add_rule(rule, cx);
        }
    }

    /// Add a rule and find the people the rules keep.
    pub fn add_rule(&mut self, rule: SearchRule, cx: &mut Context<Self>) {
        if !self.rules.contains(&rule) {
            self.rules.push(rule);
            self.rules_changed(cx);
        }
    }

    /// Remove the rule at `index`.
    pub fn remove_rule(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.rules.len() {
            self.rules.remove(index);
            self.rules_changed(cx);
        }
    }

    /// Find the people again, after a change of the rules or of the tree.
    pub fn rules_changed(&mut self, cx: &mut Context<Self>) {
        self.rule_matches = None;
        self.save_message.clear();
        if !self.rules.is_empty() {
            cx.emit(SearchEvent::ApplyRules(self.rules.clone()));
        }
        self.run(cx);
    }

    /// The people the rules keep, for `rules`; dropped when the rules have changed since.
    pub fn set_rule_matches(
        &mut self,
        rules: &[SearchRule],
        matches: HashSet<Handle>,
        cx: &mut Context<Self>,
    ) {
        if rules == self.rules.as_slice() {
            self.rule_matches = Some(Arc::new(matches));
            self.run(cx);
        }
    }

    /// Whether the people of the rules are being found.
    pub fn applying(&self) -> bool {
        !self.rules.is_empty() && self.rule_matches.is_none()
    }

    /// "Save as filter": the name field.
    pub fn start_save(&mut self, cx: &mut Context<Self>) {
        self.saving = true;
        self.save_message.clear();
        cx.notify();
    }

    /// Write the name of the filter, as typing would.
    pub fn set_filter_name(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.filter_name
            .update(cx, |s, cx| s.set_value(name.to_owned(), window, cx));
    }

    /// Save: the workspace writes the filter and answers with `set_save_message`.
    pub fn confirm_save(&mut self, cx: &mut Context<Self>) {
        let name = self.filter_name.read(cx).value().trim().to_owned();
        cx.emit(SearchEvent::SaveFilter(name, self.rules.clone()));
    }

    /// What the save said; a saved filter closes the name field.
    pub fn set_save_message(&mut self, saved: bool, message: String, cx: &mut Context<Self>) {
        if saved {
            self.saving = false;
        }
        self.save_message = message;
        cx.notify();
    }

    /// Put the cursor in the query field.
    pub fn focus_query(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.query.update(cx, |q, cx| q.focus(window, cx));
    }

    /// The index to search; `None` while it is being built.
    pub fn set_index(&mut self, index: Option<Arc<SearchIndex>>, cx: &mut Context<Self>) {
        self.indexing = index.is_none();
        self.index = index;
        self.run(cx);
    }

    /// Whether an index is ready.
    pub fn has_index(&self) -> bool {
        self.index.is_some()
    }

    /// Note that an index is being built; the current one stays usable.
    pub fn set_indexing(&mut self, indexing: bool, cx: &mut Context<Self>) {
        self.indexing = indexing;
        cx.notify();
    }

    /// Write the query, as typing would.
    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.query
            .update(cx, |q, cx| q.set_value(text.to_owned(), window, cx));
        self.run(cx);
    }

    /// Keep or drop a type of result.
    pub fn toggle_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if let Some(i) = self.kinds.iter().position(|k| *k == kind) {
            self.kinds.remove(i);
        } else {
            self.kinds.push(kind);
        }
        self.run(cx);
    }

    /// Match names by sound.
    pub fn set_sounds_like(&mut self, on: bool, cx: &mut Context<Self>) {
        self.sounds_like = on;
        self.run(cx);
    }

    /// The entry of the index a hit points to.
    pub fn entry(&self, index: usize) -> Option<&crate::search::model::Entry> {
        self.index.as_ref().and_then(|i| i.entries.get(index))
    }

    /// The entry of an object of the index.
    pub fn find(&self, kind: Kind, handle: &str) -> Option<&crate::search::model::Entry> {
        self.index
            .as_ref()?
            .entries
            .iter()
            .find(|e| e.kind == kind && e.handle == handle)
    }

    /// Run the query again.
    pub fn run(&mut self, cx: &mut Context<Self>) {
        let text = self.query.read(cx).value().to_string();
        let none = HashSet::new();
        let people = if self.rules.is_empty() {
            None
        } else {
            Some(self.rule_matches.as_deref().unwrap_or(&none))
        };
        if let Some(index) = &self.index {
            self.results = index.search_with(&text, &self.kinds, self.sounds_like, LIMIT, people);
            self.counts = if self.kinds.len() == Kind::ALL.len() {
                self.results.clone()
            } else {
                index.search_with(&text, &Kind::ALL, self.sounds_like, 0, people)
            };
        } else {
            self.results = empty();
            self.counts = empty();
        }
        cx.notify();
    }

    /// Choose a result: the workspace fills the preview.
    pub fn select(&mut self, kind: Kind, handle: Handle, cx: &mut Context<Self>) {
        self.selected = Some((kind, handle.clone()));
        cx.emit(SearchEvent::Preview(kind, handle));
        cx.notify();
    }

    /// The preview shown.
    pub fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    /// The preview of the chosen result.
    pub fn set_preview(&mut self, preview: Option<Preview>, cx: &mut Context<Self>) {
        self.preview = preview;
        cx.notify();
    }

    /// Enter: open the Gramps ID's object, else the chosen result, else the first one.
    pub fn open_first(&mut self, cx: &mut Context<Self>) {
        let target = self
            .results
            .id
            .and_then(|i| self.entry(i))
            .map(|e| (e.kind, e.handle.clone()))
            .or_else(|| self.selected.clone())
            .or_else(|| {
                let hit = self.results.groups.first()?.hits.first()?;
                self.entry(hit.entry).map(|e| (e.kind, e.handle.clone()))
            });
        if let Some((kind, handle)) = target {
            cx.emit(SearchEvent::Open(kind, handle));
        }
    }

    fn render_row(
        &self,
        hit_entry: usize,
        why: &str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let entry = self.entry(hit_entry)?;
        let (kind, handle) = (entry.kind, entry.handle.clone());
        let on = self
            .selected
            .as_ref()
            .is_some_and(|(k, h)| *k == kind && *h == handle);
        let second = if why.is_empty() {
            entry.detail.clone()
        } else {
            why.to_owned()
        };
        let open = handle.clone();
        Some(
            div()
                .id(SharedString::from(format!("hit-{hit_entry}")))
                .role(Role::ListItem)
                .aria_label(entry.label.clone())
                .flex()
                .items_center()
                .gap_3()
                .px_5()
                .py_2()
                .cursor_pointer()
                .when(on, |d| d.bg(rgb(0xeef6f4)))
                .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                    if event.click_count() > 1 {
                        cx.emit(SearchEvent::Open(kind, open.clone()));
                    } else {
                        this.select(kind, open.clone(), cx);
                    }
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::INK))
                                .child(entry.label.clone()),
                        )
                        .when(!second.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(second),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(theme::MUTED))
                        .child(entry.saga_id.clone()),
                )
                .into_any_element(),
        )
    }

    fn render_preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(preview) = &self.preview else {
            return div()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child(tr("Choose a result to see it here."))
                .into_any_element();
        };
        let mut grid = div().flex().flex_col().gap_1p5();
        for (name, value) in &preview.rows {
            grid = grid.child(
                div()
                    .flex()
                    .gap_3()
                    .text_sm()
                    .child(
                        div()
                            .w(px(90.))
                            .flex_none()
                            .text_color(rgb(theme::MUTED))
                            .child(name.clone()),
                    )
                    .child(div().flex_1().child(value.clone())),
            );
        }
        let (kind, handle) = (preview.kind, preview.handle.clone());
        let tree = handle.clone();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_3()
            .child(label(preview.caption.clone()))
            .child(
                div()
                    .font_family(crate::ui::fonts::TITLE)
                    .text_size(px(26.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::INK))
                    .child(preview.title.clone()),
            )
            .when(!preview.subtitle.is_empty(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::MUTED))
                        .child(preview.subtitle.clone()),
                )
            })
            .child(grid)
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children(kind.map(|kind| {
                        button("preview-open", tr("Open"), true).on_click(cx.listener(
                            move |_, _, _, cx| cx.emit(SearchEvent::Open(kind, handle.clone())),
                        ))
                    }))
                    .when(kind == Some(Kind::Person), |d| {
                        d.child(button("preview-tree", tr("In the tree"), false).on_click(
                            cx.listener(move |_, _, _, cx| {
                                cx.emit(SearchEvent::InTree(tree.clone()))
                            }),
                        ))
                    }),
            )
            .into_any_element()
    }
}

impl SearchPanel {
    /// The rule bar of D2: the rules joined by "and", "+ Rule", "Save as filter".
    fn render_rules(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut bar = div()
            .id("search-rules")
            .role(Role::Group)
            .aria_label(tr("Rules"))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_size(px(13.))
            .text_color(rgb(theme::MUTED));
        for (i, rule) in self.rules.iter().enumerate() {
            if i > 0 {
                bar = bar.child(tr("and"));
            }
            bar = bar.child(
                div()
                    .id(SharedString::from(format!("rule-{i}")))
                    .role(Role::Button)
                    .aria_label(format!("{} — {}", rule.label(), tr("Remove")))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(rgb(theme::ACCENT_TINT))
                    .text_color(rgb(theme::ACCENT))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_rule(i, cx)))
                    .child(rule.label())
                    .child("×"),
            );
        }
        match self.adding {
            None => {
                bar = bar.child(button("rule-add", tr("+ Rule"), false).on_click(
                    cx.listener(|this, _, window, cx| this.start_rule(RuleKind::Name, window, cx)),
                ));
            }
            Some(kind) => {
                for other in RuleKind::ALL {
                    bar = bar.child(
                        chip(format!("rule-kind-{other:?}"), other.label(), other == kind)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.start_rule(other, window, cx)
                            })),
                    );
                }
                bar = bar.child(div().w(px(180.)).child(Input::new(&self.rule_value)));
                if kind == RuleKind::Dates {
                    bar = bar
                        .child(tr("and"))
                        .child(div().w(px(100.)).child(Input::new(&self.rule_value2)));
                }
                bar = bar
                    .child(
                        button("rule-confirm", tr("Add"), true)
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_rule(cx))),
                    )
                    .child(
                        button("rule-cancel", tr("Cancel"), false).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.adding = None;
                                cx.notify();
                            },
                        )),
                    );
            }
        }
        if self.applying() {
            bar = bar.child(tr("Applying the rules…"));
        }
        bar = bar.child(div().flex_1());
        if !self.rules.is_empty() {
            if self.saving {
                bar = bar
                    .child(div().w(px(200.)).child(Input::new(&self.filter_name)))
                    .child(
                        button("filter-save", tr("Save"), true)
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_save(cx))),
                    );
            } else {
                bar = bar.child(
                    button("filter-start-save", tr("Save as filter"), false)
                        .on_click(cx.listener(|this, _, _, cx| this.start_save(cx))),
                );
            }
        }
        if !self.save_message.is_empty() {
            bar = bar.child(
                div()
                    .id("filter-save-message")
                    .role(Role::Status)
                    .aria_label(self.save_message.clone())
                    .child(self.save_message.clone()),
            );
        }
        bar.into_any_element()
    }
}

impl Render for SearchPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.query.read(cx).value().to_string();
        let status = if self.index.is_none() {
            tr("Indexing the tree…")
        } else if text.trim().is_empty() {
            if self.indexing {
                tr("Indexing the tree…")
            } else {
                String::new()
            }
        } else {
            self.results.summary()
        };
        let field = div()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .py_2()
            .rounded(px(14.))
            .border_2()
            .border_color(rgb(theme::ACCENT))
            .bg(rgb(theme::PANEL))
            .child(div().text_color(rgb(theme::ACCENT)).child("⌕"))
            .child(div().flex_1().child(Input::new(&self.query)))
            .child(
                div()
                    .id("search-status")
                    .role(Role::Status)
                    .aria_label(status.clone())
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(status),
            );

        let mut types = div().flex().flex_col().gap_2().child(label(gramps("Type")));
        for kind in Kind::ALL {
            let on = self.kinds.contains(&kind);
            types = types.child(
                div()
                    .id(SharedString::from(format!("kind-{kind:?}")))
                    .role(Role::CheckBox)
                    .aria_label(kind.label())
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_kind(kind, cx)))
                    .child(
                        div()
                            .w(px(16.))
                            .text_color(rgb(theme::ACCENT))
                            .child(if on { "☑" } else { "☐" }),
                    )
                    .child(div().flex_1().child(kind.label()))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(self.counts.count(kind).to_string()),
                    ),
            );
        }
        let sounds = self.sounds_like;
        let aside = div()
            .w(px(220.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_5()
            .pt_1()
            .child(types)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(label(tr("Names")))
                    .child(chip("sounds-like", tr("Sounds like"), sounds).on_click(
                        cx.listener(move |this, _, _, cx| this.set_sounds_like(!sounds, cx)),
                    )),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(tr("18* — any year 18xx"))
                    .child(tr("I0042 — go to an ID")),
            );

        let mut list = div()
            .id("search-results")
            .role(Role::List)
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
            .py_1p5()
            .rounded(px(14.))
            .bg(rgb(theme::PANEL));
        if let Some(entry) = self.results.id.and_then(|i| self.entry(i)) {
            let (kind, handle) = (entry.kind, entry.handle.clone());
            list = list.child(
                div()
                    .id("search-go-to-id")
                    .role(Role::Button)
                    .aria_label(format!("{} {}", tr("Go to"), entry.saga_id))
                    .mx_3()
                    .my_2()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(theme::ACCENT_TINT))
                    .text_sm()
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(SearchEvent::Open(kind, handle.clone()))
                    }))
                    .child(format!(
                        "{} {} — {} ↵",
                        tr("Go to"),
                        entry.saga_id,
                        entry.label
                    )),
            );
        }
        let groups = self.results.groups.clone();
        for group in groups {
            list = list.child(div().px_5().pt_3().pb_1().child(label(format!(
                "{} · {}",
                group.kind.label(),
                group.count
            ))));
            for hit in &group.hits {
                list = list.children(self.render_row(hit.entry, &hit.why, cx));
            }
            if group.count > group.hits.len() {
                list = list.child(
                    div()
                        .px_5()
                        .py_1()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(
                            tr("%d more; refine the search")
                                .replace("%d", &(group.count - group.hits.len()).to_string()),
                        ),
                );
            }
        }
        let preview = self.render_preview(cx);
        div()
            .id("search")
            .role(Role::Search)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    this.open_first(cx);
                }
            }))
            .flex_1()
            .h_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .px_8()
            .py_6()
            .child(field)
            .child(self.render_rules(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap_5()
                    .child(aside)
                    .child(list)
                    .child(
                        div()
                            .id("search-preview")
                            .role(Role::Complementary)
                            .aria_label(tr("Preview"))
                            .w(px(320.))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .p_5()
                            .rounded(px(14.))
                            .bg(rgb(theme::PANEL))
                            .child(preview),
                    ),
            )
    }
}
