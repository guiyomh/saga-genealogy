//! The Preferences window (D9, `saga_app::preferences`), headless: it opens from Saga > Preferences… and its shortcut, and its settings change what Saga does. The preferences are process-wide, as Gramps' `config`: each test puts back what it changed.
// Each GPUI test runs on its own thread with a single-threaded executor: the lock that keeps the tests apart is held across its awaits on purpose.
#![allow(clippy::await_holding_lock)]

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};
use saga_app::preferences::formats::{languages, levels_valid};
use saga_app::preferences::panels::{NEW_NAME_FORMAT, Page, Panel, SYMBOLS, WARNINGS};
use saga_app::session;
use saga_app::settings::{
    autobackup_interval, backup_path, clear_name_formats, scheme_color, set, set_scheme_color,
};
use saga_app::shell::Workspace;
use saga_app::shell::menus::{OpenPreferences, SagaApp};
use saga_app::start::app::{self};
use saga_db::dbconst::ObjKey;
use saga_model::person::Gender;

/// The main window on example.gramps, with the application's actions.
async fn main_window(cx: &mut TestAppContext, dir: &TempDir) -> VisualTestContext {
    cx.update(|cx| {
        saga_app::i18n::init_language("en_US");
        app::init(cx);
    });
    let path = dir.0.join("example.saga");
    if !path.exists() {
        example_saga(&dir.file("example.saga"));
    }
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
    let page = ws.read_with(&cx, |ws, cx| ws.preferences().map(|p| p.read(cx).page()));
    assert_eq!(page, Some(Page::General));
    // Six pages; each shows its panels one under the other, and every panel is on one page.
    let mut seen = Vec::new();
    for page in Page::ALL {
        let selector = format!("pref-page-{}", page.key());
        let bounds = cx
            .debug_bounds(Box::leak(selector.into_boxed_str()))
            .expect("the page");
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
        let shown = ws.read_with(&cx, |ws, cx| ws.preferences().unwrap().read(cx).page());
        assert_eq!(shown, page);
        for panel in page.panels() {
            let selector = format!("pref-panel-{}", panel.key());
            assert!(
                cx.debug_bounds(Box::leak(selector.into_boxed_str()))
                    .is_some(),
                "{panel:?}"
            );
            assert_eq!(panel.page(), page);
            seen.push(*panel);
        }
    }
    assert_eq!(seen.len(), Panel::ALL.len());
    assert!(Panel::ALL.iter().all(|panel| seen.contains(panel)));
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
    click(&mut cx, "pref-page-tree");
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
    click(&mut cx, "pref-page-display");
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
    // The ID formats are a part of the page of the tree: the page scrolls to them.
    click(&mut cx, "pref-page-tree");
    ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone())
        .update(&mut cx, |p, cx| p.set_panel(Panel::IdFormats, cx));
    cx.run_until_parked();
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
    cx.simulate_keystrokes(SELECT_ALL);
    cx.simulate_input("P%05d");
    cx.run_until_parked();
    let prefix = ws.read_with(&cx, |ws, _| {
        ws.tree().unwrap().db.id_prefix(ObjKey::Person).to_owned()
    });
    assert_eq!(prefix, "P%05d");
    set("preferences.iprefix", "I%04d");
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
    click(&mut cx, "pref-page-tree");
    assert!(cx.debug_bounds("pref-home").is_none());
}

/// The shortcut that selects a field's text: ⌘A on macOS, Ctrl+A elsewhere.
const SELECT_ALL: &str = if cfg!(target_os = "macos") {
    "cmd-a"
} else {
    "ctrl-a"
};

