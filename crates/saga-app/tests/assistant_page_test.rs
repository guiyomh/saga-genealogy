//! The page "AI assistant" of the Preferences (`docs/specs/assistant-ia.md`): what it gives to copy, and when it gives nothing.
// Each GPUI test runs on its own thread with a single-threaded executor: the lock that keeps the tests apart is held across its awaits on purpose.
#![allow(clippy::await_holding_lock)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use common::{TempDir, example_saga};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::preferences::assistant::{Assistant, Server, Shell, guide, program_beside};
use saga_app::preferences::panels::Panel;
use saga_app::preferences::view::Preferences;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::menus::SagaApp;
use saga_app::start::app;
use serde_json::{Value, json};

/// The language of the interface is that of the process.
static LANGUAGE: Mutex<()> = Mutex::new(());

fn in_language(code: &str) -> MutexGuard<'static, ()> {
    let guard = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
    saga_app::i18n::init_language(code);
    guard
}

const PROGRAM: &str = "/Applications/Saga.app/Contents/MacOS/saga";
const TREE: &str = "/home/jeanne/Mes arbres/L'arbre d'été.saga";

fn server(write: bool) -> Server {
    Server {
        program: PROGRAM.into(),
        tree: TREE.into(),
        write,
    }
}

fn arguments(write: bool) -> Vec<&'static str> {
    if write {
        vec!["mcp", "--write", TREE]
    } else {
        vec!["mcp", TREE]
    }
}

/// What a terminal passes to the program, which `printf` stands for.
#[cfg(unix)]
fn read_by_a_shell(line: &str) -> Vec<String> {
    let (_, rest) = line.split_once(' ').unwrap();
    let output = std::process::Command::new("sh")
        .args(["-c", &format!("printf '%s\\n' {rest}")])
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    text.lines().map(str::to_owned).collect()
}

#[cfg(unix)]
#[test]
fn a_terminal_reads_the_line_as_it_was_meant() {
    for write in [true, false] {
        for (assistant, program, add) in [
            (
                Assistant::ClaudeCode,
                "claude ",
                vec!["mcp", "add", "--scope", "user", "saga", "--", PROGRAM],
            ),
            (
                Assistant::Codex,
                "codex ",
                vec!["mcp", "add", "saga", "--", PROGRAM],
            ),
        ] {
            let line = assistant.to_copy(&server(write), Shell::Posix);
            assert!(line.starts_with(program), "{line}");
            assert_eq!(read_by_a_shell(&line), [add, arguments(write)].concat());
        }
    }
}

#[test]
fn powershell_doubles_the_quotation_marks() {
    let server = Server {
        program: r"C:\Users\Zoé\Saga\saga.exe".into(),
        tree: r"C:\Arbres\L'arbre d’été.saga".into(),
        write: false,
    };
    assert_eq!(
        Assistant::ClaudeCode.to_copy(&server, Shell::PowerShell),
        r"claude mcp add --scope user saga '--' 'C:\Users\Zoé\Saga\saga.exe' mcp 'C:\Arbres\L''arbre d’’été.saga'"
    );
}

#[test]
fn the_settings_files_start_saga() {
    for assistant in [
        Assistant::ClaudeApp,
        Assistant::Antigravity,
        Assistant::LmStudio,
    ] {
        for write in [true, false] {
            let text = assistant.to_copy(&server(write), Shell::Posix);
            let read: Value = serde_json::from_str(&text).unwrap();
            let saga = json!({"command": PROGRAM, "args": arguments(write)});
            assert_eq!(read, json!({"mcpServers": {"saga": saga}}));
        }
    }
}

#[test]
fn a_windows_path_is_kept_in_a_settings_file() {
    let path = r"C:\Arbres\Famille Moreau.saga";
    let server = Server {
        program: r"C:\Saga\saga.exe".into(),
        tree: path.into(),
        write: true,
    };
    let text = Assistant::ClaudeApp.to_copy(&server, Shell::PowerShell);
    let read: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(read["mcpServers"]["saga"]["args"][2], path);
}

#[test]
fn every_assistant_has_its_text_in_one_step() {
    let _language = in_language("en_US");
    for assistant in Assistant::ALL {
        let text = assistant.to_copy(&server(true), Shell::Posix);
        let steps = assistant.steps(&server(true), Shell::Posix);
        let copies: Vec<_> = steps.iter().filter_map(|step| step.copy.as_ref()).collect();
        assert_eq!(copies, [&text], "{assistant:?}");
    }
}

#[test]
fn the_command_line_is_beside_the_application() {
    let dir = TempDir::new("assistant-program");
    let name = format!("saga{}", std::env::consts::EXE_SUFFIX);
    assert_eq!(program_beside(&dir.0.join("saga-app")), None);
    std::fs::write(dir.0.join(&name), "").unwrap();
    assert_eq!(
        program_beside(&dir.0.join("saga-app")),
        Some(dir.0.join(&name))
    );
    // macOS runs a downloaded application from a place that changes at each start.
    let moved = dir.0.join("AppTranslocation");
    std::fs::create_dir(&moved).unwrap();
    std::fs::write(moved.join(&name), "").unwrap();
    assert_eq!(program_beside(&moved.join("saga-app")), None);
}

