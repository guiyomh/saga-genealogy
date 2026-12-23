//! The welcome screen and the dialogs over the window (`saga_app::welcome`, `lock_dialog`, `about`, D8 and D28 to D31): the recent trees with their counts and locks, the lock's holder, About's information, a failed import's first lines and outcome, the first person of an empty tree as home person; then the same in the main window, headless.

mod common;

use std::path::PathBuf;
use std::time::Duration;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::about::{self, AboutInfo};
use saga_app::editor::EditorEvent;
use saga_app::lock_dialog::LockQuestion;
use saga_app::session::{self, TreeState};
use saga_app::shell::{OpenEditor, Workspace};
use saga_app::welcome::Dialog;
use saga_db::dbconst::ObjKey;
use saga_usecases::exchange::{self, FailedImport, ImportFailure};
use saga_usecases::tree::OpenError;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

/// A file that is not GEDCOM, under a GEDCOM name: a web page saved in place of the download.
fn web_page(dir: &TempDir) -> PathBuf {
    let file = dir.file("kervella-2019.ged");
    std::fs::write(
        &file,
        "<!DOCTYPE html>\n<html lang=\"en\"><head><title>Download expired</title>\n<body>\n</body></html>\n",
    )
    .unwrap();
    file
}

// `CLIDbManager.current_names` for the welcome screen: each recent tree with its counts, read without a lock; the last opened first; a locked tree with its holder.
#[test]
fn recent_tree_rows() {
    let dir = TempDir::new("welcome-rows");
    let example = example_saga(&dir.file("example.saga"));
    let empty = dir.file("empty.saga");
    session::create_tree(&empty).unwrap().close();
    session::open_tree(&example, false).unwrap().close();
    let rows = session::recent_tree_rows();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].path, example);
    assert_eq!(rows[0].name, "Example");
    assert_eq!(rows[0].counts, Some((2157, 762)));
    assert_eq!(rows[0].state, TreeState::LastOpened);
    assert_eq!(rows[0].counts_text(), "2157 · 762 families");
    assert_eq!(
        rows[0].counts_lines(),
        ("2157 people".to_owned(), "762 families".to_owned())
    );
    assert!(!rows[0].last_opened_text().is_empty());
    assert_eq!(rows[1].counts, Some((0, 0)));
    assert_eq!(rows[1].state, TreeState::None);
    // Reading the counts wrote no lock.
    assert!(!session::is_locked(&example));
    assert!(rows[0].matches("EXAMP"));
    assert!(rows[1].matches("empty.saga"));
    assert!(!rows[1].matches("example"));

    // A tree open elsewhere is locked, with its holder.
    std::fs::write(
        saga_db::utils::lock_path(&empty),
        "atelier@Mac-de-l-atelier",
    )
    .unwrap();
    let rows = session::recent_tree_rows();
    assert_eq!(rows[1].state, TreeState::Locked);
    assert_eq!(rows[1].state_text(), "Locked");
    let holder = rows[1].lock.clone().unwrap();
    assert_eq!(holder.user, "atelier");
    assert_eq!(holder.host.as_deref(), Some("Mac-de-l-atelier"));
    assert_eq!(holder.who(), "atelier on Mac-de-l-atelier");
    assert!(holder.since.is_some());
    assert_eq!(rows[1].counts, Some((0, 0)));
}

// The question of `DbManager.__ask_to_break_lock`, with the lock's holder and the file.
#[test]
fn lock_question() {
    let dir = TempDir::new("welcome-lock");
    let path = dir.file("Le Bihan.saga");
    session::create_tree(&path).unwrap().close();
    std::fs::write(saga_db::utils::lock_path(&path), "atelier").unwrap();
    let question = LockQuestion::new(&path);
    assert_eq!(
        question.title(),
        "Break the lock on the 'Le Bihan' database?"
    );
    assert!(
        question
            .message()
            .starts_with("Gramps believes that someone else")
    );
    let details = question.details();
    assert_eq!(details[0], ("Locked by".to_owned(), "atelier".to_owned()));
    assert_eq!(details[1].0, "Since");
    assert_eq!(details[2], ("File".to_owned(), path.display().to_string()));
    // An unreadable lock is Gramps' "Unknown".
    std::fs::write(saga_db::utils::lock_path(&path), "").unwrap();
    assert_eq!(session::lock_holder(&path).unwrap().who(), "Unknown");
    session::break_lock(&path);
    assert_eq!(session::lock_holder(&path), None);
}

