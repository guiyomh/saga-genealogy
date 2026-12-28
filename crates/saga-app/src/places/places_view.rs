//! Several places at once, from their list: the button that opens "Tidy the places", the bar under the list when places are ticked (merge, delete, put in a place), and the dialog each of the three asks its question in.
//!
//! A Saga addition (`port/notes.md`, M9, "Several places at once"); the work is in `saga_usecases::places`. The mock-up was approved by the user.

use std::sync::Arc;

use gpui::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::place::Place;
use saga_usecases::places::{self, Choice, Uses};

use crate::i18n::tr;
use crate::records::editor::choices::matches;
use crate::records::list::view::{ListEvent, ListView};
use crate::shell::{Section, Workspace};
use crate::tools::model::ToolId;
use crate::ui::form::{button, link, text_input, value};
use crate::ui::{fonts, theme};

/// What is done with the places ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Merge,
    Delete,
    PutIn,
}

/// The most places shown for a search in "Put in…".
const FOUND: usize = 10;

// ---- The list ----------------------------------------------------------

/// Why some of the buttons of the bar are off, or what they would do.
pub fn hint(choice: &Choice) -> String {
    let (unused, all) = (choice.unused.len(), choice.count());
    if choice.nested {
        tr("A place and one that contains it cannot be merged.")
    } else if unused == 0 && all == 1 {
        tr("This place is used in the tree: it is not deleted. Tick another one to merge them.")
    } else if unused == 0 {
        tr("These places are used in the tree: they can be merged, not deleted.")
    } else if unused == all {
        tr("Nothing in the tree uses what is ticked.")
    } else {
        tr("Places ticked: %(all)d. Used by nothing, so free to delete: %(unused)d.")
            .replace("%(all)d", &all.to_string())
            .replace("%(unused)d", &unused.to_string())
    }
}

impl ListView {
    /// "Tidy the places (12)", which opens the tool.
    pub(crate) fn render_tidy_places(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = self.model().places_to_tidy()?;
        if !self.has_checks() {
            return None;
        }
        let text = match count {
            0 => ToolId::NormalizePlaces.name(),
            n => format!("{} ({n})", ToolId::NormalizePlaces.name()),
        };
        Some(
            div()
                .id("list-tidy-places")
                .debug_selector(|| "list-tidy-places".to_owned())
                .role(Role::Button)
                .aria_label(text.clone())
                .px_3()
                .py_1p5()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .text_size(px(13.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::TidyPlaces)))
                .child(text)
                .into_any_element(),
        )
    }

    /// The bar of the places ticked: how many, what can be done with them, and why the rest cannot.
    pub(crate) fn render_places_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.model().places_to_tidy()?;
        let choice = &self.places_choice;
        if !self.has_checks() || choice.count() == 0 {
            return None;
        }
        let act = |id: &'static str, text: String, on: bool, action: Action| {
            let b = button(id, text, false).bg(rgb(theme::PANEL));
            if on {
                b.on_click(cx.listener(move |_, _, _, cx| cx.emit(ListEvent::Places(action))))
            } else {
                b.text_color(rgb(theme::MUTED))
                    .bg(rgb(theme::BG))
                    .cursor_default()
            }
        };
        let title = match choice.count() {
            1 => tr("1 place ticked"),
            n => tr("%d places ticked").replace("%d", &n.to_string()),
        };
        let delete = if choice.unused.is_empty() || choice.used.is_empty() {
            tr("Delete…")
        } else {
            tr("Delete the unused (%d)…").replace("%d", &choice.unused.len().to_string())
        };
        let mut hint = hint(choice);
        if choice.dated {
            hint = format!(
                "{hint} {}",
                tr(
                    "One of them is in another place at given dates: that is changed in its editor."
                )
            );
        }
        Some(
            div()
                .id("places-bar")
                .debug_selector(|| "places-bar".to_owned())
                .mx_6()
                .mb_3()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_2()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(theme::ACCENT))
                .bg(rgb(theme::ACCENT_TINT))
                .text_size(px(13.))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(div().mr_2().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(act(
                            "places-merge",
                            tr("Merge…"),
                            choice.can_merge(),
                            Action::Merge,
                        ))
                        .child(act(
                            "places-delete",
                            delete,
                            !choice.unused.is_empty(),
                            Action::Delete,
                        ))
                        .child(act(
                            "places-put-in",
                            tr("Put in…"),
                            !choice.dated,
                            Action::PutIn,
                        ))
                        .child(div().flex_1())
                        .child(
                            link("places-untick", tr("Untick all"))
                                .debug_selector(|| "places-untick".to_owned())
                                .on_click(cx.listener(|this, _, _, cx| this.clear_checks(cx))),
                        ),
                )
                .child(div().text_color(rgb(theme::MUTED)).child(hint))
                .into_any_element(),
        )
    }
}

