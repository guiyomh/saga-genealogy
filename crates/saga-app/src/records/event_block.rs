//! The state of an event on a page that edits a person (`crate::person::person_editor`) or a union (`crate::family::family_editor`): its date, its place, its sources, the people present and its notes, and the [`EventForm`] they give. A Saga addition: Gramps edits an event in a window of its own (`EditEventRef`).
//!
//! What a field holds is what is saved: a place or a source that the tree does not have is made, and the page says so under the field.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{AnyElement, App, AppContext, Context, Entity, EventEmitter, SharedString, Window};
use gpui_component::input::{InputEvent, InputState};
use saga_calc::tool::normalizesources::{self, LinkSource};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::person::{Gender, Person};
use saga_model::placebase::PlaceBase;
use saga_model::sagatype::SagaType;
use saga_usecases::event_form::{self, EventForm, NewCitation, NewParticipant, Participant, Who};
use saga_usecases::media::RecordFile;
use saga_usecases::person_form;

use crate::i18n::{gramps, tr};
use crate::records::event_sources::{
    CitationRow, MediaOff, MediaRow, citation_row, forget_media, media_rows,
};
use crate::records::note_rows::{NoteRow, note_rows};
use crate::ui::date_input::{DateInput, Fields};
use crate::ui::form::{text_input, value};

/// A page asks to open the event editor on one of its events, or on a new one: every field of an event is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenEvent(pub Option<Handle>);

/// A page asks to open one of its notes in the note editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenNote(pub Handle);

/// A page asks for the files chosen as images of one of its events: they may have to be sent to another computer first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddBlockImages {
    /// The key of the block.
    pub block: SharedString,
    pub files: Vec<PathBuf>,
}

