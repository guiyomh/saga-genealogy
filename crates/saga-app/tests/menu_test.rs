//! The menus' and shortcuts' actions reach the workspace: they once did nothing, as their handler updated the window that was dispatching them.

mod common;

use common::{TempDir, example_saga};
use gpui::TestAppContext;
use saga_app::session;
use saga_app::shell::menus::{AddPerson, SagaApp};
use saga_app::shell::open_editor::OpenEditor;
use saga_app::start::app::{self};

/// The main window with the application's actions and shortcuts, on example.gramps.
async fn main_window(cx: &mut TestAppContext, dir: &TempDir) -> gpui::VisualTestContext {
    cx.update(|cx| {
        saga_app::i18n::init_language("en_US");
        app::init(cx);
    });
    let path = example_saga(&dir.file("example.saga"));
    let start = (path.clone(), session::read_tree(&path, false));
    let task = cx.update(|cx| app::open_main_window(Some(start), cx));
    let window = task.await.unwrap();
    cx.run_until_parked();
    gpui::VisualTestContext::from_window(window.into(), cx)
}

fn editor_open(cx: &mut gpui::VisualTestContext) -> bool {
    cx.update(|_, cx| {
        let ws = cx
            .global::<SagaApp>()
            .workspace
            .clone()
            .unwrap()
            .upgrade()
            .unwrap();
        matches!(ws.read(cx).editor(), Some(OpenEditor::Person(_)))
    })
}

/// Edit > Add Person…, as the menu dispatches it.
#[gpui::test]
async fn a_menu_action_reaches_the_workspace(cx: &mut TestAppContext) {
    let dir = TempDir::new("menu-action");
    let mut cx = main_window(cx, &dir).await;
    assert!(!editor_open(&mut cx));
    cx.dispatch_action(AddPerson);
    cx.run_until_parked();
    assert!(editor_open(&mut cx));
}

/// Its shortcut, ⌘⇧N (Ctrl+Shift+N elsewhere).
#[gpui::test]
async fn a_shortcut_reaches_the_workspace(cx: &mut TestAppContext) {
    let dir = TempDir::new("menu-shortcut");
    let mut cx = main_window(cx, &dir).await;
    let keys = if cfg!(target_os = "macos") {
        "cmd-shift-n"
    } else {
        "ctrl-shift-n"
    };
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
    assert!(editor_open(&mut cx));
}
