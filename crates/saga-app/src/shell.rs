//! The main window: the left rail, the welcome screen when no tree is open, and, with a tree, the person list beside the person sheet (`crate::sheet_view`).
//!
//! The welcome screen is what Gramps does with its empty database (gramps/gen/db/dummydb.py, `n/a`): the open tree is an `Option`, and without one the window offers New, Open and the recent trees. The family, tree, search and import views come in the next batches (`port/plans/etape-7.md`).
//!
//! Navigation keeps a history of the people shown, with a cursor, as Gramps' navigation views do (gramps/gui/views/navigationview.py, `History` of gramps/gui/navigator… is `n/a`): Go > Back, Forward and Home. The active person is remembered in the tree's metadata (`saga-active-person`) and shown again when the tree is opened; without one, the home person, else the first of the list.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::{
    Context, Entity, FontWeight, PathPromptOptions, PromptLevel, Role, ScrollStrategy,
    SharedString, UniformListScrollHandle, Window, div, prelude::*, px, rgb, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_model::baseobj::Handle;

use crate::app::{self, error_dialog};
use crate::edit;
use crate::family::{FamilySheet, family_of};
use crate::family_view;
use crate::i18n::{gramps, tr};
use crate::pedigree::Pedigree;
use crate::session::{self, OpenError, Tree};
use crate::sheet::{self, PersonSheet, Sourcing};
use crate::sheet_view::{self, Navigate};
use crate::tree_view::{TreeEvent, TreeView};
use crate::{fonts, theme};

/// The metadata key of the tree where Saga keeps the active person.
pub const ACTIVE_PERSON_KEY: &str = "saga-active-person";

/// A row of the person list: a surname group's header, or a person (an index into `tree.people`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListItem {
    Group { surname: String, count: usize },
    Person(usize),
}

/// The height of a person list row.
pub const ROW_HEIGHT: f32 = 30.;

/// The sections of the left rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Person,
    Family,
    Tree,
    Search,
    Exchange,
}

impl Section {
    const ALL: [Section; 5] = [
        Section::Person,
        Section::Family,
        Section::Tree,
        Section::Search,
        Section::Exchange,
    ];

    fn label(self) -> String {
        match self {
            Section::Person => tr("Person"),
            Section::Family => tr("Family"),
            Section::Tree => tr("Tree"),
            Section::Search => tr("Search"),
            Section::Exchange => tr("Import and export"),
        }
    }

    /// Available in this batch.
    fn enabled(self) -> bool {
        matches!(self, Section::Person | Section::Family | Section::Tree)
    }
}

