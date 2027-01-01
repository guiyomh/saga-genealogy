//! What is drawn over the window, headless: the editors' dialog and the tree's action menu take the clicks made on them, and the views under them get none (`saga_app::records::editor::frame::frame`, `saga_app::tree::tree_view`).

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{TempDir, example_saga};
use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, Modifiers, ParentElement, PinchEvent,
    Render, ScrollDelta, ScrollEvent, Styled, TestAppContext, TouchPhase, VisualTestContext,
    Window, div, point, prelude::*, px,
};
use saga_app::person::sheet::components::pinned::pinned_name;
use saga_app::records::editor::frame::{EditorEvent, frame};
use saga_app::search::model::Kind;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_app::tree::pedigree::Pedigree;
use saga_app::tree::tree_view::{MAX_ZOOM, MIN_ZOOM, TreeEvent};
use saga_usecases::edit::EventTarget;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

/// Click the middle of an element.
fn click(cx: &mut VisualTestContext, id: &'static str) {
    let point = cx.debug_bounds(id).expect(id).center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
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
            .child(frame(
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
    open_edited(cx, tag, size, |_, _| {}).await
}

/// The same, after `edit` changed the tree (given its home person).
async fn open_edited(
    cx: &mut TestAppContext,
    tag: &str,
    size: Option<gpui::Size<gpui::Pixels>>,
    edit: impl FnOnce(&mut saga_db::generic::DbGeneric, &str),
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
    let mut tree = session::open_tree(&path, false).unwrap();
    let home = tree.db.get_default_handle().unwrap();
    edit(&mut tree.db, &home);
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
    let size = gpui::size(gpui::px(1540.), gpui::px(760.));
    let (workspace, mut cx, _dir, home) = open_sized(cx, "overlay-search", Some(size)).await;
    let (event, saga_id) = workspace.read_with(&cx, |ws, _| {
        use saga_model::eventbase::EventBase;
        let db = &ws.tree().unwrap().db;
        let event = db
            .get_person_from_handle(&home)
            .unwrap()
            .get_event_ref_list()[0]
            .r#ref
            .clone()
            .unwrap();
        let saga_id = db
            .get_event_from_handle(&event)
            .unwrap()
            .saga_id
            .clone()
            .unwrap();
        (event, saga_id)
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.index_now(cx);
        ws.open_search(window, cx);
    });
    let panel = workspace.read_with(&cx, |ws, _| ws.search_panel().clone());
    panel.update_in(&mut cx, |p, window, cx| {
        p.set_query(&saga_id, window, cx);
        p.select(Kind::Event, event.clone(), cx);
    });
    cx.run_until_parked();
    let open = cx.debug_bounds("preview-open").expect("the Open button");
    cx.simulate_click(open.center(), Modifiers::none());
    assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_some()));
    let cancel = cx.debug_bounds("editor-cancel").expect("the Cancel button");
    assert!(
        open.contains(&cancel.center()),
        "Cancel lies over Open: {open:?} {cancel:?}"
    );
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

/// The tree's menu does not add a father the person has, and adds a brother or sister as a new child of the parents' family.
#[gpui::test]
async fn the_tree_menu_follows_the_family(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-tree-menu-kin").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    let tree_view = workspace.read_with(&cx, |ws, _| ws.tree_view().clone());
    let root = tree_view.read_with(&cx, |view, _| {
        let pedigree = view.pedigree().unwrap();
        assert!(pedigree.boxes[1].is_some(), "the home person has a father");
        pedigree.boxes[0].as_ref().unwrap().card.clone()
    });
    let surface = cx.debug_bounds("tree-surface").expect("the tree");
    let open_menu = |cx: &mut VisualTestContext| {
        tree_view.update(cx, |view, cx| {
            view.open_menu(root.clone(), surface.center(), cx)
        });
        cx.run_until_parked();
    };
    open_menu(&mut cx);
    let father = cx
        .debug_bounds("menu-father")
        .expect("Add the father")
        .center();
    cx.simulate_click(father, Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert!(ws.editor().is_none()));
    open_menu(&mut cx);
    let sibling = cx
        .debug_bounds("menu-sibling")
        .expect("Add a brother or sister")
        .center();
    cx.simulate_click(sibling, Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        let tree = ws.tree().unwrap();
        let parents = tree
            .db
            .get_person_from_handle(&home)
            .unwrap()
            .get_main_parents_family_handle()
            .cloned();
        // The person editor of the new child is over the family editor of the parents.
        assert!(matches!(
            ws.editor(),
            Some(saga_app::shell::open_editor::OpenEditor::Person(_))
        ));
        assert!(parents.is_some());
    });
}

/// The chevron beside a box of the last generation that has parents centres the tree on that person; the chevron beside a child who has children centres it on the child.
#[gpui::test]
async fn the_tree_chevrons_centre_on_the_person(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "overlay-chevrons").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    let tree_view = workspace.read_with(&cx, |ws, _| ws.tree_view().clone());
    // Two generations, so that the grandparents have parents of their own.
    tree_view.update(&mut cx, |_, cx| cx.emit(TreeEvent::Generations(2)));
    cx.run_until_parked();
    let (index, handle) = tree_view.read_with(&cx, |view, _| {
        let pedigree = view.pedigree().unwrap();
        let last = pedigree.generations - 1;
        pedigree
            .boxes
            .iter()
            .enumerate()
            .find_map(|(i, b)| {
                b.as_ref()
                    .filter(|b| b.has_parents && Pedigree::generation_of(i) == last)
                    .map(|b| (i, b.card.handle.clone()))
            })
            .expect("a last-generation box with parents")
    });
    let chevron = cx
        .debug_bounds(Box::leak(
            format!("more-ancestors-{index}").into_boxed_str(),
        ))
        .expect("the ancestors chevron");
    cx.simulate_click(chevron.center(), Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(handle.as_str()))
    });
    let child = tree_view.read_with(&cx, |view, _| {
        let pedigree = view.pedigree().unwrap();
        pedigree
            .child_has_children
            .iter()
            .position(|more| *more)
            .map(|c| (c, pedigree.children[c].handle.clone()))
    });
    if let Some((c, handle)) = child {
        let chevron = cx
            .debug_bounds(Box::leak(format!("more-descendants-{c}").into_boxed_str()))
            .expect("the descendants chevron");
        cx.simulate_click(chevron.center(), Modifiers::none());
        cx.run_until_parked();
        workspace.read_with(&cx, |ws, _| {
            assert_eq!(ws.selected(), Some(handle.as_str()))
        });
    }
}

/// "Set Home Person" in the tree's menu makes the person the tree's home person and centres the tree on them, as Gramps' `cb_set_home` does.
#[gpui::test]
async fn the_tree_menu_sets_the_home_person(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-home").await;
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
    assert_ne!(father.handle, home);
    let surface = cx.debug_bounds("tree-surface").expect("the tree");
    tree_view.update(&mut cx, |view, cx| {
        view.open_menu(father.clone(), surface.center(), cx)
    });
    cx.run_until_parked();
    let item = cx.debug_bounds("menu-home").expect("the menu item");
    cx.simulate_click(item.center(), Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(
            ws.tree().unwrap().db.get_default_handle().as_deref(),
            Some(father.handle.as_str())
        );
        assert_eq!(ws.selected(), Some(father.handle.as_str()));
    });
}