// ---- The dialog --------------------------------------------------------

/// A place chosen, as the dialog shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub handle: Handle,
    pub name: String,
    /// Its type and what encloses it.
    pub context: String,
    pub uses: String,
}

fn context(db: &DbGeneric, place: &Place) -> String {
    let display = saga_calc::display_place::displayer();
    let around = place
        .placeref_list
        .first()
        .and_then(|r| db.get_place_from_handle(r.r#ref.as_deref()?).ok())
        .and_then(|parent| display.display(db, Some(&parent), None, -1).ok())
        .unwrap_or_default();
    let mut text = place.place_type.to_string();
    if !around.is_empty() {
        text = format!("{text} · {around}");
    }
    text
}

pub(crate) fn item(db: &DbGeneric, handle: &Handle) -> Option<Item> {
    let place = db.get_place_from_handle(handle).ok()?;
    Some(Item {
        name: place.name.get_value().to_owned(),
        context: context(db, &place),
        uses: Uses::of(db, handle).text(),
        handle: handle.clone(),
    })
}

/// What the merge gives, for one place kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub name: String,
    pub context: String,
    pub coordinates: String,
}

fn outcome(db: &DbGeneric, keep: &Handle, handles: &[Handle]) -> Option<Outcome> {
    let place = places::merged(db, keep, handles, true).ok()?;
    let coordinates = if place.lat.is_empty() || place.long.is_empty() {
        tr("none")
    } else {
        format!(
            "{} · {}",
            crate::places::place_list::coordinate(&place.lat, true),
            crate::places::place_list::coordinate(&place.long, false)
        )
    };
    Some(Outcome {
        name: place.name.get_value().to_owned(),
        context: context(db, &place),
        coordinates,
    })
}

/// What the dialog asks.
pub enum Question {
    Merge {
        /// The place kept, by its position in `items`.
        keep: usize,
        /// The names that go become other names.
        names: bool,
        /// What each place would become if it were the one kept.
        outcomes: Vec<Option<Outcome>>,
        /// What refers to them all, together.
        total: Uses,
    },
    Delete {
        /// Those that stay, because something uses them.
        kept: Vec<Item>,
    },
    PutIn {
        parents: Arc<Vec<(Handle, String)>>,
        query: Entity<InputState>,
        chosen: Option<Handle>,
    },
}

/// What the dialog asks of the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacesEvent {
    Cancel,
    Done,
}

/// The dialog of the places ticked, over the window.
pub struct PlacesDialog {
    /// The places it is about.
    pub items: Vec<Item>,
    pub question: Question,
}

impl EventEmitter<PlacesEvent> for PlacesDialog {}

