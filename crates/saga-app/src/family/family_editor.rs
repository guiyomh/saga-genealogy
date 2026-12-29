//! The page that edits a union, or adds the parents or a spouse of someone, in place of their sheet: what Gramps' `EditFamily` (gramps/gui/editors/editfamily.py) edits in its main page and its tabs of children, events and notes, with the events written on the page itself (`crate::records::event_block`). The user's design of 2026-12-25 (`port/notes.md`, M9). Everything is saved in one transaction (`saga_usecases::family_form`).
//!
//! A parent or child is chosen among the tree's people, or made new: the new person goes through their own page, with the name Gramps guesses (`EditFamily.add_father_clicked`, `add_mother_clicked`, `ChildEmbedList.add_button_clicked`), and comes back here when saved. The relationships of a child are those of `EditChildRef` (editchildref.py); "Sort by birth" follows `ChildModel.column_birth_sort`.
//!
//! The ID, the tags, the attributes, the citations, the gallery and the LDS ordinances of the family are kept and not shown.
//!
//! The drawing is in `crate::family::family_editor_view`.

use std::collections::HashMap;

use gpui::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, ScrollHandle, Window};
use gpui_component::input::InputState;
use saga_date::date::Date;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;
use saga_usecases::event_form::EventForm;
use saga_usecases::family_form::{self, FamilyForm, UnionKind};

use crate::family::reorder::move_child;
use crate::i18n::{gramps, tr};
use crate::person::card::PersonCard;
use crate::records::editor::frame::EditorEvent;
use crate::records::event_block::{
    AddBlockImages, Choices, EventBlock, EventPage, OpenEvent, OpenNote, blank_event, not_chosen,
};
use crate::records::event_sources::forget_media;
use crate::records::form_page::{Entry, FormPage};
use crate::records::note_rows::{NoteRow, note_rows, refresh_notes};
use crate::ui::form::{text_input, value};

/// A slot of the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Father,
    Mother,
    Child,
}

/// What the page asks besides saving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FamilyRequest {
    /// Make a new person for the slot, on their own page.
    NewPerson(Slot),
    /// Someone was put in a slot: the workspace reads what the page shows of them ([`FamilyEditor::refresh_members`]) and, for a parent, checks for an existing family with the same parents (`check_for_existing_family`).
    Chosen(Slot),
}

/// What the page shows of someone of the family.
#[derive(Debug, Clone)]
pub struct Member {
    pub card: PersonCard,
    pub given: String,
    pub occupation: Option<String>,
    pub birth: Option<Date>,
    pub birth_sort: i64,
}

fn member(db: &DbGeneric, handle: &str) -> Option<Member> {
    let person = db.get_person_from_handle(handle).ok()?;
    let name = &person.primary_name;
    let given = [name.get_call_name(), name.get_first_name()]
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .unwrap_or_default()
        .to_owned();
    Some(Member {
        card: crate::person::card::card(db, &person),
        given,
        occupation: crate::person::sheet::model::occupations(db, &person)
            .into_iter()
            .next(),
        birth: crate::person::life::birth_of(db, &person).map(|e| e.get_date_object().clone()),
        birth_sort: saga_usecases::edit::birth_sort_value(db, &person),
    })
}

/// The relationships of a child to a parent offered by the page (`ChildRefType`).
pub const CHILD_RELATIONS: [i32; 7] = [
    ChildRefType::BIRTH,
    ChildRefType::ADOPTED,
    ChildRefType::STEPCHILD,
    ChildRefType::SPONSORED,
    ChildRefType::FOSTER,
    ChildRefType::UNKNOWN,
    ChildRefType::NONE,
];

/// The types offered for the other events of a union. A separation, for which Gramps has no type, comes at [`SEPARATION`], and a name of one's own after them.
pub const EVENT_TYPES: [i32; 10] = [
    EventType::ENGAGEMENT,
    EventType::MARR_BANNS,
    EventType::MARR_CONTR,
    EventType::MARR_LIC,
    EventType::MARR_SETTL,
    EventType::MARRIAGE,
    EventType::RESIDENCE,
    EventType::DIV_FILING,
    EventType::DIVORCE,
    EventType::ANNULMENT,
];

/// Before the divorce.
const SEPARATION: usize = 7;