/// The family view's arrows open the family above a grandparent or below a child, not the person under them.
#[gpui::test]
async fn the_family_arrows_open_the_next_family(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "overlay-family-arrows").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Family, cx));
    cx.run_until_parked();
    let (arrow, target) = workspace.read_with(&cx, |ws, _| {
        let family = ws.family().unwrap();
        let up = [("f", &family.father), ("m", &family.mother)]
            .into_iter()
            .find_map(|(key, spouse)| {
                let spouse = spouse.as_ref()?;
                spouse
                    .father_up
                    .clone()
                    .map(|h| (format!("{key}-gp0-up"), h))
                    .or_else(|| {
                        spouse
                            .mother_up
                            .clone()
                            .map(|h| (format!("{key}-gp1-up"), h))
                    })
            });
        up.or_else(|| {
            family
                .children
                .iter()
                .enumerate()
                .find_map(|(k, c)| c.family.clone().map(|h| (format!("child-{k}-down"), h)))
        })
        .expect("an arrow in the home person's family")
    });
    let bounds = cx
        .debug_bounds(Box::leak(arrow.into_boxed_str()))
        .expect("the arrow");
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.section(), Section::Family);
        assert_eq!(ws.family().unwrap().handle, target);
    });
}

/// The sheet's unions are at the right of the parents, and the light at the right of the name, when the content is wide enough, and below them otherwise; folding the rail and the people list gives the content their width back.
#[gpui::test]
async fn the_sheet_stacks_its_columns_when_narrow(cx: &mut TestAppContext) {
    let narrow = gpui::size(gpui::px(1100.), gpui::px(800.));
    let (workspace, mut cx, _dir, _home) =
        open_sized(cx, "overlay-sheet-columns", Some(narrow)).await;
    cx.run_until_parked();
    let width = workspace.read_with(&cx, |ws, _| ws.content_width());
    assert!(
        width < saga_app::person::sheet::view::TWO_COLUMNS,
        "{width}"
    );
    let parents = cx.debug_bounds("sheet-parents").expect("the parents");
    let unions = cx.debug_bounds("sheet-unions").expect("the unions");
    assert!(unions.top() >= parents.bottom(), "the unions go below");
    let name = cx.debug_bounds("sheet-name").expect("the name");
    let add = cx.debug_bounds("sheet-add").expect("the buttons");
    assert!(add.top() >= name.bottom(), "the buttons go below");
    // The title above the name and the nickname under it (the home person of the example is "Dr." and "Big Louie").
    let title = cx.debug_bounds("sheet-title").expect("the title");
    let nick = cx.debug_bounds("sheet-nick").expect("the nickname");
    assert!(title.bottom() <= name.top() && nick.top() >= name.bottom());
    assert!(cx.debug_bounds("sheet-private").is_none());

    // Folding the rail and the list: two columns again.
    let point = cx
        .debug_bounds("rail-toggle")
        .expect("the rail's fold button")
        .center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
    let point = cx
        .debug_bounds("list-toggle")
        .expect("the list's fold button")
        .center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.rail_collapsed() && ws.list_collapsed());
        assert!(ws.content_width() >= saga_app::person::sheet::view::TWO_COLUMNS);
    });
    let parents = cx.debug_bounds("sheet-parents").expect("the parents");
    let unions = cx.debug_bounds("sheet-unions").expect("the unions");
    assert!(unions.left() > parents.right(), "the unions at the right");
    let name = cx.debug_bounds("sheet-name").expect("the name");
    let add = cx.debug_bounds("sheet-add").expect("the buttons");
    assert!(add.left() > name.right(), "the buttons at the right");

    // Unfolded again.
    let point = cx
        .debug_bounds("list-toggle")
        .expect("the strip's button")
        .center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert!(!ws.list_collapsed()));
}

/// The home person's sheet carries the "home person" tag; another person's sheet offers "Set Home Person", which makes them the home person; the events have their edit button.
#[gpui::test]
async fn the_sheet_marks_and_sets_the_home_person(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-sheet-home").await;
    cx.run_until_parked();
    assert!(cx.debug_bounds("sheet-home-tag").is_some());
    click(&mut cx, "sheet-more");
    assert!(cx.debug_bounds("sheet-in-tree").is_some());
    assert!(cx.debug_bounds("sheet-set-home").is_none());
    assert!(cx.debug_bounds("ev0-edit").is_some());
    click(&mut cx, "sheet-more");

    let other = workspace.read_with(&cx, |ws, _| {
        ws.sheet().unwrap().parents[0]
            .father
            .clone()
            .unwrap()
            .handle
    });
    workspace.update(&mut cx, |ws, cx| ws.select(&other, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("sheet-home-tag").is_none());
    click(&mut cx, "sheet-more");
    click(&mut cx, "sheet-set-home");
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_default_handle().as_deref(), Some(other.as_str()));
        assert_ne!(other, home);
    });
    assert!(cx.debug_bounds("sheet-home-tag").is_some());
}

/// The sheet's header: "Add…" opens its menu, a click outside closes it, an item opens its editor; "•••" opens the other menu, which holds the tree, the reports, the home person, the merge and the deletion, and closes the first; "Show in the tree" goes to the tree.
#[gpui::test]
async fn the_sheet_header_actions(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-sheet-header").await;
    cx.run_until_parked();
    assert!(cx.debug_bounds("sheet-add-menu").is_none());
    let point = cx.debug_bounds("sheet-add").expect("Add…").center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("sheet-add-event").is_some());

    // A click outside closes it.
    let point = cx.debug_bounds("sheet-name").expect("the name").center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("sheet-add-event").is_none());

    // An item opens its editor and closes the menu.
    let point = cx.debug_bounds("sheet-add").expect("Add…").center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
    let point = cx.debug_bounds("sheet-add-event").expect("Event").center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert!(ws.editor().is_some()));
    assert!(cx.debug_bounds("sheet-add-event").is_none());
    workspace.update(&mut cx, |ws, cx| ws.close_editor(false, cx));
    cx.run_until_parked();

    assert!(cx.debug_bounds("sheet-in-tree").is_none());
    click(&mut cx, "sheet-more");
    for id in [
        "sheet-in-tree",
        "sheet-reports",
        "sheet-merge-person",
        "sheet-delete-person",
    ] {
        assert!(cx.debug_bounds(id).is_some(), "{id}");
    }
    assert!(cx.debug_bounds("sheet-add-event").is_none());
    let merge = cx.debug_bounds("sheet-merge-person").unwrap();
    let delete = cx.debug_bounds("sheet-delete-person").unwrap();
    assert!(delete.top() > merge.bottom(), "the deletion last, apart");
    click(&mut cx, "sheet-in-tree");
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.section(), Section::Tree);
        assert_eq!(ws.sheet().unwrap().card.handle, home);
    });
}

/// A marriage on the timeline: its spouse opens their sheet, its edit button opens the family editor, that of the birth the page of the person.
#[gpui::test]
async fn the_marriage_on_the_timeline(cx: &mut TestAppContext) {
    // Tall enough for the timeline to be on screen, where a click can reach it.
    let tall = gpui::size(gpui::px(1440.), gpui::px(3000.));
    let (workspace, mut cx, _dir, home) =
        open_sized(cx, "overlay-sheet-marriage", Some(tall)).await;
    cx.run_until_parked();
    let (index, spouse) = workspace.read_with(&cx, |ws, _| {
        let sheet = ws.sheet().unwrap();
        sheet
            .life
            .iter()
            .find_map(|line| match &line.what {
                saga_app::person::life::LifeWhat::Own {
                    event,
                    icon: "marriage",
                    spouse,
                    ..
                } => Some((*event, spouse.clone().unwrap().handle)),
                _ => None,
            })
            .expect("a marriage")
    });
    let key = |what: &str| -> &'static str { Box::leak(format!("ev{index}-{what}").into()) };
    click(&mut cx, key("edit"));
    workspace.read_with(&cx, |ws, _| {
        assert!(matches!(
            ws.editor(),
            Some(saga_app::shell::open_editor::OpenEditor::Family(_))
        ));
    });
    workspace.update(&mut cx, |ws, cx| ws.close_editor(false, cx));
    cx.run_until_parked();
    click(&mut cx, "ev0-edit");
    workspace.read_with(&cx, |ws, _| {
        assert!(matches!(
            ws.editor(),
            Some(saga_app::shell::open_editor::OpenEditor::Person(_))
        ));
    });
    workspace.update(&mut cx, |ws, cx| ws.close_editor(false, cx));
    cx.run_until_parked();
    click(&mut cx, key("spouse"));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.sheet().unwrap().card.handle, spouse);
        assert_ne!(spouse, home);
    });
}