/// The main window's view.
pub struct Workspace {
    tree: Option<Tree>,
    /// A tree being opened on a background thread.
    opening: Option<PathBuf>,
    /// Indexes into `tree.people` of the rows the filter keeps.
    filtered: Vec<usize>,
    filter: Entity<InputState>,
    /// The list's rows: the filtered people under their surname groups.
    items: Vec<ListItem>,
    list_scroll: UniformListScrollHandle,
    selected: Option<String>,
    /// The sheet of the selected person.
    sheet: Option<PersonSheet>,
    /// The people shown, oldest first, and the position of the one shown now.
    history: Vec<Handle>,
    history_pos: usize,
    /// The years and sourcing of the list rows drawn so far.
    extras: HashMap<Handle, (String, Sourcing)>,
    section: Section,
    /// The family the family view shows: the one chosen, else the active person's (`family_of`).
    family_handle: Option<Handle>,
    family: Option<FamilySheet>,
    tree_view: Entity<TreeView>,
    /// The generations the tree view shows.
    generations: usize,
    status: SharedString,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr("Filter by name or ID")));
        cx.subscribe_in(&filter, window, |this, state, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                let text = state.read(cx).value().to_lowercase();
                this.apply_filter(&text);
                cx.notify();
            }
        })
        .detach();
        let tree_view = cx.new(|_| TreeView::new());
        cx.subscribe(&tree_view, |this, _, event: &TreeEvent, cx| {
            this.tree_event(event, cx);
        })
        .detach();
        cx.on_app_quit(|this, _| {
            this.close_current();
            async {}
        })
        .detach();
        Workspace {
            tree: None,
            opening: None,
            filtered: Vec::new(),
            filter,
            items: Vec::new(),
            list_scroll: UniformListScrollHandle::new(),
            selected: None,
            sheet: None,
            history: Vec::new(),
            history_pos: 0,
            extras: HashMap::new(),
            section: Section::Person,
            family_handle: None,
            family: None,
            tree_view,
            generations: 4,
            status: SharedString::default(),
        }
    }

    /// The section shown.
    pub fn section(&self) -> Section {
        self.section
    }

    /// Show a section of the rail: its view is built for the active person.
    pub fn set_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if section.enabled() {
            self.section = section;
            self.refresh_section(cx);
        }
    }

    /// The family view's family.
    pub fn family(&self) -> Option<&FamilySheet> {
        self.family.as_ref()
    }

    /// The tree view.
    pub fn tree_view(&self) -> &Entity<TreeView> {
        &self.tree_view
    }

    /// Show a family in the family view.
    pub fn show_family(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.family_handle = Some(handle.to_owned());
        self.section = Section::Family;
        self.refresh_section(cx);
    }

    /// Build the view of the section shown, for the active person.
    fn refresh_section(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            self.family = None;
            self.tree_view.update(cx, |view, cx| {
                view.set_pedigree(None, cx);
                view.set_preview(None, cx);
            });
            cx.notify();
            return;
        };
        let started = Instant::now();
        match self.section {
            Section::Family => {
                if self.family_handle.is_none() {
                    self.family_handle = self
                        .selected
                        .as_ref()
                        .and_then(|h| tree.db.get_person_from_handle(h).ok())
                        .and_then(|p| family_of(&p));
                }
                self.family = self
                    .family_handle
                    .as_ref()
                    .and_then(|h| FamilySheet::build(&tree.db, h));
                log::debug!("family view built in {} ms", started.elapsed().as_millis());
            }
            Section::Tree => {
                let pedigree = self
                    .selected
                    .as_ref()
                    .and_then(|h| Pedigree::build(&tree.db, h, self.generations));
                log::debug!(
                    "tree of {} generations built in {} ms",
                    self.generations,
                    started.elapsed().as_millis()
                );
                self.tree_view
                    .update(cx, |view, cx| view.set_pedigree(pedigree, cx));
            }
            _ => {}
        }
        cx.notify();
    }

    /// What the tree view asks.
    fn tree_event(&mut self, event: &TreeEvent, cx: &mut Context<Self>) {
        match event {
            TreeEvent::Preview(handle) => {
                let preview = handle.as_ref().and_then(|h| {
                    self.tree
                        .as_ref()
                        .and_then(|tree| PersonSheet::build(&tree.db, h))
                });
                self.tree_view
                    .update(cx, |view, cx| view.set_preview(preview, cx));
            }
            TreeEvent::Activate(handle) => self.select(handle, cx),
            TreeEvent::OpenSheet(handle) => {
                self.section = Section::Person;
                self.select(handle, cx);
            }
            TreeEvent::Generations(generations) => {
                self.generations = *generations;
                self.refresh_section(cx);
            }
        }
    }

    /// The open tree.
    pub fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The rows the list shows, in order.
    pub fn visible_rows(&self) -> Vec<&session::ListRow> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        self.filtered.iter().map(|&i| &tree.people[i]).collect()
    }

    /// The selected person's handle.
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// The selected person's sheet.
    pub fn sheet(&self) -> Option<&PersonSheet> {
        self.sheet.as_ref()
    }

    /// The list's rows, group headers included.
    pub fn items(&self) -> &[ListItem] {
        &self.items
    }

    /// Show a person's sheet, from the list or a link: it joins the history, after the current position.
    pub fn select(&mut self, handle: &str, cx: &mut Context<Self>) {
        if self.show(handle, cx) {
            self.history.truncate(self.history_pos + 1);
            if self.history.last().map(String::as_str) != Some(handle) {
                self.history.push(handle.to_owned());
            }
            self.history_pos = self.history.len() - 1;
        }
    }

    /// Show a person's sheet without touching the history; false when the tree has no such person.
    fn show(&mut self, handle: &str, cx: &mut Context<Self>) -> bool {
        let Some(tree) = &self.tree else {
            return false;
        };
        let started = Instant::now();
        let Some(sheet) = PersonSheet::build(&tree.db, handle) else {
            return false;
        };
        log::debug!(
            "sheet of {handle} built in {} ms",
            started.elapsed().as_millis()
        );
        let family = tree
            .db
            .get_person_from_handle(handle)
            .ok()
            .and_then(|p| family_of(&p));
        self.selected = Some(handle.to_owned());
        self.sheet = Some(sheet);
        self.family_handle = family;
        if let Some(ix) = self.items.iter().position(
            |item| matches!(item, ListItem::Person(i) if tree.people[*i].row.handle == handle),
        ) {
            self.list_scroll.scroll_to_item(ix, ScrollStrategy::Center);
        }
        self.refresh_section(cx);
        true
    }

    /// Whether Go > Back and Go > Forward have somewhere to go.
    pub fn can_go(&self) -> (bool, bool) {
        (
            self.history_pos > 0,
            self.history_pos + 1 < self.history.len(),
        )
    }

    /// Go > Back.
    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.history_pos > 0 {
            self.history_pos -= 1;
            let handle = self.history[self.history_pos].clone();
            self.show(&handle, cx);
        }
    }

    /// Go > Forward.
    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        if self.history_pos + 1 < self.history.len() {
            self.history_pos += 1;
            let handle = self.history[self.history_pos].clone();
            self.show(&handle, cx);
        }
    }

    /// Go > Home: the home person's sheet.
    pub fn go_home(&mut self, cx: &mut Context<Self>) {
        let home = self
            .tree
            .as_ref()
            .and_then(|tree| tree.db.get_default_handle());
        if let Some(home) = home {
            self.select(&home, cx);
        }
    }

    /// After a transaction, an undo or a redo: read the person list again, drop the people that are gone from the history, show the active person again (or the home person, or the first of the list) and rebuild the menus, whose Undo and Redo labels follow the last transaction. `message` goes to the status bar.
    pub fn changed(&mut self, message: Option<String>, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        tree.reload_people();
        self.extras.clear();
        let exists = |h: &str| tree.db.has_handle(saga_db::dbconst::ObjKey::Person, h);
        let current = self.history.get(self.history_pos).cloned();
        self.history.retain(|h| exists(h));
        self.history_pos = current
            .as_ref()
            .and_then(|c| self.history.iter().position(|h| h == c))
            .unwrap_or(self.history.len().saturating_sub(1));
        let family_gone = self
            .family_handle
            .as_ref()
            .is_some_and(|h| !tree.db.has_handle(saga_db::dbconst::ObjKey::Family, h));
        let show = self
            .selected
            .clone()
            .filter(|h| exists(h))
            .or_else(|| self.history.get(self.history_pos).cloned())
            .or_else(|| {
                tree.db
                    .get_default_handle()
                    .filter(|h| !h.is_empty() && exists(h))
            })
            .or_else(|| tree.people.first().map(|row| row.row.handle.clone()));
        let text = self.filter.read(cx).value().to_lowercase();
        self.apply_filter(&text);
        let family = self.family_handle.clone();
        match show {
            Some(handle) => {
                if self.history.is_empty() {
                    self.select(&handle, cx);
                } else {
                    self.show(&handle, cx);
                }
            }
            None => {
                self.selected = None;
                self.sheet = None;
            }
        }
        // The family view stays on its family while it exists.
        if !family_gone && family.is_some() && self.section == Section::Family {
            self.family_handle = family;
        }
        self.refresh_section(cx);
        if let Some(message) = message {
            self.status = SharedString::from(message);
        }
        cx.defer(app::set_menus);
        cx.notify();
    }

    /// The labels of Edit > Undo and Edit > Redo, `None` when there is nothing to undo or redo.
    pub fn undo_labels(&self) -> (Option<String>, Option<String>) {
        match &self.tree {
            Some(tree) if !tree.readonly => {
                (edit::undo_label(&tree.db), edit::redo_label(&tree.db))
            }
            _ => (None, None),
        }
    }

    /// Edit > Undo.
    pub fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        let label = edit::undo_label(&tree.db);
        match tree.db.undo() {
            Ok(true) => self.changed(label, cx),
            Ok(false) => {}
            Err(error) => self.db_error(&error, window, cx),
        }
    }

    /// Edit > Redo.
    pub fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        let label = edit::redo_label(&tree.db);
        match tree.db.redo() {
            Ok(true) => self.changed(label, cx),
            Ok(false) => {}
            Err(error) => self.db_error(&error, window, cx),
        }
    }

    /// The result of a save or a deletion: the change shown, or the dialog of its refusal.
    pub fn saved(
        &mut self,
        result: edit::Saved,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match result {
            Ok(message) => {
                self.changed(message, cx);
                true
            }
            Err(edit::SaveError::Dialog { title, text }) => {
                drop(window.prompt(
                    PromptLevel::Critical,
                    &title,
                    Some(&text),
                    &[gramps("Close").as_str()],
                    cx,
                ));
                false
            }
            Err(edit::SaveError::Db(error)) => {
                self.db_error(&error, window, cx);
                false
            }
        }
    }

    fn db_error(&mut self, error: &saga_db::DbError, window: &mut Window, cx: &mut Context<Self>) {
        log::error!("database error: {error}");
        drop(window.prompt(
            PromptLevel::Critical,
            &tr("The change could not be saved"),
            Some(&error.to_string()),
            &[gramps("Close").as_str()],
            cx,
        ));
    }

    /// Delete the active person, after Gramps' question (`ListView.remove_selected_objects`).
    pub fn delete_person(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(tree), Some(handle)) = (&self.tree, self.selected.clone()) else {
            return;
        };
        if tree.readonly {
            return;
        }
        let Ok(person) = tree.db.get_person_from_handle(&handle) else {
            return;
        };
        let (title, text, button) = edit::delete_person_question(&person);
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&text),
            &[button.as_str(), tr("Cancel").as_str()],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.delete_person_now(&handle, window, cx)
                });
            }
        })
        .detach();
    }

    /// Delete a person without asking.
    pub fn delete_person_now(&mut self, handle: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        let result = edit::delete_person(&mut tree.db, handle);
        if result.is_ok() && self.selected.as_deref() == Some(handle) {
            self.selected = None;
        }
        self.saved(result, window, cx);
    }

    /// Keep the rows whose name or ID contains `text` (lower case), under their surname groups.
    pub fn apply_filter(&mut self, text: &str) {
        self.filter_rows(text);
        self.items.clear();
        let Some(tree) = &self.tree else {
            return;
        };
        let mut start = 0;
        while start < self.filtered.len() {
            let surname = &tree.people[self.filtered[start]].row.surname;
            let end = self.filtered[start..]
                .iter()
                .position(|&i| &tree.people[i].row.surname != surname)
                .map_or(self.filtered.len(), |n| start + n);
            self.items.push(ListItem::Group {
                surname: surname.clone(),
                count: end - start,
            });
            self.items.extend(
                self.filtered[start..end]
                    .iter()
                    .map(|&i| ListItem::Person(i)),
            );
            start = end;
        }
    }

    fn filter_rows(&mut self, text: &str) {
        let Some(tree) = &self.tree else {
            self.filtered.clear();
            return;
        };
        self.filtered = if text.is_empty() {
            (0..tree.people.len()).collect()
        } else {
            tree.people
                .iter()
                .enumerate()
                .filter(|(_, row)| row.search.contains(text))
                .map(|(i, _)| i)
                .collect()
        };
    }

    /// Show a tree that has been opened, or the error that kept it closed. A locked tree asks whether to break the lock, as gramps/gui/dbman.py does.
    pub fn loaded(
        &mut self,
        path: PathBuf,
        result: Result<Tree, OpenError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opening = None;
        match result {
            Ok(tree) => self.set_tree(tree, window, cx),
            Err(error @ OpenError::Locked(_)) => {
                let answer = window.prompt(
                    PromptLevel::Warning,
                    &error.title(),
                    Some(&error.message()),
                    &[tr("Break lock").as_str(), tr("Cancel").as_str()],
                    cx,
                );
                cx.spawn_in(window, async move |this, cx| {
                    if answer.await == Ok(0) {
                        let _ = this.update_in(cx, |this, window, cx| {
                            this.open_path(path, true, window, cx)
                        });
                    }
                })
                .detach();
            }
            Err(error) => {
                if matches!(error, OpenError::Missing(_)) {
                    saga_db::recentfiles::remove_filename(&path.to_string_lossy());
                    cx.defer(app::set_menus);
                }
                error_dialog(window, &error, cx);
            }
        }
        cx.notify();
    }

    /// Replace the open tree.
    pub fn set_tree(&mut self, tree: Tree, window: &mut Window, cx: &mut Context<Self>) {
        self.close_current();
        window.set_window_title(&format!("{} — Saga", tree.title));
        self.status =
            SharedString::from(tr("People: %d").replace("%d", &tree.people.len().to_string()));
        let remembered = tree
            .db
            .get_metadata(ACTIVE_PERSON_KEY, serde_json::Value::Null)
            .as_str()
            .map(str::to_owned);
        let start = remembered
            .filter(|h| tree.db.has_handle(saga_db::dbconst::ObjKey::Person, h))
            .or_else(|| tree.db.get_default_handle().filter(|h| !h.is_empty()))
            .or_else(|| tree.people.first().map(|row| row.row.handle.clone()));
        self.tree = Some(tree);
        let text = self.filter.read(cx).value().to_lowercase();
        self.apply_filter(&text);
        if let Some(start) = start {
            self.select(&start, cx);
        }
        cx.defer(app::set_menus);
        cx.notify();
    }

    /// Remember the active person in the tree's metadata, then close the tree.
    fn close_current(&mut self) {
        if let Some(mut tree) = self.tree.take() {
            if let Some(active) = &self.selected
                && !tree.readonly
            {
                tree.db
                    .set_metadata(ACTIVE_PERSON_KEY, serde_json::Value::from(active.as_str()));
            }
            tree.close();
        }
        self.items.clear();
        self.filtered.clear();
        self.selected = None;
        self.sheet = None;
        self.history.clear();
        self.history_pos = 0;
        self.extras.clear();
        self.family_handle = None;
        self.family = None;
    }

    /// File > Close.
    pub fn close_tree(&mut self, cx: &mut Context<Self>) {
        self.close_current();
        self.section = Section::Person;
        self.refresh_section(cx);
        self.status = SharedString::default();
        cx.notify();
    }

    /// Open the tree at `path` on a background thread; the window stays responsive.
    pub fn open_path(
        &mut self,
        path: PathBuf,
        force_unlock: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.as_ref().is_some_and(|tree| tree.path == path) {
            return;
        }
        self.opening = Some(path.clone());
        self.status =
            SharedString::from(tr("Opening %s…").replace("%s", &path.display().to_string()));
        cx.notify();
        let (tx, rx) = mpsc::channel();
        let thread_path = path.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let result = session::read_tree(&thread_path, force_unlock);
            let _ = tx.send((result, started.elapsed()));
        });
        cx.spawn_in(window, async move |this, cx| {
            let (result, took) = loop {
                match rx.try_recv() {
                    Ok(message) => break message,
                    Err(mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(10))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            };
            log::info!("opened {} in {} ms", path.display(), took.as_millis());
            let _ = this.update_in(cx, |this, window, cx| {
                let result = result.and_then(session::open_prepared);
                this.loaded(path, result, window, cx)
            });
        })
        .detach();
    }

    /// File > Open…: the platform's file dialog, then [`Self::open_path`].
    pub fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Open"))),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.open_path(path, false, window, cx)
                });
            }
        })
        .detach();
    }

    /// File > New Family Tree…: the platform's save dialog, then a new `.saga` file.
    pub fn new_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let directory = dirs_home();
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{}.saga", tr("Family Tree"))));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update_in(cx, |this, window, cx| match session::create_tree(&path) {
                    Ok(tree) => this.set_tree(tree, window, cx),
                    Err(error) => error_dialog(window, &error, cx),
                });
            }
        })
        .detach();
    }

    fn render_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rail = div()
            .id("rail")
            .role(Role::Navigation)
            .aria_label(tr("Views"))
            .w(px(168.))
            .h_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .bg(rgb(theme::PANEL))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .px_2()
                    .pb_4()
                    .font_family(fonts::TITLE)
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ACCENT))
                    .child("Saga"),
            );
        for section in Section::ALL {
            let active = self.section == section && self.tree.is_some();
            let enabled = section.enabled() && self.tree.is_some();
            rail = rail.child(
                div()
                    .id(SharedString::from(format!("rail-{section:?}")))
                    .role(Role::Button)
                    .aria_label(section.label())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .when(active, |d| {
                        d.bg(rgb(theme::ACCENT_TINT)).text_color(rgb(theme::ACCENT))
                    })
                    .when(!active && enabled, |d| {
                        d.text_color(rgb(theme::INK))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                    })
                    .when(!enabled, |d| d.text_color(rgb(theme::LINE)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if enabled {
                            this.set_section(section, cx);
                        }
                    }))
                    .child(section.label()),
            );
        }
        rail
    }

    fn render_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, label: String| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label.clone())
                .px_4()
                .py_2()
                .rounded_md()
                .bg(rgb(theme::ACCENT))
                .text_color(rgb(theme::PANEL))
                .text_sm()
                .cursor_pointer()
                .child(label)
        };
        let mut recent = div()
            .id("recent")
            .role(Role::List)
            .aria_label(tr("Recent family trees"))
            .flex()
            .flex_col()
            .w(px(460.))
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL));
        let items = session::recent_trees();
        if items.is_empty() {
            recent = recent.child(
                div()
                    .p_4()
                    .text_sm()
                    .text_color(rgb(theme::MUTED))
                    .child(tr("No recent family tree")),
            );
        }
        for (i, item) in items.into_iter().enumerate() {
            let path = PathBuf::from(&item.path);
            recent = recent.child(
                div()
                    .id(("recent-item", i))
                    .role(Role::ListItem)
                    .aria_label(item.name.clone())
                    .flex()
                    .flex_col()
                    .px_4()
                    .py_2()
                    .when(i > 0, |d| d.border_t_1().border_color(rgb(theme::LINE)))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_path(path.clone(), false, window, cx)
                    }))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::INK))
                            .child(item.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::MUTED))
                            .child(item.path.clone()),
                    ),
            );
        }
        div()
            .id("welcome")
            .role(Role::Main)
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_6()
            .child(
                div()
                    .font_family(fonts::TITLE)
                    .text_3xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .child(tr("Welcome to Saga")),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        button("welcome-new", tr("New Family Tree…"))
                            .on_click(cx.listener(|this, _, window, cx| this.new_tree(window, cx))),
                    )
                    .child(
                        button("welcome-open", tr("Open…")).on_click(
                            cx.listener(|this, _, window, cx| this.open_dialog(window, cx)),
                        ),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ACCENT))
                    .child(tr("Open Recent").to_uppercase()),
            )
            .child(recent)
            .when_some(self.opening.as_ref(), |d, _| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::MUTED))
                        .child(self.status.clone()),
                )
            })
    }

    fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("people")
            .role(Role::List)
            .aria_label(gramps("People"))
            .w(px(280.))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(0xfbfbf9))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_baseline()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::INK))
                                    .child(gramps("People")),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(self.filtered.len().to_string()),
                            ),
                    )
                    .child(Input::new(&self.filter))
                    .child(render_legend()),
            )
            .child(
                uniform_list(
                    "people-list",
                    self.items.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_rows(range, cx)
                    }),
                )
                .track_scroll(&self.list_scroll)
                .px_2()
                .flex_1(),
            )
    }

    /// The list rows in `range`; the years and sourcing of the people drawn are computed then, and kept.
    fn render_rows(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let mut rows = Vec::with_capacity(range.len());
        for ix in range {
            let row = match &self.items[ix] {
                ListItem::Group { surname, count } => {
                    let surname = if surname.is_empty() {
                        tr("(no surname)")
                    } else {
                        surname.clone()
                    };
                    div()
                        .id(ix)
                        .role(Role::Heading)
                        .aria_label(format!("{surname}, {count}"))
                        .h(px(ROW_HEIGHT))
                        .px_2p5()
                        .flex()
                        .items_end()
                        .pb_1()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::MUTED))
                        .child(format!("{} · {count}", surname.to_uppercase()))
                        .into_any_element()
                }
                ListItem::Person(i) => {
                    let row = &tree.people[*i];
                    let handle = row.row.handle.clone();
                    let (years, sourcing) = self
                        .extras
                        .entry(handle.clone())
                        .or_insert_with(|| sheet::list_extras(&tree.db, &handle))
                        .clone();
                    let is_selected = self.selected.as_deref() == Some(handle.as_str());
                    let given = if row.row.given_name.is_empty() {
                        row.label.clone()
                    } else {
                        row.row.given_name.clone()
                    };
                    div()
                        .id(ix)
                        .role(Role::ListItem)
                        .aria_label(format!(
                            "{}, {years}, {}, {}",
                            row.label,
                            row.row.gramps_id,
                            sheet_view::sourcing_label(sourcing)
                        ))
                        .h(px(ROW_HEIGHT))
                        .px_2p5()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(9.))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .when(is_selected, |d| {
                            d.bg(rgb(theme::ACCENT_TINT))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0b4f49))
                        })
                        .when(!is_selected, |d| {
                            d.text_color(rgb(theme::INK))
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| this.select(&handle, cx)))
                        .child(
                            div()
                                .size(px(8.))
                                .flex_none()
                                .rounded_full()
                                .bg(rgb(sheet_view::sourcing_color(sourcing))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(given),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(rgb(theme::MUTED))
                                .child(years),
                        )
                        .into_any_element()
                }
            };
            rows.push(row);
        }
        rows
    }

    fn render_person(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (back, forward) = self.can_go();
        let nav_button = |id: &'static str, label: String, glyph: &'static str, enabled: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .px_3()
                .py_1()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(0xd5dadf))
                .bg(rgb(theme::PANEL))
                .text_color(rgb(if enabled { theme::INK } else { theme::LINE }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(glyph)
        };
        let title = self
            .tree
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_default();
        let navigate = |handle: Handle| -> Navigate {
            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                this.section = Section::Person;
                this.select(&handle, cx);
            }))
        };
        let family_navigate = |handle: Handle| -> Navigate {
            Box::new(cx.listener(move |this: &mut Self, _, _, cx| this.show_family(&handle, cx)))
        };
        let toolbar = div()
            .h(px(56.))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_7()
            .child(
                nav_button("go-back", menu_label("_Back"), "‹", back)
                    .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
            )
            .child(
                nav_button("go-forward", menu_label("_Forward"), "›", forward)
                    .on_click(cx.listener(|this, _, _, cx| this.go_forward(cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(title),
            );
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(match self.section {
                Section::Family => match &self.family {
                    Some(family) => family_view::render(family, &navigate, &family_navigate),
                    None => div()
                        .flex_1()
                        .p_8()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No family."))
                        .into_any_element(),
                },
                Section::Tree => self.tree_view.clone().into_any_element(),
                _ => match &self.sheet {
                    Some(sheet) => sheet_view::render(sheet, &navigate, &family_navigate),
                    None => div()
                        .flex_1()
                        .p_8()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No person is selected."))
                        .into_any_element(),
                },
            })
    }
}

/// The legend of the list's dots: how well the civil status is sourced.
fn render_legend() -> impl IntoElement {
    let entry = |sourcing: Sourcing, label: String| {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .size(px(8.))
                    .rounded_full()
                    .bg(rgb(sheet_view::sourcing_color(sourcing))),
            )
            .child(label)
    };
    div()
        .flex()
        .gap_3()
        .text_size(px(12.))
        .text_color(rgb(theme::MUTED))
        .child(entry(Sourcing::Complete, tr("Complete")))
        .child(entry(Sourcing::Partial, tr("Partial")))
        .child(entry(Sourcing::None, tr("No source")))
}

/// A menu label from a Gramps msgid with a mnemonic: the translation without its underscore.
pub fn menu_label(msgid: &str) -> String {
    tr(msgid).replace('_', "")
}

/// The user's home directory, where New… proposes to save.
fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = if self.tree.is_some() {
            div()
                .flex()
                .flex_1()
                .overflow_hidden()
                .when(self.section == Section::Person, |d| {
                    d.child(self.render_list(cx))
                })
                .child(self.render_person(cx))
                .into_any_element()
        } else {
            self.render_welcome(cx).into_any_element()
        };
        div()
            .id("workspace")
            .role(Role::Application)
            .aria_label("Saga")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::BG))
            .font_family(fonts::TEXT)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(self.render_rail(cx))
                    .child(body),
            )
            .child(
                div()
                    .id("status")
                    .role(Role::Status)
                    .h(px(26.))
                    .px_4()
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(theme::PANEL))
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child(self.status.clone()),
            )
    }
}
