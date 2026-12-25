//! The state of a vital event on the page that edits a person (`crate::person_editor`): its date, its place, its sources, the people present and its notes, and the [`EventForm`] they give. A Saga addition: Gramps edits an event in a window of its own (`EditEventRef`).
//!
//! What a field holds is what is saved: a place or a source that the tree does not have is made, and the page says so under the field.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{App, AppContext, Context, Entity, Window};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use saga_calc::tool::normalizesources::{self, LinkSource};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::placebase::PlaceBase;
use saga_model::sagatype::SagaType;
use saga_usecases::person_form::{
    self, EventForm, NewCitation, NewParticipant, NoteForm, Participant, Who,
};

use crate::date_input::{DateInput, Fields};
use crate::editor::{text_input, value};
use crate::i18n::{gramps, tr};
use crate::person_editor::PersonEditor;

/// What the tree offers to the fields, read once when the page opens.
pub struct Choices {
    /// The places, with their titles.
    pub places: Vec<(Handle, String)>,
    /// The sources, with their titles.
    pub sources: Vec<(Handle, String)>,
    /// The titles of the registers, by their keys (`normalizesources::register_of`).
    pub registers: HashMap<String, String>,
    /// The people, with their names.
    pub people: Vec<(Handle, String)>,
}

impl Choices {
    pub fn new(db: &DbGeneric, people: Vec<(Handle, String)>) -> Self {
        let places = db
            .iter_places()
            .filter_map(Result::ok)
            .filter_map(|p| {
                let title = place_title(db, &p);
                Some((p.handle?, title))
            })
            .collect();
        let mut registers = HashMap::new();
        let mut sources = Vec::new();
        for source in db.iter_sources().filter_map(Result::ok) {
            if let Some(register) = normalizesources::register_of(&source) {
                registers.insert(register, source.title.clone());
            }
            if let Some(handle) = source.handle {
                sources.push((handle, source.title));
            }
        }
        Choices {
            places,
            sources,
            registers,
            people,
        }
    }
}

fn place_title(db: &DbGeneric, place: &saga_model::place::Place) -> String {
    saga_calc::display_place::displayer()
        .display(db, Some(place), None, 0)
        .unwrap_or_default()
}

/// The entry of `items` a typed text names, whatever its case.
pub fn named<'a>(items: &'a [(Handle, String)], text: &str) -> Option<&'a (Handle, String)> {
    let text = text.trim().to_lowercase();
    items.iter().find(|(_, label)| label.to_lowercase() == text)
}

/// Whether a text is one web address.
pub fn is_link(text: &str) -> bool {
    let text = text.trim();
    !text.contains(char::is_whitespace) && normalizesources::host_of(text).is_some()
}

/// A note of the page.
pub struct NoteRow {
    pub handle: Option<Handle>,
    pub original: String,
    /// Edited here; a note with links or styles is edited in the note editor.
    pub plain: bool,
    pub text: Entity<TextareaState>,
}

impl NoteRow {
    /// A row for `note`, or for a new one.
    pub fn new(
        note: Option<(Handle, Note)>,
        placeholder: String,
        window: &mut Window,
        cx: &mut Context<PersonEditor>,
    ) -> Self {
        let plain = note.as_ref().is_none_or(|(_, n)| person_form::is_plain(n));
        let (handle, original) = match note {
            Some((handle, note)) => (Some(handle), note.get()),
            None => (None, String::new()),
        };
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(placeholder)
                .rows(3)
                .default_value(original.clone())
        });
        cx.observe(&text, |_, _, cx| cx.notify()).detach();
        NoteRow {
            handle,
            original,
            plain,
            text,
        }
    }

    pub fn value(&self, cx: &App) -> String {
        self.text.read(cx).value().to_string()
    }

    /// What the row saves; `None` when it changes nothing.
    pub fn form(&self, cx: &App) -> Option<NoteForm> {
        let text = self.value(cx);
        (self.plain && text != self.original).then(|| NoteForm {
            handle: self.handle.clone(),
            text,
        })
    }
}