/// "With their family" shows and hides the events of the close family on the timeline; the person's own stay.
#[gpui::test]
async fn the_timeline_hides_the_family(cx: &mut TestAppContext) {
    let tall = gpui::size(gpui::px(1440.), gpui::px(3000.));
    let (workspace, mut cx, _dir, _home) = open_sized(cx, "overlay-sheet-life", Some(tall)).await;
    cx.run_until_parked();
    let lines: Vec<(&'static str, bool)> = workspace.read_with(&cx, |ws, _| {
        let life = &ws.sheet().unwrap().life;
        life.iter()
            .enumerate()
            .map(|(i, line)| {
                let own = matches!(line.what, saga_app::person::life::LifeWhat::Own { .. });
                (&*Box::leak(format!("life{i}").into_boxed_str()), own)
            })
            .collect()
    });
    assert!(lines.iter().any(|(_, own)| !own));
    let shown = |cx: &mut VisualTestContext| -> Vec<bool> {
        lines
            .iter()
            .map(|(id, _)| cx.debug_bounds(id).is_some())
            .collect()
    };
    assert!(shown(&mut cx).into_iter().all(|shown| shown));
    click(&mut cx, "sheet-with-family");
    let own: Vec<bool> = lines.iter().map(|(_, own)| *own).collect();
    assert_eq!(shown(&mut cx), own);
    click(&mut cx, "sheet-with-family");
    assert!(shown(&mut cx).into_iter().all(|shown| shown));
}

/// The sheet's name form: "+ Other name" adds an alternate name, an alias unless another type is chosen, with its date; editing it changes it; Delete removes it; editing the primary name keeps its other fields.
#[gpui::test]
async fn the_sheet_name_form(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open_sized(
        cx,
        "overlay-sheet-names",
        Some(gpui::size(gpui::px(1440.), gpui::px(4800.))),
    )
    .await;
    cx.run_until_parked();
    let person = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            ws.tree().unwrap().db.get_person_from_handle(&home).unwrap()
        })
    };
    let fill = |cx: &mut VisualTestContext, given: &str, surname: &str, date: &str| {
        workspace.update_in(cx, |ws, window, cx| {
            let form = ws.name_form().unwrap();
            let (g, s, d) = (form.given.clone(), form.surname.clone(), form.date.clone());
            g.update(cx, |st, cx| st.set_value(given.to_owned(), window, cx));
            s.update(cx, |st, cx| st.set_value(surname.to_owned(), window, cx));
            d.update(cx, |st, cx| st.set_text(date, window, cx));
        });
    };
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        let point = cx.debug_bounds(id).expect(id).center();
        cx.simulate_click(point, Modifiers::none());
        cx.run_until_parked();
    };
    let before = person(&mut cx).get_alternate_names().len();

    click(&mut cx, "sheet-add-name");
    assert!(cx.debug_bounds("name-form").is_some());
    assert!(cx.debug_bounds("name-form-delete").is_none());
    fill(&mut cx, "Lew", "Garnier", "1870");
    click(&mut cx, "name-form-save");
    assert!(cx.debug_bounds("name-form").is_none());
    let names = person(&mut cx).get_alternate_names().clone();
    assert_eq!(names.len(), before + 1);
    let added = names.last().unwrap();
    assert_eq!(added.get_first_name(), "Lew");
    assert_eq!(saga_model::SagaType::value(added.get_type()), 1);
    assert_eq!(added.date.get_year(), 1870);

    // Edit it, then delete it.
    let index = names.len();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_name_form(Some(index), window, cx)
    });
    cx.run_until_parked();
    fill(&mut cx, "Lewis", "Garnier", "");
    click(&mut cx, "name-form-save");
    let names = person(&mut cx).get_alternate_names().clone();
    assert_eq!(names.last().unwrap().get_first_name(), "Lewis");
    assert!(names.last().unwrap().date.is_empty());
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_name_form(Some(index), window, cx)
    });
    cx.run_until_parked();
    click(&mut cx, "name-form-delete");
    assert_eq!(person(&mut cx).get_alternate_names().len(), before);

    // The primary name: its other fields are kept.
    let call = person(&mut cx).primary_name.get_call_name().to_owned();
    let surname = workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_name_form(Some(0), window, cx);
        saga_app::ui::form::value(&ws.name_form().unwrap().surname, cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("name-form-delete").is_none());
    fill(&mut cx, "Lewis Anderson", &surname, "");
    click(&mut cx, "name-form-save");
    let primary = person(&mut cx).primary_name.clone();
    assert_eq!(primary.get_first_name(), "Lewis Anderson");
    assert_eq!(primary.get_call_name(), call);
}

/// `count` other names for a person, "Alias0 Somebody" and so on.
fn give_names(db: &mut saga_db::generic::DbGeneric, person: &str, count: usize) {
    use saga_model::surnamebase::SurnameBase;
    let mut person = db.get_person_from_handle(person).unwrap();
    let names = (0..count)
        .map(|i| {
            let mut name = saga_usecases::edit::no_name();
            name.set_type(<saga_model::nametype::NameType as saga_model::SagaType>::from_value(1));
            name.set_first_name(format!("Alias{i}"));
            let mut surnames = name.get_surname_list().clone();
            surnames[0].set_surname("Somebody");
            name.set_surname_list(surnames);
            name
        })
        .collect();
    person.set_alternate_names(names);
    person.primary_name.date = saga_date::date::Date::new();
    person.primary_name.citation_list.clear();
    saga_usecases::edit::save_person(db, &mut person).unwrap();
}

/// The other names are in the head of the sheet, between the tags and what follows; the name of the title is not repeated, and the part "Names" is gone.
#[gpui::test]
async fn the_other_names_are_under_the_tags(cx: &mut TestAppContext) {
    let size = gpui::size(gpui::px(1440.), gpui::px(1400.));
    let (_workspace, mut cx, _dir, _home) =
        open_edited(cx, "overlay-other-names", Some(size), |db, home| {
            give_names(db, home, 2)
        })
        .await;
    cx.run_until_parked();
    let bounds = |cx: &mut VisualTestContext, id: &'static str| cx.debug_bounds(id).expect(id);
    let marks = bounds(&mut cx, "sheet-marks");
    let add = bounds(&mut cx, "sheet-add-name");
    assert!(marks.contains(&add.center()));
    let (first, second) = (
        bounds(&mut cx, "sheet-other-name-1"),
        bounds(&mut cx, "sheet-other-name-2"),
    );
    assert!(first.top() >= marks.bottom() && second.top() >= first.bottom());
    assert!(second.bottom() <= bounds(&mut cx, "sheet-birth-text").top());
    assert!(cx.debug_bounds("sheet-other-name-0").is_none());
    assert!(cx.debug_bounds("sheet-more-names").is_none());
    assert!(cx.debug_bounds("sheet-names").is_none());

    // The pencil opens the form in place of its line.
    click(&mut cx, "sheet-edit-name-1");
    assert!(cx.debug_bounds("sheet-other-name-1").is_none());
    let form = bounds(&mut cx, "name-form");
    assert!(form.top() >= marks.bottom());
    assert!(form.bottom() <= bounds(&mut cx, "sheet-other-name-2").top());
}

