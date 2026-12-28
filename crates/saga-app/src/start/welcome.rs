//! The welcome screen (D8): the window without an open tree, and the dialogs drawn over the window (D28, D29, D31 and the tree's information).
//!
//! It stands for the empty database of gramps/gen/db/dummydb.py (`n/a`) and for Gramps' Family Trees manager (gramps/gui/dbman.py, `DbManager`), which Gramps shows instead of a welcome page. On the left, New (⌘N), Open… (⌘O), Import… (⇧⌘I, into a new tree, `import_new_db`) and the demonstration tree; on the right, the recent trees as a table, after the manager's list (`_populate_model` over `CLIDbManager.current_names`): the name and the path, the people and families (`get_dbdir_summary`, read without opening the tree for writing), the last opening, the state (the tree opened last, which the manager selects; locked, with the "Locked" badge; the example). Each tree has a menu: Open (Load), Rename… (`__rename_db`), Information (`__info_db`), Delete the tree… (`__remove_db` and its question), and Saga's Show in Finder, Export… and Remove from list. A file dropped on the zone under the list is imported into a new tree. The manager's Repair waits for the Check and repair tool (batch 12); its Close Window, Convert and Archive have no counterpart. Saga additions and deviations: `port/notes.md`, M7.

use std::path::PathBuf;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, ExternalPaths, FontWeight, Pixels, Point,
    Role, Window, anchored, deferred, div, img, prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::failure::Failure;
use crate::i18n::{gramps, tr};
use crate::session::{self, RecentTree, TreeState};
use crate::shell::{Section, Workspace};
use crate::start::about::{self, AboutInfo};
use crate::start::lock_dialog::{self, Action, LockQuestion};
use crate::start::splash;
use crate::ui::{fonts, theme};
use saga_usecases::exchange::FailedImport;

/// Width of the last column of the recent trees: the Open button and the ⋯ menu, kept on every row so that the columns line up.
const ACTIONS_WIDTH: f32 = 120.;
/// Widths of the people, last opening and state columns; the name takes the rest, and is cut short.
const PEOPLE_WIDTH: f32 = 120.;
const OPENED_WIDTH: f32 = 115.;
const STATE_WIDTH: f32 = 180.;

/// A dialog drawn over the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    /// D28: the tree is locked.
    Lock(LockQuestion),
    /// D29: an import failed.
    ImportFailed(FailedImport),
    /// D31: About.
    About(AboutInfo),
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
        let filter = crate::records::editor::text_input(window, cx, "", tr("Filter"));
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
        let filter = crate::records::editor::value(&self.filter, cx);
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
        cx.defer(crate::start::app::set_menus);
        cx.notify();
    }

    /// Remove from list: the tree leaves the recent list; its file stays.
    pub fn forget_tree(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        session::forget_tree(path);
        self.close_welcome_menu(cx);
        cx.defer(crate::start::app::set_menus);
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
        let title = crate::records::editor::value(&field, cx);
        match session::rename_closed_tree(&path, &title) {
            Ok(()) => self.welcome.update(cx, |w, _| w.error = None),
            Err(error @ saga_usecases::tree::OpenError::Locked(_)) => {
                self.show_dialog(Some(Dialog::Lock(LockQuestion::new(&path))), cx);
                drop(error);
            }
            Err(error) => crate::start::app::error_dialog(window, &error, cx),
        }
        cx.defer(crate::start::app::set_menus);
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
fn act(
    cx: &mut Context<Workspace>,
    f: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) -> Action {
    Box::new(cx.listener(move |this, _, window, cx| f(this, window, cx)))
}

/// The dialog over the window, if one is shown.
pub fn render_dialog(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<AnyElement> {
    let dialog = ws.dialog(cx)?;
    Some(match dialog {
        Dialog::Lock(question) => lock_dialog::render(
            &question,
            act(cx, |this, window, cx| this.answer_lock(false, window, cx)),
            act(cx, |this, window, cx| this.answer_lock(true, window, cx)),
        )
        .into_any_element(),
        Dialog::ImportFailed(failed) => {
            let details = failed.details();
            crate::start::exchange_view::render_failed(
                &failed,
                Box::new(move |_, _, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(details.clone()))
                }),
                act(cx, |this, _, cx| this.show_dialog(None, cx)),
                act(cx, |this, window, cx| {
                    this.show_dialog(None, cx);
                    this.import_dialog(window, cx);
                }),
            )
            .into_any_element()
        }
        Dialog::About(info) => {
            let text = info.info_text();
            about::render(
                &info,
                Box::new(move |_, _, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                }),
                act(cx, |this, _, cx| this.show_dialog(None, cx)),
                |url| Box::new(move |_, _, cx: &mut App| cx.open_url(url)),
            )
            .into_any_element()
        }
        Dialog::Information { name, lines } => {
            let title = tr("Database Information");
            let body = div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_size(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(format!("{title} · {name}")),
                )
                .child(lock_dialog::details(&lines))
                .child(
                    div().flex().child(div().flex_1()).child(
                        lock_dialog::button("info-ok", tr("OK"), true, false)
                            .on_click(act(cx, |this, _, cx| this.show_dialog(None, cx))),
                    ),
                );
            lock_dialog::frame("tree-information", title, Role::Dialog, 560., body)
                .into_any_element()
        }
    })
}