// The manager's Information, Rename, Remove from list and Delete.
#[test]
fn tree_manager_actions() {
    let dir = TempDir::new("welcome-manage");
    let path = example_saga(&dir.file("example.saga"));
    session::open_tree(&path, false).unwrap().close();
    let summary = session::tree_summary(&path, "Example");
    let get = |key: &str| {
        summary
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(get("Number of people").as_deref(), Some("2157"));
    assert_eq!(get("Family Tree").as_deref(), Some("Example"));
    assert_eq!(get("Locked?").as_deref(), Some("False"));
    assert!(summary.windows(2).all(|w| w[0] <= w[1]), "sorted by key");

    session::rename_closed_tree(&path, " New/name ").unwrap();
    assert_eq!(session::recent_trees()[0].name, "New_name");
    assert!(!session::is_locked(&path));
    std::fs::write(saga_db::utils::lock_path(&path), "x@y").unwrap();
    assert_eq!(
        session::rename_closed_tree(&path, "Other"),
        Err(OpenError::Locked(path.clone()))
    );
    session::break_lock(&path);

    let (title, text, button) = session::remove_question("New_name");
    assert_eq!(title, "Remove the 'New_name' Family Tree?");
    assert_eq!(
        text,
        "Removing this Family Tree will permanently destroy the data."
    );
    assert_eq!(button, "Remove Family Tree");

    session::forget_tree(&path);
    assert!(session::recent_trees().is_empty());
    assert!(path.is_file());
    session::open_tree(&path, false).unwrap().close();
    session::remove_tree(&path).unwrap();
    assert!(!path.exists());
    assert!(session::recent_trees().is_empty());
}

// About: the version, the system, the language; Gramps' `COPYRIGHT_MSG`; the text Copy puts on the clipboard.
#[test]
fn about_information() {
    let info = AboutInfo {
        version: "0.1.0".to_owned(),
        commit: Some("35ee4c0".to_owned()),
        system: "macOS 27.3 · Apple Silicon".to_owned(),
        language: "French (Gramps catalogue)".to_owned(),
    };
    assert_eq!(info.version_text(), "0.1.0 · commit 35ee4c0");
    assert_eq!(
        info.info_text(),
        "Saga 0.1.0 · commit 35ee4c0\nSystem: macOS 27.3 · Apple Silicon\nLanguage: French (Gramps catalogue)\n"
    );
    assert_eq!(
        about::COPYRIGHT_MSG,
        "© 2001-2006 Donald N. Allingham\n© 2007-2026 The Gramps Developers"
    );
    let current = AboutInfo::current();
    assert_eq!(current.version, env!("CARGO_PKG_VERSION"));
    assert!(!current.system.is_empty());
    assert!(!current.language.is_empty());
}

// A failed import (D29): the importer's error, the first lines of the file, the new tree removed; and its text for Copy.
#[test]
fn failed_import_model() {
    let dir = TempDir::new("welcome-failed");
    let file = web_page(&dir);
    let new = dir.file("kervella.saga");
    let failure = exchange::import_new_db(&file, &new, Box::new(saga_db::user::NoUser))
        .expect_err("a web page is not GEDCOM");
    assert!(matches!(failure, ImportFailure::Failed(_)));
    assert!(!new.exists());
    assert!(session::recent_trees().is_empty());
    let failed = FailedImport::new(&file, true, &failure);
    assert_eq!(failed.title(), "Import of “kervella-2019.ged” failed");
    assert_eq!(
        failed.first_lines,
        vec![
            "<!DOCTYPE html>".to_owned(),
            "<html lang=\"en\"><head><title>Download expired</title>".to_owned(),
            "<body>".to_owned(),
        ]
    );
    assert_eq!(
        failed.outcome(),
        "Nothing was added: the new tree “kervella-2019” was removed."
    );
    assert!(!failed.reason().is_empty());
    assert_eq!(failed.hints().len(), 2);
    let details = failed.details();
    assert!(details.contains("  1  <!DOCTYPE html>"));
    assert!(details.contains(&failed.reason().split(": ").next().unwrap().to_owned()));
    let into_open = FailedImport::new(&file, false, &failure);
    assert_eq!(
        into_open.outcome(),
        "Nothing was added: the tree is as it was."
    );
}

// The first person of a tree becomes its home person, only then.
#[test]
fn first_person_is_home_person() {
    let dir = TempDir::new("welcome-home");
    let mut tree = session::create_tree(&dir.file("Riou")).unwrap();
    let mut person = saga_usecases::edit::empty_person();
    person.primary_name.set_first_name("Anne");
    saga_usecases::edit::save_person(&mut tree.db, &mut person).unwrap();
    let handle = person.handle.clone().unwrap();
    assert!(saga_app::empty_state::first_person_saved(
        &mut tree.db,
        &handle
    ));
    assert_eq!(
        tree.db.get_default_handle().as_deref(),
        Some(handle.as_str())
    );
    // A second person does not replace it.
    let mut other = saga_usecases::edit::empty_person();
    other.primary_name.set_first_name("Yves");
    saga_usecases::edit::save_person(&mut tree.db, &mut other).unwrap();
    let second = other.handle.clone().unwrap();
    assert!(!saga_app::empty_state::first_person_saved(
        &mut tree.db,
        &second
    ));
    assert_eq!(
        tree.db.get_default_handle().as_deref(),
        Some(handle.as_str())
    );
    tree.close();
}

async fn window(cx: &mut TestAppContext) -> (Entity<Workspace>, VisualTestContext) {
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut cx).unwrap();
    (workspace, cx)
}

