//! The person editor: what Gramps' `EditPerson` (gramps/gui/editors/editperson.py) edits on its main page — the primary name's given name, surname, prefix, call name, nickname, title and suffix, the gender and the Gramps ID — with the events (opened in the D7 editor), the attributes and a new note.
//!
//! A new person also has two blocks, a Saga addition: the birth and the death, each a date and a place of the tree or a new one by its name; the save makes the events, with the person as primary participant (`port/notes.md`, M7).
//!
//! The given name guesses the gender when the field is left (`_given_focus_out_event`), for a new person of unknown gender only (`should_guess_gender`). A new note is saved first in its own transaction, as Gramps' `EditNote` does inside the person editor.

use gpui::{Context, Entity, EventEmitter, FontWeight, Role, Window, div, prelude::*, px, rgb};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use saga_db::generic::DbGeneric;
use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::{Attribute, AttributeRoot};
use saga_model::attrtype::AttributeType;
use saga_model::baseobj::Handle;
use saga_model::eventbase::EventBase;
use saga_model::genderstats::GenderStats;
use saga_model::grampstype::GrampsType;
use saga_model::notebase::NoteBase;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;

use crate::date_input::DateInput;
use crate::edit;
use crate::editor::{
    EditorEvent, chip, error_banner, frame, label, link, matches, text_input, value,
};
use crate::i18n::{gramps, tr};
use crate::theme;

/// What the person editor asks besides saving: to open the D7 editor on one of the person's events, or on a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenEvent(pub Option<Handle>);

/// The person editor asks to open one of the person's notes in the note editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenNote(pub Handle);

/// One row of the attributes.
struct AttributeRow {
    /// The attribute as it was, for its privacy, citations and notes; `None` for a new row.
    base: Option<Attribute>,
    kind: Entity<InputState>,
    value: Entity<InputState>,
}

/// The place of a birth or death block: one of the tree, or a new one by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VitalPlace {
    Tree(Handle, String),
    New(String),
}

impl VitalPlace {
    fn title(&self) -> &str {
        match self {
            VitalPlace::Tree(_, title) | VitalPlace::New(title) => title,
        }
    }
}

/// The birth or the death of a new person: a date and a place.
pub struct VitalBlock {
    pub event_type: i32,
    pub date: Entity<DateInput>,
    query: Entity<InputState>,
    pub place: Option<VitalPlace>,
}

/// The event a block makes, with the name of the new place it needs, if any.
pub struct VitalEvent {
    pub event: saga_model::event::Event,
    pub new_place: Option<String>,
}

/// Which block: the birth (0) or the death (1).
pub const BIRTH: usize = 0;
pub const DEATH: usize = 1;

/// The person editor.
pub struct PersonEditor {
    base: Person,
    given: Entity<InputState>,
    surname: Entity<InputState>,
    prefix: Entity<InputState>,
    call: Entity<InputState>,
    nick: Entity<InputState>,
    title_field: Entity<InputState>,
    suffix: Entity<InputState>,
    gramps_id: Entity<InputState>,
    pub gender: i64,
    should_guess_gender: bool,
    /// The person is new (`added`): not in the tree yet.
    added: bool,
    /// The tree's first-name statistics, for the guess; `None` once the guess no longer applies.
    stats: Option<GenderStats>,
    /// The person's events: handle and line.
    events: Vec<(Handle, String)>,
    attributes: Vec<AttributeRow>,
    notes: Vec<(Handle, String)>,
    new_note: Entity<TextareaState>,
    title: String,
    error: Option<(String, String)>,
    /// The birth and death blocks of a new person; empty for a person of the tree.
    vitals: Vec<VitalBlock>,
    /// The tree's places with their titles, for the blocks.
    places: Vec<(Handle, String)>,
}

impl EventEmitter<EditorEvent> for PersonEditor {}
impl EventEmitter<OpenEvent> for PersonEditor {}
impl EventEmitter<OpenNote> for PersonEditor {}

