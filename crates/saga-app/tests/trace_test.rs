//! "Import a trace" (`saga_app::tools::view::trace_screen`), a Saga addition: reading a trace writes nothing, the user says who the people are, and Add is one change that Undo takes back. The trace and the tree are of an invented family (`crates/saga-calc/tests/data/geneanet.tar` and `geneanet.ged`).

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::TempDir;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::tools::model::ToolId;
use saga_app::tools::model::trace::{Fact, facts};
use saga_app::tools::steps::ToolRequest;
use saga_app::tools::view::ToolsView;
use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_usecases::exchange;
use saga_usecases::trace::{Card, Fate, Said, Trace, Who};

const JEAN: usize = 0;
const ZOE: usize = 2;
const ULYSSE: usize = 3;

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../saga-calc/tests/data")
        .join(name)
}

fn tree(dir: &TempDir) -> PathBuf {
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    exchange::import_into_tree(&path, &data("geneanet.ged"), Box::new(NoUser)).unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    // The window shows Léa: Jean's portrait is on the web, which a test does not ask.
    let lea = db.get_from_saga_id::<saga_model::person::Person>("I0003");
    let lea = lea.unwrap().unwrap().handle.unwrap();
    db.set_default_person_handle(Some(&lea));
    db.close().unwrap();
    path
}

/// The window with the tool open.
async fn open(cx: &mut TestAppContext, dir: &TempDir) -> (Entity<Workspace>, VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let path = tree(dir);
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    // High enough for all the cards.
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(2600.)));
    let workspace = window.root(&mut cx).unwrap();
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    click(&mut cx, "rail-Tools");
    click(&mut cx, "tool-Trace");
    (workspace, cx)
}

fn tools(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<ToolsView> {
    workspace.read_with(cx, |ws, _| ws.tools_view().clone())
}

/// Let the steps asked run: each starts a moment later, so that the window says it first.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
    }
}

fn click(cx: &mut VisualTestContext, name: &'static str) {
    let bounds = cx.debug_bounds(name).unwrap_or_else(|| panic!("{name}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    settle(cx);
}

fn read(workspace: &Entity<Workspace>, cx: &mut VisualTestContext, file: &str) {
    tools(workspace, cx).update(cx, |v, cx| {
        v.request(vec![ToolRequest::TraceRead(data(file))], cx)
    });
    settle(cx);
}

fn card(workspace: &Entity<Workspace>, cx: &VisualTestContext, seen: usize) -> Card {
    tools(workspace, cx).read_with(cx, |v, _| {
        let model = v.trace.model.as_ref().unwrap();
        model.plan.card(seen).unwrap().clone()
    })
}

#[gpui::test]
async fn a_trace_is_added_once_the_user_says_who_is_who(cx: &mut TestAppContext) {
    let dir = TempDir::new("app-trace");
    let (workspace, mut cx) = open(cx, &dir).await;
    let counts = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            (db.get_number_of_people(), db.get_number_of_media())
        })
    };
    let before = counts(&cx);

    // Another file is refused, with words.
    read(&workspace, &mut cx, "geneanet.ged");
    tools(&workspace, &cx).read_with(&cx, |v, _| {
        assert!(v.trace.model.is_none());
        assert!(v.errors[&ToolId::Trace].contains("not a trace"));
    });

    read(&workspace, &mut cx, "geneanet.tar");
    assert_eq!(counts(&cx), before);
    let order = tools(&workspace, &cx).read_with(&cx, |v, _| {
        assert!(v.errors.is_empty());
        let model = v.trace.model.as_ref().unwrap();
        let cards = model.cards().into_iter();
        cards
            .map(|c| (c.seen, model.is_open(c)))
            .collect::<Vec<_>>()
    });
    // Those to answer for come first, with their question.
    assert_eq!(order, [(ZOE, true), (ULYSSE, true), (0, false), (1, false)]);

    // Nobody looks like Ulysse: he is created. Of the two Zoé, the user picks the second.
    click(&mut cx, "trace-create-all");
    assert!(matches!(
        card(&workspace, &cx, ULYSSE).does,
        Fate::Create { .. }
    ));
    click(&mut cx, "trace-pick-2");
    click(&mut cx, "trace-record-1");
    let zoe = card(&workspace, &cx, ZOE);
    assert!(matches!(&zoe.does, Fate::Enrich(p) if p.saga_id == "I0006"));
    // The group photo is left out of Jean's.
    click(&mut cx, "trace-image-0-3");

    click(&mut cx, "trace-add");
    let (people, media) = counts(&cx);
    // Two records, the group photo by Léa, Zoé's and Ulysse's; Jean's portrait took the place of the one on the web.
    assert_eq!((people - before.0, media - before.1), (1, 5));
    tools(&workspace, &cx).read_with(&cx, |v, _| {
        assert!(v.errors.is_empty());
        let (title, _) = &v.messages[&ToolId::Trace];
        assert_eq!(title, "Added: 1 new person and 7 pictures");
        let model = v.trace.model.as_ref().unwrap();
        assert!(!model.stale);
        assert_eq!(model.plan.waiting().count(), 0);
        // What was left out stays so.
        assert_eq!(model.totals(), Default::default());
    });

    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    settle(&mut cx);
    assert_eq!(counts(&cx), before);
    // Ulysse is nobody of the tree again: the question comes back.
    assert_eq!(card(&workspace, &cx, ULYSSE).does, Fate::Ask);
    assert!(cx.debug_bounds("trace-new-3").is_some());
}

