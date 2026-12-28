//! The changes of an AI assistant in the main window (`saga_app::shell`), headless: what `saga mcp` sends through `saga_net::assistant` is written in the open tree.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::TempDir;
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_db::DbGeneric;
use saga_db::changes::Change;
use saga_model::person::{Gender, Person};
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_net::assistant::{Refusal, Saved, Unreached, reach};

/// The window with a tree of one person, whose handle is returned.
async fn window(
    cx: &mut TestAppContext,
    dir: &TempDir,
) -> (Entity<Workspace>, VisualTestContext, PathBuf, String) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let path = dir.file("moreau.saga");
    let mut tree = session::create_tree(&path).unwrap();
    let handle = tree
        .db
        .with_txn("add", |db, trans| {
            let mut person = Person::default();
            person.primary_name.set_first_name("Henri");
            let mut surname = Surname::default();
            surname.set_surname("Moreau");
            person.primary_name.add_surname(surname);
            db.add(&mut person, trans, true)
        })
        .unwrap();
    tree.close();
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
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    (workspace, cx, path, handle.to_string())
}

/// What giving someone another gender changes, on a copy of the tree.
fn change_gender(path: &Path, handle: &str, gender: Gender) -> Change {
    let mut copy: DbGeneric = saga_usecases::tree::rehearsal(path).unwrap();
    let mut person = copy.get_person_from_handle(handle).unwrap();
    person.gender = gender;
    let mut trans = copy.transaction_begin("Edit Henri", false);
    copy.commit_person(&mut person, &mut trans, None);
    let change = Change::of(&trans, false);
    copy.transaction_commit(&mut trans).unwrap();
    change
}

/// Send changes as `saga mcp` does, while the window looks at what comes.
fn send(cx: &mut VisualTestContext, path: &Path, changes: &[Change]) -> Saved {
    let changes: Vec<_> = changes.iter().map(Change::to_json).collect();
    std::thread::scope(|scope| {
        let answer = scope.spawn(|| reach(path).unwrap().save(&changes).unwrap());
        while !answer.is_finished() {
            cx.executor().advance_clock(Duration::from_millis(50));
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(5));
        }
        answer.join().unwrap()
    })
}

fn gender(ws: &Entity<Workspace>, cx: &VisualTestContext, handle: &str) -> Gender {
    ws.read_with(cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.get_person_from_handle(handle).unwrap().gender
    })
}

#[gpui::test]
async fn a_change_is_shown_at_once_and_undone(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = TempDir::new("assistant");
    let (ws, mut cx, path, henri) = window(cx, &dir).await;
    let cx = &mut cx;
    let before = gender(&ws, cx, &henri);
    let change = change_gender(&path, &henri, Gender::Male);
    let all = Saved {
        written: 1,
        refusal: None,
    };
    assert_eq!(send(cx, &path, std::slice::from_ref(&change)), all);
    assert_eq!(gender(&ws, cx, &henri), Gender::Male);
    // The window says so, then stops saying it.
    assert!(cx.debug_bounds("collaboration-toast").is_some());
    cx.executor().advance_clock(Duration::from_secs(10));
    cx.run_until_parked();
    assert!(cx.debug_bounds("collaboration-toast").is_none());

    // Prepared from what is not there any more.
    let again = Saved {
        written: 0,
        refusal: Some(Refusal::Changed),
    };
    assert_eq!(send(cx, &path, std::slice::from_ref(&change)), again);

    let label = ws.read_with(cx, |ws, _| ws.undo_labels().0);
    assert!(label.unwrap().contains("Edit Henri"));
    ws.update_in(cx, |ws, window, cx| ws.undo(window, cx));
    assert_eq!(gender(&ws, cx, &henri), before);
}

#[gpui::test]
async fn a_record_being_edited_is_left_alone(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = TempDir::new("assistant-editing");
    let (ws, mut cx, path, henri) = window(cx, &dir).await;
    let cx = &mut cx;
    let before = gender(&ws, cx, &henri);
    let change = [change_gender(&path, &henri, Gender::Male)];
    ws.update_in(cx, |ws, window, cx| {
        ws.edit_person(Some(henri.as_str().into()), window, cx)
    });
    assert_eq!(send(cx, &path, &change).refusal, Some(Refusal::Editing));
    assert_eq!(gender(&ws, cx, &henri), before);
    ws.update(cx, |ws, cx| ws.close_editor(false, cx));
    assert_eq!(send(cx, &path, &change).written, 1);
}

#[gpui::test]
async fn a_tree_that_is_closed_or_read_only_has_no_door(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = TempDir::new("assistant-closed");
    let (ws, mut cx, path, _) = window(cx, &dir).await;
    let cx = &mut cx;
    assert!(reach(&path).is_ok());
    ws.update(cx, |ws, cx| ws.close_tree(cx));
    assert_eq!(reach(&path).unwrap_err(), Unreached::Closed);
    let mut permissions = std::fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions).unwrap();
    let tree = session::open_tree(&path, false).unwrap();
    assert!(tree.readonly);
    ws.update_in(cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    assert_eq!(reach(&path).unwrap_err(), Unreached::Closed);
}
