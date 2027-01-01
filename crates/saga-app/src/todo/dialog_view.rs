//! The dialogs of the records to find: where the user has looked for one, a task, and whether everyone a record names is identified.

use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, Role, Window, div, prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use saga_calc::records::search::{Look, Search};
use saga_model::baseobj::Handle;
use saga_usecases::records::Entry;

use crate::i18n::tr;
use crate::todo::model::Subject;
use crate::ui::checkbox::checkbox;
use crate::ui::date_input::written_day;
use crate::ui::form::{button, chip, text_input, value};
use crate::ui::text::text_action;
use crate::ui::{colors, fonts, theme};

/// What a dialog asks of the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogEvent {
    Close,
    /// Keep what is written, in the note there was or in a new one.
    Save(Option<Box<Search>>, Entry),
    /// Everyone a citation's record names is identified, or not.
    People(Handle, bool),
    /// Add someone to the event.
    AddPerson,
}

fn dialog(
    id: &'static str,
    title: String,
    who: String,
    body: AnyElement,
    actions: gpui::Div,
) -> impl IntoElement {
    div()
        .id("todo-scrim")
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x16201f52))
        .child(
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Dialog)
                .aria_label(title.clone())
                .occlude()
                .w(gpui::relative(0.92))
                .max_w(px(620.))
                .max_h(gpui::relative(0.92))
                .flex()
                .flex_col()
                .gap_4()
                .p(px(28.))
                .rounded(px(16.))
                .bg(rgb(theme::PANEL))
                .shadow_lg()
                .font_family(fonts::TEXT)
                .text_size(px(14.))
                .text_color(rgb(theme::INK))
                .child(
                    div()
                        .flex_none()
                        .child(
                            div()
                                .font_family(fonts::TITLE)
                                .text_size(px(22.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(div().text_color(rgb(colors::MUTED_2)).child(who)),
                )
                .child(body)
                .child(actions.flex_none().flex().justify_end().gap_2()),
        )
}

/// "Where I have looked", or a task.
pub struct SearchDialog {
    pub subject: Subject,
    /// What is to be done, for a task.
    title: Option<Entity<InputState>>,
    pub looks: Vec<Look>,
    draft: Entity<TextareaState>,
    pub not_found: bool,
    /// The event the task is about.
    pub event: Option<Handle>,
    /// The task is done.
    pub done: bool,
}

impl EventEmitter<DialogEvent> for SearchDialog {}

impl SearchDialog {
    pub fn new(subject: Subject, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = subject.act.is_none().then(|| {
            text_input(
                window,
                cx,
                &subject.title,
                tr("Ask the town hall for the death record"),
            )
        });
        let draft = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(if subject.act.is_some() {
                    tr("Deaths of Laon, 1910–1920: nothing")
                } else {
                    tr("Letter sent, answer awaited")
                })
                .rows(if subject.act.is_some() { 4 } else { 3 })
        });
        match &title {
            Some(title) if subject.title.is_empty() => {
                title.update(cx, |state, cx| state.focus(window, cx));
            }
            _ => draft.update(cx, |state, cx| state.focus(window, cx)),
        }
        let known = subject.known.as_ref();
        SearchDialog {
            looks: known.map(|s| s.looks.clone()).unwrap_or_default(),
            not_found: known.is_some_and(|s| s.not_found),
            event: known.and_then(|s| s.event.clone()),
            done: known.is_some_and(|s| s.done),
            title,
            draft,
            subject,
        }
    }

    /// Write the draft, as typing would.
    pub fn set_draft(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.draft
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
    }

    /// Write what is to be found, as typing would.
    pub fn set_title(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(title) = &self.title {
            title.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
    }

    /// The draft becomes a line of today.
    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.draft.read(cx).value().trim().to_owned();
        if !text.is_empty() {
            self.looks.push(Look {
                date: saga_calc::alive::today_text(),
                text,
            });
            self.set_draft("", window, cx);
            cx.notify();
        }
    }

    /// What is not added yet is kept too.
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add(window, cx);
        let entry = Entry {
            owner: self.subject.owner.clone(),
            act: self.subject.act,
            title: match &self.title {
                Some(title) => value(title, cx),
                None => self.subject.title.clone(),
            },
            looks: self.looks.clone(),
            not_found: self.not_found,
            event: self.event.clone(),
            done: self.done,
        };
        cx.emit(DialogEvent::Save(
            self.subject.known.clone().map(Box::new),
            entry,
        ));
    }
}

