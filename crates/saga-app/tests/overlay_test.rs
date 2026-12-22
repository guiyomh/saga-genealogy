//! What is drawn over the window, headless: the editors' dialog and the tree's action menu take the clicks made on them, and the views under them get none (`saga_app::editor::frame`, `saga_app::tree_view`).

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{TempDir, example_saga};
use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, Modifiers, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div, prelude::*,
};
use saga_app::edit::EventTarget;
use saga_app::editor::{self, EditorEvent};
use saga_app::search::Kind;
use saga_app::session;
use saga_app::shell::{Section, Workspace};

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

/// A view with a clickable surface under an editor's dialog.
struct Host {
    clicks_under: Rc<RefCell<usize>>,
}

impl EventEmitter<EditorEvent> for Host {}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks_under.clone();
        div()
            .id("host")
            .relative()
            .size_full()
            .child(
                div()
                    .id("under")
                    .absolute()
                    .inset_0()
                    .on_click(move |_, _, _| *clicks.borrow_mut() += 1),
            )
            .child(editor::frame(
                "Editor".to_owned(),
                div().into_any_element(),
                div().into_any_element(),
                false,
                cx,
            ))
    }
}

/// A click on Cancel cancels, and the view under the dialog does not get it: it once did, and what it did there could undo the Cancel.
#[gpui::test]
fn a_click_on_the_editor_stays_in_it(cx: &mut TestAppContext) {
    init(cx);
    let clicks_under = Rc::new(RefCell::new(0));
    let events = Rc::new(RefCell::new(Vec::new()));
    let (host, cx) = cx.add_window_view({
        let clicks_under = clicks_under.clone();
        |_, _| Host { clicks_under }
    });
    cx.update(|_, cx| {
        let events = events.clone();
        cx.subscribe(&host, move |_, event: &EditorEvent, _| {
            events.borrow_mut().push(*event)
        })
        .detach();
    });
    cx.run_until_parked();
    let cancel = cx.debug_bounds("editor-cancel").expect("the Cancel button");
    cx.simulate_click(cancel.center(), Modifiers::none());
    assert_eq!(*events.borrow(), vec![EditorEvent::Cancel]);
    assert_eq!(*clicks_under.borrow(), 0);
}

/// The window on example.gramps, with the home person shown.
async fn open(
    cx: &mut TestAppContext,
    tag: &str,
) -> (Entity<Workspace>, VisualTestContext, TempDir, String) {
    open_sized(cx, tag, None).await
}

