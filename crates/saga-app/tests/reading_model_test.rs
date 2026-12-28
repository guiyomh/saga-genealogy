//! The panel "Reading records" of the Preferences (`saga_app::media::reading_model`, a Saga addition), headless: the model is installed, stopped, resumed and removed, with files of a few bytes and no network.
#![cfg(unix)]
#![allow(clippy::await_holding_lock)]

mod common;

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::{TempDir, example_saga};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::media::reading_model::Installation;
use saga_app::preferences::panels::Panel;
use saga_app::session;
use saga_app::shell::menus::SagaApp;
use saga_app::start::app::{self};
use saga_transcribe::install::{InstallError, Offer, RemoteFile, State};

/// An offer whose files are in `dir`.
fn offer(dir: &TempDir) -> Offer {
    let net = dir.file("net");
    std::fs::create_dir_all(net.join("llama-b1")).unwrap();
    std::fs::write(net.join("llama-b1/llama-mtmd-cli"), "the program").unwrap();
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(net.join("llama.tar.gz"))
        .arg("-C")
        .arg(&net)
        .arg("llama-b1")
        .status()
        .unwrap();
    assert!(packed.success());
    std::fs::write(net.join("reader.mmproj.gguf"), "projector").unwrap();
    std::fs::write(net.join("reader.gguf"), "the weights").unwrap();
    let file = |name: &str| RemoteFile {
        url: net.join(name).display().to_string(),
        name: name.to_owned(),
        size: std::fs::metadata(net.join(name)).unwrap().len(),
        sha256: String::new(),
    };
    Offer {
        program: Some(file("llama.tar.gz")),
        files: vec![file("reader.mmproj.gguf"), file("reader.gguf")],
        ..Offer::churro()
    }
}

/// The Preferences on the panel, with an installation whose download of the weights fails while `broken` is set.
async fn open(
    cx: &mut TestAppContext,
    dir: &TempDir,
    broken: Arc<AtomicBool>,
) -> (VisualTestContext, Entity<Installation>) {
    let fetch = move |file: &RemoteFile, to: &Path, _: &dyn Fn(u64), _: &AtomicBool| {
        let bytes = std::fs::read(&file.url).unwrap();
        if broken.load(Ordering::Relaxed) && file.name == "reader.gguf" {
            std::fs::write(to, &bytes[..3]).unwrap();
            return Err(InstallError::Network("the line is cut".to_owned()));
        }
        std::fs::write(to, bytes).map_err(|e| InstallError::Disk(e.to_string()))
    };
    let installation = Installation::new(offer(dir), dir.file("transcribe"), Arc::new(fetch));
    let shared = cx.update(|cx| {
        saga_app::i18n::init_language("en_US");
        app::init(cx);
        Installation::share(installation, cx)
    });
    let path = example_saga(&dir.file("example.saga"));
    let start = (path.clone(), session::read_tree(&path, false));
    let window = cx
        .update(|cx| app::open_main_window(Some(start), cx))
        .await
        .unwrap();
    cx.run_until_parked();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let ws = cx.update(|_, cx| {
        let ws = cx.global::<SagaApp>().workspace.clone();
        ws.unwrap().upgrade().unwrap()
    });
    ws.update_in(&mut cx, |ws, window, cx| ws.open_preferences(window, cx));
    cx.run_until_parked();
    let prefs = ws.read_with(&cx, |ws, _| ws.preferences().unwrap().clone());
    prefs.update(&mut cx, |p, cx| p.set_panel(Panel::Reading, cx));
    cx.run_until_parked();
    (cx, shared)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    // The bar's timer ends with the installation.
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
}

#[gpui::test]
async fn a_model_is_installed_and_removed_from_the_preferences(cx: &mut TestAppContext) {
    let dir = TempDir::new("reading-install");
    let (mut cx, shared) = open(cx, &dir, Arc::default()).await;
    let state = |cx: &VisualTestContext| shared.read_with(cx, |i, _| i.state());
    // Nothing comes before the user asks.
    assert_eq!(state(&cx), State::Absent);
    assert!(!dir.file("transcribe").exists());
    click(&mut cx, "reading-install");
    assert_eq!(shared.read_with(&cx, |i, _| i.error().cloned()), None);
    assert_eq!(state(&cx), State::Installed);
    assert!(!shared.read_with(&cx, |i, _| i.is_running()));
    // Removing asks first.
    click(&mut cx, "reading-remove");
    assert_eq!(state(&cx), State::Installed);
    click(&mut cx, "reading-keep");
    assert_eq!(state(&cx), State::Installed);
    click(&mut cx, "reading-remove");
    click(&mut cx, "reading-remove");
    assert_eq!(state(&cx), State::Absent);
    assert!(!dir.file("transcribe").exists());
}

#[gpui::test]
async fn a_cut_installation_says_so_and_resumes(cx: &mut TestAppContext) {
    let dir = TempDir::new("reading-cut");
    let broken = Arc::new(AtomicBool::new(true));
    let (mut cx, shared) = open(cx, &dir, broken.clone()).await;
    click(&mut cx, "reading-install");
    let (state, error) = shared.read_with(&cx, |i, _| (i.state(), i.error().cloned()));
    assert!(matches!(state, State::Partial(_)), "{state:?}");
    let (_, text) = error.expect("an error");
    assert!(text.contains("the line is cut"), "{text}");
    broken.store(false, Ordering::Relaxed);
    click(&mut cx, "reading-install");
    let (state, error) = shared.read_with(&cx, |i, _| (i.state(), i.error().cloned()));
    assert_eq!((state, error), (State::Installed, None));
}

/// The real files, 4.2 GB, stopped once on the way: `SAGA_READING_DIR=/some/folder cargo test -p saga-app --test reading_model_test -- --ignored`.
#[test]
#[ignore = "downloads 4.2 GB from the Internet"]
fn the_real_model_is_installed() {
    let dir = std::env::var_os("SAGA_READING_DIR").expect("SAGA_READING_DIR");
    let dir = Path::new(&dir);
    let offer = Offer::churro();
    let install = |stop_at: u64| {
        let cancel = AtomicBool::new(false);
        let progress = |held| cancel.store(held > stop_at, Ordering::Relaxed);
        offer.install(
            dir,
            &saga_app::media::reading_model::download,
            &progress,
            &cancel,
        )
    };
    assert_eq!(install(100_000_000), Err(InstallError::Cancelled));
    assert!(matches!(offer.state(dir), State::Partial(held) if held > 100_000_000));
    assert_eq!(install(u64::MAX), Ok(()));
    assert_eq!(offer.state(dir), State::Installed);
}