/// The name form has the width its date needs, also in the narrowest window and where the actions are beside the names.
#[gpui::test]
async fn the_name_form_has_room(cx: &mut TestAppContext) {
    for width in [960., 1280., 1400., 1500.] {
        let size = gpui::size(gpui::px(width), gpui::px(1400.));
        let (_workspace, mut cx, _dir, _home) = open_edited(
            cx,
            &format!("overlay-name-form-{width}"),
            Some(size),
            |db, home| give_names(db, home, 2),
        )
        .await;
        cx.run_until_parked();
        click(&mut cx, "sheet-edit-name-1");
        let form = cx.debug_bounds("name-form").expect("the form");
        assert!(form.size.width >= gpui::px(370.), "{width}: {form:?}");
        assert!(form.right() <= gpui::px(width), "{width}: {form:?}");
        assert!(cx.debug_bounds("sheet-other-name-1").is_none());
    }
}

/// A tree that cannot be changed shows the names, without what changes them.
#[gpui::test]
async fn the_other_names_of_a_read_only_tree(cx: &mut TestAppContext) {
    let (workspace, mut cx, dir, home) =
        open_edited(cx, "overlay-read-only-names", None, |db, home| {
            give_names(db, home, 1)
        })
        .await;
    let copy = dir.file("read-only.saga");
    std::fs::copy(dir.file("example.saga"), &copy).unwrap();
    let mut tree = session::open_tree(&copy, true).unwrap();
    tree.readonly = true;
    give_names(&mut tree.db, &home, 1);
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("sheet-other-name-1").is_some());
    assert!(cx.debug_bounds("sheet-edit-name-1").is_none());
    assert!(cx.debug_bounds("sheet-add-name").is_none());
}

/// Without another name, no line; the name of the title has its line when it has a date, a source or another type than the birth name.
#[gpui::test]
async fn the_name_of_the_title_has_a_line_only_for_what_it_adds(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) =
        open_edited(cx, "overlay-no-other-name", None, |db, home| {
            give_names(db, home, 0)
        })
        .await;
    cx.run_until_parked();
    assert!(cx.debug_bounds("sheet-other-names").is_none());
    assert!(cx.debug_bounds("sheet-add-name").is_some());

    // The date and the type given to it, then whether it has a line.
    for (date, kind, line) in [
        ("1870", 2, true),
        ("", 2, false),
        ("", 3, true),
        ("", -1, false),
    ] {
        workspace.update_in(&mut cx, |ws, window, cx| {
            ws.open_name_form(Some(0), window, cx);
            ws.set_name_form_kind(Some(kind), cx);
            let field = ws.name_form().unwrap().date.clone();
            field.update(cx, |field, cx| field.set_text(date, window, cx));
            ws.save_name_form(false, window, cx);
        });
        cx.run_until_parked();
        let shown = cx.debug_bounds("sheet-other-name-0").is_some();
        assert_eq!(shown, line, "{date:?}, type {kind}");
    }
}

/// Past three names, the others wait behind a link; a name just added is in sight, and another person's names are folded again.
#[gpui::test]
async fn many_other_names_are_folded(cx: &mut TestAppContext) {
    const LINES: [&str; 6] = [
        "sheet-other-name-1",
        "sheet-other-name-2",
        "sheet-other-name-3",
        "sheet-other-name-4",
        "sheet-other-name-5",
        "sheet-other-name-6",
    ];
    let size = gpui::size(gpui::px(1440.), gpui::px(1400.));
    let (workspace, mut cx, _dir, home) =
        open_edited(cx, "overlay-many-names", Some(size), |db, home| {
            give_names(db, home, 5)
        })
        .await;
    cx.run_until_parked();
    let shown = |cx: &mut VisualTestContext| {
        LINES
            .iter()
            .filter(|id| cx.debug_bounds(id).is_some())
            .count()
    };
    assert_eq!(shown(&mut cx), 3);
    click(&mut cx, "sheet-more-names");
    assert_eq!(shown(&mut cx), 5);
    click(&mut cx, "sheet-more-names");
    assert_eq!(shown(&mut cx), 3);

    click(&mut cx, "sheet-add-name");
    workspace.update_in(&mut cx, |ws, window, cx| {
        let given = ws.name_form().unwrap().given.clone();
        given.update(cx, |st, cx| st.set_value("New", window, cx));
    });
    click(&mut cx, "name-form-save");
    assert_eq!(shown(&mut cx), 6);

    let other = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.iter_people()
            .map(|p| p.unwrap().handle.unwrap())
            .find(|h| *h != home)
            .unwrap()
    });
    workspace.update(&mut cx, |ws, cx| {
        ws.select(&other, cx);
        ws.select(&home, cx);
    });
    cx.run_until_parked();
    assert_eq!(shown(&mut cx), 3);
}

/// A long marriage place wraps inside the parents' column of the sheet instead of running out of it.
#[gpui::test]
async fn the_families_panel_wraps_a_long_marriage(cx: &mut TestAppContext) {
    use saga_model::eventbase::EventBase;
    use saga_model::placebase::PlaceBase;
    let size = gpui::size(gpui::px(1400.), gpui::px(900.));
    let (_workspace, mut cx, _dir, _home) =
        open_edited(cx, "overlay-sheet-long-marriage", Some(size), |db, home| {
            let person = db.get_person_from_handle(home).unwrap();
            let family = db
                .get_family_from_handle(&person.get_parent_family_handle_list()[0])
                .unwrap();
            let event = db
                .get_event_from_handle(family.get_event_ref_list()[0].r#ref.as_ref().unwrap())
                .unwrap();
            let mut place = db.get_place_from_handle(event.get_place_handle()).unwrap();
            let mut name = place.get_name().clone();
            name.set_value("A very long place name that cannot fit on one line of the panel, Somewhere, Some County, Some Region, Some Country".into());
            place.set_name(name);
            saga_usecases::edit::save_place(db, &mut place).unwrap();
        })
        .await;
    cx.run_until_parked();
    let aside = cx.debug_bounds("sheet-parents").expect("the parents");
    let line = cx
        .debug_bounds("parents0-marriage")
        .expect("the marriage line");
    assert!(
        line.right() <= aside.right(),
        "{line:?} runs out of {aside:?}"
    );
}

/// The sheet's association form (`EditPersonRef`): a new association, "Godfather" by default, refused without a person; then changed and deleted, each in one transaction.
#[gpui::test]
async fn the_sheet_association_form(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-sheet-associations").await;
    cx.run_until_parked();
    let refs = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            ws.tree()
                .unwrap()
                .db
                .get_person_from_handle(&home)
                .unwrap()
                .get_person_ref_list()
                .clone()
        })
    };
    let before = refs(&mut cx).len();
    assert!(cx.debug_bounds("sheet-add-association").is_some());

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_association_form(None, window, cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("association-form").is_some());
    assert!(cx.debug_bounds("association-form-delete").is_none());
    let relation = workspace.read_with(&cx, |ws, cx| {
        saga_app::ui::form::value(&ws.association_form().unwrap().relation, cx)
    });
    assert_eq!(relation, "Godfather");

    // No person: refused, and the form stays open.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.save_association_form(false, window, cx)
    });
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Close");
    assert!(workspace.read_with(&cx, |ws, _| ws.association_form().is_some()));
    assert_eq!(refs(&mut cx).len(), before);

    // The search offers the tree's people, not the person.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.set_association_query("Garner", window, cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("association-person-0").is_some());
    let first = workspace.read_with(&cx, |ws, _| {
        saga_app::records::editor::choices::matches(
            &ws.association_form().unwrap().people,
            "Garner",
            1,
        )[0]
        .clone()
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.set_association_person(Some(first), window, cx)
    });
    let chosen = workspace.read_with(&cx, |ws, _| {
        ws.association_form().unwrap().person.clone().unwrap()
    });
    assert_ne!(chosen.0, home);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.save_association_form(false, window, cx)
    });
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.association_form().is_none()));
    let list = refs(&mut cx);
    assert_eq!(list.len(), before + 1);
    assert_eq!(list[before].get_relation(), "Godfather");
    assert_eq!(list[before].r#ref.as_ref(), Some(&chosen.0));
    assert!(workspace.read_with(&cx, |ws, _| {
        ws.sheet()
            .unwrap()
            .associations
            .iter()
            .any(|a| a.index == before)
    }));

    // Changed, then deleted.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_association_form(Some(before), window, cx);
        let relation = ws.association_form().unwrap().relation.clone();
        relation.update(cx, |s, cx| s.set_value("Witness", window, cx));
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("association-form-delete").is_some());
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.save_association_form(false, window, cx)
    });
    cx.run_until_parked();
    assert_eq!(refs(&mut cx)[before].get_relation(), "Witness");
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_association_form(Some(before), window, cx);
        ws.save_association_form(true, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(refs(&mut cx).len(), before);
}