/// A shortcut's key cap.
fn kbd(text: &'static str) -> impl IntoElement {
    div()
        .px_1p5()
        .py_0p5()
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(0xfbfbf9))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// One of the three actions on the left: an icon, a label, what it does, its shortcut.
fn action_card(
    id: &'static str,
    icon: &'static str,
    tint: (u32, u32),
    label: String,
    text: String,
    key: &'static str,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .aria_label(label.clone())
        .w_full()
        .flex()
        .items_center()
        .gap(px(14.))
        .px_4()
        .py(px(14.))
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(theme::PANEL))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(
            div()
                .size(px(40.))
                .flex_none()
                .rounded(px(11.))
                .bg(rgb(tint.0))
                .text_color(rgb(tint.1))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(18.))
                .child(icon),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(text),
                ),
        )
        .when(!key.is_empty(), |d| d.child(kbd(key)))
}

/// The ⌘ of the shortcuts, or Ctrl.
fn shortcut(key: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        match key {
            "n" => "⌘N",
            "o" => "⌘O",
            _ => "⇧⌘I",
        }
    } else {
        match key {
            "n" => "Ctrl+N",
            "o" => "Ctrl+O",
            _ => "Shift+Ctrl+I",
        }
    }
}

/// The welcome screen.
pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> impl IntoElement {
    let welcome = ws.welcome().clone();
    welcome.update(cx, |w, _| w.refresh());
    let (rows, filter, menu, renaming, demo_busy, error) = {
        let w = welcome.read(cx);
        (
            w.rows(cx),
            w.filter.clone(),
            w.menu.clone(),
            w.renaming.clone(),
            w.demo_busy,
            w.error.clone(),
        )
    };
    let demo = session::demo_source().is_some();
    let aside = div()
        .id("welcome-start")
        .role(Role::Complementary)
        .aria_label(tr("Start"))
        .w(px(440.))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(14.))
        .px(px(48.))
        .pt(px(56.))
        .pb_8()
        .border_r_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(0xfbfbf9))
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .mb_1p5()
                .child(img(splash::logo()).size(px(56.)).aria_label("Saga"))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .font_family(fonts::TITLE)
                                .text_size(px(30.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::INK))
                                .child(tr("Welcome to Saga")),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(theme::MUTED))
                                .child(
                                    tr("Version %s · no tree open")
                                        .replace("%s", env!("CARGO_PKG_VERSION")),
                                ),
                        ),
                ),
        )
        .child(
            div()
                .mb_3()
                .text_size(px(14.))
                .text_color(rgb(0x3d474f))
                .child(tr("Open a recent tree on the right, or start with one of these actions.")),
        )
        .child(
            action_card(
                "welcome-new",
                "+",
                (0xe3efec, theme::ACCENT),
                tr("New Family Tree…"),
                tr("An empty tree, to fill in by hand"),
                shortcut("n"),
            )
            .on_click(cx.listener(|this, _, window, cx| this.new_tree(window, cx))),
        )
        .child(
            action_card(
                "welcome-open",
                "▭",
                (0xe4ecf7, 0x3b6aa8),
                tr("Open…"),
                tr("A Saga tree saved elsewhere"),
                shortcut("o"),
            )
            .on_click(cx.listener(|this, _, window, cx| this.open_dialog(window, cx))),
        )
        .child(
            action_card(
                "welcome-join",
                "⇥",
                (0xede5f3, 0x7a4f9e),
                tr("Join…"),
                tr("A tree shared by another computer"),
                "",
            )
            .on_click(cx.listener(|this, _, window, cx| {
                let join = crate::sharing::collaboration::CollaborationDialog::Join;
                this.show_collaboration(Some(join), window, cx)
            })),
        )
        .child(
            action_card(
                "welcome-import",
                "↓",
                (0xf6efe0, 0x8a5a12),
                tr("Import…"),
                tr("GEDCOM, Gramps XML, GeneWeb"),
                shortcut("i"),
            )
            .on_click(cx.listener(|this, _, window, cx| this.import_dialog(window, cx))),
        )
        .when(demo, |d| {
            d.child(
                div()
                    .mt_2()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::MUTED))
                            .child(tr("To discover").to_uppercase()),
                    )
                    .child(
                        crate::records::editor::link(
                            "welcome-demo",
                            if demo_busy {
                                tr("Preparing the demonstration tree…")
                            } else {
                                tr("Open the demonstration tree")
                            },
                        )
                        .text_size(px(14.))
                        .on_click(cx.listener(|this, _, window, cx| this.open_demo(window, cx))),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("A fictional family of 2,157 people, from Gramps. Your changes stay in a copy.")),
                    ),
            )
        })
        .child(div().flex_1())
        .child(
            div().flex().gap(px(18.)).child(
                crate::records::editor::link("welcome-about", tr("About Saga"))
                    .on_click(cx.listener(|this, _, _, cx| this.show_about(cx))),
            ),
        );

    let header = |text: String, width: Option<f32>| {
        div()
            .map(|d| match width {
                Some(width) => d.flex_none().w(px(width)),
                None => d.flex_1().min_w_0(),
            })
            .whitespace_nowrap()
            .px(px(14.))
            .py(px(10.))
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::MUTED))
            .child(text.to_uppercase())
    };
    let mut table = div()
        .id("recent")
        .role(Role::Table)
        .aria_label(tr("Recent family trees"))
        .flex()
        .flex_col()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(0xe8ebe8))
        .child(
            div()
                .flex()
                .border_b_1()
                .border_color(rgb(0xe3e6e2))
                .child(header(tr("Tree"), None))
                .child(header(gramps("People"), Some(PEOPLE_WIDTH)))
                .child(header(tr("Last opened"), Some(OPENED_WIDTH)))
                .child(header(tr("State"), Some(STATE_WIDTH)))
                .child(div().flex_none().w(px(ACTIONS_WIDTH))),
        );
    if rows.is_empty() {
        table = table.child(
            div()
                .p_4()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child(tr("No recent family tree")),
        );
    }
    let count = rows.len();
    for (i, row) in rows.into_iter().enumerate() {
        let highlight = row.state == TreeState::LastOpened;
        let open_path = row.path.clone();
        let name_cell = match &renaming {
            Some((path, field)) if *path == row.path => {
                div().child(Input::new(field)).into_any_element()
            }
            _ => div()
                .truncate()
                .font_family(fonts::TITLE)
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(row.name.clone())
                .into_any_element(),
        };
        let state = match row.state {
            TreeState::Locked => div()
                .flex()
                .items_center()
                .gap_1p5()
                .px_2p5()
                .py_0p5()
                .rounded_full()
                .bg(rgb(0xfbefdf))
                .text_color(rgb(0x8a4a12))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .child("🔒")
                .child(row.state_text())
                .into_any_element(),
            TreeState::LastOpened => div()
                .px_2p5()
                .py_0p5()
                .rounded_full()
                .bg(rgb(0xd9ece8))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(0x0b4f49))
                .child(row.state_text())
                .into_any_element(),
            _ => div()
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .child(row.state_text())
                .into_any_element(),
        };
        let menu_path = row.path.clone();
        let more = div()
            .id(("recent-more", i))
            .debug_selector(move || format!("recent-more-{i}"))
            .role(Role::Button)
            .aria_label(tr("Other actions for %s").replace("%s", &row.name))
            .px(px(10.))
            .py_1p5()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(0xd5dadf))
            .bg(rgb(0xf0f2ef))
            .cursor_pointer()
            .child("⋯")
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                cx.stop_propagation();
                this.open_welcome_menu(menu_path.clone(), event.position(), cx)
            }));
        let open_button =
            lock_dialog::button("recent-open", tr("Open"), true, false).on_click(cx.listener({
                let path = row.path.clone();
                move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_path(path.clone(), false, window, cx)
                }
            }));
        table = table.child(
            div()
                .id(("recent-item", i))
                .debug_selector(move || format!("recent-item-{i}"))
                .role(Role::Row)
                .aria_label(row.name.clone())
                .flex()
                .items_center()
                .when(i + 1 < count, |d| {
                    d.border_b_1().border_color(rgb(0xeef0ed))
                })
                .when(highlight, |d| d.bg(rgb(0xeef6f4)))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_path(open_path.clone(), false, window, cx)
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .px(px(14.))
                        .py_3()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(name_cell)
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(rgb(theme::MUTED))
                                .child(if row.state == TreeState::Example {
                                    tr("from Gramps · local copy")
                                } else {
                                    row.path.display().to_string()
                                }),
                        ),
                )
                .child(two_lines(PEOPLE_WIDTH, row.counts_lines()))
                .child(two_lines(OPENED_WIDTH, row.last_opened_lines()))
                .child(
                    div()
                        .flex_none()
                        .w(px(STATE_WIDTH))
                        .debug_selector(move || format!("recent-state-{i}"))
                        .px(px(14.))
                        .flex()
                        .whitespace_nowrap()
                        .child(state),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(ACTIONS_WIDTH))
                        .pr(px(14.))
                        .flex()
                        .justify_end()
                        .gap_2()
                        .when(highlight, |d| d.child(open_button))
                        .child(more),
                ),
        );
    }

    let drop_zone = div()
        .id("welcome-drop")
        .role(Role::Button)
        .aria_label(tr("Drop a file here to import it into a new tree"))
        .flex_1()
        .min_h(px(120.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1p5()
        .p_5()
        .rounded(px(14.))
        .border_2()
        .border_dashed()
        .border_color(rgb(0xc9d3cf))
        .text_size(px(14.))
        .text_color(rgb(theme::MUTED))
        .drag_over::<ExternalPaths>(|style, _, _, _| style.bg(rgb(theme::ACCENT_TINT)))
        .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
            if let Some(path) = paths.paths().first() {
                this.import_path(path.clone(), window, cx);
            }
        }))
        .child(
            div()
                .text_size(px(26.))
                .text_color(rgb(theme::ACCENT))
                .child("⇪"),
        )
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::INK))
                .child(tr("Drop a file here to import it into a new tree")),
        )
        .child(".ged · .gramps · .gw");

    let main = div()
        .id("welcome-recent")
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(18.))
        .px(px(48.))
        .pt(px(48.))
        .pb_8()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(
                    div()
                        .flex_1()
                        .font_family(fonts::TITLE)
                        .text_size(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(tr("Recent trees")),
                )
                .child(div().w(px(240.)).child(
                    Input::new(&filter).prefix(div().text_color(rgb(theme::MUTED)).child("⌕")),
                )),
        )
        .child(table)
        .children(ws.render_joined(cx))
        .when_some(error, |d, error| {
            d.child(
                div()
                    .id("welcome-error")
                    .role(Role::Alert)
                    .text_size(px(13.))
                    .text_color(rgb(0xa3302a))
                    .child(error),
            )
        })
        .when_some(ws.opening(), |d, _| {
            d.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::MUTED))
                    .child(ws.status().clone()),
            )
        })
        .child(drop_zone);

    div()
        .id("welcome")
        .role(Role::Main)
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .child(aside)
        .child(main)
        .children(menu.and_then(|(path, at)| render_menu(&welcome, &path, at, cx)))
}

