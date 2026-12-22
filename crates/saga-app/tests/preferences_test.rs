//! The Preferences window (D9, `saga_app::preferences`), headless: it opens from Saga > Preferences… and its shortcut, and its settings change what Saga does. The preferences are process-wide, as Gramps' `config`: each test puts back what it changed.
// Each GPUI test runs on its own thread with a single-threaded executor: the lock that keeps the tests apart is held across its awaits on purpose.
#![allow(clippy::await_holding_lock)]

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
    let _global = one_at_a_time();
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
    let _global = one_at_a_time();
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
    let _global = one_at_a_time();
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
    let _global = one_at_a_time();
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
    let _global = one_at_a_time();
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

/// Type `text` in place of what `field` holds.
fn retype(
    cx: &mut VisualTestContext,
    field: &gpui::Entity<gpui_component::input::InputState>,
    text: &str,
) {
    field.update_in(cx, |state, window, cx| state.focus(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

/// The preferences are process-wide: the tests that change them run one at a time.
static GLOBAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    GLOBAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Data > Name format > Edit…: Add makes a custom format the tree keeps; its text, typed with the keywords of the interface, becomes its format; a format that exists already is refused; Remove makes it inactive (`cb_del_fmt_str`).
#[gpui::test]
async fn the_name_format_editor(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-names");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    click(&mut cx, "pref-name-edit");
    // example.gramps has one custom format.
    let stored = |cx: &mut VisualTestContext| {
        ws.read_with(cx, |ws, _| ws.tree().unwrap().db.name_formats.clone())
    };
    assert_eq!(stored(&mut cx).len(), 1);
    click(&mut cx, "pref-name-add");
    let formats = stored(&mut cx);
    assert_eq!(formats.len(), 2, "{formats:?}");
    let new = formats
        .iter()
        .position(|f| f[2] == preferences::NEW_NAME_FORMAT)
        .expect("the new format");
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    let (row, field) = prefs.read_with(&cx, |p, _| {
        let rows = p.name_editor.as_ref().unwrap();
        (rows.len() - 1, rows.last().unwrap().text.clone())
    });
    // The keywords are stored as Gramps' `KEYWORDS` write them, in lower case.
    retype(&mut cx, &field, "Given SURNAME");
    assert_eq!(stored(&mut cx)[new][2], "given SURNAME");
    // The name of the tree's other custom format: refused.
    retype(&mut cx, &field, "SURNAME, Given (Common)");
    let error = prefs.read_with(&cx, |p, _| {
        p.name_editor.as_ref().unwrap()[row].error.clone()
    });
    assert_eq!(error.as_deref(), Some("This format exists already."));
    assert_eq!(stored(&mut cx)[new][2], "given SURNAME");
    let remove = format!("pref-name-remove-{row}");
    click(&mut cx, Box::leak(remove.into_boxed_str()));
    let formats = stored(&mut cx);
    assert_eq!(formats[new][3], false, "inactive: {formats:?}");
    preferences::load_name_formats(&[]);
}

/// Data > Place format > Edit…: Add makes a format "New"; levels that cannot be read are not taken (`_validate`); Remove takes it away; the first format cannot be changed.
#[gpui::test]
async fn the_place_format_editor(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-places");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    click(&mut cx, "pref-place-edit");
    assert!(
        cx.debug_bounds("pref-place-remove").is_none(),
        "the first format stays"
    );
    let count = || saga_calc::display_place::displayer().get_formats().len();
    let before = count();
    // The editor is under the fold of the panel: its buttons are pressed through the window's methods.
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    prefs.update_in(&mut cx, |p, window, cx| p.add_place_format(window, cx));
    cx.run_until_parked();
    assert_eq!(count(), before + 1);
    let levels = prefs.read_with(&cx, |p, _| p.place_editor.as_ref().unwrap().levels.clone());
    retype(&mut cx, &levels, "a:b");
    let last = || {
        saga_calc::display_place::displayer()
            .get_formats()
            .last()
            .unwrap()
            .clone()
    };
    assert_eq!(last().levels, ":");
    assert!(prefs.read_with(&cx, |p, _| p.place_editor.as_ref().unwrap().error));
    retype(&mut cx, &levels, "0:2");
    assert_eq!(last().levels, "0:2");
    prefs.update(&mut cx, |p, cx| p.set_place_reverse(true, cx));
    assert!(last().reverse);
    prefs.update_in(&mut cx, |p, window, cx| p.remove_place_format(window, cx));
    cx.run_until_parked();
    assert_eq!(count(), before);
}

#[test]
fn levels_are_validated() {
    assert!(preferences::levels_valid(":"));
    assert!(preferences::levels_valid("0:2,p:-1"));
    assert!(!preferences::levels_valid("1:2:3"));
    assert!(!preferences::levels_valid("x"));
}