/// "Association" in the menu "Add…" scrolls the page to the form it opens, which is far below; another person's sheet starts at its top.
#[gpui::test]
async fn the_add_menu_scrolls_to_the_association_form(cx: &mut TestAppContext) {
    // Narrow, the head of the sheet is longer: the button is in sight in a taller window.
    for (width, height) in [(1440., 900.), (900., 1300.)] {
        let size = gpui::size(gpui::px(width), gpui::px(height));
        let (workspace, mut cx, _dir, _home) =
            open_sized(cx, &format!("overlay-sheet-scroll-{width}"), Some(size)).await;
        cx.run_until_parked();
        let (offset, other) = workspace.read_with(&cx, |ws, _| {
            let father = ws.sheet().unwrap().parents[0].father.clone().unwrap();
            (ws.sheet_scroll.offset().y, father.handle)
        });
        assert_eq!(offset, gpui::px(0.));
        click(&mut cx, "sheet-add");
        click(&mut cx, "sheet-menu-association");
        let form = cx.debug_bounds("association-form").expect("the form");
        assert!(
            form.top() > gpui::px(0.) && form.top() < gpui::px(height),
            "{form:?}"
        );
        let bar = cx.debug_bounds("sheet-pinned").expect("the pinned bar");
        let part = cx
            .debug_bounds("sheet-associations")
            .expect("the associations");
        assert!(
            part.top() >= bar.bottom() && form.top() > part.top(),
            "{part:?} under {bar:?}"
        );
        workspace.update(&mut cx, |ws, cx| ws.select(&other, cx));
        cx.run_until_parked();
        let offset = workspace.read_with(&cx, |ws, _| ws.sheet_scroll.offset().y);
        assert_eq!(offset, gpui::px(0.));
    }
}

/// Once the name has left the top of the page, a bar there repeats it with the chips; it goes when the page is back at its top, and another person's sheet starts without it.
#[gpui::test]
async fn the_name_stays_in_sight(cx: &mut TestAppContext) {
    for width in [1440., 900.] {
        let size = gpui::size(gpui::px(width), gpui::px(900.));
        let (workspace, mut cx, _dir, _home) =
            open_sized(cx, &format!("overlay-sheet-pinned-{width}"), Some(size)).await;
        cx.run_until_parked();
        assert!(cx.debug_bounds("sheet-pinned").is_none());
        let scroll_to = |cx: &mut gpui::VisualTestContext, y: f32| {
            workspace.update(cx, |ws, cx| {
                ws.sheet_scroll
                    .set_offset(gpui::point(gpui::px(0.), gpui::px(-y)));
                cx.notify();
            });
            cx.run_until_parked();
        };
        scroll_to(&mut cx, 10.);
        assert!(cx.debug_bounds("sheet-pinned").is_none());
        scroll_to(&mut cx, 400.);
        let page = workspace.read_with(&cx, |ws, _| ws.sheet_scroll.bounds());
        let bar = cx.debug_bounds("sheet-pinned").expect("the bar");
        assert_eq!(bar.origin, page.origin);
        assert_eq!(bar.size.width, page.size.width);
        for chip in [
            "pinned-name",
            "pinned-badges",
            "pinned-records-tag",
            "pinned-copy-id",
        ] {
            let chip = cx.debug_bounds(chip).expect("a chip");
            assert!(chip.left() >= bar.left() && chip.right() <= bar.right());
            assert!(chip.top() >= bar.top() && chip.bottom() <= bar.bottom());
        }
        let name = workspace.read_with(&cx, |ws, _| {
            let mut sheet = ws.sheet().unwrap().clone();
            let name = pinned_name(&sheet);
            sheet.given.clear();
            sheet.surnames.clear();
            sheet.suffix.clear();
            assert_eq!(pinned_name(&sheet), sheet.card.name);
            name
        });
        assert_eq!(name, "Lewis Anderson GARNER VON ZIELIŃSKI Sr");
        let drawn = cx.debug_bounds("pinned-name").expect("the name");
        assert!(drawn.size.width > gpui::px(100.), "{drawn:?}");
        // The wheel over the bar moves the page under it.
        cx.simulate_event(gpui::ScrollEvent {
            position: bar.center(),
            delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-50.))),
            ..Default::default()
        });
        cx.run_until_parked();
        let offset = workspace.read_with(&cx, |ws, _| ws.sheet_scroll.offset().y);
        assert_eq!(offset, gpui::px(-450.));
        scroll_to(&mut cx, 0.);
        assert!(cx.debug_bounds("sheet-pinned").is_none());

        scroll_to(&mut cx, 400.);
        let other = workspace.read_with(&cx, |ws, _| {
            let father = ws.sheet().unwrap().parents[0].father.clone().unwrap();
            father.handle
        });
        workspace.update(&mut cx, |ws, cx| ws.select(&other, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("sheet-pinned").is_none());
    }
}

/// The light of the records is a tag beside the Sosa number, and what is left to do is under the head of the sheet.
#[gpui::test]
async fn the_light_is_a_tag(cx: &mut TestAppContext) {
    let size = gpui::size(gpui::px(1440.), gpui::px(900.));
    let (_workspace, mut cx, _dir, _home) = open_sized(cx, "overlay-sheet-light", Some(size)).await;
    cx.run_until_parked();
    let badges = cx.debug_bounds("sheet-badges").expect("the tags");
    let light = cx.debug_bounds("sheet-records-tag").expect("the light");
    assert!(badges.contains(&light.center()));
    let todo = cx.debug_bounds("sheet-todo").expect("the panel");
    let parents = cx.debug_bounds("sheet-parents").expect("the parents");
    assert!(todo.top() >= badges.bottom() && todo.bottom() <= parents.top());
}