impl PlacesDialog {
    /// The dialog of `action` on `handles`; `None` when there is nothing to ask.
    pub fn new(
        db: &DbGeneric,
        action: Action,
        handles: &[Handle],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Self> {
        let list = |handles: &[Handle]| -> Vec<Item> {
            handles.iter().filter_map(|h| item(db, h)).collect()
        };
        let (items, question) = match action {
            Action::Merge => {
                let items = list(handles);
                let best = places::best(db, handles)?;
                let handles: Vec<Handle> = items.iter().map(|i| i.handle.clone()).collect();
                let mut total = Uses::default();
                for handle in &handles {
                    let uses = Uses::of(db, handle);
                    total.events += uses.events;
                    total.places += uses.places;
                    total.others += uses.others;
                }
                let question = Question::Merge {
                    keep: handles.iter().position(|h| *h == best)?,
                    names: true,
                    outcomes: handles.iter().map(|h| outcome(db, h, &handles)).collect(),
                    total,
                };
                (items, question)
            }
            Action::Delete => {
                let choice = Choice::of(db, handles);
                let kept = list(&choice.used);
                (list(&choice.unused), Question::Delete { kept })
            }
            Action::PutIn => {
                let query = text_input(window, cx, "", tr("Name of the place"));
                cx.subscribe(&query, |_, _, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        cx.notify();
                    }
                })
                .detach();
                let question = Question::PutIn {
                    parents: Arc::new(places::parents(db, handles)),
                    query,
                    chosen: None,
                };
                (list(handles), question)
            }
        };
        (!items.is_empty()).then_some(PlacesDialog { items, question })
    }

    /// The places it is about, in the order shown.
    pub fn handles(&self) -> Vec<Handle> {
        self.items.iter().map(|i| i.handle.clone()).collect()
    }

    /// Keep the place at `index`, in a merge.
    pub fn keep(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Question::Merge { keep, .. } = &mut self.question {
            *keep = index;
            cx.notify();
        }
    }

    /// Choose the place to put the others in.
    pub fn choose(&mut self, handle: Handle, cx: &mut Context<Self>) {
        if let Question::PutIn { chosen, .. } = &mut self.question {
            *chosen = Some(handle);
            cx.notify();
        }
    }

    /// Write what the dialog asks.
    fn apply(&self, db: &mut DbGeneric) -> saga_usecases::edit::Saved {
        let handles = self.handles();
        match &self.question {
            Question::Merge { keep, names, .. } => {
                places::merge(db, &handles[*keep], &handles, *names)
            }
            Question::Delete { .. } => places::delete_unused(db, &handles),
            Question::PutIn { chosen, .. } => match chosen {
                Some(parent) => places::place_in(db, parent, &handles),
                None => Ok(None),
            },
        }
    }

    fn title(&self) -> String {
        let count = self.items.len();
        let one = |text: &str| tr(text).replace("%s", &self.items[0].name);
        let many = |text: &str| tr(text).replace("%d", &count.to_string());
        match (&self.question, count) {
            (Question::Merge { .. }, _) => many("Merge %d places"),
            (Question::Delete { .. }, 1) => one("Delete “%s”?"),
            (Question::Delete { .. }, _) => many("Delete %d places?"),
            (Question::PutIn { .. }, 1) => one("Put “%s” in…"),
            (Question::PutIn { .. }, _) => many("Put %d places in…"),
        }
    }

    /// A line to choose, with its round mark.
    fn choice_line(id: String, on: bool, last: bool, label: String) -> gpui::Stateful<gpui::Div> {
        let selector = id.clone();
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector.clone())
            .role(Role::RadioButton)
            .aria_label(label)
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .text_size(px(13.))
            .cursor_pointer()
            .when(!last, |d| d.border_b_1().border_color(rgb(theme::LINE)))
            .when(on, |d| d.bg(rgb(theme::ACCENT_TINT)))
            .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
            .child(
                div()
                    .flex_none()
                    .text_color(rgb(theme::ACCENT))
                    .child(if on { "◉" } else { "○" }),
            )
    }

    fn render_question(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let muted = |text: String| {
            div()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let boxed = |id: &'static str| {
            div()
                .id(id)
                .max_h(px(300.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(theme::LINE))
        };
        match &self.question {
            Question::Merge {
                keep,
                names,
                outcomes,
                total,
            } => {
                let mut list = boxed("places-keep");
                for (i, item) in self.items.iter().enumerate() {
                    list = list.child(
                        Self::choice_line(
                            format!("places-keep-{i}"),
                            i == *keep,
                            i + 1 == self.items.len(),
                            item.name.clone(),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(item.name.clone())
                                .child(muted(item.context.clone())),
                        )
                        .child(muted(item.uses.clone()).flex_none())
                        .on_click(cx.listener(move |this, _, _, cx| this.keep(i, cx))),
                    );
                }
                let after = outcomes[*keep].as_ref().map(|outcome| {
                    div()
                        .id("places-after")
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .rounded(px(10.))
                        .bg(rgb(theme::BG))
                        .text_size(px(13.))
                        .child(muted(tr("After the merge")))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(outcome.name.clone()),
                        )
                        .child(outcome.context.clone())
                        .child(format!("{} : {}", tr("Coordinates"), outcome.coordinates))
                        .child(format!("{} : {}", tr("Used by"), total.text()))
                        .into_any_element()
                });
                let names_label = tr("Keep the names that go as other names");
                let mut out = vec![
                    div()
                        .text_size(px(13.))
                        .child(tr(
                            "Which place to keep? The others go, and what used them uses this one.",
                        ))
                        .into_any_element(),
                    list.into_any_element(),
                ];
                out.extend(after);
                out.push(
                    div()
                        .id("places-names")
                        .debug_selector(|| "places-names".to_owned())
                        .role(Role::CheckBox)
                        .aria_label(names_label.clone())
                        .flex()
                        .gap_2()
                        .text_size(px(13.))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Question::Merge { names, .. } = &mut this.question {
                                *names = !*names;
                                cx.notify();
                            }
                        }))
                        .child(if *names { "☑" } else { "☐" })
                        .child(names_label)
                        .into_any_element(),
                );
                out
            }
            Question::Delete { kept } => {
                let mut list = boxed("places-gone");
                for (i, item) in self.items.iter().enumerate() {
                    list = list.child(
                        div()
                            .px_3()
                            .py_2()
                            .text_size(px(13.))
                            .when(i + 1 < self.items.len(), |d| {
                                d.border_b_1().border_color(rgb(theme::LINE))
                            })
                            .child(item.name.clone())
                            .child(muted(item.context.clone())),
                    );
                }
                let mut out = vec![
                    list.into_any_element(),
                    div()
                        .text_size(px(13.))
                        .child(if self.items.len() == 1 {
                            tr("Nothing in the tree uses it.")
                        } else {
                            tr("Nothing in the tree uses them.")
                        })
                        .into_any_element(),
                ];
                if !kept.is_empty() {
                    out.push(
                        div()
                            .id("places-kept")
                            .debug_selector(|| "places-kept".to_owned())
                            .max_h(px(160.))
                            .overflow_y_scroll()
                            .p_3()
                            .flex()
                            .flex_col()
                            .rounded(px(10.))
                            .bg(rgb(0xfdf0e1))
                            .text_size(px(13.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr("Not deleted, because the tree uses them:")),
                            )
                            .children(
                                kept.iter()
                                    .map(|item| format!("{} · {}", item.name, item.uses)),
                            )
                            .into_any_element(),
                    );
                }
                out
            }
            Question::PutIn {
                parents,
                query,
                chosen,
            } => {
                let text = value(query, cx);
                let found: Vec<(Handle, String)> = if text.trim().is_empty() {
                    parents.iter().take(FOUND).cloned().collect()
                } else {
                    matches(parents, &text, FOUND)
                        .into_iter()
                        .cloned()
                        .collect()
                };
                let mut list = boxed("places-parents");
                let count = found.len();
                for (i, (handle, title)) in found.into_iter().enumerate() {
                    let on = chosen.as_ref() == Some(&handle);
                    list = list.child(
                        Self::choice_line(
                            format!("places-parent-{i}"),
                            on,
                            i + 1 == count,
                            title.clone(),
                        )
                        .child(div().flex_1().min_w_0().child(title))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.choose(handle.clone(), cx)),
                        ),
                    );
                }
                vec![
                    div()
                        .text_size(px(13.))
                        .child(tr(
                            "For what Wikidata does not know: a hamlet, a farm, a parish.",
                        ))
                        .into_any_element(),
                    Input::new(query).into_any_element(),
                    if count == 0 {
                        muted(tr("No result")).into_any_element()
                    } else {
                        list.into_any_element()
                    },
                ]
            }
        }
    }
}