#[gpui::test]
async fn someone_recognised_can_be_said_to_be_another(cx: &mut TestAppContext) {
    let dir = TempDir::new("app-trace-change");
    let (workspace, mut cx) = open(cx, &dir).await;
    read(&workspace, &mut cx, "geneanet.tar");
    assert!(cx.debug_bounds("trace-new-0").is_none());
    click(&mut cx, "trace-change-0");
    click(&mut cx, "trace-new-0");
    assert!(matches!(
        card(&workspace, &cx, JEAN).does,
        Fate::Create { .. }
    ));
    // He is still offered the one who looks like him, for the user to change their mind.
    assert_eq!(card(&workspace, &cx, JEAN).proposed[0].saga_id, "I0001");

    // A search by name and year.
    click(&mut cx, "trace-pick-0");
    let filter = tools(&workspace, &cx).read_with(&cx, |v, _| v.trace.filter.clone());
    filter.update_in(&mut cx, |state, window, cx| {
        state.set_value("durand 1920", window, cx)
    });
    settle(&mut cx);
    assert!(cx.debug_bounds("trace-record-1").is_none());
    click(&mut cx, "trace-record-0");
    let jean = card(&workspace, &cx, JEAN);
    assert!(matches!(&jean.does, Fate::Enrich(p) if p.saga_id == "I0002"));
}

/// The date and the place of an event are one line, and its box is for both.
#[test]
fn the_date_and_the_place_of_an_event_go_together() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("app-trace-facts");
    let db = DbGeneric::load(&tree(&dir), true).unwrap();
    let trace = Trace::read(std::fs::read(data("geneanet.tar")).unwrap()).unwrap();
    let mut said = Said::default();
    said.set(JEAN, Who::New);
    let plan = trace.plan(&db, &said);
    let Fate::Create { facts: rows, .. } = &plan.card(JEAN).unwrap().does else {
        panic!("Jean is to be created");
    };
    let facts = facts(rows);
    let texts: Vec<&str> = facts.iter().map(|f| f.text.as_str()).collect();
    let birth: &Fact = facts.iter().find(|f| f.text.starts_with("Birth:")).unwrap();
    assert!(birth.text.contains("1872") && birth.text.contains("Vertou"));
    assert_eq!(birth.rows.len(), 2, "{texts:?}");
    assert!(texts.contains(&"Occupation: Cultivateur"), "{texts:?}");
}