/// Add a child, from the tree's menu on a mother: the family editor opens on her family with her husband, with her as mother and him as father, even when a family where she has no spouse comes first in her list.
#[gpui::test]
async fn add_child_to_a_mother(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open_edited(cx, "overlay-add-child", None, |db, home| {
        let person = db.get_person_from_handle(home).unwrap();
        let parents = db
            .get_family_from_handle(&person.get_parent_family_handle_list()[0])
            .unwrap();
        let mother = parents.get_mother_handle().unwrap().clone();
        let mut alone = saga_model::family::Family {
            handle: Some(saga_db::id::create_id()),
            ..Default::default()
        };
        alone.set_mother_handle(Some(mother.clone()));
        saga_usecases::edit::save_family(db, &mut alone).unwrap();
        let mut mother = db.get_person_from_handle(&mother).unwrap();
        let mut list = mother.get_family_handle_list().clone();
        list.rotate_right(1);
        mother.set_family_handle_list(list);
        saga_usecases::edit::save_person(db, &mut mother).unwrap();
    })
    .await;
    let (mother, father) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_handle(&home).unwrap();
        let family = person.get_main_parents_family_handle().unwrap().clone();
        let family = db.get_family_from_handle(&family).unwrap();
        (
            family.get_mother_handle().unwrap().clone(),
            family.get_father_handle().unwrap().clone(),
        )
    });
    workspace.update_in(&mut cx, |ws, window, cx| ws.add_child(&mother, window, cx));
    cx.run_until_parked();
    let (got_father, got_mother) = workspace.read_with(&cx, |ws, cx| {
        let family = ws
            .editors()
            .iter()
            .find_map(|e| match e {
                saga_app::shell::open_editor::OpenEditor::Family(f) => Some(f.clone()),
                _ => None,
            })
            .expect("the family editor");
        let f = family.read(cx);
        (
            f.father.as_ref().map(|(h, _)| h.clone()),
            f.mother.as_ref().map(|(h, _)| h.clone()),
        )
    });
    assert_eq!(got_mother, Some(mother));
    assert_eq!(got_father, Some(father));
}

/// "Delete Person…" on the sheet asks first, Yes or No: No keeps the person, Yes deletes them.
#[gpui::test]
async fn the_sheet_deletes_after_a_yes(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-sheet-delete").await;
    let people = workspace.read_with(&cx, |ws, _| ws.tree().unwrap().db.get_number_of_people());
    cx.run_until_parked();
    click(&mut cx, "sheet-more");
    let delete = cx
        .debug_bounds("sheet-delete-person")
        .expect("Delete Person…");
    cx.simulate_click(delete.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "the question");
    cx.simulate_prompt_answer("No");
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_number_of_people(), people);
    });
    click(&mut cx, "sheet-more");
    let delete = cx
        .debug_bounds("sheet-delete-person")
        .expect("Delete Person…");
    cx.simulate_click(delete.center(), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_prompt_answer("Yes");
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_number_of_people(), people - 1);
        assert!(db.get_person_from_handle(&home).is_err());
    });
}

/// The rail shows the splash screen's logo, open or folded.
#[gpui::test]
async fn the_rail_shows_the_logo(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "overlay-rail-logo").await;
    cx.run_until_parked();
    let open = cx.debug_bounds("rail-logo").expect("the logo");
    assert!(
        open.size.width > gpui::px(60.),
        "the logo and the name: {open:?}"
    );
    // What tells which build is open is below the logo, inside the rail, and goes when the rail is folded.
    let build = cx.debug_bounds("rail-build").expect("the build's label");
    assert!(build.top() >= open.bottom(), "{build:?} under {open:?}");
    assert!(build.right() <= gpui::px(saga_app::shell::RAIL_WIDTH));
    workspace.update(&mut cx, |ws, cx| ws.toggle_rail(cx));
    cx.run_until_parked();
    let folded = cx.debug_bounds("rail-logo").expect("the logo, folded");
    assert!(
        folded.size.width < gpui::px(40.),
        "the logo alone: {folded:?}"
    );
    assert!(cx.debug_bounds("rail-build").is_none());
}

/// The page of a union takes the place of what was shown, and grows with the window.
#[gpui::test]
async fn the_page_of_a_union_fits(cx: &mut TestAppContext) {
    let size = gpui::size(gpui::px(1440.), gpui::px(900.));
    let (workspace, mut cx, _dir, _home) =
        open_sized(cx, "overlay-family-editor-fits", Some(size)).await;
    workspace.update_in(&mut cx, |ws, window, cx| ws.edit_family(None, window, cx));
    cx.run_until_parked();
    let page = cx.debug_bounds("editor").expect("the page of the union");
    assert!(page.size.width > gpui::px(1000.), "{page:?}");
    let children = cx.debug_bounds("family-children").expect("the children");
    assert!(
        children.right() <= page.right(),
        "{children:?} out of {page:?}"
    );
}

/// The tree's settings panel (Gramps' "Layout"): marriage dates, unknown people and Saga's extended style with the siblings and spouses.
#[gpui::test]
async fn the_tree_settings(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "overlay-tree-settings").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    let tree_view = workspace.read_with(&cx, |ws, _| ws.tree_view().clone());
    let (unknown, married, siblings, spouses) = tree_view.read_with(&cx, |view, _| {
        let p = view.pedigree().unwrap();
        let unknown =
            (1..p.boxes.len()).find(|&i| p.boxes[i].is_none() && p.boxes[(i - 1) / 2].is_some());
        let married = (0..p.boxes.len() / 2).find(|&i| {
            p.boxes[i]
                .as_ref()
                .is_some_and(|b| b.parents_marriage.is_some())
        });
        (unknown, married, p.siblings.len(), p.spouses.len())
    });
    assert!(
        siblings > 0 && spouses > 0,
        "the home person has siblings and a spouse"
    );
    assert!(unknown.is_some() && married.is_some());
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        let at = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("{id}"))
            .center();
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    };
    // Gramps' defaults: marriage data and unknown people shown, the standard style.
    if let Some(i) = married {
        assert!(cx.debug_bounds(format!("marriage-{i}").leak()).is_some());
    }
    if let Some(i) = unknown {
        assert!(cx.debug_bounds(format!("unknown-{i}").leak()).is_some());
    }
    assert!(cx.debug_bounds("tree-sibling-0").is_none());
    assert!(cx.debug_bounds("tree-spouse-0").is_none());

    click(&mut cx, "tree-settings");
    assert!(cx.debug_bounds("tree-settings-panel").is_some());
    click(&mut cx, "tree-style-extended");
    assert!(tree_view.read_with(&cx, |view, _| view.settings().extended));
    if siblings > 0 {
        assert!(cx.debug_bounds("tree-sibling-0").is_some());
    }
    if spouses > 0 {
        assert!(cx.debug_bounds("tree-spouse-0").is_some());
    }
    click(&mut cx, "tree-opt-marriage");
    click(&mut cx, "tree-opt-unknown");
    let settings = tree_view.read_with(&cx, |view, _| view.settings());
    assert!(!settings.show_marriage && !settings.show_unknown);
    if let Some(i) = married {
        assert!(cx.debug_bounds(format!("marriage-{i}").leak()).is_none());
    }
    if let Some(i) = unknown {
        assert!(cx.debug_bounds(format!("unknown-{i}").leak()).is_none());
    }
    click(&mut cx, "tree-style-standard");
    assert!(cx.debug_bounds("tree-sibling-0").is_none());
    click(&mut cx, "tree-settings");
    assert!(cx.debug_bounds("tree-settings-panel").is_none());
}