/// The same, in a window of `size`.
async fn open_sized(
    cx: &mut TestAppContext,
    tag: &str,
    size: Option<gpui::Size<gpui::Pixels>>,
) -> (Entity<Workspace>, VisualTestContext, TempDir, String) {
    init(cx);
    let dir = TempDir::new(tag);
    let path = example_saga(&dir.file("example.saga"));
    let window = cx
        .update(|cx| {
            let options = gpui::WindowOptions {
                window_bounds: size.map(|size| {
                    gpui::WindowBounds::Windowed(gpui::Bounds::new(gpui::Point::default(), size))
                }),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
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
    (workspace, cx, dir, home)
}

/// Cancel, clicked, closes the event editor of an event of the tree and keeps no draft.
#[gpui::test]
async fn cancel_closes_the_event_editor(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-cancel").await;
    let event = workspace.read_with(&cx, |ws, _| {
        use saga_model::eventbase::EventBase;
        let db = &ws.tree().unwrap().db;
        db.get_person_from_handle(&home)
            .unwrap()
            .get_event_ref_list()[0]
            .r#ref
            .clone()
            .unwrap()
    });
    for section in [Section::Person, Section::Search, Section::Tree] {
        workspace.update(&mut cx, |ws, cx| ws.set_section(section, cx));
        workspace.update_in(&mut cx, |ws, window, cx| {
            ws.edit_event(
                EventTarget::Person(home.clone()),
                Some(event.clone()),
                window,
                cx,
            )
        });
        cx.run_until_parked();
        let cancel = cx.debug_bounds("editor-cancel").expect("the Cancel button");
        cx.simulate_click(cancel.center(), Modifiers::none());
        workspace.read_with(&cx, |ws, _| {
            assert!(ws.editor().is_none(), "{section:?}");
            assert_eq!(ws.draft_count(), 0, "{section:?}");
        });
    }
}

/// The case reported: an event opened with Open in the search preview, then Cancel, which lies over Open. The click went through to Open, which opened the editor again.
#[gpui::test]
async fn cancel_over_the_search_preview(cx: &mut TestAppContext) {
    // A window in which Cancel lies over Open, as in the report.
    let size = gpui::size(gpui::px(1250.), gpui::px(850.));
    let (workspace, mut cx, _dir, home) = open_sized(cx, "overlay-search", Some(size)).await;
    let (event, gramps_id) = workspace.read_with(&cx, |ws, _| {
        use saga_model::eventbase::EventBase;
        let db = &ws.tree().unwrap().db;
        let event = db
            .get_person_from_handle(&home)
            .unwrap()
            .get_event_ref_list()[0]
            .r#ref
            .clone()
            .unwrap();
        let gramps_id = db
            .get_event_from_handle(&event)
            .unwrap()
            .gramps_id
            .clone()
            .unwrap();
        (event, gramps_id)
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.index_now(cx);
        ws.open_search(window, cx);
    });
    let panel = workspace.read_with(&cx, |ws, _| ws.search_panel().clone());
    panel.update_in(&mut cx, |p, window, cx| {
        p.set_query(&gramps_id, window, cx);
        p.select(Kind::Event, event.clone(), cx);
    });
    cx.run_until_parked();
    let open = cx.debug_bounds("preview-open").expect("the Open button");
    cx.simulate_click(open.center(), Modifiers::none());
    assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_some()));
    let cancel = cx.debug_bounds("editor-cancel").expect("the Cancel button");
    assert!(open.contains(&cancel.center()), "Cancel lies over Open");
    cx.simulate_click(cancel.center(), Modifiers::none());
    workspace.read_with(&cx, |ws, _| assert!(ws.editor().is_none()));
}

/// A click on an item of the tree's action menu, drawn over the tree, does what the item says: the surface under it once closed the menu on mouse down, before the click.
#[gpui::test]
async fn the_tree_menu_takes_its_clicks(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-menu").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    let tree_view = workspace.read_with(&cx, |ws, _| ws.tree_view().clone());
    let father = tree_view.read_with(&cx, |view, _| {
        view.pedigree().unwrap().boxes[1]
            .as_ref()
            .unwrap()
            .card
            .clone()
    });
    let surface = cx.debug_bounds("tree-surface").expect("the tree");
    tree_view.update(&mut cx, |view, cx| {
        view.open_menu(father.clone(), surface.center(), cx)
    });
    cx.run_until_parked();
    let centre = cx.debug_bounds("menu-centre").expect("the menu item");
    assert!(surface.contains(&centre.center()));
    cx.simulate_click(centre.center(), Modifiers::none());
    tree_view.read_with(&cx, |view, _| assert!(view.menu().is_none()));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(father.handle.as_str()));
        assert_ne!(ws.selected(), Some(home.as_str()));
    });
}

/// A click on the full-screen document view does not reach the window under it: here, the rail's Tree button.
#[gpui::test]
async fn the_document_view_takes_its_clicks(cx: &mut TestAppContext) {
    // Lewis Anderson Garner, who has two media.
    const GARNER: &str = "GNUJQCL9MD64AM56OH";
    let (workspace, mut cx, _dir, _) = open(cx, "overlay-document").await;
    workspace.update(&mut cx, |ws, cx| ws.select(GARNER, cx));
    cx.run_until_parked();
    let rail = cx
        .debug_bounds("rail-Tree")
        .expect("the rail's Tree button");
    let lines = workspace.read_with(&cx, |ws, _| ws.sheet().unwrap().media.clone());
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_document(lines, 0, Some(GARNER.to_owned()), window, cx)
    });
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.document().is_some()));
    cx.simulate_click(rail.center(), Modifiers::none());
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.section(), Section::Person);
        assert!(ws.document().is_some());
    });
}
