//! The Preferences window (D9, `saga_app::preferences`), headless: it opens from Saga > Preferences… and its shortcut, and its settings change what Saga does. The preferences are process-wide, as Gramps' `config`: each test puts back what it changed.

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};
use saga_app::app::{self, OpenPreferences, SagaApp};
use saga_app::preferences::{self, Panel};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_db::dbconst::ObjKey;

/// The main window on example.gramps, with the application's actions.
async fn main_window(cx: &mut TestAppContext, dir: &TempDir) -> VisualTestContext {
    cx.update(|cx| {
        saga_app::i18n::init_language("en_US");
        app::init(cx);
    });
    let path = example_saga(&dir.file("example.saga"));
    let start = (path.clone(), session::read_tree(&path, false));
    let task = cx.update(|cx| app::open_main_window(Some(start), cx));
    let window = task.await.unwrap();
    cx.run_until_parked();
    VisualTestContext::from_window(window.into(), cx)
}

fn workspace(cx: &mut VisualTestContext) -> gpui::Entity<Workspace> {
    cx.update(|_, cx| {
        cx.global::<SagaApp>()
            .workspace
            .clone()
            .unwrap()
            .upgrade()
            .unwrap()
    })
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

/// ⌘, opens the window on Data; Close closes it.
#[gpui::test]
async fn the_preferences_open_and_close(cx: &mut TestAppContext) {
    let dir = TempDir::new("prefs-open");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    cx.dispatch_action(OpenPreferences);
    cx.run_until_parked();
    let panel = ws.read_with(&cx, |ws, cx| ws.preferences().map(|p| p.read(cx).panel));
    assert_eq!(panel, Some(Panel::Data));
    for panel in Panel::ALL {
        let selector = format!("pref-panel-{}", panel.key());
        let bounds = cx
            .debug_bounds(Box::leak(selector.into_boxed_str()))
            .expect("the panel");
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
        let shown = ws.read_with(&cx, |ws, cx| ws.preferences().unwrap().read(cx).panel);
        assert_eq!(shown, panel);
    }
    click(&mut cx, "preferences-close");
    assert!(ws.read_with(&cx, |ws, _| ws.preferences().is_none()));
}

/// Family Tree > Home person > Change…: the person chosen becomes the home person.
#[gpui::test]
async fn the_preferences_change_the_home_person(cx: &mut TestAppContext) {
    let dir = TempDir::new("prefs-home");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    click(&mut cx, "pref-panel-tree");
    click(&mut cx, "pref-home-change");
    let (prefs, other) = ws.read_with(&cx, |ws, cx| {
        let prefs = ws.preferences().unwrap().clone();
        let home = ws.tree().unwrap().db.get_default_handle().unwrap();
        let other = prefs
            .read(cx)
            .tree
            .as_ref()
            .unwrap()
            .people
            .iter()
            .find(|(h, name)| *h != home && name.contains("Garner"))
            .cloned()
            .unwrap();
        (prefs, other)
    });
    let query = prefs.read_with(&cx, |p, _| p.home_query.clone().unwrap());
    query.update_in(&mut cx, |state, window, cx| {
        state.set_value(other.1.clone(), window, cx)
    });
    cx.run_until_parked();
    click(&mut cx, "pref-home-choice-0");
    let home = ws.read_with(&cx, |ws, _| ws.tree().unwrap().db.get_default_handle());
    assert_eq!(home, Some(other.0.clone()));
    let shown = prefs.read_with(&cx, |p, _| p.tree.as_ref().unwrap().home.clone());
    assert_eq!(shown.map(|(h, _)| h), Some(other.0));
}

/// Data > Date format: the dates are written in the format chosen at once.
#[gpui::test]
async fn the_preferences_change_the_date_format(cx: &mut TestAppContext) {
    let dir = TempDir::new("prefs-date");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    let date = saga_date::date::Date::from_ymd(1867, 4, 22);
    click(&mut cx, "pref-date-format-0");
    assert_eq!(saga_date::datehandler::display(&date), "1867-04-22");
    click(&mut cx, "pref-date-format-2");
    let after = saga_date::datehandler::display(&date);
    assert_ne!(after, "1867-04-22");
    // Put back the format of the other tests.
    click(&mut cx, "pref-date-format-0");
}

/// ID Formats: the open tree takes the new format at once (`update_gendb`).
#[gpui::test]
async fn the_preferences_change_the_id_formats(cx: &mut TestAppContext) {
    let dir = TempDir::new("prefs-ids");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    click(&mut cx, "pref-panel-ids");
    let field = ws.read_with(&cx, |ws, cx| {
        ws.preferences()
            .unwrap()
            .read(cx)
            .field("preferences.iprefix")
            .unwrap()
            .clone()
    });
    field.update_in(&mut cx, |state, window, cx| state.focus(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("P%05d");
    cx.run_until_parked();
    let prefix = ws.read_with(&cx, |ws, _| {
        ws.tree().unwrap().db.id_prefix(ObjKey::Person).to_owned()
    });
    assert_eq!(prefix, "P%05d");
    preferences::set("preferences.iprefix", "I%04d");
}

/// Close the window with nothing open: no tree, the Family Tree panel says so.
#[gpui::test]
async fn the_family_tree_panel_without_a_tree(cx: &mut TestAppContext) {
    cx.update(|cx| {
        saga_app::i18n::init_language("en_US");
        gpui_component::init(cx);
    });
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let ws = window.root(&mut cx).unwrap();
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    click(&mut cx, "pref-panel-tree");
    assert!(cx.debug_bounds("pref-home").is_none());
}