/// The types offered for the other events: those of Gramps, a separation, and one with a name of its own.
pub(crate) fn event_types() -> Vec<EventType> {
    let mut types: Vec<EventType> = EVENT_TYPES.map(EventType::from_value).to_vec();
    let separation = EventType::from_parts(EventType::CUSTOM, &tr("Separation"));
    types.insert(SEPARATION, separation);
    types.push(EventType::from_parts(EventType::CUSTOM, ""));
    types
}

/// The union, first of the blocks; the other events follow.
pub const UNION: usize = 0;

/// The menus of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Menu {
    /// The type of a block.
    Type(usize),
    /// The type of the event to add.
    Add,
    /// The relationship of a child to their father, or to their mother.
    Relation { child: usize, father: bool },
}

/// The page.
pub struct FamilyEditor {
    base: Family,
    /// The family is new (`added`): not in the tree yet.
    added: bool,
    /// The page adds the parents of someone: their cards say who is the father and who the mother.
    pub(crate) parents: bool,
    pub father: Option<(Handle, String)>,
    pub mother: Option<(Handle, String)>,
    /// The parents whose field shows although someone is chosen.
    pub(crate) changing: Vec<Slot>,
    pub private: bool,
    /// The children in order: their reference and label.
    pub children: Vec<(ChildRef, String)>,
    /// The child whose relationships show.
    pub(crate) open_child: Option<usize>,
    members: HashMap<Handle, Member>,
    father_query: Entity<InputState>,
    mother_query: Entity<InputState>,
    child_query: Entity<InputState>,
    /// The type of the union, and what the tree says of it: an untouched type is saved as it is.
    union_kind: UnionKind,
    union_before: (UnionKind, String),
    /// The union, then the other events.
    pub blocks: Vec<EventBlock>,
    /// The number of blocks made, for the names of their elements.
    made: usize,
    pub(crate) choices: Choices,
    pub(crate) notes: Vec<NoteRow>,
    pub(crate) menu: Option<Menu>,
    title: String,
    error: Option<(String, String)>,
    /// What the link before the bar says: where it goes back.
    pub back: String,
    /// Whether "Save and add another" is offered.
    pub another: bool,
    pub scroll: ScrollHandle,
    pub(crate) focus: FocusHandle,
    /// What the page showed when it opened, to say whether something changed.
    opened: String,
}

impl EventEmitter<EditorEvent> for FamilyEditor {}
impl EventEmitter<FamilyRequest> for FamilyEditor {}
impl EventEmitter<OpenEvent> for FamilyEditor {}
impl EventEmitter<AddBlockImages> for FamilyEditor {}
impl EventEmitter<OpenNote> for FamilyEditor {}

impl EventPage for FamilyEditor {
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
        [&self.father, &self.mother]
            .into_iter()
            .flatten()
            .any(|(handle, _)| handle == person)
    }
    fn type_line(&self, block: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        Some(self.render_type(block, cx))
    }
    fn can_delete(&self, block: usize) -> bool {
        block != UNION
    }
    fn delete_block(&mut self, block: usize, cx: &mut Context<Self>) {
        self.menu = None;
        if self.blocks[block].is_known() {
            self.blocks[block].remove = true;
        } else {
            self.blocks.remove(block);
        }
        cx.notify();
    }
}

impl FormPage for FamilyEditor {
    const ID: &'static str = "family";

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
        if let Some(block) = section
            .checked_sub(1)
            .filter(|b| *b < self.blocks.len() && !self.blocks[*b].remove)
        {
            self.set_open(block, true, cx);
        }
        self.scroll.scroll_to_top_of_item(section);
        cx.notify();
    }
    fn entries(&self, cx: &App) -> Vec<Entry> {
        let mut entries = vec![Entry::new(0, self.couple_title())];
        entries.extend(self.blocks.iter().enumerate().map(|(i, block)| Entry {
            section: i + 1,
            title: block.title(),
            light: Some(block.light(cx)),
        }));
        // After the blocks comes the line that adds one.
        let next = self.blocks.len() + 2;
        let children = format!("{} · {}", gramps("Children"), self.children.len());
        entries.push(Entry::new(next, children));
        entries.push(Entry::new(next + 1, gramps("Notes")));
        entries
    }
}