#[test]
fn the_guide_is_in_the_language_of_the_interface() {
    for (language, page) in [
        ("fr_FR", "fr/assistant-ia.md"),
        ("en_US", "en/ai-assistant.md"),
    ] {
        let _language = in_language(language);
        assert!(guide().ends_with(page), "{language}");
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/guide");
        assert!(file.join(page).is_file(), "{page}");
    }
}

/// A window on `tree`, its Preferences open on the page.
async fn open_page(
    cx: &mut TestAppContext,
    tree: Option<PathBuf>,
) -> (VisualTestContext, Entity<Preferences>) {
    cx.update(app::init);
    let start = tree.map(|path| (path.clone(), session::read_tree(&path, false)));
    let task = cx.update(|cx| app::open_main_window(start, cx));
    let window = task.await.unwrap();
    cx.run_until_parked();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace: Entity<Workspace> = cx.update(|_, cx| {
        let workspace = cx.global::<SagaApp>().workspace.clone();
        workspace.unwrap().upgrade().unwrap()
    });
    workspace.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    let page = workspace.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    page.update(&mut cx, |page, cx| {
        page.command_line = Some(PROGRAM.into());
        page.set_panel(Panel::Assistant, cx);
    });
    cx.run_until_parked();
    (cx, page)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

fn copied(cx: &mut VisualTestContext) -> String {
    click(cx, "pref-assistant-copy");
    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap()
}

#[gpui::test]
async fn the_page_copies_the_open_tree(cx: &mut TestAppContext) {
    let _language = in_language("en_US");
    let dir = TempDir::new("assistant-page");
    let path = PathBuf::from(example_saga(&dir.file("example.saga")));
    let (mut cx, page) = open_page(cx, Some(path.clone())).await;
    assert!(cx.debug_bounds("pref-assistant-nothing").is_none());
    let expected = |assistant: Assistant, write| {
        let server = Server {
            program: PROGRAM.into(),
            tree: path.clone(),
            write,
        };
        assistant.to_copy(&server, Shell::here())
    };
    assert_eq!(copied(&mut cx), expected(Assistant::ClaudeCode, true));
    let says = page.read_with(&cx, |page, _| page.assistant.copied.clone());
    assert_eq!(says, Some(expected(Assistant::ClaudeCode, true)));
    click(&mut cx, "pref-assistant-write-0");
    assert_eq!(copied(&mut cx), expected(Assistant::ClaudeCode, false));
    click(&mut cx, "pref-assistant-3");
    assert_eq!(copied(&mut cx), expected(Assistant::Codex, false));
    // High enough for the bottom of the page to be in sight.
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1400.)));
    cx.run_until_parked();
    click(&mut cx, "pref-assistant-guide");
    assert_eq!(cx.opened_url().as_deref(), Some(guide()));
}

#[gpui::test]
async fn the_page_follows_the_open_tree(cx: &mut TestAppContext) {
    let _language = in_language("en_US");
    let dir = TempDir::new("assistant-follows");
    let first = PathBuf::from(example_saga(&dir.file("first.saga")));
    let second = PathBuf::from(example_saga(&dir.file("second.saga")));
    let (mut cx, _) = open_page(cx, Some(first)).await;
    assert!(copied(&mut cx).contains("first.saga"));
    let workspace: Entity<Workspace> = cx.update(|_, cx| {
        let workspace = cx.global::<SagaApp>().workspace.clone();
        workspace.unwrap().upgrade().unwrap()
    });
    let tree = session::open_tree(&second, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    assert!(copied(&mut cx).contains("second.saga"));
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("pref-assistant-copy").is_none());
    assert!(cx.debug_bounds("pref-assistant-nothing").is_some());
}

#[test]
fn a_connected_assistant_is_removed_before_it_changes() {
    let _language = in_language("en_US");
    for (assistant, hint) in [
        (
            Assistant::ClaudeCode,
            "**claude mcp remove --scope user saga**",
        ),
        (Assistant::Codex, "**codex mcp remove saga**"),
        (Assistant::LmStudio, "in place of"),
    ] {
        let steps = assistant.steps(&server(false), Shell::Posix);
        let step = steps.iter().find(|step| step.copy.is_some()).unwrap();
        assert!(step.hint.as_ref().unwrap().contains(hint), "{assistant:?}");
    }
}

#[gpui::test]
async fn nothing_to_copy_without_a_tree_or_its_program(cx: &mut TestAppContext) {
    let _language = in_language("en_US");
    let dir = TempDir::new("assistant-nothing");
    let path = PathBuf::from(example_saga(&dir.file("example.saga")));
    let (mut cx, page) = open_page(cx, Some(path)).await;
    let mut shows = |change: &dyn Fn(&mut Preferences)| {
        page.update(&mut cx, |page, cx| {
            change(page);
            cx.notify();
        });
        cx.run_until_parked();
        let copy = cx.debug_bounds("pref-assistant-copy").is_some();
        let nothing = cx.debug_bounds("pref-assistant-nothing").is_some();
        assert_ne!(copy, nothing);
        copy
    };
    assert!(shows(&|_| {}));
    assert!(!shows(&|page| page.tree.as_mut().unwrap().visited = true));
    assert!(shows(&|page| page.tree.as_mut().unwrap().visited = false));
    assert!(!shows(&|page| page.command_line = None));
    assert!(!shows(&|page| {
        page.command_line = Some(PROGRAM.into());
        page.tree = None;
    }));
}