/// Type `text` in place of what `field` holds.
fn retype(
    cx: &mut VisualTestContext,
    field: &gpui::Entity<gpui_component::input::InputState>,
    text: &str,
) {
    field.update_in(cx, |state, window, cx| state.focus(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(SELECT_ALL);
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
    click(&mut cx, "pref-page-display");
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
        .position(|f| f[2] == NEW_NAME_FORMAT)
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
    clear_name_formats();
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
    click(&mut cx, "pref-page-display");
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
    assert!(levels_valid(":"));
    assert!(levels_valid("0:2,p:-1"));
    assert!(!levels_valid("1:2:3"));
    assert!(!levels_valid("x"));
}

fn get(key: &str) -> saga_calc::pyvalue::PyValue {
    saga_calc::config::config().get(key).unwrap()
}

fn put(key: &str, value: saga_calc::pyvalue::PyValue) {
    saga_calc::config::config().set(key, value).unwrap();
}

/// Open the window on `panel`.
fn open_panel(cx: &mut VisualTestContext, ws: &gpui::Entity<Workspace>, panel: Panel) {
    ws.update_in(cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    let prefs = ws.read_with(cx, |ws, _| ws.preferences().unwrap().clone());
    prefs.update(cx, |p, cx| p.set_panel(panel, cx));
    cx.run_until_parked();
}

/// Warnings and Import: each checkbox turns its preference over (`add_checkbox`); the tag format is written as typed.
#[gpui::test]
async fn the_warnings_and_import_panels(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-warnings");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let saved: Vec<_> = WARNINGS
        .iter()
        .map(|(_, k)| *k)
        .chain([
            "preferences.tag-on-import",
            "preferences.default-source",
            "preferences.tag-on-import-format",
        ])
        .map(|k| (k, get(k)))
        .collect();
    open_panel(&mut cx, &ws, Panel::Warnings);
    for (_, key) in WARNINGS {
        let before = get(key).truth();
        let selector = format!("pref-{}", key.replace('.', "-"));
        click(&mut cx, Box::leak(selector.into_boxed_str()));
        assert_eq!(get(key).truth(), !before, "{key}");
    }
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    prefs.update(&mut cx, |p, cx| p.set_panel(Panel::Import, cx));
    cx.run_until_parked();
    let before = get("preferences.tag-on-import").truth();
    click(&mut cx, "pref-preferences-tag-on-import");
    assert_eq!(get("preferences.tag-on-import").truth(), !before);
    click(&mut cx, "pref-preferences-default-source");
    let field = prefs.read_with(&cx, |p, _| {
        p.field("preferences.tag-on-import-format").unwrap().clone()
    });
    retype(&mut cx, &field, "Saga %Y");
    assert_eq!(
        get("preferences.tag-on-import-format").as_str(),
        Some("Saga %Y")
    );
    for (key, value) in saved {
        put(key, value);
    }
}

/// Text: the replacement texts are written as typed (`add_text_panel`).
#[gpui::test]
async fn the_text_panel(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-text");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let key = "preferences.no-surname-text";
    let saved = get(key);
    open_panel(&mut cx, &ws, Panel::Text);
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    let field = prefs.read_with(&cx, |p, _| p.field(key).unwrap().clone());
    assert_eq!(
        field.read_with(&cx, |s, _| s.value().to_string()),
        saved.as_str().unwrap()
    );
    retype(&mut cx, &field, "(no surname)");
    assert_eq!(get(key).as_str(), Some("(no surname)"));
    put(key, saved);
}

/// Colors: a colour typed changes the current scheme's only; the dark scheme shows its own; Restore to defaults puts back the scheme's defaults (`restore_colors`).
#[gpui::test]
async fn the_colors_panel(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-colors");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let key = "colors.male-alive";
    let saved = (get(key), get("colors.scheme"));
    open_panel(&mut cx, &ws, Panel::Colors);
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    let field = prefs.read_with(&cx, |p, _| p.colors[0].1.clone());
    retype(&mut cx, &field, "#123456");
    assert_eq!(scheme_color(key, false), "#123456");
    let dark = get(key).as_list().unwrap()[1].as_str().unwrap().to_owned();
    assert_eq!(dark, "#1f344a");
    // A colour that cannot be read is not taken.
    retype(&mut cx, &field, "blue");
    assert_eq!(scheme_color(key, false), "#123456");
    click(&mut cx, "pref-scheme-1");
    assert_eq!(
        field.read_with(&cx, |s, _| s.value().to_string()),
        "#1f344a"
    );
    click(&mut cx, "pref-scheme-0");
    click(&mut cx, "pref-colors-restore");
    assert_eq!(scheme_color(key, false), "#b8cee6");
    assert_eq!(
        field.read_with(&cx, |s, _| s.value().to_string()),
        "#b8cee6"
    );
    put(key, saved.0);
    put("colors.scheme", saved.1);
}

/// Genealogical Symbols: the death symbol is chosen; Restore to defaults puts back `reset_substitution_symbol`'s values.
#[gpui::test]
async fn the_symbols_panel(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-symbols");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let saved: Vec<_> = SYMBOLS
        .iter()
        .map(|(_, k, _)| *k)
        .chain(["utf8.death-symbol"])
        .map(|k| (k, get(k)))
        .collect();
    open_panel(&mut cx, &ws, Panel::Symbols);
    click(&mut cx, "pref-death-symbol-0");
    assert_eq!(get("utf8.death-symbol").as_int(), Some(0));
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    let field = prefs.read_with(&cx, |p, _| p.field("utf8.birth-symbol").unwrap().clone());
    retype(&mut cx, &field, "b.");
    assert_eq!(get("utf8.birth-symbol").as_str(), Some("b."));
    // The link is under the fold of the panel: pressed through the window's method.
    prefs.update_in(&mut cx, |p, window, cx| p.reset_symbols(window, cx));
    cx.run_until_parked();
    assert_eq!(get("utf8.birth-symbol").as_str(), Some("*"));
    assert_eq!(get("utf8.dead-symbol").as_str(), Some("+"));
    assert_eq!(field.read_with(&cx, |s, _| s.value().to_string()), "*");
    for (key, value) in saved {
        put(key, value);
    }
}

/// Sets `key` for the time of the test.
struct Setting(&'static str, saga_calc::pyvalue::PyValue);

impl Setting {
    fn new(key: &'static str, value: impl Into<saga_calc::pyvalue::PyValue>) -> Self {
        let before = get(key);
        put(key, value.into());
        Setting(key, before)
    }
}

impl Drop for Setting {
    fn drop(&mut self) {
        put(self.0, self.1.clone());
    }
}

/// Data: the settings Saga had not, each written by its choice.
#[gpui::test]
async fn the_display_and_input_settings(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-display");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    open_panel(&mut cx, &ws, Panel::Data);
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    for (key, value) in [
        ("preferences.coord-format", 2),
        ("preferences.age-display-precision", 3),
        ("preferences.calendar-format-report", 3),
        ("preferences.calendar-format-input", 3),
        ("preferences.february-29", 1),
        ("interface.statusbar", 2),
    ] {
        let _kept = Setting::new(key, get(key));
        prefs.update(&mut cx, |p, cx| p.set_number(key, value, cx));
        cx.run_until_parked();
        assert_eq!(get(key).as_int(), Some(value), "{key}");
    }
    // The first of them, by its button.
    let _kept = Setting::new("preferences.coord-format", 1i64);
    let bounds = cx.debug_bounds("pref-coord-format-0");
    assert!(bounds.is_some());
}

/// The age at death is written at the precision chosen (`Span.format`).
#[gpui::test]
async fn the_age_precision(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-age");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let age = |cx: &VisualTestContext| {
        ws.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            let handle = ws.selected().unwrap().to_owned();
            saga_app::person::sheet::model::PersonSheet::build(db, &handle)
                .unwrap()
                .vitals
                .iter()
                .find_map(|v| v.age.clone())
                .unwrap()
        })
    };
    let years = age(&cx);
    assert!(!years.contains(", "), "{years}");
    let _kept = Setting::new("preferences.age-display-precision", 2i64);
    let months = age(&cx);
    assert!(months.contains(", "), "{months}");
}

/// A new date starts in the calendar for input; a date already entered keeps its own (`EditDate`).
#[gpui::test]
async fn the_calendar_on_input(cx: &mut TestAppContext) {
    use saga_date::date::{Calendar, Date};
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-calendar");
    let mut cx = main_window(cx, &dir).await;
    let _kept = Setting::new("preferences.calendar-format-input", 3i64);
    let mut calendar = |date: Date| {
        let input = cx.update(|window, cx| {
            cx.new(|cx| saga_app::ui::date_input::DateInput::new(&date, "test-date", window, cx))
        });
        input.read_with(&cx, |input, cx| input.fields(cx).calendar)
    };
    assert_eq!(calendar(Date::new()), Calendar::French);
    assert_eq!(calendar(Date::from_ymd(1867, 4, 22)), Calendar::Gregorian);
}

/// The status bar names the active person, with the relationship to the home person when asked (`modify_statusbar`).
#[gpui::test]
async fn the_status_bar(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-status");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let father = ws.update(&mut cx, |ws, cx| {
        let db = &ws.tree().unwrap().db;
        let home = db.get_default_handle().unwrap();
        let sheet = saga_app::person::sheet::model::PersonSheet::build(db, &home).unwrap();
        let father = sheet.parents[0].father.clone().unwrap().handle;
        ws.select(&father, cx);
        father
    });
    let label = |cx: &VisualTestContext| ws.read_with(cx, |ws, cx| ws.active_label(cx).unwrap());
    let id = ws.read_with(&cx, |ws, _| {
        let person = ws.tree().unwrap().db.get_person_from_handle(&father);
        person.unwrap().saga_id.unwrap()
    });
    let _kept = Setting::new("interface.statusbar", 0i64);
    let plain = label(&cx);
    assert!(plain.starts_with(&format!("[{id}] ")), "{plain}");
    put("interface.statusbar", 2i64.into());
    assert_eq!(label(&cx), format!("{plain} (stepfather)"));
}