/// The rows of the notes of an object.
pub fn note_rows(
    db: &DbGeneric,
    notes: &[Handle],
    window: &mut Window,
    cx: &mut Context<PersonEditor>,
) -> Vec<NoteRow> {
    notes
        .iter()
        .filter_map(|h| Some((h.clone(), db.get_note_from_handle(h).ok()?)))
        .map(|note| NoteRow::new(Some(note), String::new(), window, cx))
        .collect()
}

/// A source the event has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationRow {
    pub handle: Handle,
    pub title: String,
    pub page: String,
    /// The web address of the record.
    pub link: Option<String>,
}

fn citation_row(db: &DbGeneric, handle: &Handle) -> Option<CitationRow> {
    let citation = db.get_citation_from_handle(handle).ok()?;
    let title = citation
        .get_reference_handle()
        .and_then(|h| db.get_source_from_handle(h).ok())
        .map(|s| s.title)
        .unwrap_or_default();
    let link = citation
        .note_list
        .iter()
        .filter_map(|h| db.get_note_from_handle(h).ok())
        .flat_map(|note| crate::sheet::note_links(&note))
        .next();
    Some(CitationRow {
        handle: handle.clone(),
        title,
        page: citation.page,
        link,
    })
}

/// A source to add to the event.
pub enum NewSource {
    Link { url: String, shown: LinkSource },
    Tree { handle: Handle, title: String },
    Title(String),
}

/// A new source with the field of its place in the source; a link says it by itself.
pub struct NewSourceRow {
    pub source: NewSource,
    pub page: Entity<InputState>,
}

/// Someone to add to the event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPresence {
    pub participant: NewParticipant,
    pub name: String,
    pub role_label: String,
}

/// What someone was at an event: the role, and for a new person of the tree their gender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Witness,
    Godfather,
    Godmother,
    Informant,
}

impl Presence {
    pub const ALL: [Presence; 4] = [
        Presence::Witness,
        Presence::Godfather,
        Presence::Godmother,
        Presence::Informant,
    ];

    pub fn label(self) -> String {
        match self {
            Presence::Witness => gramps("Witness"),
            Presence::Godfather => tr("Godfather"),
            Presence::Godmother => tr("Godmother"),
            Presence::Informant => gramps("Informant"),
        }
    }

    fn role(self) -> i32 {
        match self {
            Presence::Witness => EventRoleType::WITNESS,
            Presence::Godfather | Presence::Godmother => EventRoleType::GODPARENT,
            Presence::Informant => EventRoleType::INFORMANT,
        }
    }

    fn gender(self) -> i64 {
        match self {
            Presence::Godfather => Person::MALE,
            Presence::Godmother => Person::FEMALE,
            _ => Person::UNKNOWN,
        }
    }
}

/// What the page knows of a death.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathState {
    Dead,
    /// Dead, at an unknown date.
    Undated,
    /// No death known: a death of the tree is removed.
    NotKnown,
}

/// The light of a block, in the list of the sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Empty,
    Unsourced,
    Sourced,
}

/// A vital event of the page.
pub struct EventBlock {
    /// What its elements are named after.
    pub key: &'static str,
    pub types: &'static [i32],
    pub base: Event,
    pub open: bool,
    pub date: Entity<DateInput>,
    /// The date as it was loaded: an untouched date is saved as it is.
    date_before: Fields,
    pub place: Entity<InputState>,
    place_before: String,
    /// The place chosen in the list, with its title: two places may have the same.
    pub chosen: Option<(Handle, String)>,
    pub citations: Vec<CitationRow>,
    pub new_sources: Vec<NewSourceRow>,
    pub source: Entity<InputState>,
    /// The source field shows although the event has a source.
    pub more_source: bool,
    pub images: Vec<PathBuf>,
    pub participants: Vec<Participant>,
    pub removed: Vec<Handle>,
    pub added: Vec<NewPresence>,
    pub who: Entity<InputState>,
    pub presence: Presence,
    pub show_people: bool,
    pub notes: Vec<NoteRow>,
    /// For the death only.
    pub death: Option<DeathState>,
}

