//! "Link the browser" (`saga_app::tools::browser`), a Saga addition: a browser is linked with the code of the screen, sends the people of an invented family (`crates/saga-calc/tests/data/geneanet-jean.tar`, `geneanet-anne.tar`), and nothing is written before the user says so.

mod common;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::TempDir;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_app::tools::view::ToolsView;
use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_usecases::exchange;
use saga_usecases::received::Does;
use serde_json::{Value, json};

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../saga-calc/tests/data")
        .join(name)
}

/// The window with the tool open, and a port of its own.
async fn open(cx: &mut TestAppContext, dir: &TempDir) -> (Entity<Workspace>, VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    exchange::import_into_tree(&path, &data("geneanet.ged"), Box::new(NoUser)).unwrap();
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    // High enough for the button under the two tables.
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(2400.)));
    let workspace = window.root(&mut cx).unwrap();
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    let store = dir.file("browsers.json");
    tools(&workspace, &cx).update(&mut cx, |tools, _| {
        tools.browser.port = 0;
        tools.browser.store = store;
    });
    cx.run_until_parked();
    click(&mut cx, "rail-Tools");
    click(&mut cx, "tool-Browser");
    (workspace, cx)
}

fn tools(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<ToolsView> {
    workspace.read_with(cx, |ws, _| ws.tools_view().clone())
}

fn click(cx: &mut VisualTestContext, name: &'static str) {
    let bounds = cx.debug_bounds(name).unwrap_or_else(|| panic!("{name}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    // A step of a tool starts a moment later, so that the window says it first.
    wait(cx);
}

/// Let the window look at what the browser sent.
fn wait(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
}

/// What the extension of Chrome does.
fn post(port: u16, path: &str, key: &str, body: &[u8]) -> (u16, Value) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: chrome-extension://saga\r\nAuthorization: Bearer {key}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, serde_json::from_str(body).unwrap())
}

/// "Copy" puts the six digits in the clipboard, without the space between them.
#[gpui::test]
async fn the_code_is_copied(cx: &mut TestAppContext) {
    let dir = TempDir::new("browser-copy");
    let (workspace, mut cx) = open(cx, &dir).await;
    let door = tools(&workspace, &cx).read_with(&cx, |t, _| t.browser.door.clone().unwrap());
    click(&mut cx, "browser-copy");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied, door.code());
}

/// Link the browser with the code shown: the port and the key.
fn link(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> (u16, String) {
    assert!(cx.debug_bounds("browser-digits").is_some());
    let door = tools(workspace, cx).read_with(cx, |t, _| t.browser.door.clone().unwrap());
    let ask = json!({ "protocol": 1, "name": "Chrome", "code": door.code().unwrap() });
    let (status, answer) = post(door.port(), "/pair", "", ask.to_string().as_bytes());
    assert_eq!(status, 200);
    wait(cx);
    // The code has served.
    assert!(cx.debug_bounds("browser-digits").is_none());
    (door.port(), answer["key"].as_str().unwrap().to_owned())
}

fn people(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> usize {
    workspace.read_with(cx, |ws, _| ws.tree().unwrap().people.len())
}

#[gpui::test]
async fn someone_of_the_tree_is_enriched_and_taken_back(cx: &mut TestAppContext) {
    let dir = TempDir::new("browser-enrich");
    let (workspace, mut cx) = open(cx, &dir).await;
    let before = people(&workspace, &cx);
    let (port, key) = link(&workspace, &mut cx);
    // Only what checks a key is kept, never the key.
    let kept = std::fs::read_to_string(dir.file("browsers.json")).unwrap();
    assert!(kept.contains("Chrome") && !kept.contains(&key));

    assert_eq!(post(port, "/state", "wrong", b"").0, 401);
    let jean = std::fs::read(data("geneanet-jean.tar")).unwrap();
    let (status, said) = post(port, "/look", &key, &jean);
    assert_eq!((status, &said["known"]), (200, &json!("yes")));
    assert_eq!(said["years"], "1872–?");
    assert!(!said["more"].as_array().unwrap().is_empty());
    // The tree has the address of his portrait, and no other image of the page.
    assert_eq!(said["images"], 1);
    wait(&mut cx);
    // To look shows nothing in the window.
    let tools = tools(&workspace, &cx);
    assert!(tools.read_with(&cx, |t, _| t.browser.model.is_none()));

    // The user is elsewhere: the person sent is shown at once.
    workspace.update_in(&mut cx, |ws, _, cx| ws.set_section(Section::Person, cx));
    assert_eq!(post(port, "/person", &key, &jean).0, 200);
    wait(&mut cx);
    let section = workspace.read_with(&cx, |ws, _| ws.section());
    assert_eq!(section, Section::Tools);
    assert_eq!(people(&workspace, &cx), before);

    // Two people, then one again.
    click(&mut cx, "received-create");
    assert!(tools.read_with(&cx, |t, _| {
        t.browser.model.as_ref().unwrap().plan.known.is_none()
    }));
    click(&mut cx, "received-enrich");
    let told = tools.read_with(&cx, |t, _| {
        let model = t.browser.model.as_ref().unwrap();
        model.plan.totals(&model.ticks)
    });
    click(&mut cx, "received-add");
    let done = tools.read_with(&cx, |t, _| t.browser.done.clone().unwrap());
    assert!(!done.created && done.added.facts > 0);
    // As much as announced: his mother and his daughter come with their dates.
    assert_eq!(done.added, told);
    assert_eq!(done.added.people, 2);
    assert_eq!(people(&workspace, &cx), before + 2);
    click(&mut cx, "browser-undo");
    assert_eq!(people(&workspace, &cx), before);
    assert!(tools.read_with(&cx, |t, _| t.browser.done.is_none()));
}

/// Two people of the tree are named Jean Durand: what is written of them, and their details under the pointer, tell which one is meant.
#[gpui::test]
async fn a_namesake_is_told_from_the_person(cx: &mut TestAppContext) {
    let dir = TempDir::new("browser-namesake");
    let (workspace, mut cx) = open(cx, &dir).await;
    let (port, key) = link(&workspace, &mut cx);
    let jean = std::fs::read(data("geneanet-jean.tar")).unwrap();
    assert_eq!(post(port, "/person", &key, &jean).0, 200);
    wait(&mut cx);
    let tools = tools(&workspace, &cx);
    let offered = tools.read_with(&cx, |t, _| {
        let model = t.browser.model.as_ref().unwrap();
        model.offered.clone().unwrap().person
    });
    let told = |handle: &str, cx: &VisualTestContext| {
        tools.read_with(cx, |t, cx| {
            let identity = t.identity(handle, cx).unwrap();
            (identity.summary(), identity.parents_text())
        })
    };
    let paul = "Parents: Paul Durand".to_owned();
    assert_eq!(
        told(&offered, &cx),
        ("I0001 · 1872–?".to_owned(), paul.clone())
    );
    let other = workspace.read_with(&cx, |ws, _| {
        let people = &ws.tree().unwrap().people;
        let other = people.iter().find(|p| p.row.saga_id == "I0002");
        other.unwrap().row.handle.clone()
    });
    assert_eq!(
        told(&other, &cx),
        ("I0002 · 1920–?".to_owned(), "Parents unknown".to_owned())
    );

    let point = |name: &'static str, cx: &mut VisualTestContext| {
        let at = cx.debug_bounds(name).unwrap().center();
        cx.simulate_mouse_move(at, None, Modifiers::none());
        wait(cx);
        cx.debug_bounds("identity-details").is_some()
    };
    assert!(!point("received-create", &mut cx));
    assert!(point("received-enrich", &mut cx));
    // His father, whom the tree has, is told beside the father of the online tree; it has no mother.
    assert!(point("received-mine-0", &mut cx));
    assert!(cx.debug_bounds("received-mine-1").is_none());
    let mother = |cx: &VisualTestContext| {
        tools.read_with(cx, |t, _| {
            let model = t.browser.model.as_ref().unwrap();
            let mother = &model.plan.family[1];
            let ticked = matches!(&mother.does, Does::Link(id) if model.ticks.rows.contains(id));
            (mother.mine.clone(), mother.does.clone(), ticked)
        })
    };
    assert!(matches!(mother(&cx), (None, Does::Create(_), _)));
    // His mother is in the tree under another name: the user finds her there.
    click(&mut cx, "received-choose-1");
    assert!(cx.debug_bounds("received-record-0").is_some());
    click(&mut cx, "received-record-0");
    let (chosen, _, ticked) = mother(&cx);
    let chosen = tools.read_with(&cx, |t, cx| t.identity(&chosen.unwrap(), cx).unwrap());
    assert!(ticked);
    // A woman, and not his wife, who has her place already.
    assert_eq!(chosen.name, "Zoé Durand");
    // Then changes their mind.
    click(&mut cx, "received-new-1");
    assert!(matches!(mother(&cx), (None, Does::Create(_), _)));
    click(&mut cx, "received-pick");
    assert!(point("received-record-0", &mut cx));

    // The Sosa number comes with the home person.
    workspace.update_in(&mut cx, |ws, _, cx| ws.set_home_person(&offered, cx));
    cx.run_until_parked();
    assert_eq!(
        told(&offered, &cx),
        ("I0001 · Sosa 1 · 1872–?".to_owned(), paul)
    );
}

#[gpui::test]
async fn people_sent_wait_for_their_turn(cx: &mut TestAppContext) {
    let dir = TempDir::new("browser-queue");
    let (workspace, mut cx) = open(cx, &dir).await;
    let before = people(&workspace, &cx);
    let (port, key) = link(&workspace, &mut cx);
    let anne = std::fs::read(data("geneanet-anne.tar")).unwrap();
    let jean = std::fs::read(data("geneanet-jean.tar")).unwrap();
    for bytes in [&anne, &jean] {
        assert_eq!(post(port, "/person", &key, bytes).0, 200);
    }
    wait(&mut cx);
    let tools = tools(&workspace, &cx);
    let shown = |cx: &VisualTestContext| {
        tools.read_with(cx, |t, _| {
            let state = &t.browser;
            let model = state.model.as_ref();
            (model.map(|m| m.plan.name.clone()), state.waiting.len())
        })
    };
    let (name, waiting) = shown(&cx);
    assert!(name.unwrap().contains("Anne"));
    assert_eq!(waiting, 1);
    click(&mut cx, "received-add");
    let done = tools.read_with(&cx, |t, _| t.browser.done.clone().unwrap());
    assert!(done.created);
    assert_eq!(people(&workspace, &cx), before + 1);

    wait(&mut cx);
    let (name, waiting) = shown(&cx);
    assert!(name.unwrap().contains("Jean"));
    assert_eq!(waiting, 0);
    click(&mut cx, "received-drop");
    assert_eq!(shown(&cx), (None, 0));
    assert_eq!(people(&workspace, &cx), before + 1);

    // Without its key, the browser has to be linked again.
    click(&mut cx, "browser-forget-0");
    assert_eq!(post(port, "/state", &key, b"").0, 401);
}