/// Change the open tree: a burial for the person shown.
fn add_a_burial(cx: &mut VisualTestContext, ws: &gpui::Entity<Workspace>) {
    let home = ws.read_with(cx, |ws, _| ws.selected().unwrap().to_owned());
    ws.update_in(cx, |ws, window, cx| {
        ws.edit_event(
            saga_usecases::edit::EventTarget::Person(home),
            None,
            window,
            cx,
        )
    });
    ws.update(cx, |ws, cx| {
        if let Some(saga_app::shell::open_editor::OpenEditor::Event(e)) = ws.editor().cloned() {
            e.update(cx, |e, cx| {
                e.set_type(saga_model::eventtype::EventType::BURIAL, cx);
                cx.emit(saga_app::records::editor::frame::EditorEvent::Save { another: false })
            });
        }
    });
    cx.run_until_parked();
}

/// `ViewManager.autobackup`: nothing without a change; then a backup in the folder chosen, once.
#[gpui::test]
async fn the_automatic_backup(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-backup");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let folder = dir.file("backups");
    std::fs::create_dir(&folder).unwrap();
    let _kept = Setting::new("database.backup-path", get("database.backup-path"));
    let _timer = Setting::new("database.autobackup", 1i64);
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    prefs.update_in(&mut cx, |p, window, cx| {
        p.set_backup_path(&folder.display().to_string(), window, cx)
    });
    assert_eq!(backup_path(), Some(folder.clone()));
    assert_eq!(
        autobackup_interval(),
        Some(std::time::Duration::from_secs(900))
    );
    assert_eq!(ws.update(&mut cx, |ws, _| ws.autobackup()), None);
    add_a_burial(&mut cx, &ws);
    let backup = ws
        .update(&mut cx, |ws, _| ws.autobackup())
        .expect("a backup");
    assert_eq!(backup.parent(), Some(folder.as_path()));
    let copy = saga_db::DbGeneric::load(&backup, true).unwrap();
    let events = |db: &saga_db::DbGeneric| db.get_number_of(saga_db::dbconst::ObjKey::Event);
    ws.read_with(&cx, |ws, _| {
        assert_eq!(events(&copy), events(&ws.tree().unwrap().db))
    });
    assert_eq!(ws.update(&mut cx, |ws, _| ws.autobackup()), None);
}