impl EventBlock {
    pub fn new(
        db: &DbGeneric,
        person: &Person,
        key: &'static str,
        types: &'static [i32],
        window: &mut Window,
        cx: &mut Context<PersonEditor>,
    ) -> Self {
        let base = person_form::find_event(db, person, types).unwrap_or_else(|| {
            let mut event = Event::new();
            event.set_type(EventType::from_value(types[0]));
            event
        });
        let date = cx.new(|cx| DateInput::new(base.get_date_object(), key, window, cx));
        cx.observe(&date, |_, _, cx| cx.notify()).detach();
        let source = text_input(
            window,
            cx,
            "",
            tr("Paste the link of the record, or search a source"),
        );
        cx.subscribe_in(
            &source,
            window,
            move |this: &mut PersonEditor, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.take_link(key, window, cx);
                }
            },
        )
        .detach();
        let is_death = types == person_form::DEATH_TYPES;
        let mut block = EventBlock {
            key,
            types,
            open: false,
            date_before: date.read(cx).fields(cx),
            date,
            place: text_input(window, cx, "", tr("Start typing the name of the place")),
            place_before: String::new(),
            chosen: None,
            citations: Vec::new(),
            new_sources: Vec::new(),
            source,
            more_source: false,
            images: Vec::new(),
            participants: Vec::new(),
            removed: Vec::new(),
            added: Vec::new(),
            who: text_input(window, cx, "", tr("Someone of the tree, or someone new")),
            presence: if types == person_form::BAPTISM_TYPES {
                Presence::Godfather
            } else {
                Presence::Witness
            },
            show_people: false,
            notes: Vec::new(),
            death: is_death.then_some(DeathState::NotKnown),
            base,
        };
        block.load(db, person, window, cx);
        // What is known shows at once; a baptism or a burial, less often edited, on demand.
        block.open = block.is_known()
            && (types == person_form::BIRTH_TYPES || types == person_form::DEATH_TYPES);
        block
    }

    /// Show the event `base` in the fields.
    fn load(
        &mut self,
        db: &DbGeneric,
        person: &Person,
        window: &mut Window,
        cx: &mut Context<PersonEditor>,
    ) {
        let date = self.base.get_date_object().clone();
        self.date.update(cx, |d, cx| d.set_date(&date, window, cx));
        self.date_before = self.date.read(cx).fields(cx);
        self.load_place(db, window, cx);
        self.load_lists(db, person);
        self.notes = note_rows(db, &self.base.note_list, window, cx);
        if self.death.is_some() {
            self.death = Some(match (self.is_known(), date.is_empty()) {
                (false, _) => DeathState::NotKnown,
                (true, true) => DeathState::Undated,
                (true, false) => DeathState::Dead,
            });
        }
    }

    fn load_place(&mut self, db: &DbGeneric, window: &mut Window, cx: &mut Context<PersonEditor>) {
        let handle = self.base.get_place_handle().clone();
        self.chosen = db
            .get_place_from_handle(&handle)
            .ok()
            .map(|place| (handle, place_title(db, &place)));
        self.place_before = self
            .chosen
            .as_ref()
            .map(|(_, title)| title.clone())
            .unwrap_or_default();
        let title = self.place_before.clone();
        self.place
            .update(cx, |s, cx| s.set_value(title, window, cx));
    }

    fn load_lists(&mut self, db: &DbGeneric, person: &Person) {
        self.citations = self
            .base
            .get_citation_list()
            .iter()
            .filter_map(|h| citation_row(db, h))
            .collect();
        self.participants = match (&self.base.handle, &person.handle) {
            (Some(event), Some(person)) => person_form::participants(db, event, person),
            _ => Vec::new(),
        };
    }

    /// The event editor saved this event, or it was deleted: take what the tree has now, but keep the date and the place typed here.
    pub fn refresh(
        &mut self,
        db: &DbGeneric,
        person: &Person,
        window: &mut Window,
        cx: &mut Context<PersonEditor>,
    ) {
        let found = person_form::find_event(db, person, self.types);
        if found.as_ref() == Some(&self.base) {
            return;
        }
        let Some(event) = found else {
            if self.is_known() {
                self.base = Event::new();
                self.base.set_type(EventType::from_value(self.types[0]));
                self.load(db, person, window, cx);
            }
            return;
        };
        let date_typed = self.date.read(cx).fields(cx) != self.date_before;
        let place_typed = value(&self.place, cx) != self.place_before;
        let new = !self.is_known();
        self.base = event;
        if !date_typed {
            let date = self.base.get_date_object().clone();
            self.date.update(cx, |d, cx| d.set_date(&date, window, cx));
            self.date_before = self.date.read(cx).fields(cx);
        }
        if !place_typed {
            self.load_place(db, window, cx);
        }
        self.load_lists(db, person);
        if new {
            self.open = true;
            if self.death.is_some() {
                self.death = Some(DeathState::Dead);
            }
        }
    }

    /// Whether the tree has the event.
    pub fn is_known(&self) -> bool {
        self.base.handle.is_some()
    }

    pub fn title(&self) -> String {
        self.base.get_type().to_string()
    }

    /// Whether a field holds something.
    fn is_filled(&self, cx: &App) -> bool {
        !self.date.read(cx).fields(cx).is_empty()
            || !value(&self.place, cx).trim().is_empty()
            || !value(&self.source, cx).trim().is_empty()
            || !self.new_sources.is_empty()
            || !self.images.is_empty()
            || !self.added.is_empty()
            || self.notes.iter().any(|n| !n.value(cx).trim().is_empty())
    }

    /// Unfold the block, or fold it. A new death unfolded says that the person died; folded without anything in it, it says nothing again.
    pub fn set_open(&mut self, open: bool, cx: &App) {
        self.open = open;
        if self.death.is_none() || self.is_known() {
            return;
        }
        if open && self.death == Some(DeathState::NotKnown) {
            self.death = Some(DeathState::Dead);
        } else if !open && self.death == Some(DeathState::Dead) && !self.is_filled(cx) {
            self.death = Some(DeathState::NotKnown);
        }
    }

    /// Whether there is an event once saved.
    fn stays(&self, cx: &App) -> bool {
        match self.death {
            Some(DeathState::NotKnown) => false,
            Some(_) => true,
            None => self.is_known() || self.is_filled(cx),
        }
    }

    pub fn light(&self, cx: &App) -> Light {
        if !self.stays(cx) {
            Light::Empty
        } else if self.citations.is_empty()
            && self.new_sources.is_empty()
            && value(&self.source, cx).trim().is_empty()
        {
            Light::Unsourced
        } else {
            Light::Sourced
        }
    }

    /// The line beside the title of a folded block.
    pub fn summary(&self, cx: &App) -> String {
        if !self.stays(cx) {
            return tr("nothing noted");
        }
        let date = match self.death {
            Some(DeathState::Undated) => String::new(),
            _ => crate::date_input::written(&self.date.read(cx).date(cx)),
        };
        let place = value(&self.place, cx);
        let parts: Vec<&str> = [date.trim(), place.split(',').next().unwrap_or_default()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        if parts.is_empty() {
            tr("without date or place")
        } else {
            parts.join(", ")
        }
    }

    /// The place the field names: one of the tree, a new one, or none.
    pub fn place_choice(&self, choices: &Choices, cx: &App) -> (Option<Handle>, Option<String>) {
        let text = value(&self.place, cx).trim().to_owned();
        if text.is_empty() {
            return (None, None);
        }
        if let Some((handle, title)) = &self.chosen
            && title.trim() == text
        {
            return (Some(handle.clone()), None);
        }
        match named(&choices.places, &text) {
            Some((handle, _)) => (Some(handle.clone()), None),
            None => (None, Some(text)),
        }
    }

    /// What the source field names.
    pub fn typed_source(&self, choices: &Choices, cx: &App) -> Option<NewSource> {
        source_named(&value(&self.source, cx), choices)
    }

    /// What the block saves; `None` when there is no event.
    pub fn form(&self, choices: &Choices, cx: &App) -> Option<EventForm> {
        if !self.stays(cx) {
            return self.is_known().then(|| EventForm {
                event: self.base.clone(),
                remove: true,
                ..Default::default()
            });
        }
        let mut event = self.base.clone();
        let fields = self.date.read(cx).fields(cx);
        if self.death == Some(DeathState::Undated) {
            if !event.get_date_object().is_empty() {
                event.set_date_object(Default::default());
            }
        } else if fields != self.date_before {
            event.set_date_object(self.date.read(cx).date(cx));
        }
        let mut new_place = None;
        let other = self
            .chosen
            .as_ref()
            .is_some_and(|(handle, _)| handle != self.base.get_place_handle());
        if other || value(&self.place, cx) != self.place_before {
            let (handle, new) = self.place_choice(choices, cx);
            event.set_place_handle(handle.unwrap_or_default());
            new_place = new;
        }
        event.set_citation_list(self.citations.iter().map(|c| c.handle.clone()).collect());
        let citation = |source: &NewSource, page: String| match source {
            NewSource::Link { url, .. } => NewCitation::Link(url.clone()),
            NewSource::Tree { handle, .. } => NewCitation::Source {
                handle: handle.clone(),
                page,
            },
            NewSource::Title(title) => NewCitation::Title {
                title: title.clone(),
                page,
            },
        };
        let mut citations: Vec<NewCitation> = self
            .new_sources
            .iter()
            .map(|row| citation(&row.source, value(&row.page, cx).trim().to_owned()))
            .collect();
        citations.extend(
            self.typed_source(choices, cx)
                .map(|source| citation(&source, String::new())),
        );
        Some(EventForm {
            event,
            new_place,
            citations,
            images: self.images.clone(),
            notes: self.notes.iter().filter_map(|n| n.form(cx)).collect(),
            participants: self.added.iter().map(|p| p.participant.clone()).collect(),
            removed_participants: self.removed.clone(),
            remove: false,
        })
    }

    /// Add someone to the event, with the role chosen.
    pub fn add_presence(&mut self, who: Who, name: String) {
        let who = match who {
            Who::New { given, surname, .. } => Who::New {
                given,
                surname,
                gender: self.presence.gender(),
            },
            who => who,
        };
        // Someone taken off by mistake comes back as they were.
        if let Who::Tree(handle) = &who {
            if self.participants.iter().any(|p| p.handle == *handle) {
                self.removed.retain(|h| h != handle);
                return;
            }
            if self.added.iter().any(|p| p.participant.who == who) {
                return;
            }
        }
        self.added.push(NewPresence {
            participant: NewParticipant {
                who,
                role: self.presence.role(),
            },
            name,
            role_label: self.presence.label(),
        });
    }
}

/// The source a text names: the record of a link, a source of the tree by its title, or a new one.
pub fn source_named(text: &str, choices: &Choices) -> Option<NewSource> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if is_link(text) {
        let shown = normalizesources::link_source(text, &crate::tools::normalize_wording())?;
        return Some(NewSource::Link {
            url: text.to_owned(),
            shown,
        });
    }
    Some(match named(&choices.sources, text) {
        Some((handle, title)) => NewSource::Tree {
            handle: handle.clone(),
            title: title.clone(),
        },
        None => NewSource::Title(text.to_owned()),
    })
}