impl PersonEditor {
    /// An editor of `person`, of the tree or new.
    pub fn new(
        db: &DbGeneric,
        mut person: Person,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // `_local_init`: a new person gets its handle now.
        let added = person.handle.is_none();
        if added {
            person.handle = Some(saga_db::id::create_id());
        }
        let name = &person.primary_name;
        let primary = name
            .get_surname_list()
            .iter()
            .find(|s| s.get_primary())
            .or_else(|| name.get_surname_list().first())
            .cloned()
            .unwrap_or_default();
        let given = text_input(window, cx, name.get_first_name(), gramps("Given name"));
        cx.subscribe(&given, |this: &mut Self, state, event: &InputEvent, cx| {
            if let InputEvent::Blur = event {
                this.given_left(state.read(cx).value().as_ref(), cx);
            }
        })
        .detach();
        let events = event_lines(db, &person);
        let attributes = person
            .get_attribute_list()
            .iter()
            .map(|a| AttributeRow {
                base: Some(a.clone()),
                kind: text_input(window, cx, &a.get_type().to_string(), gramps("Attribute")),
                value: text_input(window, cx, a.get_value(), gramps("Value")),
            })
            .collect();
        let notes = note_lines(db, &person);
        let new_note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(tr("Add a note"))
                .rows(3)
        });
        let (vitals, places) = if added {
            let places = db
                .iter_places()
                .filter_map(Result::ok)
                .filter_map(|p| {
                    let title = saga_calc::display_place::displayer()
                        .display(db, Some(&p), None, 0)
                        .unwrap_or_default();
                    Some((p.handle.clone()?, title))
                })
                .collect();
            let vitals = [
                (saga_model::eventtype::EventType::BIRTH, "birth"),
                (saga_model::eventtype::EventType::DEATH, "death"),
            ]
            .into_iter()
            .map(|(event_type, id)| {
                let date =
                    cx.new(|cx| DateInput::new(&saga_date::date::Date::default(), id, window, cx));
                cx.observe(&date, |_, _, cx| cx.notify()).detach();
                VitalBlock {
                    event_type,
                    date,
                    query: text_input(window, cx, "", tr("Search a place")),
                    place: None,
                }
            })
            .collect();
            (vitals, places)
        } else {
            (Vec::new(), Vec::new())
        };
        PersonEditor {
            vitals,
            places,
            given,
            surname: text_input(window, cx, primary.get_surname(), gramps("Surname")),
            prefix: text_input(window, cx, primary.get_prefix(), gramps("Prefix")),
            call: text_input(window, cx, name.get_call_name(), gramps("Call name")),
            nick: text_input(window, cx, name.get_nick_name(), gramps("Nickname")),
            title_field: text_input(window, cx, name.get_title(), gramps("Title")),
            suffix: text_input(window, cx, name.get_suffix(), gramps("Suffix")),
            gramps_id: text_input(
                window,
                cx,
                person
                    .get_gramps_id()
                    .map(String::as_str)
                    .unwrap_or_default(),
                gramps("ID"),
            ),
            gender: person.gender,
            should_guess_gender: edit::should_guess_gender(&person),
            stats: edit::should_guess_gender(&person).then(|| db.gender_stats.clone()),
            events,
            attributes,
            notes,
            new_note,
            title,
            error: None,
            base: person,
            added,
        }
    }

    /// `_given_focus_out_event`: guess the gender from the given name, while the person is new and of unknown gender.
    pub fn given_left(&mut self, given: &str, cx: &mut Context<Self>) {
        if self.should_guess_gender
            && self.gender == Person::UNKNOWN
            && let Some(stats) = &self.stats
        {
            self.gender = stats.guess_gender(given);
            cx.notify();
        }
    }

    /// The birth and death blocks of a new person.
    pub fn vitals(&self) -> &[VitalBlock] {
        &self.vitals
    }

    /// Write a block's date, as typed text.
    pub fn set_vital_date(
        &mut self,
        block: usize,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(vital) = self.vitals.get(block) {
            vital
                .date
                .update(cx, |date, cx| date.set_text(text, window, cx));
        }
    }

    /// Write a block's place search, as typed text.
    pub fn set_vital_query(
        &mut self,
        block: usize,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(vital) = self.vitals.get(block) {
            vital
                .query
                .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
        cx.notify();
    }

    /// Choose a block's place, or none.
    pub fn set_vital_place(
        &mut self,
        block: usize,
        place: Option<VitalPlace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(vital) = self.vitals.get_mut(block) {
            vital.place = place;
            vital
                .query
                .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }
        cx.notify();
    }

    /// The events the blocks make: those with a date or a place.
    pub fn vital_events(&self, cx: &gpui::App) -> Vec<VitalEvent> {
        use saga_model::datebase::DateBase;
        use saga_model::placebase::PlaceBase;
        self.vitals
            .iter()
            .filter_map(|vital| {
                let date = vital.date.read(cx).date(cx);
                if date.is_empty() && vital.place.is_none() {
                    return None;
                }
                let mut event = saga_model::event::Event::new();
                event.set_type(saga_model::eventtype::EventType::from_value(
                    vital.event_type,
                ));
                event.set_date_object(date);
                let new_place = match &vital.place {
                    Some(VitalPlace::Tree(handle, _)) => {
                        event.set_place_handle(handle.clone());
                        None
                    }
                    Some(VitalPlace::New(name)) => Some(name.clone()),
                    None => None,
                };
                Some(VitalEvent { event, new_place })
            })
            .collect()
    }

    fn render_vital(&self, block: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let vital = &self.vitals[block];
        let prefix = if block == BIRTH { "birth" } else { "death" };
        let query = value(&vital.query, cx);
        let mut choices = div().flex().flex_col();
        for (i, (handle, title)) in matches(&self.places, &query, 6).into_iter().enumerate() {
            let choice = VitalPlace::Tree(handle.clone(), title.clone());
            choices = choices.child(
                div()
                    .id(gpui::ElementId::Name(format!("{prefix}-place-{i}").into()))
                    .debug_selector(move || format!("{prefix}-place-{i}"))
                    .role(Role::ListBoxOption)
                    .aria_label(title.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_vital_place(block, Some(choice.clone()), window, cx)
                    }))
                    .child(title.clone()),
            );
        }
        let typed = query.trim().to_owned();
        let known = self
            .places
            .iter()
            .any(|(_, title)| title.eq_ignore_ascii_case(&typed));
        if !typed.is_empty() && !known {
            let choice = VitalPlace::New(typed.clone());
            choices = choices.child(
                link(
                    format!("{prefix}-place-new"),
                    tr("New place: %s").replace("%s", &typed),
                )
                .debug_selector(move || format!("{prefix}-place-new"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_vital_place(block, Some(choice.clone()), window, cx)
                })),
            );
        }
        let chosen = vital.place.as_ref().map(|p| {
            let new = matches!(p, VitalPlace::New(_));
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .child(
                    div()
                        .text_color(rgb(theme::INK))
                        .child(p.title().to_owned()),
                )
                .when(new, |d| {
                    d.child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(format!("({})", tr("new place"))),
                    )
                })
                .child(
                    link(format!("{prefix}-place-clear"), tr("Remove")).on_click(cx.listener(
                        move |this, _, window, cx| this.set_vital_place(block, None, window, cx),
                    )),
                )
        });
        let title = saga_model::eventtype::EventType::from_value(vital.event_type).to_string();
        div()
            .id(gpui::ElementId::Name(format!("person-{prefix}").into()))
            .debug_selector(move || format!("person-{prefix}"))
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(10.))
            .bg(rgb(theme::BG))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .child(title),
            )
            .child(label(gramps("Date")))
            .child(vital.date.clone())
            .child(label(gramps("Place")))
            .children(chosen)
            .child(Input::new(&vital.query))
            .child(choices)
    }

    /// The refusal of the last save.
    pub fn set_error(&mut self, title: String, text: String, cx: &mut Context<Self>) {
        self.error = Some((title, text));
        cx.notify();
    }

    /// The refusal of the last save.
    pub fn error(&self) -> Option<&(String, String)> {
        self.error.as_ref()
    }

    /// Set the gender.
    pub fn set_gender(&mut self, gender: i64, cx: &mut Context<Self>) {
        self.gender = gender;
        self.should_guess_gender = false;
        cx.notify();
    }

    /// Write a field, as typing would: `given`, `surname`, `call`, `id`.
    pub fn set_field(
        &mut self,
        field: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = match field {
            "given" => &self.given,
            "surname" => &self.surname,
            "prefix" => &self.prefix,
            "call" => &self.call,
            "nick" => &self.nick,
            "title" => &self.title_field,
            "suffix" => &self.suffix,
            _ => &self.gramps_id,
        };
        state.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        cx.notify();
    }

    /// Add an empty attribute row.
    pub fn add_attribute(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.attributes.push(AttributeRow {
            base: None,
            kind: text_input(window, cx, "", gramps("Attribute")),
            value: text_input(window, cx, "", gramps("Value")),
        });
        cx.notify();
    }

    /// Write the new note's text.
    pub fn set_new_note(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.new_note
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
    }

    /// The text of the new note.
    pub fn new_note(&self, cx: &gpui::App) -> String {
        self.new_note.read(cx).value().trim().to_owned()
    }

    /// Reload the person's events from the tree, after the D7 editor saved one: the references and the birth and death indexes the save changed.
    pub fn refresh_events(&mut self, db: &DbGeneric) {
        if let Some(handle) = &self.base.handle
            && let Ok(person) = db.get_person_from_handle(handle)
        {
            self.base
                .set_event_ref_list(person.get_event_ref_list().clone());
            self.base.birth_ref_index = person.birth_ref_index;
            self.base.death_ref_index = person.death_ref_index;
        }
        self.events = event_lines(db, &self.base);
    }

    /// Reload the notes' text, after the note editor saved one.
    pub fn refresh_notes(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
        self.notes = note_lines(db, &self.base);
        cx.notify();
    }

    /// The person's handle, once in the tree.
    pub fn handle(&self) -> Option<Handle> {
        if self.added {
            None
        } else {
            self.base.handle.clone()
        }
    }

    /// Whether the editor holds a new person.
    pub fn is_new(&self) -> bool {
        self.added
    }

    /// The person as the editor shows it.
    pub fn person(&self, cx: &gpui::App) -> Person {
        let mut person = self.base.clone();
        let name = &mut person.primary_name;
        name.set_first_name(value(&self.given, cx));
        name.set_call_name(value(&self.call, cx));
        name.set_nick_name(value(&self.nick, cx));
        name.set_title(value(&self.title_field, cx));
        name.set_suffix(value(&self.suffix, cx));
        let mut surnames = name.get_surname_list().clone();
        if surnames.is_empty() {
            surnames.push(Surname::new());
        }
        let index = surnames.iter().position(Surname::get_primary).unwrap_or(0);
        surnames[index].set_surname(value(&self.surname, cx));
        surnames[index].set_prefix(value(&self.prefix, cx));
        name.set_surname_list(surnames);
        person.gender = self.gender;
        let gid = value(&self.gramps_id, cx);
        person.set_gramps_id((!gid.trim().is_empty()).then(|| gid.trim().to_owned()));
        let attributes = self
            .attributes
            .iter()
            .filter_map(|row| {
                let kind = value(&row.kind, cx);
                let val = value(&row.value, cx);
                if kind.trim().is_empty() && val.trim().is_empty() {
                    return None;
                }
                let mut attribute = row.base.clone().unwrap_or_default();
                attribute.set_type(AttributeType::from_string(kind.trim()));
                attribute.set_value(val);
                Some(attribute)
            })
            .collect();
        person.set_attribute_list(attributes);
        person
    }
}