/// Closing the window, as quitting does, makes the backup on exit, then closes the tree and removes its lock.
#[gpui::test]
async fn closing_the_window_closes_the_tree(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-close-window");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let folder = dir.file("backups");
    std::fs::create_dir(&folder).unwrap();
    let _kept = Setting::new("database.backup-path", folder.display().to_string());
    let _exit = Setting::new("database.backup-on-exit", true);
    let path = ws.read_with(&cx, |ws, _| ws.tree().unwrap().path.clone());
    add_a_burial(&mut cx, &ws);
    drop(ws);
    let lock = saga_db::utils::lock_path(&path);
    assert!(lock.is_file());
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert!(!lock.exists());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
}

/// "Use symbols": the birth and death symbols beside the years of the cards.
#[gpui::test]
async fn the_symbols_of_the_cards(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-card-symbols");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let years = |cx: &VisualTestContext| {
        ws.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            let person = db.get_person_from_handle(ws.selected().unwrap()).unwrap();
            saga_app::person::card::card(db, &person)
        })
    };
    assert_eq!(years(&cx).years, "1855–1911");
    let _in_use = Setting::new("utf8.in-use", true);
    let _death = Setting::new("utf8.death-symbol", 12i64);
    assert_eq!(years(&cx).years, "* 1855  \u{271d} 1911");
    assert_eq!(years(&cx).birth_year, "1855");
    let helper = saga_app::person::libformatting::FormattingHelper::new();
    assert_eq!(helper.gender_symbols(), ("\u{2642}", "\u{2640}"));
}