/// The menu of a recent tree.
fn render_menu(
    welcome: &Entity<Welcome>,
    path: &std::path::Path,
    at: Point<Pixels>,
    cx: &mut Context<Workspace>,
) -> Option<AnyElement> {
    let row = welcome
        .read(cx)
        .rows
        .iter()
        .find(|r| r.path == path)?
        .clone();
    let item = |id: &'static str, label: String, danger: bool| {
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .role(Role::MenuItem)
            .aria_label(label.clone())
            .px_3()
            .py(px(7.))
            .rounded(px(8.))
            .text_size(px(14.))
            .text_color(rgb(if danger { 0xa3302a } else { theme::INK }))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .child(label)
    };
    let reveal = if cfg!(target_os = "macos") {
        tr("Show in Finder")
    } else {
        tr("Show in the file manager")
    };
    let with_row = |f: fn(&mut Workspace, &RecentTree, &mut Window, &mut Context<Workspace>)| {
        let row = row.clone();
        cx.listener(move |this: &mut Workspace, _, window, cx| f(this, &row, window, cx))
    };
    let menu = div()
        .id("recent-menu")
        .debug_selector(|| "recent-menu".to_owned())
        .role(Role::Menu)
        .aria_label(tr("Actions on %s").replace("%s", &row.name))
        .w(px(250.))
        .flex()
        .flex_col()
        .p_1p5()
        .rounded(px(12.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
        .shadow_lg()
        // Drawn over the list: a click on the menu must not reach the rows under it.
        .occlude()
        .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_welcome_menu(cx)))
        .child(
            item("menu-open", tr("Open"), false).on_click(with_row(|this, row, window, cx| {
                this.close_welcome_menu(cx);
                this.open_path(row.path.clone(), false, window, cx)
            })),
        )
        .child(item("menu-rename", tr("Rename…"), false).on_click(with_row(
            |this, row, window, cx| this.start_rename(row, window, cx),
        )))
        .child(
            item("menu-reveal", reveal, false).on_click(with_row(|this, row, _, cx| {
                this.close_welcome_menu(cx);
                cx.reveal_path(&row.path);
            })),
        )
        .child(item("menu-export", tr("Export…"), false).on_click(with_row(
            |this, row, window, cx| this.export_recent(row.path.clone(), window, cx),
        )))
        .child(
            item("menu-info", tr("Information"), false)
                .on_click(with_row(|this, row, _, cx| this.tree_information(row, cx))),
        )
        .child(div().my_1().mx_1p5().h(px(1.)).bg(rgb(0xeef0ed)))
        .child(
            item("menu-forget", tr("Remove from list"), false)
                .on_click(with_row(|this, row, _, cx| this.forget_tree(&row.path, cx))),
        )
        .child(
            item("menu-delete", tr("Delete the tree…"), true).on_click(with_row(
                |this, row, window, cx| this.remove_tree_dialog(row, window, cx),
            )),
        );
    Some(
        deferred(anchored().position(at).snap_to_window().child(menu))
            .with_priority(1)
            .into_any_element(),
    )
}

/// A cell of the recent trees on two lines that do not wrap: the first in ink, the second muted.
fn two_lines(width: f32, (first, second): (String, String)) -> gpui::Div {
    div()
        .flex_none()
        .w(px(width))
        .px(px(14.))
        .flex()
        .flex_col()
        .whitespace_nowrap()
        .child(
            div()
                .text_size(px(14.))
                .text_color(rgb(theme::INK))
                .child(first),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(second),
        )
}