impl Render for PlacesDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.title();
        let (label, ready, danger) = match &self.question {
            Question::Merge { .. } => (tr("Merge"), true, false),
            Question::Delete { .. } => (tr("Delete"), true, true),
            Question::PutIn { chosen, .. } => (tr("Put in this place"), chosen.is_some(), false),
        };
        let done = button("places-done", label, ready)
            .when(danger, |d| {
                d.bg(rgb(theme::DANGER)).border_color(rgb(theme::DANGER))
            })
            .when(!ready, |d| d.text_color(rgb(theme::MUTED)).cursor_default())
            .when(ready, |d| {
                d.on_click(cx.listener(|_, _, _, cx| cx.emit(PlacesEvent::Done)))
            });
        div()
            .id("places-scrim")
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
                    .id("places-dialog")
                    .debug_selector(|| "places-dialog".to_owned())
                    .role(Role::Dialog)
                    .aria_label(title.clone())
                    .w(px(600.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_6()
                    .rounded(px(14.))
                    .bg(rgb(theme::PANEL))
                    .shadow_lg()
                    .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape" {
                            cx.emit(PlacesEvent::Cancel);
                        }
                    }))
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .children(self.render_question(cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(tr("Undo takes it all back at once.")),
                            )
                            .child(
                                button("places-cancel", tr("Do nothing"), false).on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(PlacesEvent::Cancel)),
                                ),
                            )
                            .child(done),
                    ),
            )
    }
}

