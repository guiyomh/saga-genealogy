//! The page that edits a person, in place of their sheet: what Gramps' `EditPerson` (gramps/gui/editors/editperson.py) edits on its main page and in its tabs of names, events, attributes and notes, with the birth, the baptism, the death and the burial written on the page itself (`crate::records::event_block`). The user's design of 2026-12-25, after the form of Geneanet (`port/notes.md`, M9). Everything is saved in one transaction (`saga_usecases::person_form`).
//!
//! The marriage and the other events are edited from the sheet. The ID is kept and not shown.
//!
//! The given name guesses the gender when the field is left (`_given_focus_out_event`), for a new person of unknown gender only (`should_guess_gender`).
//!
//! The drawing is in `crate::person::person_editor_view`.

use gpui::{App, AppContext, Context, Entity, EventEmitter, FocusHandle, ScrollHandle, Window};
use gpui_component::input::{InputEvent, InputState};
use saga_db::generic::DbGeneric;
use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::{Attribute, AttributeRoot};
use saga_model::attrtype::AttributeType;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::genderstats::GenderStats;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::notebase::NoteBase;
use saga_model::person::{Gender, Person};
use saga_model::placebase::PlaceBase;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::edit;
use saga_usecases::event_form::EventForm;
use saga_usecases::person_form::{self, PersonForm};

use crate::i18n::{gramps, tr};
use crate::media::thumbnails::Thumbnails;
use crate::open_tree::OpenTree;
use crate::person::name_form::{kind_of, type_says_something};
use crate::person::portrait::view::PortraitBox;
use crate::records::editor::frame::EditorEvent;
use crate::records::event_block::{
    AddBlockImages, Choices, DeathState, EventBlock, EventPage, OpenEvent, OpenNote, blank_event,
};
use crate::records::event_sources::forget_media;
use crate::records::form_page::{Entry, FormPage};
use crate::records::note_rows::{NoteRow, note_rows, refresh_notes};
use crate::ui::date_input::{DateInput, Fields};
use crate::ui::form::{text_input, value};

/// One row of the attributes.
pub(crate) struct AttributeRow {
    /// The attribute as it was, for its privacy, citations and notes; `None` for a new row.
    base: Option<Attribute>,
    pub(crate) kind: Entity<InputState>,
    pub(crate) value: Entity<InputState>,
}

/// An alternate name: "Other name".
pub(crate) struct NameRow {
    base: Option<Name>,
    pub(crate) given: Entity<InputState>,
    pub(crate) surname: Entity<InputState>,
}

/// An occupation: an event whose description is the trade.
pub(crate) struct OccupationRow {
    pub(crate) base: Event,
    pub(crate) text: Entity<InputState>,
    /// Its event is to be deleted when the page is saved.
    pub(crate) remove: bool,
}

/// The blocks, in the order of the page.
pub const BIRTH: usize = 0;
pub const BAPTISM: usize = 1;
pub const DEATH: usize = 2;
pub const BURIAL: usize = 3;

/// The parts of the page, as the children of what scrolls: the civil status, the blocks from [`BIRTH`] on, the notes, the attributes and the visibility.
pub const SECTION_NOTES: usize = 5;
pub const SECTION_ATTRIBUTES: usize = 6;

/// The part of a block.
pub fn section_of(block: usize) -> usize {
    block + 1
}

/// The block that shows an event of a person, if any.
pub fn block_of(db: &DbGeneric, person: &Person, event: &str) -> Option<usize> {
    KINDS.iter().position(|(_, types)| {
        person_form::find_event(db, person, types)
            .is_some_and(|found| found.handle.as_deref() == Some(event))
    })
}

const KINDS: [(&str, &[i32]); 4] = [
    ("birth", person_form::BIRTH_TYPES),
    ("baptism", person_form::BAPTISM_TYPES),
    ("death", person_form::DEATH_TYPES),
    ("burial", person_form::BURIAL_TYPES),
];