/// The boxes of the tree: Saga's palette, except for a colour the user changed.
#[test]
fn the_colours_of_the_tree() {
    use saga_app::tree::graph_colors;
    use saga_app::ui::theme;
    let _global = one_at_a_time();
    let own = theme::tree_box(true, Gender::Male);
    assert_eq!(graph_colors::tree_box(true, Gender::Male), own);
    let _kept = Setting::new("colors.male-alive", get("colors.male-alive"));
    let _scheme = Setting::new("colors.scheme", 0i64);
    set_scheme_color("colors.male-alive", "#123456");
    assert_eq!(
        graph_colors::tree_box(true, Gender::Male),
        (0x123456, own.1)
    );
    assert_eq!(
        graph_colors::tree_box(false, Gender::Male),
        theme::tree_box(false, Gender::Male)
    );
}

/// "Any changes are saved immediately", unless the preferences hide it.
#[gpui::test]
async fn the_immediate_notice(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-immediate");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let _kept = Setting::new("behavior.immediate-warn", false);
    open_panel(&mut cx, &ws, Panel::Warnings);
    assert!(cx.debug_bounds("pref-immediate").is_some());
    click(&mut cx, "pref-behavior-immediate-warn");
    assert!(cx.debug_bounds("pref-immediate").is_none());
}

/// `EditFamily`'s message on a new family with one child, and its "Do not show this dialog again".
#[gpui::test]
async fn the_message_on_new_parents(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-parents");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    let _kept = Setting::new("preferences.family-warn", false);
    let person = ws.read_with(&cx, |ws, _| ws.selected().unwrap().to_owned());
    ws.update_in(&mut cx, |ws, window, cx| {
        ws.add_parents(&person, window, cx);
    });
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Do not show this dialog again");
    cx.run_until_parked();
    assert!(get("preferences.family-warn").truth());
    ws.update_in(&mut cx, |ws, window, cx| {
        ws.close_editor(false, cx);
        ws.add_parents(&person, window, cx);
    });
    assert!(!cx.has_pending_prompt());
}

/// The event list with its detail panel open: the column that shares the room keeps a readable width, inside the list.
#[gpui::test]
async fn the_event_columns_keep_a_width(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-columns");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(800.)));
    ws.update(&mut cx, |ws, cx| {
        ws.set_section(saga_app::shell::section::Section::Events, cx)
    });
    cx.run_until_parked();
    let participants = cx.debug_bounds("list-head-1").expect("the header");
    assert!(
        participants.size.width >= gpui::px(180.),
        "{participants:?}"
    );
}

/// A panel opens at its top, wherever the one before was scrolled.
#[gpui::test]
async fn a_panel_opens_at_its_top(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-scroll");
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    open_panel(&mut cx, &ws, Panel::Colors);
    let top = cx.debug_bounds("pref-scheme-0").unwrap();
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    prefs.update(&mut cx, |p, cx| p.set_panel(Panel::Data, cx));
    cx.run_until_parked();
    let position = cx.debug_bounds("pref-date-format-0").unwrap().center();
    cx.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-300.))),
        ..Default::default()
    });
    cx.run_until_parked();
    let scrolled = cx.debug_bounds("pref-date-format-0").unwrap().center();
    assert!(scrolled.y < position.y, "the panel scrolls");
    prefs.update(&mut cx, |p, cx| p.set_panel(Panel::Colors, cx));
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("pref-scheme-0").unwrap(), top);
}

