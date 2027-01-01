//! What the components of the sheet receive from the window: what each click does, and what is open.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{AnyElement, Bounds, Pixels};
use saga_calc::records::Act;
use saga_model::baseobj::Handle;

use crate::person::history;
use crate::person::sheet::components::todo::TodoFrame;
use crate::ui::click::{DropFiles, MouseDownOut, Navigate};
use crate::ui::tags::TagMarks;

/// The editing actions of the sheet, when the tree can be changed: open the D7 editor on an event (or a new one), open the person editor.
pub struct SheetEdit<'a> {
    pub event: &'a dyn Fn(Option<Handle>) -> Navigate,
    /// "+ Record" on an event: "Add a record".
    pub record: &'a dyn Fn(Handle) -> Navigate,
    /// Whether a source is the record of an event, or another source about it.
    pub is_record: &'a dyn Fn(Handle, Act, bool) -> Navigate,
    pub person: &'a dyn Fn() -> Navigate,
    /// Open the family editor on a family, or on a new one: with the person as child (`add_parents`), or as spouse (`add_spouse`).
    pub family: &'a dyn Fn(FamilyEdit) -> Navigate,
    /// "Merge with…": the search for the other person, then the merge (D11).
    pub merge: &'a dyn Fn() -> Navigate,
    /// Open the name form on a name of the sheet (by index, the primary name first), or on a new one.
    pub name: &'a dyn Fn(Option<usize>) -> Navigate,
    /// Open the association form on an association (by index in the person's list), or on a new one.
    pub association: &'a dyn Fn(Option<usize>) -> Navigate,
    /// "Set Home Person", offered when the person is not the home person already.
    pub set_home: &'a dyn Fn() -> Navigate,
    /// "Delete Person…": Gramps' question, then the deletion.
    pub delete: &'a dyn Fn() -> Navigate,
    /// "+ Document": files added to the person's gallery.
    pub add_media: &'a dyn Fn() -> Navigate,
    /// The photo of someone without one: choose a file, or drop it.
    pub add_portrait: &'a dyn Fn() -> Navigate,
    pub drop_portrait: &'a dyn Fn() -> DropFiles,
    /// Whether the menu of "Add…" is open, what opens or closes it, and what closes it on a click outside.
    pub add_open: bool,
    pub toggle_add: &'a dyn Fn() -> Navigate,
    pub close_add: &'a dyn Fn() -> MouseDownOut,
}

/// What the family editor opens on, from the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FamilyEdit {
    Family(Handle),
    /// A family, on one of its events.
    Event(Handle, Handle),
    Parents,
    Spouse,
    /// The Reorder Relationships dialog.
    Reorder,
}

/// Where the bar of `pinned` stands, kept by the window between two drawings of the sheet.
#[derive(Default)]
pub struct Pinned {
    /// Whether the name is above the top of the page: the bar is then shown.
    pub(crate) passed: Cell<bool>,
    /// The page was just scrolled to its associations: they must not stay under the bar.
    pub(crate) clear_associations: Cell<bool>,
}

/// What the workspace adds around the sheet: where its menu goes, the open forms, and the width the sheet has.
pub struct SheetFrame<'a> {
    /// "Show in the tree".
    pub in_tree: &'a dyn Fn() -> Navigate,
    /// "Reports": the Reports section, on this person.
    pub reports: &'a dyn Fn() -> Navigate,
    /// "Relationship with…": the Relationship Calculator, about this person.
    pub relationship: &'a dyn Fn() -> Navigate,
    /// "Search on other sites…", on the whole life or on one event; `None` for someone who may be alive.
    pub search: Option<&'a dyn Fn(Option<Handle>) -> Navigate>,
    /// Opens or closes the menu "•••".
    pub toggle_more: &'a dyn Fn() -> Navigate,
    /// When that menu is open, what closes it on a click outside.
    pub more: Option<MouseDownOut>,
    /// Someone else is editing the person: "Edit" and "Add…" are shown, but closed.
    pub locked: bool,
    /// The panel "To do".
    pub todo: TodoFrame<'a>,
    /// Whether the life shows the events of the close family, and what changes it.
    pub with_family: bool,
    pub toggle_family: Navigate,
    /// The history among the events of the life.
    pub history: HistoryFrame<'a>,
    /// Where the page is scrolled, and where its associations are drawn, which the menu "Add…" scrolls to.
    pub scroll: &'a gpui::ScrollHandle,
    pub associations: &'a Rc<Cell<Bounds<Pixels>>>,
    /// The bar that keeps the name in sight.
    pub pinned: &'a Rc<Pinned>,
    /// The other names, under the tags.
    pub names: NamesFrame,
    /// "+ Tag" and the open tag form.
    pub tags: TagMarks,
    /// The open association form, with the index of the association it edits.
    pub association_form: Option<(Option<usize>, AnyElement)>,
    pub width: f32,
    /// The map of the person's places (`crate::places::place_map::PlaceMap`, compact), drawn when the sheet has places.
    pub map: Option<AnyElement>,
}

/// The other names of the person: their form, and whether all of them are shown when they are many.
pub struct NamesFrame {
    /// The open name form, with the index of the name it edits.
    pub form: Option<(Option<usize>, AnyElement)>,
    pub open: bool,
    pub toggle: Navigate,
}

/// The history on the timeline (`crate::person::history`): whether it is shown, what the tables have, and what the clicks do.
pub struct HistoryFrame<'a> {
    pub shown: bool,
    pub toggle: Navigate,
    pub data: Option<&'a history::SheetHistory>,
    /// The item of the line whose panel is open.
    pub open: Option<&'a str>,
    /// Opens or closes the panel of a line.
    pub open_line: &'a dyn Fn(String) -> Navigate,
    /// Hides an event on every sheet.
    pub hide: &'a dyn Fn(String) -> Navigate,
    /// Asks Wikidata: for what is missing, or again for everything.
    pub search: &'a dyn Fn(bool) -> Navigate,
    /// Where a running search stands, and whether it was asked to stop.
    pub searching: Option<(crate::tools::model::places::LookupProgress, bool)>,
    /// Stops the running search.
    pub stop: &'a dyn Fn() -> Navigate,
    /// Why the last search ended early.
    pub error: Option<String>,
}