/// Run the window until `done`, while a background thread works.
fn wait_for(cx: &mut VisualTestContext, done: impl Fn(&mut VisualTestContext) -> bool) {
    for _ in 0..600 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out");
}

/// The welcome screen lists the recent trees; a locked tree shows the D28 dialog: Cancel leaves it closed and locked, Break lock opens it.
#[gpui::test]
async fn welcome_and_locked_tree(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("welcome-window");
    let path = example_saga(&dir.file("example.saga"));
    session::open_tree(&path, false).unwrap().close();
    let (workspace, mut cx) = window(cx).await;
    cx.run_until_parked();
    let rows = workspace.read_with(&cx, |ws, cx| ws.welcome().read(cx).rows(cx));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].counts, Some((2157, 762)));
    assert!(cx.debug_bounds("recent-item-0").is_some());

    // The tree's menu opens over the list.
    let more = cx.debug_bounds("recent-more-0").unwrap();
    cx.simulate_click(more.center(), Modifiers::none());
    assert_eq!(
        workspace.read_with(&cx, |ws, cx| ws.welcome().read(cx).menu().cloned()),
        Some(path.clone())
    );
    let info = cx.debug_bounds("menu-info").unwrap();
    cx.simulate_click(info.center(), Modifiers::none());
    assert!(matches!(
        workspace.read_with(&cx, |ws, cx| ws.dialog(cx)),
        Some(Dialog::Information { .. })
    ));
    let ok = cx.debug_bounds("info-ok").unwrap();
    cx.simulate_click(ok.center(), Modifiers::none());
    assert_eq!(workspace.read_with(&cx, |ws, cx| ws.dialog(cx)), None);

    // Locked elsewhere: the dialog, Cancel by default.
    std::fs::write(saga_db::utils::lock_path(&path), "atelier@Mac-de-l-atelier").unwrap();
    let locked = || Err(OpenError::Locked(path.clone()));
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.loaded(path.clone(), locked(), window, cx)
    });
    cx.run_until_parked();
    match workspace.read_with(&cx, |ws, cx| ws.dialog(cx)) {
        Some(Dialog::Lock(question)) => {
            assert_eq!(question.path, path);
            assert_eq!(
                question.holder.unwrap().who(),
                "atelier on Mac-de-l-atelier"
            );
        }
        other => panic!("no lock dialog: {other:?}"),
    }
    assert!(!cx.has_pending_prompt());
    let cancel = cx.debug_bounds("lock-cancel").expect("the Cancel button");
    cx.simulate_click(cancel.center(), Modifiers::none());
    assert_eq!(workspace.read_with(&cx, |ws, cx| ws.dialog(cx)), None);
    assert!(workspace.read_with(&cx, |ws, _| ws.tree().is_none()));
    assert!(session::is_locked(&path));

    // Break lock: the tree opens.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.loaded(path.clone(), locked(), window, cx)
    });
    cx.run_until_parked();
    let break_lock = cx
        .debug_bounds("lock-break")
        .expect("the Break lock button");
    cx.simulate_click(break_lock.center(), Modifiers::none());
    wait_for(&mut cx, |cx| {
        workspace.read_with(cx, |ws, _| ws.tree().is_some())
    });
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.tree().map(|t| t.people.len())),
        Some(2157)
    );
    assert_eq!(workspace.read_with(&cx, |ws, cx| ws.dialog(cx)), None);
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    assert!(!session::is_locked(&path));
}

