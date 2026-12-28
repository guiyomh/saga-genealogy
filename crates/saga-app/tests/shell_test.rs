//! The main window and the splash screen, headless, with GPUI's test context (`gpui::TestAppContext`), as `port/plans/etape-6-framework.md` asks for the first batch of stage 7.

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::section::Section;
use saga_app::shell::{ListItem, Workspace};
use saga_app::start::splash::Splash;
use saga_app::tree::tree_view::TreeEvent;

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
    // As the Search section: the words in any order, accents and case aside.
    let count = |cx: &mut VisualTestContext, text: &'static str| {
        workspace.update(cx, |ws, _| ws.apply_filter(text));
        workspace.read_with(cx, |ws, _| ws.visible_rows().len())
    };
    let lewis = count(&mut cx, "lewis garner");
    assert!(lewis >= 1 && lewis < kept.len());
    assert_eq!(count(&mut cx, "GÄRNER  léwis"), lewis);
    assert!(cx.debug_bounds("people-no-result").is_none());
    assert_eq!(count(&mut cx, "garner nobody"), 0);
    workspace.update(&mut cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(cx.debug_bounds("people-no-result").is_some());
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

/// The family view follows the active person and opens any family; the tree view shows the active person's ancestors, previews a box, centres on a person with a double click, opens a sheet from the menu, and shows more or fewer generations; links of the other views go back to the person sheet.
#[gpui::test]
async fn family_and_tree_views(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("views");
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
    let tree = session::open_tree(&path, false).unwrap();
    let home = tree.db.get_default_handle().unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));

    // The family view: the home person's union, then their parents' family.
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Family, cx));
    cx.run_until_parked();
    let (union, parents) = workspace.read_with(&cx, |ws, _| {
        let sheet = ws.sheet().unwrap();
        (
            sheet.unions[0].handle.clone(),
            sheet.parents[0].handle.clone(),
        )
    });
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.section(), Section::Family);
        let family = ws.family().unwrap();
        assert_eq!(family.handle, union);
        assert_eq!(family.father.as_ref().unwrap().card.handle, home);
    });
    workspace.update(&mut cx, |ws, cx| ws.show_family(&parents, cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.family().unwrap().handle, parents);
        assert_eq!(ws.family().unwrap().children.len(), 12);
    });

    // The tree view on the home person.
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    let tree_view = workspace.read_with(&cx, |ws, _| ws.tree_view().clone());
    let father = tree_view.read_with(&cx, |view, _| {
        let pedigree = view.pedigree().unwrap();
        assert_eq!(pedigree.generations, 5, "Gramps' default tree size");
        assert_eq!(pedigree.boxes[0].as_ref().unwrap().card.handle, home);
        pedigree.boxes[1].as_ref().unwrap().card.clone()
    });
    // A click shows the preview, a second click makes the father active.
    tree_view.update(&mut cx, |view, cx| view.click_box(&father.handle, 1, cx));
    cx.run_until_parked();
    tree_view.read_with(&cx, |view, _| {
        assert_eq!(view.preview().unwrap().card.handle, father.handle);
    });
    tree_view.update(&mut cx, |view, cx| view.click_box(&father.handle, 2, cx));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(father.handle.as_str()));
        assert_eq!(ws.section(), Section::Tree);
    });
    tree_view.read_with(&cx, |view, _| {
        assert_eq!(
            view.pedigree().unwrap().boxes[0]
                .as_ref()
                .unwrap()
                .card
                .handle,
            father.handle
        );
    });
    // More generations, then fewer than the least.
    tree_view.update(&mut cx, |_, cx| cx.emit(TreeEvent::Generations(6)));
    cx.run_until_parked();
    tree_view.read_with(&cx, |view, _| {
        assert_eq!(view.pedigree().unwrap().boxes.len(), 63)
    });
    tree_view.update(&mut cx, |_, cx| cx.emit(TreeEvent::Generations(1)));
    cx.run_until_parked();
    tree_view.read_with(&cx, |view, _| {
        assert_eq!(view.pedigree().unwrap().generations, 2)
    });
    // Zoom stays within its bounds.
    tree_view.update(&mut cx, |view, cx| {
        for _ in 0..20 {
            view.zoom_by(1.2, cx);
        }
    });
    tree_view.read_with(&cx, |view, _| {
        assert_eq!(view.zoom(), saga_app::tree::tree_view::MAX_ZOOM)
    });
    // The action menu opens the sheet.
    tree_view.update(&mut cx, |view, cx| {
        view.open_menu(
            father.clone(),
            gpui::point(gpui::px(100.), gpui::px(100.)),
            cx,
        )
    });
    cx.run_until_parked();
    tree_view.read_with(&cx, |view, _| {
        assert_eq!(view.menu().unwrap().handle, father.handle)
    });
    tree_view.update(&mut cx, |_, cx| cx.emit(TreeEvent::OpenSheet(home.clone())));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.section(), Section::Person);
        assert_eq!(ws.selected(), Some(home.as_str()));
        assert_eq!(ws.can_go(), (true, false));
    });
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.family().is_none());
        assert_eq!(ws.section(), Section::Person);
    });
    tree_view.read_with(&cx, |view, _| assert!(view.pedigree().is_none()));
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
    cx.update(saga_app::start::app::init);
    cx.update(|cx| {
        let bindings = cx.key_bindings();
        let bindings = bindings.borrow();
        assert!(
            bindings
                .bindings_for_action(&saga_app::shell::menus::OpenTree)
                .next()
                .is_some()
        );
    });
}

