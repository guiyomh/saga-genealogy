//! The editor open in the main window, and where to go back when it closes.

use gpui::Entity;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;

use crate::family::family_editor::{FamilyEditor, Slot};
use crate::family::reorder_editor::ReorderEditor;
use crate::media::media_editor::MediaEditor;
use crate::person::person_editor::PersonEditor;
use crate::records::editor::event_editor::EventEditor;
use crate::records::editor::frame::EditorEvent;
use crate::records::editor::sections::Sections;
use crate::records::note_editor::NoteEditor;
use crate::records::record_editor::RecordEditor;

/// An editor open over the window, or kept as a draft.
#[derive(Clone)]
pub enum OpenEditor {
    Event(Entity<EventEditor>),
    Person(Entity<PersonEditor>),
    Family(Entity<FamilyEditor>),
    Record(Entity<RecordEditor>),
    Reorder(Entity<ReorderEditor>),
    Media(Entity<MediaEditor>),
    Note(Entity<NoteEditor>),
}

/// An editor with sections, to which a nested editor gives back what it saved.
#[derive(Clone)]
pub(crate) enum SectionOwner {
    Record(Entity<RecordEditor>),
    Media(Entity<MediaEditor>),
    Note(Entity<NoteEditor>),
}

impl SectionOwner {
    /// Run `f` on the owner's sections.
    pub(crate) fn update(&self, cx: &mut gpui::App, f: impl FnOnce(&mut dyn SectionsDyn)) {
        match self {
            SectionOwner::Record(e) => e.update(cx, |e, cx| {
                f(e);
                cx.notify();
            }),
            SectionOwner::Media(e) => e.update(cx, |e, cx| {
                f(e);
                cx.notify();
            }),
            SectionOwner::Note(e) => e.update(cx, |e, cx| {
                f(e);
                cx.notify();
            }),
        }
    }
}

/// [`Sections`] without its events, as a trait object.
pub(crate) trait SectionsDyn {
    fn lists(&mut self) -> &mut Vec<crate::records::editor::sections::RefList>;
    fn tags(&mut self) -> &mut crate::records::editor::sections::TagField;
}

impl<T: Sections> SectionsDyn for T {
    fn lists(&mut self) -> &mut Vec<crate::records::editor::sections::RefList> {
        self.ref_lists()
    }
    fn tags(&mut self) -> &mut crate::records::editor::sections::TagField {
        self.tag_field()
    }
}

/// Where what a nested editor saves goes back.
#[derive(Clone)]
pub(crate) enum Return {
    /// Nowhere: the editor is not nested.
    None,
    /// A new person, on a page of their own, into a slot of the page of the union.
    Slot(Entity<FamilyEditor>, Slot),
    /// A saved event: the person editor's events are reloaded.
    PersonEvents(Entity<PersonEditor>),
    /// A saved event: the family editor's events are reloaded.
    FamilyEvents(Entity<FamilyEditor>),
    /// A new place, chosen in the event editor.
    Place(Entity<EventEditor>),
    /// A saved note or citation of an event: the event editor's lists are reloaded.
    EventNotes(Entity<EventEditor>),
    /// A new repository, chosen in the source editor.
    Repository(Entity<RecordEditor>),
    /// A saved note: the person editor's notes are reloaded.
    Notes(Entity<PersonEditor>),
    /// A saved note: the notes of the union's page are reloaded.
    FamilyNotes(Entity<FamilyEditor>),
    /// A saved citation, note or media: added to the section of its kind, or relabelled there.
    Refs(SectionOwner, ObjKey),
    /// The editor under it, which reads the tree again by itself: the media editor, from the card of a record.
    Under,
}

/// What an editor saved.
pub(crate) enum Saved {
    Person(Handle),
    Event,
    Family,
    /// A record, with its label for the editor under it.
    Record(Handle, String),
}

impl std::fmt::Debug for OpenEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OpenEditor({:?})", self.id())
    }
}

impl OpenEditor {
    pub(crate) fn id(&self) -> gpui::EntityId {
        match self {
            OpenEditor::Event(e) => e.entity_id(),
            OpenEditor::Person(e) => e.entity_id(),
            OpenEditor::Family(e) => e.entity_id(),
            OpenEditor::Record(e) => e.entity_id(),
            OpenEditor::Reorder(e) => e.entity_id(),
            OpenEditor::Media(e) => e.entity_id(),
            OpenEditor::Note(e) => e.entity_id(),
        }
    }

    /// What the editor would save, as text to compare (`self.obj.serialize()`).
    pub(crate) fn state(&self, cx: &gpui::App) -> String {
        match self {
            OpenEditor::Event(e) => e.read(cx).state(cx),
            OpenEditor::Person(e) => e.read(cx).state(cx),
            OpenEditor::Family(e) => e.read(cx).state(cx),
            OpenEditor::Record(e) => {
                let e = e.read(cx);
                format!(
                    "{:?} {:?} {:?} {:?}",
                    e.result(cx),
                    e.note_text(cx),
                    e.record_address(cx),
                    e.changed_records()
                )
            }
            OpenEditor::Reorder(e) => format!("{:?}", e.read(cx).reorder.result()),
            OpenEditor::Media(e) => {
                let e = e.read(cx);
                let records = e.cards.read(cx).changes(cx);
                format!("{:?} {:?} {records:?}", e.media(cx), e.path_text(cx))
            }
            OpenEditor::Note(e) => format!("{:?}", e.read(cx).note(cx)),
        }
    }

    /// Save, as the editor's own button does.
    pub(crate) fn save(&self, cx: &mut gpui::App) {
        let event = EditorEvent::Save { another: false };
        match self {
            OpenEditor::Event(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Person(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Family(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Record(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Reorder(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Media(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Note(e) => e.update(cx, |_, cx| cx.emit(event)),
        }
    }

    pub(crate) fn view(&self) -> gpui::AnyView {
        match self {
            OpenEditor::Event(e) => e.clone().into(),
            OpenEditor::Person(e) => e.clone().into(),
            OpenEditor::Family(e) => e.clone().into(),
            OpenEditor::Record(e) => e.clone().into(),
            OpenEditor::Reorder(e) => e.clone().into(),
            OpenEditor::Media(e) => e.clone().into(),
            OpenEditor::Note(e) => e.clone().into(),
        }
    }
}