/// A page with event blocks: it draws them with `crate::records::form_page`.
pub trait EventPage:
    Sized + EventEmitter<OpenEvent> + EventEmitter<OpenNote> + EventEmitter<AddBlockImages> + 'static
{
    fn blocks(&self) -> &[EventBlock];
    fn blocks_mut(&mut self) -> &mut [EventBlock];
    fn block_mut(&mut self, key: &str) -> Option<&mut EventBlock> {
        self.blocks_mut().iter_mut().find(|b| *b.key == *key)
    }
    fn choices(&self) -> &Choices;
    /// The type of the event of a block, as the page shows it now.
    fn type_of(&self, block: &EventBlock, cx: &App) -> EventType {
        block.event_type(cx)
    }
    /// Whether someone cannot be added to the people present: they have the event already.
    fn has_event(&self, person: &Handle) -> bool;
    /// Whether the event can be that of other people too, with the primary role: not a birth, nor an event of a union, which is of both spouses already.
    fn can_concern_others(&self) -> bool {
        false
    }
    /// The first line of a block: its type, where it can be chosen.
    fn type_line(&self, _block: usize, _cx: &mut Context<Self>) -> Option<AnyElement> {
        None
    }
    /// Whether a source of the event opens in the citation editor from here.
    fn can_open_citation(&self) -> bool {
        false
    }
    /// Open a source of the event in the citation editor.
    fn open_citation(&mut self, _citation: Handle, _cx: &mut Context<Self>) {}
    /// Whether a block can be deleted from the page.
    fn can_delete(&self, _block: usize) -> bool {
        false
    }
    /// Delete a block: at once when it is new, else when the page is saved.
    fn delete_block(&mut self, block: usize, cx: &mut Context<Self>) {
        self.blocks_mut()[block].remove = true;
        cx.notify();
    }

    /// Unfold a block, or fold it.
    fn set_open(&mut self, block: usize, open: bool, cx: &mut Context<Self>) {
        self.blocks_mut()[block].set_open(open, cx);
        cx.notify();
    }

    /// Write a block's date, as typed text; the block unfolds.
    fn set_date(&mut self, block: usize, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.set_open(block, true, cx);
        let date = self.blocks()[block].date.clone();
        date.update(cx, |date, cx| date.set_text(text, window, cx));
    }

    /// Write a block's place, source or person present, as typing would; the block unfolds.
    fn set_block_field(
        &mut self,
        block: usize,
        field: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_open(block, true, cx);
        let block = &mut self.blocks_mut()[block];
        let state = match field {
            "place" => &block.place,
            "source" => &block.source,
            _ => {
                block.show_people = true;
                &block.who
            }
        };
        state.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        cx.notify();
    }

    /// Choose a block's place in the list.
    fn choose_place(
        &mut self,
        block: usize,
        place: (Handle, String),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let block = &mut self.blocks_mut()[block];
        let title = place.1.clone();
        block.chosen = Some(place);
        block
            .place
            .update(cx, |s, cx| s.set_value(title, window, cx));
        cx.notify();
    }

    /// Add a source to a block, and empty the field.
    fn add_source(
        &mut self,
        block: usize,
        source: NewSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = text_input(window, cx, "", tr("Page, view, number…"));
        let block = &mut self.blocks_mut()[block];
        block.new_sources.push(NewSourceRow { source, page });
        block.more_source = false;
        block
            .source
            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        cx.notify();
    }

    /// The link in a block's source field becomes a source.
    fn take_link(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(block) = self.blocks().iter().position(|b| b.key == key) else {
            return;
        };
        let text = value(&self.blocks()[block].source, cx);
        if is_link(&text)
            && let Some(source) = source_named(&text, self.choices())
        {
            self.add_source(block, source, window, cx);
        }
    }

    /// The source field of a block is left. Its link becomes a source, which moves what is under the mouse: while a button is pressed this waits for the release, or the click would be lost.
    fn leave_source(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.block_mut(key) {
            Some(block) if block.press != Press::Up => block.press = Press::SourceLeft,
            _ => self.take_link(key, window, cx),
        }
    }

    /// The mouse is pressed somewhere in the window. A second button does not make the block forget that the first one left the field.
    fn mouse_pressed(&mut self, key: &str) {
        if let Some(block) = self.block_mut(key)
            && block.press == Press::Up
        {
            block.press = Press::Down;
        }
    }

    /// The mouse is released: a link left by the press becomes a source.
    fn mouse_released(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(block) = self.block_mut(key) else {
            return;
        };
        if std::mem::take(&mut block.press) == Press::SourceLeft {
            self.take_link(key, window, cx);
        }
    }

    /// "Paste a link": the text of the clipboard goes in the source field, and a link becomes a source.
    fn paste_source(&mut self, block: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let key = self.blocks()[block].key.clone();
        // A link typed before is kept: a quick click comes before the field says it is left.
        self.take_link(&key, window, cx);
        let same = |new: &NewSourceRow| matches!(&new.source, NewSource::Link { url, .. } if url == text.trim());
        if self.blocks()[block].new_sources.iter().any(same) {
            return;
        }
        // What is not a link stays in the field, which has to be seen.
        self.blocks_mut()[block].more_source = true;
        self.set_block_field(block, "source", text.trim(), window, cx);
        self.take_link(&key, window, cx);
    }

    /// Add images of the record to a block.
    fn add_images(&mut self, block: usize, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        let block = self.blocks()[block].key.clone();
        cx.emit(AddBlockImages { block, files });
    }

    /// Choose the images of a block's record.
    fn ask_images(&mut self, block: usize, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr("Add").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let _ = this.update(cx, |this, cx| this.add_images(block, paths, cx));
            }
        })
        .detach();
    }

    /// Add someone to a block's event, with the role chosen, and empty the field.
    fn add_presence(
        &mut self,
        block: usize,
        who: Who,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let block = &mut self.blocks_mut()[block];
        block.add_presence(who, name);
        block
            .who
            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        cx.notify();
    }

    /// Add a note to a block's event.
    fn add_block_note(&mut self, block: usize, window: &mut Window, cx: &mut Context<Self>) {
        let row = NoteRow::new(None, tr("Add a note"), window, cx);
        self.blocks_mut()[block].notes.push(row);
        cx.notify();
    }

    /// Why the page cannot be saved yet: a name typed among the people present, that is neither chosen nor made, or an image that is still being sent.
    fn unfinished_block(&self, cx: &App) -> Option<(usize, String, String)> {
        self.blocks().iter().enumerate().find_map(|(i, block)| {
            if block.coming > 0 {
                let title = tr("An image is still being sent");
                return Some((i, title, tr("Save again in a moment.")));
            }
            let name = value(&block.who, cx).trim().to_owned();
            (!name.is_empty()).then(|| {
                let (title, text) = not_chosen(&name);
                (i, title, text)
            })
        })
    }
}