/// General > Interface language: every language can be reached, by its name in the language Saga speaks, and the one chosen is in view.
#[gpui::test]
async fn the_languages(cx: &mut TestAppContext) {
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-languages");
    let mut cx = main_window(cx, &dir).await;
    let all = languages("", "fr_FR");
    assert_eq!(
        all.len(),
        saga_calc::sagalocale::get_available_translations().len()
    );
    let names: Vec<&str> = all.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(
        names[..3],
        ["Allemand", "Allemand (Autriche)", "Anglais (États-Unis)"]
    );
    let french = ("fr".to_owned(), "Français".to_owned());
    assert_eq!(languages("francais", "fr_FR"), [french]);
    assert!(languages("klingon", "fr_FR").is_empty());

    let ws = workspace(&mut cx);
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    let in_view = |cx: &mut VisualTestContext, selector: &'static str| {
        let list = cx.debug_bounds("pref-lang-list").expect("the list");
        let line = cx.debug_bounds(selector).expect(selector);
        line.top() >= list.top() && line.bottom() <= list.bottom()
    };
    assert!(!in_view(&mut cx, "pref-lang-en"));
    // "Follow the system's language", unticked, chooses the language Saga speaks.
    click(&mut cx, "pref-lang-system");
    assert!(in_view(&mut cx, "pref-lang-en"));
    // The wheel reaches the last line, and a click there chooses it.
    let list = cx.debug_bounds("pref-lang-list").unwrap();
    cx.simulate_event(gpui::ScrollEvent {
        position: list.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-5000.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert!(in_view(&mut cx, "pref-lang-uk"));
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    click(&mut cx, "pref-lang-uk");
    assert!(in_view(&mut cx, "pref-lang-uk"));
    prefs.update(&mut cx, |prefs, cx| prefs.set_language(None, cx));
}

/// This tree > Folder of the images and documents: a tree with files asks whether to move them; moved, left behind or cancelled.
#[gpui::test]
async fn the_media_folder_changes(cx: &mut TestAppContext) {
    use saga_app::preferences::view::PreferencesEvent;
    let _global = one_at_a_time();
    let dir = TempDir::new("prefs-media");
    let path = example_saga(&dir.file("example.saga"));
    let mut db = saga_db::DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(None);
    db.with_txn::<_, saga_db::DbError>("media", |db, trans| {
        let mut media = saga_model::media::Media::new();
        media.path = "invented.txt".to_owned();
        db.add_media(&mut media, trans, true)
    })
    .unwrap();
    db.close().unwrap();
    let beside = dir.0.join("Saga Media");
    std::fs::create_dir_all(&beside).unwrap();
    std::fs::write(beside.join("invented.txt"), "invented").unwrap();
    let mut cx = main_window(cx, &dir).await;
    let ws = workspace(&mut cx);
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    click(&mut cx, "pref-page-tree");
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    let folder = prefs.read_with(&cx, |p, _| p.tree.as_ref().unwrap().media_folder.clone());
    assert_eq!(folder.as_ref(), Some(&beside));
    let kept =
        |cx: &VisualTestContext| ws.read_with(cx, |ws, _| ws.tree().unwrap().db.own_mediapath());
    let ask = |cx: &mut VisualTestContext, folder: &std::path::Path| {
        let path = folder.display().to_string();
        prefs.update(cx, |_, cx| cx.emit(PreferencesEvent::MediaPath(Some(path))));
        cx.run_until_parked();
    };

    // Cancelled, nothing changes.
    let new = dir.0.join("new");
    ask(&mut cx, &new);
    click(&mut cx, "media-move-later");
    assert!(cx.debug_bounds("media-move").is_none());
    assert_eq!(kept(&cx), None);
    assert!(beside.join("invented.txt").is_file());

    ask(&mut cx, &new);
    click(&mut cx, "media-move-yes");
    for _ in 0..100 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        cx.run_until_parked();
        if cx.debug_bounds("media-move-close").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    click(&mut cx, "media-move-close");
    assert_eq!(kept(&cx), Some(new.display().to_string()));
    assert!(new.join("invented.txt").is_file() && !beside.join("invented.txt").exists());

    // Left behind: the folder changes alone.
    let other = dir.0.join("other");
    ask(&mut cx, &other);
    click(&mut cx, "media-move-leave");
    assert_eq!(kept(&cx), Some(other.display().to_string()));
    assert!(new.join("invented.txt").is_file() && !other.exists());
}