/// A failed import of a file that is not GEDCOM shows D29 over the window and leaves no new tree; Close closes it.
#[gpui::test]
async fn failed_import_dialog(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("welcome-import");
    let file = web_page(&dir);
    let (workspace, mut cx) = window(cx).await;
    let new = dir.file("kervella.saga");
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.import_now(file.clone(), Some(new.clone()), window, cx)
    });
    cx.run_until_parked();
    match workspace.read_with(&cx, |ws, cx| ws.dialog(cx)) {
        Some(Dialog::ImportFailed(failed)) => {
            assert_eq!(failed.file, file);
            assert_eq!(failed.new_tree.as_deref(), Some("kervella-2019"));
            assert_eq!(failed.first_lines[0], "<!DOCTYPE html>");
        }
        other => panic!("no failed import: {other:?}"),
    }
    assert!(!new.exists());
    assert!(session::recent_trees().is_empty());
    assert!(workspace.read_with(&cx, |ws, _| ws.tree().is_none()));
    let close = cx.debug_bounds("import-failed-close").expect("Close");
    cx.simulate_click(close.center(), Modifiers::none());
    assert_eq!(workspace.read_with(&cx, |ws, cx| ws.dialog(cx)), None);
}

/// An empty tree shows the empty state (D30); "Add the first person" opens the person editor, and the person saved becomes the home person.
#[gpui::test]
async fn empty_tree_first_person(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("welcome-empty");
    let (workspace, mut cx) = window(cx).await;
    let tree = session::create_tree(&dir.file("Famille Riou")).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| saga_app::empty_state::is_empty_tree(ws)));
    let add = cx
        .debug_bounds("empty-action")
        .expect("Add the first person");
    cx.simulate_click(add.center(), Modifiers::none());
    let editor = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Person(e)) => e.clone(),
        _ => panic!("no person editor"),
    });
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("given", "Anne", window, cx);
        e.set_field("surname", "Riou", window, cx);
        e.given_left("Anne", cx);
    });
    editor.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    if cx.has_pending_prompt() {
        cx.simulate_prompt_answer("Female");
        cx.run_until_parked();
    }
    let (count, home, selected) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        (
            db.get_number_of(ObjKey::Person),
            db.get_default_handle(),
            ws.selected().map(str::to_owned),
        )
    });
    assert_eq!(count, 1);
    assert!(home.is_some());
    assert_eq!(home, selected);
    assert!(!workspace.read_with(&cx, |ws, _| saga_app::empty_state::is_empty_tree(ws)));
}

/// About shows over the window and closes.
#[gpui::test]
async fn about_dialog(cx: &mut TestAppContext) {
    init(cx);
    let _dir = TempDir::new("welcome-about");
    let (workspace, mut cx) = window(cx).await;
    workspace.update(&mut cx, |ws, cx| ws.show_about(cx));
    cx.run_until_parked();
    assert!(matches!(
        workspace.read_with(&cx, |ws, cx| ws.dialog(cx)),
        Some(Dialog::About(_))
    ));
    let close = cx.debug_bounds("about-close").expect("Close");
    cx.simulate_click(close.center(), Modifiers::none());
    assert_eq!(workspace.read_with(&cx, |ws, cx| ws.dialog(cx)), None);
}

/// The demonstration tree: a copy of `example.gramps` in Saga's user data directory, titled, opened, and kept for the next time.
#[gpui::test]
async fn demonstration_tree(cx: &mut TestAppContext) {
    init(cx);
    let _dir = TempDir::new("welcome-demo");
    let (workspace, mut cx) = window(cx).await;
    workspace.update_in(&mut cx, |ws, window, cx| ws.open_demo_now(window, cx));
    let (title, people, path) = workspace.read_with(&cx, |ws, _| {
        let tree = ws.tree().unwrap();
        (tree.title.clone(), tree.people.len(), tree.path.clone())
    });
    assert_eq!(title, "Demonstration tree");
    assert_eq!(people, 2157);
    assert_eq!(path, session::demo_path());
    assert!(path.starts_with(&_dir.0));
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    let rows = session::recent_tree_rows();
    assert_eq!(rows[0].state, TreeState::Example);
}

/// The recent trees keep their columns: the state of the tree opened last, beside its Open button, stays on one line.
#[gpui::test]
async fn recent_trees_columns(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("welcome-columns");
    let path = example_saga(&dir.file("example.saga"));
    session::open_tree(&path, false).unwrap().close();
    let (_workspace, mut cx) = window(cx).await;
    cx.run_until_parked();
    let state = cx.debug_bounds("recent-state-0").expect("the state cell");
    let row = cx.debug_bounds("recent-item-0").expect("the row");
    assert!(state.size.width >= gpui::px(150.), "{state:?}");
    assert!(row.size.height < gpui::px(90.), "{row:?}");
}