/// What is said of a name typed in a field that takes someone of a list.
pub fn not_chosen(name: &str) -> (String, String) {
    (
        tr("“%s” is not chosen yet").replace("%s", name),
        tr("Choose this person in the list under the field, or empty the field."),
    )
}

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
    /// The event is theirs as well.
    Concerned,
    Witness,
    Godfather,
    Godmother,
    Informant,
}

impl Presence {
    pub const ALL: [Presence; 5] = [
        Presence::Concerned,
        Presence::Witness,
        Presence::Godfather,
        Presence::Godmother,
        Presence::Informant,
    ];

    pub fn label(self) -> String {
        match self {
            Presence::Concerned => gramps("Primary"),
            Presence::Witness => gramps("Witness"),
            Presence::Godfather => tr("Godfather"),
            Presence::Godmother => tr("Godmother"),
            Presence::Informant => gramps("Informant"),
        }
    }

    fn role(self) -> i32 {
        match self {
            Presence::Concerned => EventRoleType::PRIMARY,
            Presence::Witness => EventRoleType::WITNESS,
            Presence::Godfather | Presence::Godmother => EventRoleType::GODPARENT,
            Presence::Informant => EventRoleType::INFORMANT,
        }
    }

    fn gender(self) -> Gender {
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

/// An event of a type, with nothing in it.
pub fn blank_event(kind: i32) -> Event {
    let mut event = Event::new();
    event.set_type(EventType::from_value(kind));
    event
}

/// The mouse, as the source field of a block follows it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Press {
    #[default]
    Up,
    Down,
    /// Down, and that press left the source field.
    SourceLeft,
}

/// An event of the page.
pub struct EventBlock {
    /// What its elements are named after.
    pub key: SharedString,
    /// The person whose event it is, who is not among the people present.
    owner: Option<Handle>,
    pub types: &'static [i32],
    /// What its title says, in place of its type.
    pub heading: Option<String>,
    pub base: Event,
    /// The type chosen, with the field of its name when it has one of its own.
    pub kind: EventType,
    pub custom: Entity<InputState>,
    /// There is an event even when nothing else is said of it.
    pub always: bool,
    /// The event is to be deleted when the page is saved.
    pub remove: bool,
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
    press: Press,
    pub images: Vec<RecordFile>,
    /// The choices of images on their way: they are being sent to the computer that shares the tree.
    pub coming: usize,
    /// The media of the event itself, beside those of its sources.
    pub media: Vec<MediaRow>,
    pub media_off: MediaOff,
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
    /// A block for `base`, an event of the tree or a blank one; `owner` is the person whose event it is.
    pub fn new<P: EventPage>(
        db: &DbGeneric,
        base: Event,
        owner: Option<&Handle>,
        key: String,
        types: &'static [i32],
        window: &mut Window,
        cx: &mut Context<P>,
    ) -> Self {
        let mut block = Self::blank(base, owner, key, types, window, cx);
        block.load(db, window, cx);
        // What is known shows at once; a baptism or a burial, less often edited, on demand.
        block.open = block.is_known()
            && (types == person_form::BIRTH_TYPES || types == person_form::DEATH_TYPES);
        block
    }

    /// A block for a new event, `base`, with empty fields.
    pub fn blank<P: EventPage>(
        base: Event,
        owner: Option<&Handle>,
        key: String,
        types: &'static [i32],
        window: &mut Window,
        cx: &mut Context<P>,
    ) -> Self {
        let key = SharedString::from(key);
        let date = cx.new(|cx| DateInput::new(base.get_date_object(), key.clone(), window, cx));
        cx.observe(&date, |_, _, cx| cx.notify()).detach();
        let source = text_input(
            window,
            cx,
            "",
            tr("Paste the link of the record, or search a source"),
        );
        let field = key.clone();
        cx.subscribe_in(
            &source,
            window,
            move |this: &mut P, _, event: &InputEvent, window, cx| match event {
                InputEvent::Blur => this.leave_source(&field, window, cx),
                InputEvent::PressEnter { .. } => this.take_link(&field, window, cx),
                _ => {}
            },
        )
        .detach();
        let is_death = types == person_form::DEATH_TYPES;
        EventBlock {
            key,
            owner: owner.cloned(),
            types,
            heading: None,
            kind: base.get_type().clone(),
            custom: text_input(window, cx, base.get_type().custom_string(), tr("Its name")),
            always: false,
            remove: false,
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
            press: Press::default(),
            images: Vec::new(),
            coming: 0,
            media: Vec::new(),
            media_off: MediaOff::default(),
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
        }
    }