/// "+ Document" of the sheet: the files become media of the person's gallery, in one undoable transaction.
#[gpui::test]
async fn the_sheet_adds_documents(cx: &mut TestAppContext) {
    use saga_model::mediabase::MediaBase;
    // The file is copied into the media folder of the tree, which is not to be the user's here.
    let media = TempDir::new("overlay-sheet-media");
    let base = media.0.to_string_lossy().into_owned();
    let (workspace, mut cx, dir, home) =
        open_edited(cx, "overlay-sheet-add-media", None, |db, _| {
            db.set_mediapath(Some(&base))
        })
        .await;
    cx.run_until_parked();
    assert!(cx.debug_bounds("sheet-add-media").is_some());
    let file = dir.file("register.txt");
    std::fs::write(&file, "a page of the register").unwrap();
    let (before, media_before) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        (
            db.get_person_from_handle(&home)
                .unwrap()
                .get_media_list()
                .len(),
            db.get_number_of_media(),
        )
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.add_person_files(&home, std::slice::from_ref(&file), window, cx)
    });
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_handle(&home).unwrap();
        assert_eq!(person.get_media_list().len(), before + 1);
        assert_eq!(db.get_number_of_media(), media_before + 1);
        assert_eq!(ws.sheet().unwrap().media.len(), before + 1);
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

/// "+ Tag" on the sheet and on the page of a union: the form sets a new tag, then the same tag of the tree on the family, takes one off by its cross and closes; each change is one transaction that Undo names.
#[gpui::test]
async fn tags_from_the_sheet_and_the_union(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-tags").await;
    cx.run_until_parked();
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        let point = cx.debug_bounds(id).expect(id).center();
        cx.simulate_click(point, Modifiers::none());
        cx.run_until_parked();
    };
    let tags = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            let person = db.get_person_from_handle(&home).unwrap();
            (person.tag_list.len(), db.get_number_of_tags())
        })
    };
    let (mine, known) = tags(&mut cx);
    assert!(cx.debug_bounds("tag-form").is_none());
    click(&mut cx, "sheet-add-tag");
    assert!(cx.debug_bounds("tag-form").is_some());
    assert!(cx.debug_bounds("sheet-add-tag").is_none());

    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tag("To check", window, cx));
    cx.run_until_parked();
    assert_eq!(tags(&mut cx), (mine + 1, known + 1));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(
            ws.undo_labels().0.as_deref(),
            Some("Undo Add the tag “To check”")
        );
    });
    // The form stays open for another tag, and the sheet shows the new one.
    assert!(cx.debug_bounds("tag-form").is_some());
    let last: &'static str = Box::leak(format!("sheet-tag-{mine}").into_boxed_str());
    assert!(cx.debug_bounds(last).is_some());

    // So does the bar at the top of the page, once the name is out of sight.
    let scroll_to = |cx: &mut VisualTestContext, y: f32| {
        workspace.update(cx, |ws, cx| {
            ws.sheet_scroll
                .set_offset(gpui::point(gpui::px(0.), gpui::px(-y)));
            cx.notify();
        });
        cx.run_until_parked();
    };
    let pinned: &'static str = Box::leak(format!("pinned-tag-{mine}").into_boxed_str());
    scroll_to(&mut cx, 600.);
    assert!(cx.debug_bounds(pinned).is_some());
    scroll_to(&mut cx, 0.);
    assert!(cx.debug_bounds(pinned).is_none());

    // The cross of the tag takes it off the person; the tree keeps it.
    let off: &'static str = Box::leak(format!("tag-form-off-{mine}").into_boxed_str());
    click(&mut cx, off);
    assert_eq!(tags(&mut cx), (mine, known + 1));
    assert!(cx.debug_bounds(last).is_none());
    click(&mut cx, "tag-form-close");
    assert!(cx.debug_bounds("tag-form").is_none());
    assert!(cx.debug_bounds("sheet-add-tag").is_some());

    // The page of a union: the tag of the tree, typed otherwise, is set and not made again.
    let family = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.get_person_from_handle(&home)
            .unwrap()
            .get_family_handle_list()[0]
            .clone()
    });
    let had = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.get_family_from_handle(&family).unwrap().tag_list.len()
    });
    workspace.update(&mut cx, |ws, cx| ws.show_family(&family, cx));
    cx.run_until_parked();
    click(&mut cx, "family-add-tag");
    assert!(cx.debug_bounds("tag-form").is_some());
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tag("to check", window, cx));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_number_of_tags(), known + 1);
        assert_eq!(
            db.get_family_from_handle(&family).unwrap().tag_list.len(),
            had + 1
        );
    });
    let shown: &'static str = Box::leak(format!("family-tag-{had}").into_boxed_str());
    assert!(cx.debug_bounds(shown).is_some());
}

/// The search of the tree's toolbar: a person on show is marked with their line to the centre and previewed, another one becomes the centre, from the keyboard as from a click.
#[gpui::test]
async fn the_tree_finds_a_person(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "overlay-tree-find").await;
    workspace.update(&mut cx, |ws, cx| {
        ws.set_section(Section::Tree, cx);
        ws.index_now(cx);
    });
    cx.run_until_parked();
    let tree_view = workspace.read_with(&cx, |ws, _| ws.tree_view().clone());
    let (index, card) = tree_view.read_with(&cx, |view, _| {
        let boxes = &view.pedigree().unwrap().boxes;
        let index = (3..7).find(|&i| boxes[i].is_some()).expect("a grandparent");
        (index, boxes[index].as_ref().unwrap().card.clone())
    });
    tree_view.update_in(&mut cx, |view, window, cx| {
        view.set_query(&card.name.to_uppercase(), window, cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("tree-found").is_some());
    tree_view.read_with(&cx, |view, _| {
        let first = &view.found()[0];
        assert_eq!((first.slot, &first.handle), (Some(index), &card.handle));
        assert!(first.detail.contains("grand"), "{}", first.detail);
    });
    click(&mut cx, "tree-found-0");
    assert!(cx.debug_bounds("tree-found").is_none());
    assert!(cx.debug_bounds("tree-halo").is_some());
    tree_view.read_with(&cx, |view, _| {
        assert_eq!(view.marked(), Some(card.handle.as_str()));
        assert_eq!(view.preview().unwrap().card.handle, card.handle);
    });
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.selected(), Some(home.as_str())));

    // Someone the tree does not show: the second row, reached with the arrow, once the first is not enough.
    tree_view.update_in(&mut cx, |view, window, cx| {
        view.set_query("smith", window, cx)
    });
    cx.run_until_parked();
    let (row, handle) = tree_view.read_with(&cx, |view, _| {
        let found = view.found();
        let row = found.iter().position(|f| f.slot.is_none()).expect("others");
        assert!(found[..row].iter().all(|f| f.slot.is_some()));
        assert!(found[row..].iter().all(|f| f.slot.is_none()));
        (row, found[row].handle.clone())
    });
    let field = cx.debug_bounds("tree-search").unwrap().center();
    cx.simulate_click(field, Modifiers::none());
    cx.run_until_parked();
    for _ in 0..row {
        cx.simulate_keystrokes("down");
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(handle.as_str()))
    });
    tree_view.read_with(&cx, |view, _| {
        assert!(!view.finding());
        assert_eq!(view.marked(), None);
    });

    // Escape empties the field; nothing found says so.
    tree_view.update_in(&mut cx, |view, window, cx| {
        view.set_query("zzzz", window, cx)
    });
    cx.run_until_parked();
    assert!(tree_view.read_with(&cx, |view, _| view.finding() && view.found().is_empty()));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!tree_view.read_with(&cx, |view, _| view.finding()));
}

