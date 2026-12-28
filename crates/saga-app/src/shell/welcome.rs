//! The welcome screen (D8): the window without an open tree, and the dialogs drawn over the window (D28, D29, D31 and the tree's information).
//!
//! It stands for the empty database of gramps/gen/db/dummydb.py (`n/a`) and for Gramps' Family Trees manager (gramps/gui/dbman.py, `DbManager`), which Gramps shows instead of a welcome page. On the left, New (⌘N), Open… (⌘O), Import… (⇧⌘I, into a new tree, `import_new_db`) and the demonstration tree; on the right, the recent trees as a table, after the manager's list (`_populate_model` over `CLIDbManager.current_names`): the name and the path, the people and families (`get_dbdir_summary`, read without opening the tree for writing), the last opening, the state (the tree opened last, which the manager selects; locked, with the "Locked" badge; the example). Each tree has a menu: Open (Load), Rename… (`__rename_db`), Information (`__info_db`), Delete the tree… (`__remove_db` and its question), and Saga's Show in Finder, Export… and Remove from list. A file dropped on the zone under the list is imported into a new tree. The manager's Repair waits for the Check and repair tool (batch 12); its Close Window, Convert and Archive have no counterpart. Saga additions and deviations: `port/notes.md`, M7.

pub mod dialogs;
pub mod menu;
pub mod screen;

use std::path::PathBuf;

use gpui::{App, Context, Entity, Pixels, Point, Window, prelude::*};
use gpui_component::input::{InputEvent, InputState};
use saga_usecases::exchange::FailedImport;

use crate::failure::Failure;
use crate::i18n::tr;
use crate::session::{self, RecentTree};
use crate::shell::Workspace;
use crate::shell::section::Section;
use crate::start::about::AboutInfo;
use crate::start::lock_dialog::{Action, LockQuestion};
use crate::start::updates::model::UpdateDialog;

/// A dialog drawn over the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    /// D28: the tree is locked.
    Lock(LockQuestion),
    /// D29: an import failed.
    ImportFailed(FailedImport),
    /// D31: About.
    About(AboutInfo),
    /// The new versions of Saga (`crate::shell::updates`).
    Update(UpdateDialog),
    /// The tree's information (`DbManager.__info_db`, Gramps' `Information` dialog).
    Information {
        name: String,
        lines: Vec<(String, String)>,
    },
}

/// The welcome screen's state, and the dialog over the window.
pub struct Welcome {
    filter: Entity<InputState>,
    /// The recent trees, read when the recent list or a lock changes.
    rows: Vec<RecentTree>,
    signature: Vec<(String, String, i64, bool)>,
    /// The tree whose menu is open, and where.
    menu: Option<(PathBuf, Point<Pixels>)>,
    /// The tree being renamed, and its field.
    renaming: Option<(PathBuf, Entity<InputState>)>,
    dialog: Option<Dialog>,
    /// The demonstration tree is being made.
    demo_busy: bool,
    /// The last error of an action of the list.
    error: Option<String>,
}

impl Welcome {
    /// The welcome screen's state, for the workspace being built.
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Entity<Welcome> {
        let filter = crate::ui::form::text_input(window, cx, "", tr("Filter"));
        cx.new(|_| Welcome {
            filter,
            rows: Vec::new(),
            signature: Vec::new(),
            menu: None,
            renaming: None,
            dialog: None,
            demo_busy: false,
            error: None,
        })
    }

    /// Read the recent trees again if the recent list or a lock changed.
    pub fn refresh(&mut self) {
        let signature: Vec<(String, String, i64, bool)> = session::recent_trees()
            .into_iter()
            .map(|item| {
                let locked = session::is_locked(std::path::Path::new(&item.path));
                (item.path, item.name, item.time, locked)
            })
            .collect();
        if signature != self.signature {
            self.rows = session::recent_tree_rows();
            self.signature = signature;
        }
    }

    /// The recent trees the filter keeps.
    pub fn rows(&self, cx: &App) -> Vec<RecentTree> {
        let filter = crate::ui::form::value(&self.filter, cx);
        self.rows
            .iter()
            .filter(|row| row.matches(&filter))
            .cloned()
            .collect()
    }

    /// The filter's field.
    pub fn filter(&self) -> &Entity<InputState> {
        &self.filter
    }

    /// The tree whose menu is open.
    pub fn menu(&self) -> Option<&PathBuf> {
        self.menu.as_ref().map(|(path, _)| path)
    }

    /// The dialog shown over the window.
    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    /// The last error of an action of the list.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

impl Workspace {
    /// The welcome screen's state.
    pub fn welcome(&self) -> &Entity<Welcome> {
        &self.welcome
    }

    /// The dialog shown over the window.
    pub fn dialog(&self, cx: &App) -> Option<Dialog> {
        self.welcome.read(cx).dialog.clone()
    }

    /// Show `dialog` over the window, or close the one shown.
    pub fn show_dialog(&mut self, dialog: Option<Dialog>, cx: &mut Context<Self>) {
        self.welcome.update(cx, |w, _| {
            w.dialog = dialog;
            w.menu = None;
        });
        cx.notify();
    }

    /// Saga > About Saga (D31).
    pub fn show_about(&mut self, cx: &mut Context<Self>) {
        self.show_dialog(Some(Dialog::About(AboutInfo::current())), cx);
    }

    /// The answer to the locked tree question (D28): Cancel leaves the tree closed; Break lock breaks it and opens the tree, as `__really_break_lock` then Load.
    pub fn answer_lock(&mut self, break_lock: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Lock(question)) = self.dialog(cx) else {
            return;
        };
        self.show_dialog(None, cx);
        if break_lock {
            self.open_path(question.path, true, window, cx);
        }
    }