impl Render for SearchDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = |text: String| div().font_weight(FontWeight::MEDIUM).child(text);
        let looks = self.looks.iter().enumerate().map(|(i, look)| {
            div()
                .flex()
                .gap_4()
                .py_2()
                .border_b_1()
                .border_color(rgb(colors::RULE))
                .child(
                    div()
                        .w(px(130.))
                        .flex_none()
                        .text_color(rgb(colors::MUTED_2))
                        .child(written_day(&look.date).unwrap_or_default()),
                )
                .child(div().flex_1().min_w_0().child(look.text.clone()))
                .child(text_action(
                    format!("todo-look{i}-remove"),
                    tr("Remove"),
                    Box::new(cx.listener(move |this, _, _, cx| {
                        this.looks.remove(i);
                        cx.notify();
                    })),
                ))
        });
        let task = self.subject.act.is_none();
        let events = (!self.subject.events.is_empty()).then(|| {
            let none = (None, tr("None"));
            let events = self.subject.events.iter();
            let choices = events.map(|(event, name)| (Some(event.clone()), name.clone()));
            let chips = [none].into_iter().chain(choices).enumerate();
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(caption(tr("Event concerned (optional)")))
                .child(div().flex().flex_wrap().gap_1p5().children(chips.map(
                    |(i, (event, name))| {
                        let id = format!("todo-task-event{i}");
                        chip(id.clone(), name, self.event == event)
                            .debug_selector(move || id.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.event = event.clone();
                                cx.notify();
                            }))
                    },
                )))
        });
        let body = div()
            .id("todo-search-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .children(self.title.as_ref().map(|title| {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(caption(tr("What is to be done")))
                    .child(Input::new(title))
            }))
            .children(events)
            .child(
                div()
                    .child(caption(if task {
                        tr("What has been done")
                    } else {
                        tr("Where I have looked")
                    }))
                    .children(looks),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(!task, |d| {
                        d.child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(colors::MUTED_2))
                                .child(tr("The register or site consulted, and what it gave")),
                        )
                    })
                    .child(Textarea::new(&self.draft))
                    .child(
                        div().flex().justify_end().pt_1().child(
                            button("todo-search-add", tr("Add"), false)
                                .on_click(cx.listener(|this, _, window, cx| this.add(window, cx))),
                        ),
                    ),
            )
            .when(self.subject.missing, |d| {
                d.child(
                    checkbox(
                        "todo-search-lost",
                        tr("Not found: goes to the bottom of the list"),
                        self.not_found,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.not_found = !this.not_found;
                        cx.notify();
                    })),
                )
            })
            .when(task, |d| {
                d.child(
                    checkbox("todo-task-done", tr("Done"), self.done).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.done = !this.done;
                            cx.notify();
                        },
                    )),
                )
            });
        let title = match self.subject.title.as_str() {
            "" => tr("New task"),
            title => title.to_owned(),
        };
        dialog(
            "todo-search",
            title,
            self.subject.who.clone(),
            body.into_any_element(),
            div()
                .child(
                    button("todo-search-cancel", tr("Cancel"), false)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(DialogEvent::Close))),
                )
                .child(
                    button("todo-search-save", tr("Save"), true)
                        .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
                ),
        )
    }
}

/// "People named in the record".
pub struct PeopleDialog {
    pub citation: Handle,
    who: String,
    /// The people of the event, with their role.
    pub people: Vec<(String, String)>,
    /// Whether an event can take more people.
    can_add: bool,
    pub all: bool,
}

impl EventEmitter<DialogEvent> for PeopleDialog {}

impl PeopleDialog {
    pub fn new(
        citation: Handle,
        who: String,
        people: Vec<(String, String)>,
        can_add: bool,
    ) -> Self {
        PeopleDialog {
            citation,
            who,
            people,
            can_add,
            all: false,
        }
    }
}

impl Render for PeopleDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let people = self.people.iter().map(|(name, role)| {
            div()
                .flex()
                .justify_between()
                .gap_4()
                .py_2()
                .border_b_1()
                .border_color(rgb(colors::RULE))
                .child(
                    div()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .child(name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(colors::MUTED_2))
                        .child(role.clone()),
                )
        });
        let body = div()
            .id("todo-people-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().children(people))
            .when(self.can_add, |d| {
                d.child(div().flex().child(text_action(
                    "todo-people-add",
                    tr("+ Person"),
                    Box::new(cx.listener(|_, _, _, cx| cx.emit(DialogEvent::AddPerson))),
                )))
            })
            .child(
                checkbox("todo-people-all", tr("Everyone is identified"), self.all).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.all = !this.all;
                        cx.notify();
                    }),
                ),
            );
        dialog(
            "todo-people",
            tr("People named in the record"),
            self.who.clone(),
            body.into_any_element(),
            div()
                .child(
                    button("todo-people-cancel", tr("Cancel"), false)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(DialogEvent::Close))),
                )
                .child(
                    button("todo-people-save", tr("Save"), true).on_click(cx.listener(
                        |this, _, _, cx| {
                            cx.emit(DialogEvent::People(this.citation.clone(), this.all))
                        },
                    )),
                ),
        )
    }
}