/// The person editor.
pub struct PersonEditor {
    pub(crate) base: Person,
    pub(crate) given: Entity<InputState>,
    pub(crate) surname: Entity<InputState>,
    pub(crate) prefix: Entity<InputState>,
    pub(crate) call: Entity<InputState>,
    pub(crate) nick: Entity<InputState>,
    pub(crate) title_field: Entity<InputState>,
    pub(crate) suffix: Entity<InputState>,
    /// The type of the person's own name, as `crate::person::name_form` shows it, and its date.
    pub(crate) name_kind: Option<i32>,
    pub(crate) name_custom: Entity<InputState>,
    pub(crate) name_date: Entity<DateInput>,
    /// The type and the date the page opened with: a page saved without touching them leaves the name's as they are.
    name_before: ((Option<i32>, String), Fields),
    pub(crate) names: Vec<NameRow>,
    /// The less common names show: at first, when the person has one.
    pub(crate) more_names: bool,
    pub(crate) occupations: Vec<OccupationRow>,
    pub gender: Gender,
    pub private: bool,
    should_guess_gender: bool,
    /// The person is new (`added`): not in the tree yet.
    added: bool,
    /// The tree's first-name statistics, for the guess; `None` once the guess no longer applies.
    stats: Option<GenderStats>,
    pub blocks: Vec<EventBlock>,
    pub portrait: Entity<PortraitBox>,
    pub(crate) choices: Choices,
    pub(crate) attributes: Vec<AttributeRow>,
    pub(crate) notes: Vec<NoteRow>,
    pub(crate) title: String,
    pub(crate) error: Option<(String, String)>,
    /// What the link before the bar says: where it goes back.
    pub back: String,
    /// Whether "Save and add another" is offered.
    pub another: bool,
    pub scroll: ScrollHandle,
    pub(crate) focus: FocusHandle,
    /// What the page showed when it opened, to say whether something changed.
    opened: String,
}

impl EventEmitter<EditorEvent> for PersonEditor {}
impl EventEmitter<OpenEvent> for PersonEditor {}
impl EventEmitter<AddBlockImages> for PersonEditor {}
impl EventEmitter<OpenNote> for PersonEditor {}

impl FormPage for PersonEditor {
    const ID: &'static str = "person";

    fn title(&self) -> String {
        self.title.clone()
    }
    fn error(&self) -> Option<&(String, String)> {
        self.error.as_ref()
    }
    fn is_private(&self) -> bool {
        self.private
    }
    fn set_private(&mut self, private: bool, cx: &mut Context<Self>) {
        self.private = private;
        cx.notify();
    }
    fn back_label(&self) -> String {
        self.back.clone()
    }
    fn is_changed(&self, cx: &App) -> bool {
        self.opened != self.state(cx)
    }
    fn adds_another(&self) -> bool {
        self.another
    }
    fn focus(&self) -> &FocusHandle {
        &self.focus
    }
    fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }
    fn go_to(&mut self, section: usize, cx: &mut Context<Self>) {
        if let Some(block) = section.checked_sub(1).filter(|b| *b < self.blocks.len()) {
            self.set_open(block, true, cx);
        }
        self.scroll.scroll_to_top_of_item(section);
        cx.notify();
    }
    fn entries(&self, cx: &App) -> Vec<Entry> {
        let mut entries = vec![Entry::new(0, tr("Civil status"))];
        entries.extend(self.blocks.iter().enumerate().map(|(i, block)| Entry {
            section: section_of(i),
            title: block.title(),
            light: Some(block.light(cx)),
        }));
        entries.push(Entry::new(SECTION_NOTES, gramps("Notes")));
        entries.push(Entry::new(SECTION_ATTRIBUTES, gramps("Attributes")));
        entries
    }
}