/// "Vertical" puts the ancestors above the person and their children under them; the whole tree is in sight after each change of direction.
#[gpui::test]
async fn the_tree_stands_upright(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "overlay-tree-vertical").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    let tree_view = workspace.read_with(&cx, |ws, _| ws.tree_view().clone());
    // Three generations are read on any window.
    tree_view.update(&mut cx, |_, cx| cx.emit(TreeEvent::Generations(3)));
    cx.run_until_parked();
    let boxes = tree_view.read_with(&cx, |view, _| {
        let boxes = &view.pedigree().unwrap().boxes;
        (0..boxes.len())
            .filter(|&i| boxes[i].is_some())
            .collect::<Vec<_>>()
    });
    assert!(boxes.contains(&1) && boxes.contains(&2));
    let in_sight = |cx: &mut VisualTestContext| {
        let surface = cx.debug_bounds("tree-surface").unwrap();
        for i in &boxes {
            let at = cx.debug_bounds(format!("box-{i}").leak()).unwrap();
            assert!(
                surface.contains(&at.origin) && surface.contains(&at.bottom_right()),
                "box {i}: {at:?} in {surface:?}"
            );
        }
    };
    in_sight(&mut cx);
    let (root, father) = (
        cx.debug_bounds("box-0").unwrap(),
        cx.debug_bounds("box-1").unwrap(),
    );
    assert!(father.left() > root.right());

    click(&mut cx, "tree-settings");
    click(&mut cx, "tree-vertical");
    in_sight(&mut cx);
    let (root, father, mother) = (
        cx.debug_bounds("box-0").unwrap(),
        cx.debug_bounds("box-1").unwrap(),
        cx.debug_bounds("box-2").unwrap(),
    );
    assert!(father.bottom() < root.top() && mother.bottom() < root.top());
    assert!(father.right() < mother.left());
    let child = cx.debug_bounds("tree-child-0").expect("a child");
    assert!(child.top() > root.bottom());
    click(&mut cx, "tree-style-extended");
    let (sibling, spouse) = (
        cx.debug_bounds("tree-sibling-0").unwrap(),
        cx.debug_bounds("tree-spouse-0").unwrap(),
    );
    let root = cx.debug_bounds("box-0").unwrap();
    assert!(sibling.right() < root.left() && spouse.left() > root.right());

    // Moved away, then the whole tree again.
    tree_view.update(&mut cx, |view, cx| {
        for _ in 0..5 {
            view.zoom_by(1.2, cx);
        }
        view.reset_view(cx);
    });
    cx.run_until_parked();
    in_sight(&mut cx);
}

/// A pinch, or Ctrl and Cmd with the mouse's wheel, zooms the tree and the wheel about the pointer, within the limits of the zoom; two fingers sliding still move the view.
#[gpui::test]
async fn the_tree_zooms_where_the_fingers_are(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "overlay-tree-pinch").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    let tree_view = workspace.read_with(&cx, |ws, _| ws.tree_view().clone());
    let zoom = |cx: &VisualTestContext| tree_view.read_with(cx, |view, _| view.zoom());
    for (mode, mark) in [("tree-mode-tree", "box-1"), ("tree-mode-wheel", "wedge-1")] {
        click(&mut cx, mode);
        tree_view.update(&mut cx, |view, cx| view.reset_view(cx));
        cx.run_until_parked();
        let pointer = cx.debug_bounds(mark).unwrap().center();
        let pinch = |cx: &mut VisualTestContext, delta: f32| {
            cx.simulate_event(PinchEvent {
                position: pointer,
                delta,
                modifiers: Modifiers::default(),
                phase: TouchPhase::Moved,
            });
            cx.run_until_parked();
        };
        let scroll = |cx: &mut VisualTestContext, x: f32, y: f32, platform: bool| {
            cx.simulate_event(ScrollEvent {
                position: pointer,
                delta: ScrollDelta::Pixels(point(px(x), px(y))),
                modifiers: Modifiers {
                    platform,
                    ..Modifiers::default()
                },
                ..ScrollEvent::default()
            });
            cx.run_until_parked();
        };
        // The person under the pointer has not moved.
        let still = |cx: &mut VisualTestContext| {
            let off = cx.debug_bounds(mark).unwrap().center() - pointer;
            assert!(
                off.x.abs() < px(1.) && off.y.abs() < px(1.),
                "{mark}: {off:?}"
            );
        };

        let before = zoom(&cx);
        pinch(&mut cx, 0.2);
        assert!((zoom(&cx) / before - 1.2).abs() < 1e-3);
        still(&mut cx);
        pinch(&mut cx, -0.1);
        assert!((zoom(&cx) / before - 1.08).abs() < 1e-3);
        still(&mut cx);
        let pinched = zoom(&cx);
        scroll(&mut cx, 0., 10., true);
        assert!(zoom(&cx) > pinched);
        still(&mut cx);

        for _ in 0..8 {
            pinch(&mut cx, 0.5);
        }
        assert_eq!(zoom(&cx), MAX_ZOOM);
        still(&mut cx);
        for _ in 0..8 {
            pinch(&mut cx, -0.5);
        }
        assert_eq!(zoom(&cx), MIN_ZOOM);
        still(&mut cx);

        // Without a key, the same zoom, elsewhere.
        scroll(&mut cx, 30., -20., false);
        assert_eq!(zoom(&cx), MIN_ZOOM);
        let off = cx.debug_bounds(mark).unwrap().center() - pointer;
        assert!(
            (off.x - px(30.)).abs() < px(1.) && (off.y + px(20.)).abs() < px(1.),
            "{mark}: {off:?}"
        );
    }
}

/// The wheel: a click on a wedge previews its person, a double click centres on them, a right click opens the menu, and Print opens the fan chart with the same shape.
#[gpui::test]
async fn the_wheel_answers_as_the_tree(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "overlay-wheel").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    let tree_view = workspace.read_with(&cx, |ws, _| ws.tree_view().clone());
    click(&mut cx, "tree-mode-wheel");
    assert!(cx.debug_bounds("box-0").is_none());
    assert!(tree_view.read_with(&cx, |view, _| view.has_wheel_picture()));
    let at = |cx: &mut VisualTestContext, i: usize| {
        cx.debug_bounds(format!("wedge-{i}").leak())
            .unwrap_or_else(|| panic!("wedge {i}"))
            .center()
    };
    let person = |cx: &VisualTestContext, i: usize| {
        tree_view.read_with(cx, |view, _| {
            view.pedigree().unwrap().boxes[i]
                .as_ref()
                .map(|b| b.card.handle.clone())
        })
    };
    let father = person(&cx, 1).unwrap();
    let point = at(&mut cx, 1);
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
    tree_view.read_with(&cx, |view, _| {
        assert_eq!(view.preview().unwrap().card.handle, father)
    });

    // The full circle, from the settings: every wedge answers for its person.
    click(&mut cx, "tree-settings");
    click(&mut cx, "wheel-full");
    click(&mut cx, "wheel-genders");
    click(&mut cx, "tree-settings");
    tree_view.read_with(&cx, |view, _| {
        let settings = view.settings();
        assert!(settings.wheel && settings.full_circle);
        let wheel = view.wheel().unwrap();
        for &i in wheel.slots() {
            let (x, y) = wheel.middle_of(i).unwrap();
            assert_eq!(wheel.slot_at(x, y), Some(i));
        }
        let (x, y, _) = wheel.outside_of(0, 10_000.).unwrap();
        assert_eq!(wheel.slot_at(x, y), None);
    });
    let mother = person(&cx, 2).unwrap();
    let point = at(&mut cx, 2);
    cx.simulate_mouse_down(point, gpui::MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    tree_view.read_with(&cx, |view, _| {
        assert_eq!(view.menu().unwrap().handle, mother)
    });
    click(&mut cx, "menu-centre");
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(mother.as_str()))
    });

    click(&mut cx, "tree-print");
    workspace.read_with(&cx, |ws, cx| {
        assert_eq!(ws.section(), Section::Reports);
        let reports = ws.reports_view().read(cx);
        assert_eq!(reports.screen, Some("fan_chart"));
        let circle = reports.form.as_ref().unwrap().option("circle").unwrap();
        assert_eq!(circle.get_value().as_int(), Some(0));
    });
}
