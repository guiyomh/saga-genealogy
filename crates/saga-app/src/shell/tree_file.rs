//! The tree open in the window: what follows a change, undo and redo, deleting a person, the list filter, opening, closing and backing up the tree.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::session::dirs_home;
use crate::shell::menus;

impl Workspace {
    /// After a transaction, an undo or a redo: read the person list again, drop the people that are gone from the history, show the active person again (or the home person, or the first of the list) and rebuild the menus, whose Undo and Redo labels follow the last transaction. `message` goes to the status bar.
    pub fn changed(&mut self, message: Option<String>, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        // Its "Undo" is about the change before this one.
        self.record_toast = None;
        let combined = tree.db.take_combined();
        tree.reload_people();
        self.tools
            .update(cx, |view, cx| view.refresh_records(&tree.db, cx));
        self.extras.clear();
        for view in self.lists.values() {
            view.update(cx, |view, _| view.invalidate());
        }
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
        self.refresh_media_editors(cx);
        if let Some(view) = &self.document {
            let index = view.read(cx).index;
            self.show_document(index, cx);
        }
        self.index_tree(cx);
        if combined {
            self.toast(
                tr("Saved, with what someone else had changed on this record."),
                cx,
            );
        }
        if !self.search.read(cx).rules.is_empty() {
            self.search.update(cx, |panel, cx| panel.rules_changed(cx));
        }
        if let Some(message) = message {
            self.status = SharedString::from(message);
        }
        cx.defer(menus::set_menus);
        cx.notify();
    }

    /// The labels of Undo and Edit > Redo, `None` when there is nothing to undo or redo.
    pub fn undo_labels(&self) -> (Option<String>, Option<String>) {
        match &self.tree {
            Some(tree) if !tree.readonly => {
                (edit::undo_label(&tree.db), edit::redo_label(&tree.db))
            }
            _ => (None, None),
        }
    }