impl EventPage for PersonEditor {
    fn blocks(&self) -> &[EventBlock] {
        &self.blocks
    }
    fn blocks_mut(&mut self) -> &mut [EventBlock] {
        &mut self.blocks
    }
    fn choices(&self) -> &Choices {
        &self.choices
    }
    fn has_event(&self, person: &Handle) -> bool {
        self.base.handle.as_ref() == Some(person)
    }
    /// The death has its own way: "No known death".
    fn can_delete(&self, block: usize) -> bool {
        block != DEATH && self.blocks[block].is_known()
    }
}

fn primary_surname(name: &Name) -> Surname {
    name.get_surname_list()
        .iter()
        .find(|s| s.get_primary())
        .or_else(|| name.get_surname_list().first())
        .cloned()
        .unwrap_or_default()
}

/// Write the primary surname of a name.
fn set_primary_surname(name: &mut Name, write: impl FnOnce(&mut Surname)) {
    let mut surnames = name.get_surname_list().clone();
    if surnames.is_empty() {
        surnames.push(Surname::new());
    }
    let index = surnames.iter().position(Surname::get_primary).unwrap_or(0);
    write(&mut surnames[index]);
    name.set_surname_list(surnames);
}

impl PersonEditor {
    /// An editor of `person`, of the tree or new. `people` are the tree's, with their names.
    pub fn new(
        db: &DbGeneric,
        mut person: Person,
        people: Vec<(Handle, String)>,
        title: String,
        pictures: (OpenTree, Thumbnails),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // `_local_init`: a new person gets its handle now.
        let added = person.handle.is_none();
        if added {
            person.handle = Some(saga_db::id::create_id());
        }
        let name = person.primary_name.clone();
        let primary = primary_surname(&name);
        let given = text_input(window, cx, name.get_first_name(), gramps("Given name"));
        cx.subscribe(&given, |this: &mut Self, state, event: &InputEvent, cx| {
            if let InputEvent::Blur = event {
                this.given_left(state.read(cx).value().as_ref(), cx);
            }
        })
        .detach();
        let names: Vec<NameRow> = person
            .alternate_names
            .iter()
            .map(|n| NameRow {
                base: Some(n.clone()),
                given: text_input(window, cx, n.get_first_name(), gramps("Given name")),
                surname: text_input(
                    window,
                    cx,
                    primary_surname(n).get_surname(),
                    gramps("Surname"),
                ),
            })
            .collect();
        let (name_kind, custom) = kind_of(&name);
        let name_date = cx.new(|cx| DateInput::new(&name.date, "person-name-date", window, cx));
        cx.observe(&name_date, |_, _, cx| cx.notify()).detach();
        let more_names = !names.is_empty()
            || !name.date.is_empty()
            || type_says_something(&name)
            || [
                primary.get_prefix(),
                name.get_nick_name(),
                name.get_title(),
                name.get_suffix(),
            ]
            .iter()
            .any(|s| !s.is_empty());
        let attributes = person
            .get_attribute_list()
            .iter()
            .map(|a| AttributeRow {
                base: Some(a.clone()),
                kind: text_input(window, cx, &a.get_type().to_string(), attribute_hint()),
                value: text_input(window, cx, a.get_value(), gramps("Value")),
            })
            .collect();
        let mut blocks: Vec<EventBlock> = KINDS
            .iter()
            .map(|(key, types)| {
                let base = person_form::find_event(db, &person, types)
                    .unwrap_or_else(|| blank_event(types[0]));
                let owner = person.handle.as_ref();
                EventBlock::new(db, base, owner, format!("person-{key}"), types, window, cx)
            })
            .collect();
        blocks[BIRTH].open |= added;
        let notes = note_rows(db, person.note_list(), window, cx);
        let focus = cx.focus_handle();
        let portrait = cx.new(|cx| PortraitBox::new(db, &person, pictures, window, cx));
        // What it frames is over the page, and its photo is part of what the page changes.
        cx.observe(&portrait, |_, _, cx| cx.notify()).detach();
        let mut editor = PersonEditor {
            portrait,
            choices: Choices::new(db, people),
            surname: text_input(window, cx, primary.get_surname(), gramps("Surname")),
            prefix: text_input(window, cx, primary.get_prefix(), tr("de, van…")),
            call: text_input(window, cx, name.get_call_name(), gramps("Call name")),
            nick: text_input(window, cx, name.get_nick_name(), gramps("Nickname")),
            title_field: text_input(window, cx, name.get_title(), gramps("Title")),
            suffix: text_input(window, cx, name.get_suffix(), gramps("Suffix")),
            name_before: ((name_kind, custom.clone()), name_date.read(cx).fields(cx)),
            name_kind,
            name_custom: text_input(window, cx, &custom, gramps("Type")),
            name_date,
            given,
            names,
            more_names,
            occupations: Vec::new(),
            gender: person.gender,
            private: person.private,
            should_guess_gender: edit::should_guess_gender(&person),
            stats: edit::should_guess_gender(&person).then(|| db.gender_stats.clone()),
            blocks,
            attributes,
            notes,
            title,
            error: None,
            back: tr("‹ Back"),
            another: added,
            scroll: ScrollHandle::new(),
            focus,
            opened: String::new(),
            base: person,
            added,
        };
        for event in person_form::events_of(db, &editor.base, &[EventType::OCCUPATION]) {
            editor.push_occupation(event, window, cx);
        }
        if editor.occupations.is_empty() {
            editor.add_occupation(window, cx);
        }
        if editor.notes.is_empty() {
            editor.add_note(window, cx);
        }
        editor.opened = editor.state(cx);
        editor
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

    /// What the page would save, as text to compare.
    pub fn state(&self, cx: &App) -> String {
        let typed: Vec<String> = self.blocks.iter().map(|b| value(&b.who, cx)).collect();
        format!("{:?} {typed:?}", self.form(cx))
    }

    /// Say whether the person is dead.
    pub fn set_death(&mut self, state: DeathState, cx: &mut Context<Self>) {
        self.blocks[DEATH].death = Some(state);
        cx.notify();
    }

    /// Add a note to the person.
    pub(crate) fn add_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hint = tr("What you know, what is left to look for");
        self.notes.push(NoteRow::new(None, hint, window, cx));
        cx.notify();
    }