/// Deleting the active person removes them from the list and shows another; Undo, labelled from the transaction, brings them back and Redo deletes them again.
#[gpui::test]
async fn delete_undo_redo(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("shell-undo");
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
    let tree = session::open_tree(&path, false).unwrap();
    let victim = tree
        .db
        .get_person_from_saga_id("I0001")
        .unwrap()
        .unwrap()
        .handle
        .unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.update_in(&mut cx, |ws, _, cx| ws.select(&victim, cx));
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.undo_labels()),
        (None, None)
    );

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.delete_person_now(&victim, window, cx)
    });
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.visible_rows().len(), 2156);
        assert!(ws.selected().is_some_and(|h| h != victim));
        let (undo, redo) = ws.undo_labels();
        assert!(undo.unwrap().starts_with("Undo "));
        assert!(redo.is_none());
    });

    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.visible_rows().len(), 2157);
        assert!(ws.visible_rows().iter().any(|r| r.row.handle == victim));
        assert!(ws.undo_labels().0.is_none());
        assert!(ws.undo_labels().1.unwrap().starts_with("Redo "));
    });
    workspace.update_in(&mut cx, |ws, window, cx| ws.redo(window, cx));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.visible_rows().len(), 2156));

    // The foot of the rail: Undo and Redo as buttons, for the systems without a menu bar.
    let click = |cx: &mut VisualTestContext, selector: &'static str| {
        let point = cx.debug_bounds(selector).expect(selector).center();
        cx.simulate_click(point, Modifiers::none());
        cx.run_until_parked();
    };
    click(&mut cx, "rail-undo");
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.visible_rows().len(), 2157));
    click(&mut cx, "rail-redo");
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.visible_rows().len(), 2156));
    // Its menu: closed until asked for, then Close closes the tree.
    assert!(cx.debug_bounds("rail-menu").is_none());
    click(&mut cx, "rail-more");
    assert!(cx.debug_bounds("rail-menu-preferences").is_some());
    assert!(cx.debug_bounds("rail-menu-about").is_some());
    click(&mut cx, "rail-menu-close");
    assert!(cx.debug_bounds("rail-menu").is_none());
    workspace.read_with(&cx, |ws, _| assert!(ws.tree().is_none()));
}

/// A read of the tree that fails where Saga has no error to return is told at once, in a band over the window, with the error of the storage; "Hide" takes the band away, and a tree that reads well shows none (`port/notes.md`, M9).
#[gpui::test]
async fn a_tree_that_cannot_be_read_says_so_at_once(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("read-fault");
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

    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.read_fault(), None));
    assert!(cx.debug_bounds("read-fault").is_none());
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    cx.run_until_parked();

    // The storage of this tree answers no more: every read fails.
    let mut tree = session::open_tree(&path, false).unwrap();
    tree.db.close().unwrap();
    assert_eq!(tree.db.get_number_of_people(), 0);
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(
            ws.read_fault().map(ToString::to_string).as_deref(),
            Some("the tree is closed")
        );
    });
    let hide = cx
        .debug_bounds("read-fault-hide")
        .expect("the band is shown");
    cx.simulate_click(hide.center(), Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.read_fault(), None));
    assert!(cx.debug_bounds("read-fault").is_none());
}