    /// Show the event `base` in the fields.
    fn load<P: 'static>(&mut self, db: &DbGeneric, window: &mut Window, cx: &mut Context<P>) {
        let date = self.base.get_date_object().clone();
        self.date.update(cx, |d, cx| d.set_date(&date, window, cx));
        self.date_before = self.date.read(cx).fields(cx);
        self.load_place(db, window, cx);
        self.load_lists(db);
        self.notes = note_rows(db, &self.base.note_list, window, cx);
        if self.death.is_some() {
            self.death = Some(match (self.is_known(), date.is_empty()) {
                (false, _) => DeathState::NotKnown,
                (true, true) => DeathState::Undated,
                (true, false) => DeathState::Dead,
            });
        }
    }

    fn load_place<P: 'static>(&mut self, db: &DbGeneric, window: &mut Window, cx: &mut Context<P>) {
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

    /// The sources and the people present, as the tree has them.
    pub fn load_lists(&mut self, db: &DbGeneric) {
        self.citations = self
            .base
            .get_citation_list()
            .iter()
            .filter_map(|h| citation_row(db, h))
            .collect();
        self.media = media_rows(db, &self.base.media_list);
        self.participants = match &self.base.handle {
            Some(event) => {
                event_form::participants(db, event, self.owner.as_deref().unwrap_or_default())
            }
            None => Vec::new(),
        };
    }