    /// The refusal of the last save.
    pub fn set_error(&mut self, title: String, text: String, cx: &mut Context<Self>) {
        self.error = Some((title, text));
        cx.notify();
    }

    /// Set the gender.
    pub fn set_gender(&mut self, gender: Gender, cx: &mut Context<Self>) {
        self.gender = gender;
        self.should_guess_gender = false;
        cx.notify();
    }

    /// Write a field, as typing would: `given`, `surname`, `prefix`, `call`, `nick`, `title`, `suffix`, `name-kind` (a type of one's own), `occupation` (the first one).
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
            "name-kind" => &self.name_custom,
            "prefix" => &self.prefix,
            "call" => &self.call,
            "nick" => &self.nick,
            "title" => &self.title_field,
            "suffix" => &self.suffix,
            _ => &self.occupations[0].text,
        };
        state.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        cx.notify();
    }

    fn push_occupation(&mut self, base: Event, window: &mut Window, cx: &mut Context<Self>) {
        let text = text_input(window, cx, base.get_description(), tr("Occupation"));
        self.occupations.push(OccupationRow {
            base,
            text,
            remove: false,
        });
    }

    /// Add an empty occupation.
    pub fn add_occupation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut event = Event::new();
        event.set_type(EventType::from_value(EventType::OCCUPATION));
        self.push_occupation(event, window, cx);
        cx.notify();
    }

    /// Take an occupation off: at once when it is new, else when the page is saved, with all that its event holds.
    pub fn remove_occupation(&mut self, row: usize, cx: &mut Context<Self>) {
        if self.occupations[row].base.handle.is_some() {
            self.occupations[row].remove = true;
        } else {
            self.occupations.remove(row);
        }
        cx.notify();
    }

    /// Keep an occupation that was to be deleted.
    pub fn keep_occupation(&mut self, row: usize, cx: &mut Context<Self>) {
        self.occupations[row].remove = false;
        cx.notify();
    }

    /// Choose the type of the person's own name among the offered ones, or the custom one (`None`).
    pub fn set_name_kind(&mut self, kind: Option<i32>, cx: &mut Context<Self>) {
        self.name_kind = kind;
        cx.notify();
    }

    /// The date of the person's own name.
    pub fn name_date(&self) -> &Entity<DateInput> {
        &self.name_date
    }

    /// Write an alternate name, as typing would.
    pub fn set_name(
        &mut self,
        row: usize,
        given: &str,
        surname: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (state, text) in [
            (&self.names[row].given, given),
            (&self.names[row].surname, surname),
        ] {
            state.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
        cx.notify();
    }

    /// Take an alternate name off.
    pub fn remove_name(&mut self, row: usize, cx: &mut Context<Self>) {
        self.names.remove(row);
        cx.notify();
    }

    /// Add an empty alternate name.
    pub fn add_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.names.push(NameRow {
            base: None,
            given: text_input(window, cx, "", gramps("Given name")),
            surname: text_input(window, cx, "", gramps("Surname")),
        });
        cx.notify();
    }

    /// Add an empty attribute row.
    pub fn add_attribute(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.attributes.push(AttributeRow {
            base: None,
            kind: text_input(window, cx, "", attribute_hint()),
            value: text_input(window, cx, "", gramps("Value")),
        });
        cx.notify();
    }

    /// Write an attribute's type and value, as typing would.
    pub fn set_attribute(
        &mut self,
        row: usize,
        kind: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (state, text) in [
            (&self.attributes[row].kind, kind),
            (&self.attributes[row].value, text),
        ] {
            state.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
        cx.notify();
    }

    /// Take an attribute off.
    pub fn remove_attribute(&mut self, row: usize, cx: &mut Context<Self>) {
        self.attributes.remove(row);
        cx.notify();
    }

    /// Write the text of the person's last note, the empty one of a person without notes.
    pub fn set_new_note(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(note) = self.notes.last() {
            note.text
                .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
    }

    /// Reload the person's events from the tree, after the event editor saved one or it was deleted: the references and the birth and death indexes the save changed. What was typed here stays.
    pub fn refresh_events(&mut self, db: &DbGeneric, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.is_changed(cx);
        if let Some(handle) = &self.base.handle
            && let Ok(person) = db.get_person_from_handle(handle)
        {
            self.base
                .set_event_ref_list(person.get_event_ref_list().clone());
            self.base.birth_ref_index = person.birth_ref_index;
            self.base.death_ref_index = person.death_ref_index;
        }
        for block in &mut self.blocks {
            let found = person_form::find_event(db, &self.base, block.types);
            block.refresh(db, found, window, cx);
        }
        if !changed {
            self.opened = self.state(cx);
        }
        cx.notify();
    }

    /// Reload the notes the note editor saved: those that were not changed here.
    pub fn refresh_notes(&mut self, db: &DbGeneric, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.is_changed(cx);
        let rows = self
            .blocks
            .iter_mut()
            .flat_map(|b| b.notes.iter_mut())
            .chain(self.notes.iter_mut());
        refresh_notes(rows, db, window, cx);
        if !changed {
            self.opened = self.state(cx);
        }
        cx.notify();
    }

    /// A media object was deleted from the tree: saving must not refer to it again.
    pub(crate) fn forget_media(&mut self, media: &str, cx: &mut Context<Self>) {
        let changed = self.is_changed(cx);
        self.portrait
            .update(cx, |portrait, cx| portrait.forget_media(media, cx));
        forget_media(&mut self.base.media_list, media);
        for block in &mut self.blocks {
            block.forget_media(media);
        }
        for row in &mut self.occupations {
            forget_media(&mut row.base.media_list, media);
        }
        if !changed {
            self.opened = self.state(cx);
        }
    }

    /// The media the person has now in the tree: a file added on their sheet while the page waited stays.
    pub(crate) fn refresh_media(&mut self, db: &DbGeneric) {
        let handle = self.base.handle.as_deref();
        if let Some(stored) = handle.and_then(|h| db.get_person_from_handle(h).ok()) {
            self.base.media_list = stored.media_list;
        }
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

    /// The person as the editor shows it, without its events and new notes.
    pub fn person(&self, cx: &App) -> Person {
        let mut person = self.base.clone();
        let name = &mut person.primary_name;
        name.set_first_name(value(&self.given, cx));
        name.set_call_name(value(&self.call, cx));
        name.set_nick_name(value(&self.nick, cx));
        name.set_title(value(&self.title_field, cx));
        name.set_suffix(value(&self.suffix, cx));
        set_primary_surname(name, |surname| {
            surname.set_surname(value(&self.surname, cx));
            surname.set_prefix(value(&self.prefix, cx));
        });
        let kind = (self.name_kind, value(&self.name_custom, cx));
        if kind != self.name_before.0 {
            match kind {
                (Some(code), _) => name.set_type(NameType::from_value(code)),
                // "Other" without a word says nothing.
                (None, custom) if custom.trim().is_empty() => {}
                (None, custom) => name.set_type(NameType::from_string(custom.trim())),
            }
        }
        let date = self.name_date.read(cx);
        if date.fields(cx) != self.name_before.1 {
            name.date = date.date(cx);
        }
        person.alternate_names = self
            .names
            .iter()
            .filter_map(|row| {
                let given = value(&row.given, cx);
                let surname = value(&row.surname, cx);
                if given.trim().is_empty() && surname.trim().is_empty() {
                    return None;
                }
                let mut name = row.base.clone().unwrap_or_else(edit::other_name);
                name.set_first_name(given);
                if primary_surname(&name).get_surname() != surname {
                    set_primary_surname(&mut name, |s| s.set_surname(surname));
                }
                Some(name)
            })
            .collect();
        person.gender = self.gender;
        person.private = self.private;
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
                if attribute.get_type().to_string() != kind {
                    attribute.set_type(AttributeType::from_string(kind.trim()));
                }
                attribute.set_value(val);
                Some(attribute)
            })
            .collect();
        person.set_attribute_list(attributes);
        person
    }

    /// The occupations that change. One emptied goes, unless its event says something else.
    fn occupation_forms(&self, cx: &App) -> Vec<EventForm> {
        self.occupations
            .iter()
            .filter_map(|row| {
                if row.remove {
                    return Some(EventForm {
                        event: row.base.clone(),
                        remove: true,
                        ..Default::default()
                    });
                }
                let text = value(&row.text, cx).trim().to_owned();
                if text == row.base.get_description().trim() {
                    return None;
                }
                let bare = row.base.get_date_object().is_empty()
                    && row.base.get_place_handle().is_empty()
                    && row.base.citation_list.is_empty()
                    && row.base.note_list.is_empty()
                    && row.base.media_list.is_empty()
                    && row.base.attribute_list.is_empty();
                let mut event = row.base.clone();
                let remove = text.is_empty() && bare;
                event.set_description(text);
                Some(EventForm {
                    event,
                    remove,
                    ..Default::default()
                })
            })
            .collect()
    }

    /// Everything the page saves.
    pub fn form(&self, cx: &App) -> PersonForm {
        let mut events: Vec<EventForm> = self
            .blocks
            .iter()
            .filter_map(|b| b.form(&self.choices, cx))
            .collect();
        events.extend(self.occupation_forms(cx));
        PersonForm {
            person: self.person(cx),
            events,
            notes: self.notes.iter().filter_map(|n| n.form(cx)).collect(),
            portrait: self.portrait.read(cx).change(),
            wording: crate::tools::model::sources::normalize_wording(),
        }
    }
}

fn attribute_hint() -> String {
    tr("Type: height, religion…")
}
