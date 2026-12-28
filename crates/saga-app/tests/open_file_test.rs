//! A `.saga` file opened from the system: double-clicked in the Finder, or dropped on the Dock icon.

mod common;

use std::path::{Path, PathBuf};

use common::{TempDir, example_saga};
use gpui::TestAppContext;
use saga_app::session;
use saga_app::shell::menus::SagaApp;
use saga_app::start::app::{self, AskedTree, file_url_path};

#[test]
fn a_file_url_gives_its_path() {
    let path = |url| file_url_path(url);
    assert_eq!(
        path("file:///Users/me/Arbre%20de%20la%20famille%20L%C3%A9vy.saga"),
        Some(PathBuf::from("/Users/me/Arbre de la famille Lévy.saga"))
    );
    assert_eq!(
        path("file://localhost/a.saga"),
        Some(PathBuf::from("/a.saga"))
    );
    // A percent sign that codes nothing stays as it is.
    assert_eq!(
        path("file:///100%/é%2.saga"),
        Some(PathBuf::from("/100%/é%2.saga"))
    );
    assert_eq!(path("https://example.org/a.saga"), None);
    assert_eq!(path("file://"), None);
}

#[test]
fn an_installed_saga_finds_the_example_tree() {
    let mac = session::installed_demo_sources(Path::new(
        "/Applications/Saga.app/Contents/MacOS/saga-app",
    ));
    assert!(mac.contains(&PathBuf::from(
        "/Applications/Saga.app/Contents/Resources/example.gramps"
    )));
    let linux = session::installed_demo_sources(Path::new("/usr/bin/saga-app"));
    assert!(linux.contains(&PathBuf::from("/usr/share/saga-genealogy/example.gramps")));
}

fn open_tree(cx: &mut TestAppContext) -> Option<PathBuf> {
    cx.update(|cx| {
        let ws = cx.global::<SagaApp>().workspace.clone()?.upgrade()?;
        ws.read(cx).tree().map(|tree| tree.path.clone())
    })
}

/// Wait for the thread that reads a tree.
async fn wait_for_tree(cx: &mut TestAppContext, path: &Path) {
    for _ in 0..1000 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(20));
        cx.run_until_parked();
        if open_tree(cx).as_deref() == Some(path) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("{} is not open: {:?}", path.display(), open_tree(cx));
}

/// The tree asked for before the main window is there waits for it, and one asked for later replaces the open one.
#[gpui::test]
async fn a_tree_the_system_asks_for_is_opened(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = TempDir::new("open-file");
    let first = example_saga(&dir.file("first.saga"));
    let second = dir.file("second.saga");
    std::fs::copy(&first, &second).unwrap();
    let asked = AskedTree::default();
    cx.update(|cx| {
        saga_app::i18n::init_language("en_US");
        app::init(cx);
        cx.set_global(asked.clone());
    });

    asked.ask(first.clone());
    cx.update(app::open_asked_tree);
    assert_eq!(open_tree(cx), None);
    let task = cx.update(|cx| app::open_main_window(None, cx));
    task.await.unwrap();
    cx.update(app::open_asked_tree);
    wait_for_tree(cx, &first).await;

    asked.ask(second.clone());
    cx.update(app::open_asked_tree);
    wait_for_tree(cx, &second).await;

    // The open tree under another name stays open, without the question about its lock.
    asked.ask(dir.0.join(".").join("second.saga"));
    cx.update(app::open_asked_tree);
    cx.run_until_parked();
    assert_eq!(open_tree(cx), Some(second));
}
