//! The texts of the pages are selected with the mouse and copied (`saga_app::ui::selectable`), a Saga addition, without getting in the way of the links, the maps and the lists. In the real main window: its `Root` holds the selection.

mod common;

use std::path::Path;

use common::{TempDir, example_saga};
use gpui::{Bounds, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext};
use gpui::{point, px};
use saga_app::session;
use saga_app::shell::menus::SagaApp;
use saga_app::start::app;
use saga_db::{DbError, DbGeneric};

/// The main window on example.gramps, high enough for the whole sheet of its home person, Lewis Anderson Garner.
async fn main_window(cx: &mut TestAppContext, dir: &TempDir) -> VisualTestContext {
    window_on(cx, &example_saga(&dir.file("example.saga"))).await
}

async fn window_on(cx: &mut TestAppContext, path: &Path) -> VisualTestContext {
    cx.update(|cx| {
        saga_app::i18n::init_language("en_US");
        app::init(cx);
    });
    let start = (path.to_owned(), session::read_tree(path, false));
    let task = cx.update(|cx| app::open_main_window(Some(start), cx));
    let window = task.await.unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_resize(gpui::size(px(1500.), px(5000.)));
    cx.run_until_parked();
    cx
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name).unwrap_or_else(|| panic!("{name}"))
}

/// Pull the pointer from a point to another, the button down.
fn pull(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

/// Pull the pointer over the whole of an element.
fn pull_over(cx: &mut VisualTestContext, name: &'static str) {
    let b = bounds(cx, name);
    let edge = point(px(1.), px(3.));
    pull(cx, b.origin + edge, b.bottom_right() - edge);
}

/// What ⌘C (Ctrl+C elsewhere) puts in the clipboard, emptied first.
fn copied(cx: &mut VisualTestContext) -> String {
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("nothing".to_owned()));
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    });
    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap()
}

/// The name of the person whose sheet is shown.
fn shown(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| {
        let workspace = cx.global::<SagaApp>().workspace.clone().unwrap();
        let workspace = workspace.upgrade().unwrap();
        workspace.read(cx).sheet().unwrap().card.name.clone()
    })
}

#[gpui::test]
async fn the_name_of_the_sheet_is_copied(cx: &mut TestAppContext) {
    let dir = TempDir::new("selection-name");
    let mut cx = main_window(cx, &dir).await;
    pull_over(&mut cx, "sheet-name");
    assert_eq!(copied(&mut cx), "Lewis Anderson\nGARNER VON ZIELIŃSKI Sr");
    // A click elsewhere takes the selection away.
    let title = bounds(&mut cx, "sheet-name");
    cx.simulate_click(title.bottom_right(), Modifiers::none());
    assert_eq!(copied(&mut cx), "nothing");
}

/// A name that is a link is selected when the pointer is pulled over it, and still opens its sheet at a click, even one that shook.
#[gpui::test]
async fn a_link_is_selected_or_clicked(cx: &mut TestAppContext) {
    let dir = TempDir::new("selection-link");
    let mut cx = main_window(cx, &dir).await;
    let home = shown(&mut cx);
    pull_over(&mut cx, "union0-person0");
    assert_eq!(copied(&mut cx), "Martel, Luella Jacques");
    assert_eq!(shown(&mut cx), home);

    let link = bounds(&mut cx, "union0-person0").center();
    pull(&mut cx, link, link + point(px(3.), px(1.)));
    assert_eq!(shown(&mut cx), "Martel, Luella Jacques");
    assert_eq!(copied(&mut cx), "nothing");
}

/// Moving the map of the places, or pulling the pointer from the list of the people, selects nothing of the sheet.
#[gpui::test]
async fn the_map_and_the_list_select_nothing(cx: &mut TestAppContext) {
    let dir = TempDir::new("selection-map");
    let mut cx = main_window(cx, &dir).await;
    let name = bounds(&mut cx, "sheet-name");
    let map = bounds(&mut cx, "sheet-map").center();
    pull(&mut cx, map, name.origin);
    assert_eq!(copied(&mut cx), "nothing");

    let list = point(bounds(&mut cx, "sheet-page").left() - px(60.), px(4900.));
    pull(&mut cx, list, name.origin);
    assert_eq!(copied(&mut cx), "nothing");
}

/// A web address in a note opens at a click, and is selected with the text around it when the pointer is pulled over it.
#[gpui::test]
async fn a_web_address_is_opened_or_selected(cx: &mut TestAppContext) {
    let dir = TempDir::new("selection-url");
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    let person = db.get_person_from_saga_id("I0044").unwrap().unwrap();
    let mut note = db.get_note_from_handle(&person.note_list[0]).unwrap();
    note.set("https://example.org/record/1 is the record");
    db.with_txn("note", |db, trans| {
        db.commit_note(&mut note, trans, None);
        Ok::<_, DbError>(())
    })
    .unwrap();
    db.close().unwrap();
    let mut cx = window_on(cx, &path).await;

    pull_over(&mut cx, "sheet-note-0-links");
    assert_eq!(
        copied(&mut cx),
        "https://example.org/record/1 is the record"
    );
    assert_eq!(cx.opened_url(), None);
    let note = bounds(&mut cx, "sheet-note-0-links");
    cx.simulate_click(note.origin + point(px(40.), px(8.)), Modifiers::none());
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.org/record/1")
    );
}