    /// Open the demonstration tree: a copy of Gramps' `example.gramps` in Saga's user data directory, made the first time on a background thread, then opened.
    pub fn open_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = session::demo_source() else {
            return;
        };
        if self.welcome.read(cx).demo_busy {
            return;
        }
        self.welcome.update(cx, |w, _| {
            w.demo_busy = true;
            w.error = None;
        });
        cx.notify();
        // The thread's recent list is the process's, unless a test moved it: pass the file on.
        let recent = saga_db::recentfiles::recent_filename();
        let rx = crate::background::thread(move || {
            saga_db::recentfiles::set_path_override(Some(recent));
            session::prepare_demo(&source)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = match crate::background::answer(
                &rx,
                std::time::Duration::from_millis(50),
                cx,
                |_| {},
            )
            .await
            {
                Some(answer) => answer,
                None => return,
            };
            let _ = this.update_in(cx, |this, window, cx| this.demo_ready(result, window, cx));
        })
        .detach();
    }

    /// Make and open the demonstration tree now, on this thread; for the tests.
    pub fn open_demo_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = session::demo_source()
            .ok_or_else(|| Failure(tr("The demonstration tree is not available.")))
            .and_then(|source| session::prepare_demo(&source));
        match result.map(|path| session::open_tree(&path, false)) {
            Ok(Ok(tree)) => self.set_tree(tree, window, cx),
            Ok(Err(error)) => self
                .welcome
                .update(cx, |w, _| w.error = Some(error.message())),
            Err(Failure(error)) => self.welcome.update(cx, |w, _| w.error = Some(error)),
        }
    }

    fn demo_ready(
        &mut self,
        result: Result<PathBuf, Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.welcome.update(cx, |w, _| w.demo_busy = false);
        match result {
            Ok(path) => self.open_path(path, false, window, cx),
            Err(Failure(error)) => self.welcome.update(cx, |w, _| w.error = Some(error)),
        }
        cx.notify();
    }

    /// The tree's Information (`DbManager.__info_db`).
    pub fn tree_information(&mut self, row: &RecentTree, cx: &mut Context<Self>) {
        let lines = session::tree_summary(&row.path, &row.name);
        self.show_dialog(
            Some(Dialog::Information {
                name: row.name.clone(),
                lines,
            }),
            cx,
        );
    }

    /// Delete the tree… : Gramps' question (`DbManager.__remove_db`), then the tree's file deleted (`__really_delete_db`).
    pub fn remove_tree_dialog(
        &mut self,
        row: &RecentTree,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_welcome_menu(cx);
        let (title, text, confirm) = session::remove_question(&row.name);
        let answer = window.prompt(
            gpui::PromptLevel::Warning,
            &title,
            Some(&text),
            &[confirm.as_str(), tr("Cancel").as_str()],
            cx,
        );
        let path = row.path.clone();
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update(cx, |this, cx| this.remove_tree_now(&path, cx));
            }
        })
        .detach();
    }

    /// Delete the tree at `path` now, after the question.
    pub fn remove_tree_now(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let result = session::remove_tree(path);
        self.welcome
            .update(cx, |w, _| w.error = result.err().map(|Failure(text)| text));
        cx.defer(crate::shell::menus::set_menus);
        cx.notify();
    }

    /// Remove from list: the tree leaves the recent list; its file stays.
    pub fn forget_tree(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        session::forget_tree(path);
        self.close_welcome_menu(cx);
        cx.defer(crate::shell::menus::set_menus);
        cx.notify();
    }

    /// Rename… : the tree's name becomes a field in its row (Gramps edits the name in the manager's list).
    pub fn start_rename(&mut self, row: &RecentTree, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| InputState::new(window, cx).default_value(row.name.clone()));
        cx.subscribe_in(&field, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                this.finish_rename(window, cx);
            }
        })
        .detach();
        field.update(cx, |state, cx| state.focus(window, cx));
        let path = row.path.clone();
        self.welcome.update(cx, |w, _| {
            w.menu = None;
            w.renaming = Some((path, field));
        });
        cx.notify();
    }

    /// The name typed: the tree takes it, with the rules of `rename_database`.
    pub fn finish_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, field)) = self.welcome.update(cx, |w, _| w.renaming.take()) else {
            return;
        };
        let title = crate::ui::form::value(&field, cx);
        match session::rename_closed_tree(&path, &title) {
            Ok(()) => self.welcome.update(cx, |w, _| w.error = None),
            Err(error @ saga_usecases::tree::OpenError::Locked(_)) => {
                self.show_dialog(Some(Dialog::Lock(LockQuestion::new(&path))), cx);
                drop(error);
            }
            Err(error) => crate::shell::alert::error_dialog(window, &error, cx),
        }
        cx.defer(crate::shell::menus::set_menus);
        cx.notify();
    }

    /// Export… of a recent tree: open it, on D3.
    pub fn export_recent(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.close_welcome_menu(cx);
        self.set_section(Section::Exchange, cx);
        self.open_path(path, false, window, cx);
    }

    fn open_welcome_menu(&mut self, path: PathBuf, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.welcome.update(cx, |w, _| w.menu = Some((path, at)));
        cx.notify();
    }

    fn close_welcome_menu(&mut self, cx: &mut Context<Self>) {
        self.welcome.update(cx, |w, _| w.menu = None);
        cx.notify();
    }
}

/// An action of the welcome screen, on the workspace.
pub(in crate::shell) fn act(
    cx: &mut Context<Workspace>,
    f: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) -> Action {
    Box::new(cx.listener(move |this, _, window, cx| f(this, window, cx)))
}