/// A person's label in the pickers: "Surname, Given (ID)".
pub fn person_label(db: &DbGeneric, handle: &str) -> String {
    db.get_person_from_handle(handle)
        .ok()
        .map(|p| {
            let name = saga_calc::display_name::displayer()
                .display(&p)
                .unwrap_or_default();
            match p.get_saga_id() {
                Some(id) => format!("{name} ({id})"),
                None => name,
            }
        })
        .unwrap_or_default()
}

impl FamilyEditor {
    /// A page for `family`, of the tree or new; `people` are the tree's, labelled.
    pub fn new(
        db: &DbGeneric,
        mut family: Family,
        people: Vec<(Handle, String)>,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // `_local_init`: a new family gets its handle now.
        let added = family.handle.is_none();
        if added {
            family.handle = Some(saga_db::id::create_id());
        }
        let slot = |h: Option<&Handle>| h.map(|h| (h.clone(), person_label(db, h)));
        let father = slot(family.get_father_handle());
        let mother = slot(family.get_mother_handle());
        let children: Vec<(ChildRef, String)> = family
            .get_child_ref_list()
            .iter()
            .filter_map(|r| Some((r.clone(), person_label(db, r.r#ref.as_ref()?))))
            .collect();
        let mut events = family_form::events_of(db, &family);
        let union = family_form::union_event(&family, &events).map(|i| events.remove(i));
        let (union_kind, name) = family_form::kind_of(&family, union.as_ref());
        let search = tr("Search a person");
        let mut editor = FamilyEditor {
            parents: added && !children.is_empty() && father.is_none() && mother.is_none(),
            father,
            mother,
            changing: Vec::new(),
            private: family.private,
            children,
            open_child: None,
            members: HashMap::new(),
            father_query: text_input(window, cx, "", search.clone()),
            mother_query: text_input(window, cx, "", search),
            child_query: text_input(window, cx, "", tr("Search a person to add")),
            union_kind,
            union_before: (union_kind, name.clone()),
            blocks: Vec::new(),
            made: 0,
            choices: Choices::new(db, people),
            notes: note_rows(db, &family.note_list, window, cx),
            menu: None,
            title,
            error: None,
            back: tr("‹ Back"),
            another: added,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            opened: String::new(),
            base: family,
            added,
        };
        let event = union.unwrap_or_else(|| {
            let mut event = Event::new();
            event.set_type(family_form::event_type_of(union_kind, &name));
            event
        });
        let mut block = EventBlock::new(db, event, None, "family-union".into(), &[], window, cx);
        block.heading = Some(tr("Union"));
        block.open = true;
        // The field of the name is that of the union: the relationship of the family says it.
        block
            .custom
            .update(cx, |s, cx| s.set_value(name, window, cx));
        editor.blocks.push(block);
        for event in events {
            editor.push_event(db, event, window, cx);
        }
        if editor.notes.is_empty() {
            editor.add_note(window, cx);
        }
        editor.refresh_members(db);
        editor.opened = editor.state(cx);
        editor
    }

    fn push_event(
        &mut self,
        db: &DbGeneric,
        event: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = format!("family-event-{}", self.made);
        self.made += 1;
        self.blocks
            .push(EventBlock::new(db, event, None, key, &[], window, cx));
    }

    /// What the page would save, as text to compare.
    pub fn state(&self, cx: &App) -> String {
        let typed: Vec<String> = self
            .blocks
            .iter()
            .map(|b| &b.who)
            .chain([&self.father_query, &self.mother_query, &self.child_query])
            .map(|field| value(field, cx))
            .collect();
        format!("{:?} {typed:?}", self.form(cx))
    }

    /// A media object was deleted from the tree: saving must not refer to it again.
    pub(crate) fn forget_media(&mut self, media: &str, cx: &App) {
        let changed = self.is_changed(cx);
        forget_media(&mut self.base.media_list, media);
        for block in &mut self.blocks {
            block.forget_media(media);
        }
        if !changed {
            self.opened = self.state(cx);
        }
    }

    /// Reload the family's events from the tree, after the event editor saved one or it was deleted. What was typed here stays.
    pub fn refresh_events(&mut self, db: &DbGeneric, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.is_changed(cx);
        if let Some(handle) = self.handle()
            && let Ok(family) = db.get_family_from_handle(&handle)
        {
            self.base
                .set_event_ref_list(family.get_event_ref_list().clone());
        }
        let mut events = family_form::events_of(db, &self.base);
        for (i, block) in self.blocks.iter_mut().enumerate() {
            if !block.is_known() {
                continue;
            }
            let found = events
                .iter()
                .position(|e| e.handle == block.base.handle)
                .map(|at| events.remove(at));
            // The name of a union is that of its family: it does not follow its event.
            let name = value(&block.custom, cx);
            block.refresh(db, found, window, cx);
            if i == UNION {
                block
                    .custom
                    .update(cx, |s, cx| s.set_value(name, window, cx));
            }
        }
        if !self.blocks[UNION].is_known() {
            let name = value(&self.blocks[UNION].custom, cx);
            let kind = family_form::event_type_of(self.union_kind, &name);
            self.blocks[UNION].base.set_type(kind);
        }
        // A block whose event is gone goes; the union stays, empty.
        let mut index = 0;
        self.blocks.retain(|block| {
            index += 1;
            index == 1 || block.is_known() || block.always
        });
        for event in events {
            self.push_event(db, event, window, cx);
        }
        self.menu = None;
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

    /// Read what the page shows of the people of the family.
    pub fn refresh_members(&mut self, db: &DbGeneric) {
        let handles: Vec<Handle> = self.in_family().into_iter().cloned().collect();
        self.members = handles
            .into_iter()
            .filter_map(|h| Some((h.clone(), member(db, &h)?)))
            .collect();
    }

    /// What the page shows of someone of the family.
    pub fn member(&self, handle: &str) -> Option<&Member> {
        self.members.get(handle)
    }

    /// The family's handle, once in the tree.
    pub fn handle(&self) -> Option<Handle> {
        if self.added {
            None
        } else {
            self.base.handle.clone()
        }
    }

    /// The refusal of the last save.
    pub fn set_error(&mut self, title: String, text: String, cx: &mut Context<Self>) {
        self.error = Some((title, text));
        cx.notify();
    }

    pub(crate) fn couple_title(&self) -> String {
        if self.parents {
            tr("The parents")
        } else {
            tr("The couple")
        }
    }

    pub(crate) fn parent(&self, slot: Slot) -> Option<&(Handle, String)> {
        match slot {
            Slot::Father => self.father.as_ref(),
            Slot::Mother => self.mother.as_ref(),
            Slot::Child => None,
        }
    }

    pub(crate) fn query(&self, slot: Slot) -> &Entity<InputState> {
        match slot {
            Slot::Father => &self.father_query,
            Slot::Mother => &self.mother_query,
            Slot::Child => &self.child_query,
        }
    }

    /// Put a person in a slot: father, mother, or a new last child.
    pub fn set_person(
        &mut self,
        slot: Slot,
        person: Option<(Handle, String)>,
        cx: &mut Context<Self>,
    ) {
        // Someone just made is offered by the fields too.
        if let Some(new) = &person
            && !self.choices.people.iter().any(|(h, _)| *h == new.0)
        {
            self.choices.people.push(new.clone());
        }
        match slot {
            Slot::Father => self.father = person,
            Slot::Mother => self.mother = person,
            Slot::Child => {
                if let Some((handle, label)) = person
                    && !self
                        .children
                        .iter()
                        .any(|(r, _)| r.r#ref.as_ref() == Some(&handle))
                {
                    let mut child_ref = ChildRef::new();
                    child_ref.r#ref = Some(handle);
                    self.children.push((child_ref, label));
                }
            }
        }
        self.changing.retain(|s| *s != slot);
        cx.emit(FamilyRequest::Chosen(slot));
        cx.notify();
    }

    /// Choose someone in the list under a field, and empty it.
    pub(crate) fn choose_person(
        &mut self,
        slot: Slot,
        person: (Handle, String),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.query(slot)
            .clone()
            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.set_person(slot, Some(person), cx);
    }

    /// Write a field that searches a person, as typing would.
    pub fn search(&mut self, slot: Slot, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.query(slot)
            .clone()
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        cx.notify();
    }

    /// Remove the child at `index`.
    pub fn remove_child(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.children.len() {
            self.children.remove(index);
            self.close_child();
            cx.notify();
        }
    }

    fn close_child(&mut self) {
        self.open_child = None;
        self.menu = None;
    }

    /// Move the child at `from` to `to` (`move_child`).
    pub fn move_child(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if from >= self.children.len() || to >= self.children.len() {
            return;
        }
        self.menu = None;
        if self.open_child == Some(from) {
            self.open_child = Some(to);
        } else {
            self.open_child = None;
        }
        let refs: Vec<ChildRef> = self.children.iter().map(|(r, _)| r.clone()).collect();
        let moved = move_child(&refs, from, to);
        let mut labels: Vec<(ChildRef, String)> = std::mem::take(&mut self.children);
        self.children = moved
            .into_iter()
            .map(|r| {
                let i = labels
                    .iter()
                    .position(|(c, _)| c.r#ref == r.r#ref)
                    .unwrap_or(0);
                let (_, label) = labels.remove(i);
                (r, label)
            })
            .collect();
        cx.notify();
    }

    /// "Sort by birth": the children by the birth sort key of `ChildModel`, stable.
    pub fn sort_by_birth(&mut self, cx: &mut Context<Self>) {
        self.close_child();
        let members = &self.members;
        self.children.sort_by_key(|(r, _)| {
            r.r#ref
                .as_ref()
                .and_then(|h| members.get(h))
                .map_or(0, |m| m.birth_sort)
        });
        cx.notify();
    }

    /// Set the relationship of the child at `index` to their father (`father`) or mother (`EditChildRef`).
    pub fn set_relation(
        &mut self,
        index: usize,
        father: bool,
        relation: ChildRefType,
        cx: &mut Context<Self>,
    ) {
        if let Some((r, _)) = self.children.get_mut(index) {
            if father {
                r.set_father_relation(relation);
            } else {
                r.set_mother_relation(relation);
            }
        }
        self.menu = None;
        cx.notify();
    }

    /// The type of the union.
    pub fn union_kind(&self) -> UnionKind {
        self.union_kind
    }

    /// Choose the type of the union.
    pub fn set_union_kind(&mut self, kind: UnionKind, cx: &mut Context<Self>) {
        self.union_kind = kind;
        self.menu = None;
        cx.notify();
    }

    /// Choose the type of another event.
    pub fn set_event_kind(
        &mut self,
        block: usize,
        kind: EventType,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.blocks[block].set_kind(kind, window, cx);
        self.menu = None;
        cx.notify();
    }

    /// Write the name of a type of one's own, as typing would.
    pub fn set_type_name(
        &mut self,
        block: usize,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.blocks[block]
            .custom
            .update(cx, |s, cx| s.set_value(name.to_owned(), window, cx));
        cx.notify();
    }

    /// Add an event of a type, unfolded.
    pub fn add_event(&mut self, kind: EventType, window: &mut Window, cx: &mut Context<Self>) {
        let key = format!("family-event-{}", self.made);
        self.made += 1;
        let base = blank_event(EventType::UNKNOWN);
        let mut block = EventBlock::blank(base, None, key, &[], window, cx);
        block.set_kind(kind, window, cx);
        block.always = true;
        block.open = true;
        self.blocks.push(block);
        self.menu = None;
        cx.notify();
    }

    /// Add a note to the family.
    pub(crate) fn add_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hint = tr("What you know, what is left to look for");
        self.notes.push(NoteRow::new(None, hint, window, cx));
        cx.notify();
    }

    /// Write the text of the last note, the empty one of a family without notes.
    pub fn set_new_note(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(note) = self.notes.last() {
            note.text
                .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
    }

    /// The block of an event of the family.
    pub fn block_of(&self, event: &str) -> Option<usize> {
        self.blocks
            .iter()
            .position(|b| b.base.handle.as_deref() == Some(event))
    }

    fn union_touched(&self, cx: &App) -> bool {
        let (kind, name) = &self.union_before;
        self.union_kind != *kind
            || (*kind == UnionKind::Other && value(&self.blocks[UNION].custom, cx) != *name)
    }

    /// Whether a block needs a name for its type, and has none.
    fn is_unnamed(&self, block: usize, cx: &App) -> bool {
        let block_ = &self.blocks[block];
        let own = if block == UNION {
            self.union_kind == UnionKind::Other && self.union_touched(cx)
        } else {
            // A type without a name in the tree stays as it is.
            let before = block_.base.get_type();
            block_.kind.is_custom()
                && !(block_.kind == *before && before.custom_string().is_empty())
        };
        own && !block_.remove && value(&block_.custom, cx).trim().is_empty()
    }

    /// Why the page cannot be saved yet, and in which part: a type without its name, or a name typed that is neither chosen nor made.
    pub fn unfinished(&self, cx: &App) -> Option<(usize, String, String)> {
        for (slot, section) in [
            (Slot::Father, 0),
            (Slot::Mother, 0),
            (Slot::Child, self.blocks.len() + 2),
        ] {
            let name = value(self.query(slot), cx);
            if !name.trim().is_empty() {
                let (title, text) = not_chosen(name.trim());
                return Some((section, title, text));
            }
        }
        if let Some(block) = (0..self.blocks.len()).find(|i| self.is_unnamed(*i, cx)) {
            return Some((
                block + 1,
                tr("The type has no name yet"),
                tr("Write the name of this type, or choose another one in the list."),
            ));
        }
        self.unfinished_block(cx)
            .map(|(block, title, text)| (block + 1, title, text))
    }

    /// The family as the page shows it, without its events and new notes.
    pub fn family(&self, cx: &App) -> Family {
        let mut family = self.base.clone();
        family.set_father_handle(self.father.as_ref().map(|(h, _)| h.clone()));
        family.set_mother_handle(self.mother.as_ref().map(|(h, _)| h.clone()));
        family.set_child_ref_list(self.children.iter().map(|(r, _)| r.clone()).collect());
        family.private = self.private;
        if self.union_touched(cx) {
            let name = value(&self.blocks[UNION].custom, cx);
            family.set_relationship(family_form::relation_of(self.union_kind, &name));
        }
        family
    }

    /// The event of the union. Its type follows that of the union; an engagement is an event even without a date, for the family itself cannot say it.
    fn union_form(&self, cx: &App) -> Option<EventForm> {
        let block = &self.blocks[UNION];
        let touched = self.union_touched(cx);
        let engaged = touched && self.union_kind == UnionKind::Engagement;
        let mut form = block
            .form(&self.choices, cx)
            .or_else(|| engaged.then(EventForm::default))?;
        let kind = if touched {
            let name = value(&block.custom, cx);
            family_form::event_type_of(self.union_kind, &name)
        } else {
            block.base.get_type().clone()
        };
        form.event.set_type(kind);
        Some(form)
    }

    /// Everything the page saves.
    pub fn form(&self, cx: &App) -> FamilyForm {
        let others = self.blocks[UNION + 1..]
            .iter()
            .filter_map(|b| b.form(&self.choices, cx));
        FamilyForm {
            family: self.family(cx),
            events: self.union_form(cx).into_iter().chain(others).collect(),
            notes: self.notes.iter().filter_map(|n| n.form(cx)).collect(),
            wording: crate::tools::model::sources::normalize_wording(),
        }
    }

    /// The people of the family: a picker leaves them out.
    pub(crate) fn in_family(&self) -> Vec<&Handle> {
        self.father
            .iter()
            .chain(self.mother.iter())
            .map(|(h, _)| h)
            .chain(self.children.iter().filter_map(|(r, _)| r.r#ref.as_ref()))
            .collect()
    }

    /// After the preview of a date: the day of the week and, for the union, the ages of the couple.
    pub(crate) fn date_note(&self, block: usize, cx: &App) -> String {
        let date = self.blocks[block].date.read(cx).date(cx);
        let mut parts: Vec<String> = crate::ui::date_input::weekday(&date).into_iter().collect();
        if block == UNION {
            let ages: Vec<String> = [&self.father, &self.mother]
                .into_iter()
                .flatten()
                .filter_map(|(h, _)| self.members.get(h)?.birth.as_ref())
                .filter_map(|birth| crate::person::life::age(birth, &date))
                .collect();
            match ages.as_slice() {
                [one] => parts.push(tr("aged %s").replace("%s", one)),
                [one, two] => parts.push(
                    tr("aged %(one)s and %(two)s")
                        .replace("%(one)s", one)
                        .replace("%(two)s", two),
                ),
                _ => {}
            }
        }
        parts.join(" · ")
    }
}
