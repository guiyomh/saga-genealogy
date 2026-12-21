//! The main window and the splash screen, headless, with GPUI's test context (`gpui::TestAppContext`), as `port/plans/etape-6-framework.md` asks for the first batch of stage 7.

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::{ListItem, Workspace};
use saga_app::splash::Splash;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

/// The window shows the welcome screen without a tree; with example.gramps open, the list holds its 2,157 people under their surname groups and the home person's sheet is shown; links and the list add to the history, Back and Forward walk it; the filter keeps the matching rows; Close goes back to the welcome screen, and the tree opens again on the person shown last.
#[gpui::test]
async fn open_navigate_filter_close(cx: &mut TestAppContext) {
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
        assert!(ws.sheet().is_none());
    });

    let tree = session::open_tree(&path, false).unwrap();
    let home = tree.db.get_default_handle().unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    let (count, groups, people_items) = workspace.read_with(&cx, |ws, _| {
        let groups = ws
            .items()
            .iter()
            .filter(|item| matches!(item, ListItem::Group { .. }))
            .count();
        (ws.visible_rows().len(), groups, ws.items().len() - groups)
    });
    assert_eq!(count, 2157);
    assert_eq!(people_items, 2157);
    assert!(groups > 1);
    workspace.read_with(&cx, |ws, _| {
        let ListItem::Group { count, .. } = &ws.items()[0] else {
            panic!("the list starts with a group")
        };
        assert!(*count >= 1);
        assert_eq!(ws.selected(), Some(home.as_str()));
        assert_eq!(ws.sheet().unwrap().card.handle, home);
        assert_eq!(ws.can_go(), (false, false));
    });

    // A link of the sheet: the father, then back and forward.
    let father = workspace.read_with(&cx, |ws, _| {
        ws.sheet().unwrap().parents[0]
            .father
            .clone()
            .unwrap()
            .handle
    });
    workspace.update(&mut cx, |ws, cx| ws.select(&father, cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.sheet().unwrap().card.handle, father);
        assert_eq!(ws.can_go(), (true, false));
    });
    workspace.update(&mut cx, |ws, cx| ws.go_back(cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(home.as_str()));
        assert_eq!(ws.can_go(), (false, true));
    });
    workspace.update(&mut cx, |ws, cx| ws.go_forward(cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(father.as_str()))
    });
    workspace.update(&mut cx, |ws, cx| ws.go_home(cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(home.as_str()));
        assert_eq!(ws.can_go(), (true, false));
    });
    workspace.update(&mut cx, |ws, cx| ws.select(&father, cx));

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
    workspace.update(&mut cx, |ws, _| ws.apply_filter(""));

    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.tree().is_none());
        assert!(ws.sheet().is_none());
    });
    assert!(!saga_db::utils::lock_path(&path).is_file());

    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(father.as_str()))
    });
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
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