/// Reload the notes' text, after the note editor saved one.
pub fn note_lines(db: &DbGeneric, person: &Person) -> Vec<(Handle, String)> {
    person
        .note_list()
        .iter()
        .filter_map(|h| Some((h.clone(), db.get_note_from_handle(h).ok()?.get())))
        .collect()
}

/// The person's events: handle and "Type date".
fn event_lines(db: &DbGeneric, person: &Person) -> Vec<(Handle, String)> {
    person
        .get_event_ref_list()
        .iter()
        .filter_map(|r| {
            let handle = r.r#ref.clone()?;
            let event = db.get_event_from_handle(&handle).ok()?;
            let date = saga_date::datehandler::display(
                saga_model::datebase::DateBase::get_date_object(&event),
            );
            Some((
                handle,
                format!("{} {date}", event.get_type()).trim().to_owned(),
            ))
        })
        .collect()
}

impl Render for PersonEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let genders = [
            (Person::FEMALE, gramps("female")),
            (Person::MALE, gramps("male")),
            (Person::OTHER, tr("other")),
            (Person::UNKNOWN, gramps("unknown")),
        ];
        let mut gender_row = div().flex().gap_2();
        for (gender, text) in genders {
            gender_row = gender_row.child(
                chip(format!("gender-{gender}"), text, self.gender == gender)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_gender(gender, cx))),
            );
        }
        let field = |title: String, state: &Entity<InputState>| {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(label(title))
                .child(Input::new(state))
        };
        let mut events = div().flex().flex_col().gap_1();
        for (i, (handle, line)) in self.events.iter().enumerate() {
            let handle = handle.clone();
            events = events.child(link(format!("person-event-{i}"), line.clone()).on_click(
                cx.listener(move |_, _, _, cx| cx.emit(OpenEvent(Some(handle.clone())))),
            ));
        }
        if !self.is_new() {
            events = events.child(
                link("person-event-new", tr("Add an event…"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenEvent(None)))),
            );
        }
        let mut attributes = div().flex().flex_col().gap_2();
        for row in &self.attributes {
            attributes = attributes.child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().w(px(220.)).child(Input::new(&row.kind)))
                    .child(div().flex_1().child(Input::new(&row.value))),
            );
        }
        attributes = attributes.child(
            link("person-attribute-new", tr("Add an attribute"))
                .on_click(cx.listener(|this, _, window, cx| this.add_attribute(window, cx))),
        );
        let mut notes = div().flex().flex_col().gap_2();
        for (i, (handle, note)) in self.notes.iter().enumerate() {
            let handle = handle.clone();
            notes = notes.child(
                div()
                    .id(("person-note", i))
                    .role(Role::Button)
                    .aria_label(note.clone())
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenNote(handle.clone()))))
                    .p_2()
                    .rounded_md()
                    .bg(rgb(theme::BG))
                    .text_sm()
                    .text_color(rgb(theme::INK))
                    .child(note.clone()),
            );
        }
        notes = notes.child(Textarea::new(&self.new_note));
        let header = div()
            .w(px(110.))
            .child(Input::new(&self.gramps_id))
            .into_any_element();
        let body = div()
            .flex()
            .flex_col()
            .gap_4()
            .children(error_banner(&self.error))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(field(gramps("Given name"), &self.given))
                    .child(field(gramps("Call name"), &self.call)),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .w(px(120.))
                            .child(field(gramps("Prefix"), &self.prefix)),
                    )
                    .child(field(gramps("Surname"), &self.surname)),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(field(gramps("Title"), &self.title_field))
                    .child(field(gramps("Suffix"), &self.suffix))
                    .child(field(gramps("Nickname"), &self.nick)),
            )
            .child(label(gramps("Gender")))
            .child(gender_row)
            .when(self.vitals.len() == 2, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(320.))
                                .child(self.render_vital(BIRTH, cx)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(320.))
                                .child(self.render_vital(DEATH, cx)),
                        ),
                )
            })
            .child(
                div()
                    .id("person-events")
                    .role(Role::List)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(gramps("Events")))
                    .child(events),
            )
            .child(label(gramps("Attributes")))
            .child(attributes)
            .child(
                div()
                    .font_weight(FontWeight::NORMAL)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(gramps("Notes")))
                    .child(notes),
            )
            .into_any_element();
        frame(self.title.clone(), header, body, self.is_new(), cx)
    }
}