    /// Undo.
    pub fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.tree.as_mut().filter(|tree| !tree.readonly) else {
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
        let Some(tree) = self.tree.as_mut().filter(|tree| !tree.readonly) else {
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
                    &[tr("Close").as_str()],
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

    pub(super) fn db_error(
        &mut self,
        error: &saga_db::DbError,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let saga_db::DbError::Conflict(conflicts) = error {
            return self.ask_to_choose(conflicts, cx);
        }
        log::error!("database error: {error}");
        let text = match error {
            saga_db::DbError::Changed => tr(
                "Someone else has changed or deleted this since: it cannot be done here any more.",
            ),
            error => error.to_string(),
        };
        drop(window.prompt(
            PromptLevel::Critical,
            &tr("The change could not be saved"),
            Some(&text),
            &[tr("Close").as_str()],
            cx,
        ));
        // What cannot be undone any more is forgotten.
        cx.defer(menus::set_menus);
    }

    /// Delete the active person, after Gramps' question (`ListView.remove_selected_objects`).
    pub fn delete_person(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(handle) = self.selected.clone() {
            self.ask_delete_person(handle, window, cx);
        }
    }

    /// Gramps' question before deleting a person (`delete_person_question`), answered Yes or No, then the deletion on Yes.
    pub fn ask_delete_person(
        &mut self,
        handle: Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let Ok(person) = tree.db.get_person_from_handle(&handle) else {
            return;
        };
        let (title, text, _) = edit::delete_person_question(&person);
        // Yes or No, at the user's request, where Gramps offers "Delete" and "Cancel" (`port/notes.md`, M7).
        let (yes, no) = (tr("_Yes").replace('_', ""), tr("_No").replace('_', ""));
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&text),
            &[yes.as_str(), no.as_str()],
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
        let extras = &mut self.extras;
        let sourcing = self.sourcing_filter;
        self.filtered = tree
            .people
            .iter()
            .enumerate()
            .filter(|(_, row)| row.matches(text))
            .filter(|(_, row)| {
                sourcing.is_none_or(|wanted| {
                    extras
                        .entry(row.row.handle.clone())
                        .or_insert_with(|| sheet::list_extras(&tree.db, &row.row.handle))
                        .1
                        == wanted
                })
            })
            .map(|(i, _)| i)
            .collect();
    }

    /// The civil status filter of the person list.
    pub fn sourcing_filter(&self) -> Option<Sourcing> {
        self.sourcing_filter
    }

    /// Keep only the people whose civil status is sourced so, or everyone with `None`. Choosing the filter shown clears it.
    pub fn set_sourcing_filter(&mut self, sourcing: Option<Sourcing>, cx: &mut Context<Self>) {
        let started = Instant::now();
        self.sourcing_filter = sourcing;
        let text = self.filter.read(cx).value().to_lowercase();
        self.apply_filter(&text);
        log::debug!(
            "civil status filter applied in {} ms",
            started.elapsed().as_millis()
        );
        cx.notify();
    }

    /// Show a tree that has been opened, or the error that kept it closed. A locked tree asks whether to break the lock, as gramps/gui/dbman.py does, in the D28 dialog.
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
            Err(OpenError::Locked(locked)) => {
                let question = crate::start::lock_dialog::LockQuestion::new(&locked);
                self.show_dialog(Some(welcome::Dialog::Lock(question)), cx);
            }
            Err(error) => {
                if matches!(error, OpenError::Missing(_)) {
                    saga_db::recentfiles::remove_filename(&path.to_string_lossy());
                    cx.defer(menus::set_menus);
                }
                error_dialog(window, &error, cx);
            }
        }
        cx.notify();
    }

    /// Replace the open tree.
    pub fn set_tree(&mut self, tree: Tree, window: &mut Window, cx: &mut Context<Self>) {
        self.close_current();
        self.keep_sharing_only(&tree.path);
        self.show_image_batch(cx);
        self.show_web_batch(cx);
        // The lists hold the rows, the selection and the rules of the tree just closed.
        self.refresh_section(cx);
        window.set_window_title(&format!("{} — Saga", tree.title));
        self.status =
            SharedString::from(tr("People: %d").replace("%d", &tree.people.len().to_string()));
        let start = settings::active_person(&tree.db)
            .filter(|h| tree.db.has_handle(saga_db::dbconst::ObjKey::Person, h))
            .or_else(|| tree.db.get_default_handle().filter(|h| !h.is_empty()))
            .or_else(|| tree.people.first().map(|row| row.row.handle.clone()));
        let writable = !tree.readonly;
        let photos = MediaPaths::of(&tree.db);
        let thumbs = self.thumbs.clone();
        self.tree_view.update(cx, |view, _| {
            view.set_writable(writable);
            view.set_photo_source(photos, thumbs);
        });
        self.editors.clear();
        self.drafts.clear();
        self.drafts_over.clear();
        self.opened.clear();
        self.backed_up = (Instant::now(), tree.db.has_changed);
        self.tree = Some(tree);
        self.offer_media_folder();
        self.share_again();
        self.open_assistant_door(cx);
        let text = self.filter.read(cx).value().to_lowercase();
        self.apply_filter(&text);
        if let Some(start) = start {
            self.select(&start, cx);
        }
        self.refresh_section(cx);
        self.tree_view
            .update(cx, |view, cx| view.set_search_index(None, cx));
        self.search.update(cx, |panel, cx| {
            panel.set_index(None, cx);
            if !panel.rules.is_empty() {
                panel.rules_changed(cx);
            }
        });
        self.index_tree(cx);
        let title = self
            .tree
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_default();
        self.exchange
            .update(cx, |panel, cx| panel.set_title(&title, window, cx));
        self.refresh_exchange(cx);
        self.refresh_preferences(window, cx);
        cx.defer(menus::set_menus);
        cx.notify();
    }

    /// Leave Saga: the backup on exit, then the tree closes and its lock goes. Nothing is left to do the second time.
    pub(super) fn leave(&mut self) {
        if crate::settings::get_bool("database.backup-on-exit") {
            self.autobackup();
        }
        self.close_current();
        self.end_collaboration();
    }

    /// An automatic backup when its time has come (`preferences`, "Autobackup").
    pub(super) fn backup_tick(&mut self, cx: &mut Context<Self>) {
        if crate::settings::autobackup_interval()
            .is_some_and(|interval| self.backed_up.0.elapsed() >= interval)
        {
            self.autobackup();
            cx.notify();
        }
    }

    /// `ViewManager.autobackup`: a backup of the open tree, only when it changed since the last one. The time asleep does not count, so Gramps' delay after a wake-up is not needed.
    pub fn autobackup(&mut self) -> Option<PathBuf> {
        self.backed_up.0 = Instant::now();
        // The tree visited has its backups on its own computer.
        if self.collaboration.visiting().is_some() {
            return None;
        }
        let tree = self.tree.as_mut()?;
        if tree.db.has_changed <= self.backed_up.1 {
            return None;
        }
        self.backed_up.1 = tree.db.has_changed;
        match crate::tools::model::backup::autobackup(&mut tree.db, &tree.path, &tree.title) {
            Ok(path) => {
                self.status = SharedString::from(
                    tr("Backup saved: %s").replace("%s", &path.display().to_string()),
                );
                Some(path)
            }
            Err(error) => {
                log::error!("automatic backup: {error}");
                self.status = SharedString::from(tr("Error saving backup data"));
                None
            }
        }
    }

    /// `UiState.modify_statusbar`: the active object's ID and name and, for a person, the relationship to the home person when the preferences ask for it.
    pub fn active_label(&self, cx: &gpui::App) -> Option<String> {
        let tree = self.tree.as_ref()?;
        let (kind, handle) = match self.section {
            Section::Person | Section::Tree => (ObjKey::Person, self.selected.clone()?),
            Section::Family => (ObjKey::Family, self.family_handle.clone()?),
            section => {
                let view = self.lists.get(&section)?.read(cx);
                let handle = view.selected()?;
                (view.row_key(handle), handle.to_owned())
            }
        };
        let label = saga_calc::utils_db::navigation_label(&tree.db, kind.class_name(), &handle)
            .ok()
            .flatten()?;
        let wanted = kind == ObjKey::Person && crate::settings::get_int("interface.statusbar") > 1;
        let relation = self
            .sheet
            .as_ref()
            .filter(|sheet| wanted && sheet.card.handle == handle)
            .and_then(|sheet| sheet.relationship());
        Some(match relation {
            Some((text, _)) => format!("{label} ({})", text.trim()),
            None => label,
        })
    }

    /// Remember the active person in the tree's metadata, then close the tree.
    pub(super) fn close_current(&mut self) {
        let leaves = self.tree.is_some() && self.importing.is_none();
        self.assistant_door = None;
        if let Some(mut tree) = self.tree.take() {
            if let Some(active) = &self.selected
                && !tree.readonly
            {
                settings::set_active_person(&mut tree.db, active);
            }
            tree.close();
        }
        if leaves {
            self.tree_left();
        }
        // A batch of images stops with its tree.
        self.image_batch = None;
        self.web_batch = None;
        self.editors.clear();
        self.drafts.clear();
        self.drafts_over.clear();
        self.opened.clear();
        self.items.clear();
        self.filtered.clear();
        self.selected = None;
        self.sheet = None;
        self.history.clear();
        self.history_pos = 0;
        self.extras.clear();
        self.family_handle = None;
        self.family = None;
        self.document = None;
        self.index_generation += 1;
    }

    /// File > Close.
    pub fn close_tree(&mut self, cx: &mut Context<Self>) {
        self.places_dialog = None;
        self.alike_places = None;
        self.close_current();
        self.show_image_batch(cx);
        self.show_web_batch(cx);
        crate::settings::clear_name_formats();
        if let Some(view) = &self.preferences {
            view.update(cx, |view, cx| {
                view.tree = None;
                cx.notify();
            });
        }
        self.search
            .update(cx, |panel, cx| panel.set_index(None, cx));
        self.section = Section::Person;
        self.refresh_section(cx);
        self.status = SharedString::default();
        cx.notify();
    }

    /// Open the tree at `path` in place of the open one, after a question when that would lose unsaved input.
    pub fn open_path(
        &mut self,
        path: PathBuf,
        force_unlock: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.as_ref().is_some_and(|tree| tree.path == path) || self.importing.is_some() {
            return;
        }
        // A forced lock follows a question about the same tree, which came after this one.
        if !force_unlock && self.has_unsaved_input(cx) {
            return self.ask_before_replacing(path, window, cx);
        }
        self.read_path(path, force_unlock, window, cx)
    }

    /// Whether an editor, shown or kept as a draft, holds something that opening another tree would lose; never when the preferences say not to ask.
    pub(crate) fn has_unsaved_input(&self, cx: &gpui::App) -> bool {
        !crate::settings::get_bool("interface.dont-ask")
            && self
                .editors
                .iter()
                .map(|(_, editor, _)| editor)
                .chain(self.drafts.values())
                .chain(self.drafts_over.values().map(|(_, editor, _)| editor))
                .any(|editor| self.data_has_changed(editor, cx))
    }

    /// Ask before the tree at `path` takes the place of one with unsaved input.
    fn ask_before_replacing(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let answer = window.prompt(
            PromptLevel::Warning,
            &tr("Open %s without saving?").replace("%s", &name),
            Some(&tr(
                "What you typed in the open tree and did not save will be lost.",
            )),
            &[tr("Open without saving").as_str(), tr("Cancel").as_str()],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(0) = answer.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.read_path(path, false, window, cx)
                });
            }
        })
        .detach();
    }

    /// Read the tree at `path` on a background thread, then show it.
    fn read_path(
        &mut self,
        path: PathBuf,
        force_unlock: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opening = Some(path.clone());
        self.status =
            SharedString::from(tr("Opening %s…").replace("%s", &path.display().to_string()));
        cx.notify();
        let thread_path = path.clone();
        let rx = crate::background::thread(move || {
            let started = Instant::now();
            let result = session::read_tree(&thread_path, force_unlock);
            (result, started.elapsed())
        });
        cx.spawn_in(window, async move |this, cx| {
            let (result, took) =
                match crate::background::answer(&rx, Duration::from_millis(10), cx, |_| {}).await {
                    Some(answer) => answer,
                    None => return,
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
}