    /// The event editor saved this event, or it was deleted: take `found`, what the tree has now, but keep the date and the place typed here.
    pub fn refresh<P: 'static>(
        &mut self,
        db: &DbGeneric,
        found: Option<Event>,
        window: &mut Window,
        cx: &mut Context<P>,
    ) {
        if found.as_ref() == Some(&self.base) {
            // Its sources may have other media now.
            for row in &mut self.citations {
                if let Some(now) = citation_row(db, &row.handle) {
                    *row = now;
                }
            }
            return;
        }
        let Some(event) = found else {
            if self.is_known() {
                self.base = match self.types.first() {
                    Some(kind) => blank_event(*kind),
                    None => blank_event(self.base.get_type().value()),
                };
                self.load(db, window, cx);
            }
            return;
        };
        let date_typed = self.date.read(cx).fields(cx) != self.date_before;
        let place_typed = value(&self.place, cx) != self.place_before;
        let new = !self.is_known();
        if self.event_type(cx) == *self.base.get_type() {
            self.kind = event.get_type().clone();
            let name = self.kind.custom_string().to_owned();
            self.custom
                .update(cx, |s, cx| s.set_value(name, window, cx));
        }
        self.base = event;
        if !date_typed {
            let date = self.base.get_date_object().clone();
            self.date.update(cx, |d, cx| d.set_date(&date, window, cx));
            self.date_before = self.date.read(cx).fields(cx);
        }
        if !place_typed {
            self.load_place(db, window, cx);
        }
        self.load_lists(db);
        if new {
            self.open = true;
            if self.death.is_some() {
                self.death = Some(DeathState::Dead);
            }
        }
    }

    /// A media object was deleted from the tree.
    pub(crate) fn forget_media(&mut self, media: &str) {
        forget_media(&mut self.base.media_list, media);
        self.media.retain(|row| row.handle != media);
        for citation in &mut self.citations {
            citation.media.retain(|row| row.handle != media);
        }
    }

    /// Whether the tree has the event.
    pub fn is_known(&self) -> bool {
        self.base.handle.is_some()
    }

    pub fn title(&self) -> String {
        self.heading
            .clone()
            .unwrap_or_else(|| self.kind.to_string())
    }

    /// The type of the event as the page shows it: an untouched one stays as it is, and a name that Gramps knows is its type.
    pub fn event_type(&self, cx: &App) -> EventType {
        let name = value(&self.custom, cx);
        if !self.kind.is_custom()
            || (self.kind == *self.base.get_type() && name == self.kind.custom_string())
        {
            return self.kind.clone();
        }
        EventType::from_string(name.trim())
    }

    /// Choose the type; `name` is that of a type of one's own.
    pub fn set_kind<P: 'static>(
        &mut self,
        kind: EventType,
        window: &mut Window,
        cx: &mut Context<P>,
    ) {
        let name = kind.custom_string().to_owned();
        self.custom
            .update(cx, |s, cx| s.set_value(name, window, cx));
        self.kind = kind;
    }

    /// The address of the record its images are of, as `saga_usecases::event_form` attaches them to an event of type `kind`: the last new source, else the first one that is the record; empty when it has none.
    pub fn record_link(&self, db: &DbGeneric, kind: EventType) -> String {
        let mut event = self.base.clone();
        event.r#type = kind;
        event.set_citation_list(self.citations.iter().map(|c| c.handle.clone()).collect());
        let record = saga_calc::records::first_record(db, &event);
        match (self.new_sources.last(), record) {
            (Some(new), _) => match &new.source {
                NewSource::Link { url, .. } => url.clone(),
                NewSource::Tree { .. } | NewSource::Title(_) => String::new(),
            },
            (None, Some(handle)) => db
                .get_citation_from_handle(&handle)
                .map(|citation| saga_usecases::record_image::record_link(db, &citation))
                .unwrap_or_default(),
            (None, None) => String::new(),
        }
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
        if self.remove {
            return false;
        }
        match self.death {
            Some(DeathState::NotKnown) => false,
            Some(_) => true,
            None => self.always || self.is_known() || self.is_filled(cx),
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
        if self.remove {
            return tr("will be deleted when you save");
        }
        if !self.stays(cx) {
            return tr("nothing noted");
        }
        let date = match self.death {
            Some(DeathState::Undated) => String::new(),
            _ => crate::ui::date_input::written(&self.date.read(cx).date(cx)),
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
        let kind = self.event_type(cx);
        if kind != *event.get_type() {
            event.set_type(kind);
        }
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
        Some(self.form_of(event, new_place, choices, cx))
    }

    /// The form of `event`, which already has its type, its date and its place, with what the block holds besides: the citations kept, the new sources, the images, the notes and the people present. The event window (`crate::records::editor::event_editor::EventEditor`) has its own fields for the first three.
    pub fn form_of(
        &self,
        mut event: Event,
        new_place: Option<String>,
        choices: &Choices,
        cx: &App,
    ) -> EventForm {
        event.set_citation_list(self.citations.iter().map(|c| c.handle.clone()).collect());
        event.media_list.retain(|r| {
            r.r#ref
                .as_ref()
                .is_none_or(|h| !self.media_off.event.contains(h))
        });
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
        EventForm {
            event,
            new_place,
            citations,
            images: self.images.clone(),
            detached: self.media_off.sources.clone(),
            notes: self.notes.iter().filter_map(|n| n.form(cx)).collect(),
            participants: self.added.iter().map(|p| p.participant.clone()).collect(),
            removed_participants: self.removed.clone(),
            remove: false,
        }
    }

    /// The people the tree has at the event, as they stay: without those taken off, nor those given another role.
    pub fn present(&self) -> impl Iterator<Item = &Participant> {
        self.participants.iter().filter(|p| {
            let again = |n: &NewPresence| n.participant.who == Who::Tree(p.handle.clone());
            !self.removed.contains(&p.handle) && !self.added.iter().any(again)
        })
    }

    /// Add someone to the event, with the role chosen; someone there already takes that role.
    pub fn add_presence(&mut self, who: Who, name: String) {
        let who = match who {
            Who::New { given, surname, .. } => Who::New {
                given,
                surname,
                gender: self.presence.gender(),
            },
            who => who,
        };
        if let Who::Tree(handle) = &who {
            self.added.retain(|p| p.participant.who != who);
            self.removed.retain(|h| h != handle);
            let role = self.presence.role();
            let before = self.participants.iter().find(|p| p.handle == *handle);
            // Someone taken off by mistake comes back as they were.
            if before.is_some_and(|p| p.role.value() == role) {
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
        let shown = normalizesources::link_source(
            text,
            &crate::tools::model::sources::normalize_wording(),
        )?;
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
