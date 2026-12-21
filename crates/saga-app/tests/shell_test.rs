//! The main window and the splash screen, headless, with GPUI's test context (`gpui::TestAppContext`), as `port/plans/etape-6-framework.md` asks for the first batch of stage 7.

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::splash::Splash;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

/// The window shows the welcome screen without a tree; with example.gramps open, the list holds its 2,157 people, the first is selected, a click selects another, the filter keeps the matching rows, and Close goes back to the welcome screen.
#[gpui::test]
async fn open_filter_select_close(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("shell");
    let path = example_saga(&dir.file("example.saga"));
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
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.tree().is_none());
        assert!(ws.visible_rows().is_empty());
    });

    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    let (count, first, second) = workspace.read_with(&cx, |ws, _| {
        let rows = ws.visible_rows();
        (
            rows.len(),
            rows[0].row.handle.clone(),
            rows[1].row.handle.clone(),
        )
    });
    assert_eq!(count, 2157);
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.selected(), Some(first.as_str())));
    workspace.update(&mut cx, |ws, cx| ws.select(&second, cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(second.as_str()))
    });

    workspace.update(&mut cx, |ws, _| ws.apply_filter("garner"));
    let kept = workspace.read_with(&cx, |ws, _| {
        ws.visible_rows()
            .iter()
            .map(|r| r.label.clone())
            .collect::<Vec<_>>()
    });
    assert!(!kept.is_empty() && kept.len() < 2157);
    assert!(
        kept.iter()
            .all(|label| label.to_lowercase().contains("garner"))
    );
    workspace.update(&mut cx, |ws, _| ws.apply_filter("i0044"));
    let by_id = workspace.read_with(&cx, |ws, _| ws.visible_rows().len());
    assert!(by_id >= 1);

    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    workspace.read_with(&cx, |ws, _| assert!(ws.tree().is_none()));
    assert!(!saga_db::utils::lock_path(&path).is_file());
}

/// The splash screen shows the start-up step it is told.
#[gpui::test]
async fn splash_shows_the_step(cx: &mut TestAppContext) {
    init(cx);
    let window = cx
        .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(|_| Splash::new())))
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let splash = window.root(&mut cx).unwrap();
    splash.read_with(&cx, |view, _| {
        assert_eq!(view.status().as_ref(), "Starting…")
    });
    splash.update(&mut cx, |view, cx| {
        view.set_status("Loading preferences…", cx)
    });
    splash.read_with(&cx, |view, _| {
        assert_eq!(view.status().as_ref(), "Loading preferences…")
    });
}

/// The application's set-up (actions, shortcuts, menus) runs: the shortcuts parse on this platform.
#[gpui::test]
fn app_init_runs(cx: &mut TestAppContext) {
    cx.update(saga_app::app::init);
    cx.update(|cx| {
        let bindings = cx.key_bindings();
        let bindings = bindings.borrow();
        assert!(
            bindings
                .bindings_for_action(&saga_app::app::OpenTree)
                .next()
                .is_some()
        );
    });
}