// ---- The workspace -----------------------------------------------------

impl Workspace {
    /// Open "Tidy the places", with a link back to the places.
    pub(crate) fn tidy_places(&mut self, cx: &mut Context<Self>) {
        self.set_section(Section::Tools, cx);
        self.tools_view().clone().update(cx, |tools, cx| {
            tools.open(ToolId::NormalizePlaces, cx);
            tools.from_places = true;
        });
        cx.notify();
    }

    /// The dialog of the places ticked, open over the window.
    pub fn places_dialog(&self) -> Option<&Entity<PlacesDialog>> {
        self.places_dialog.as_ref()
    }

    /// Ask what `action` needs to know about the places ticked.
    pub(crate) fn open_places_dialog(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.list(Section::Places) else {
            return;
        };
        let handles = view.read(cx).checked_handles();
        self.ask_about_places(action, handles, window, cx);
    }

    /// Ask what `action` needs to know about these places, in a dialog over the window.
    pub(crate) fn ask_about_places(
        &mut self,
        action: Action,
        handles: Vec<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree().is_none_or(|t| t.readonly) || !self.hold(handles.clone(), window, cx) {
            return;
        }
        let Some(tree) = self.tree() else {
            return;
        };
        let mut dialog = None;
        let view = cx.new(|cx| {
            let made = PlacesDialog::new(&tree.db, action, &handles, window, cx);
            dialog = Some(made.is_some());
            made.unwrap_or(PlacesDialog {
                items: Vec::new(),
                question: Question::Delete { kept: Vec::new() },
            })
        });
        if dialog != Some(true) {
            return;
        }
        cx.subscribe_in(&view, window, |this, _, event: &PlacesEvent, window, cx| {
            match event {
                PlacesEvent::Cancel => this.places_dialog = None,
                PlacesEvent::Done => this.places_done(window, cx),
            }
            cx.notify();
        })
        .detach();
        if let Question::PutIn { query, .. } = &view.read(cx).question {
            let query = query.clone();
            query.update(cx, |state, cx| state.focus(window, cx));
        }
        self.places_dialog = Some(view);
        cx.notify();
    }

    /// Do what the dialog asks, then untick the places and show the one kept.
    pub fn places_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(dialog), Some(tree)) = (self.places_dialog.take(), &mut self.tree) else {
            return;
        };
        let dialog = dialog.read(cx);
        let result = dialog.apply(&mut tree.db);
        let kept = match &dialog.question {
            Question::Merge { keep, .. } => Some(dialog.items[*keep].handle.clone()),
            _ => None,
        };
        if self.saved(result, window, cx)
            && let Some(view) = self.list(Section::Places).cloned()
        {
            view.update(cx, |view, cx| {
                view.clear_checks(cx);
                if let Some(kept) = kept {
                    view.select(&kept, cx);
                }
            });
        }
    }
}
