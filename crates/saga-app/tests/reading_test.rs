//! Reading the handwriting of a record in the document view (`saga_app::reading`, a Saga addition), headless, with a script in place of llama.cpp's program: it answers with the context it was given, so the reading without the names differs.
#![cfg(unix)]
#![allow(clippy::await_holding_lock)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::TempDir;
use gpui::{Entity, TestAppContext, VisualTestContext};
use image::{Rgb, RgbImage};
use saga_app::document::{Document, FileState};
use saga_app::document_view::{DocumentEvent, DocumentView, DrawTarget};
use saga_app::reading::{Check, Reading, ReadingEvent};
use saga_app::reading_model::Installation;
use saga_transcribe::install::{InstallError, Offer};
use saga_usecases::transcription::Known;

/// The script answers with the last line of its instructions, and with the size of the image in `sizes`.
fn install(dir: &TempDir, body: &str, cx: &mut TestAppContext) {
    let model = dir.file("model");
    std::fs::create_dir_all(&model).unwrap();
    let program = model.join("llama-mtmd-cli");
    let script = format!(
        "#!/bin/sh\nwhile [ $# -gt 0 ]; do\ncase \"$1\" in\n--image) image=\"$2\" ;;\n--prompt) prompt=\"$2\" ;;\nesac\nshift\ndone\n{body}\n"
    );
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(model.join("a.gguf"), "").unwrap();
    std::fs::write(model.join("a.mmproj.gguf"), "").unwrap();
    share(dir, "model", cx);
}

fn share(dir: &TempDir, name: &str, cx: &mut TestAppContext) {
    let installation = Installation::new(
        Offer::churro(),
        dir.file(name),
        Arc::new(|_, _, _, _| Err(InstallError::Cancelled)),
    );
    cx.update(|cx| {
        saga_app::i18n::init_language("en_US");
        saga_app::app::init(cx);
        Installation::share(installation, cx);
    });
}

type Asked = Arc<Mutex<(Vec<ReadingEvent>, Vec<DocumentEvent>)>>;

/// The document view on an image of 200 × 100 pixels, the reading open.
fn open(
    cx: &mut TestAppContext,
    dir: &TempDir,
) -> (
    Entity<DocumentView>,
    Entity<Reading>,
    Asked,
    VisualTestContext,
) {
    let image = dir.file("record.png");
    RgbImage::from_pixel(200, 100, Rgb([250, 245, 230]))
        .save(&image)
        .unwrap();
    let document = Document {
        handle: "media".to_owned(),
        gramps_id: "O0001".to_owned(),
        title: "A record".to_owned(),
        path: "record.png".to_owned(),
        mime: "image/png".to_owned(),
        date: String::new(),
        file: FileState::Found {
            full_path: image.to_string_lossy().into_owned(),
            size: (200, 100),
        },
        citations: Vec::new(),
        people: Vec::new(),
        transcription: None,
        used_by: Vec::new(),
    };
    let window = cx.add_window(|_, cx| {
        let mut view = DocumentView::new(document, Vec::new(), 0, Vec::new(), None, true, cx);
        view.known = Known {
            record: "Birth, Villeneuve, 1850".to_owned(),
            people: "Jean Martin".to_owned(),
        };
        view
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let view = window.root(&mut cx).unwrap();
    let asked = Asked::default();
    cx.update(|_, cx| {
        let of = asked.clone();
        cx.subscribe(&view, move |_, event: &ReadingEvent, _| {
            of.lock().unwrap().0.push(event.clone());
        })
        .detach();
        let of = asked.clone();
        cx.subscribe(&view, move |_, event: &DocumentEvent, _| {
            of.lock().unwrap().1.push(event.clone());
        })
        .detach();
    });
    cx.run_until_parked();
    view.update_in(&mut cx, |view, window, cx| view.open_reading(window, cx));
    cx.run_until_parked();
    let reading = view.read_with(&cx, |view, _| view.reading.clone().unwrap());
    (view, reading, asked, cx)
}

fn start(reading: &Entity<Reading>, cx: &mut VisualTestContext) {
    reading.update_in(cx, |reading, window, cx| reading.start(window, cx));
}

/// The program runs outside the test's clock.
fn wait(reading: &Entity<Reading>, cx: &mut VisualTestContext, until: impl Fn(&Reading) -> bool) {
    let start = Instant::now();
    cx.executor().allow_parking();
    loop {
        cx.run_until_parked();
        if reading.read_with(cx, |reading, _| until(reading)) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "too long");
        std::thread::sleep(Duration::from_millis(20));
    }
}

const ECHO: &str = r#"printf '<output>%s</output>' "$(printf '%s' "$prompt" | tail -n 1)""#;

#[gpui::test]
fn a_record_is_read_with_and_without_the_names(cx: &mut TestAppContext) {
    let dir = TempDir::new("reading-names");
    install(&dir, ECHO, cx);
    let (view, reading, asked, mut cx) = open(cx, &dir);
    start(&reading, &mut cx);
    wait(&reading, &mut cx, |r| matches!(r.check, Check::Done(_)));
    let (text, check) = reading.read_with(&cx, |r, cx| (r.text(cx), r.check.clone()));
    assert_eq!(text, "Context: Birth, Villeneuve, 1850. Jean Martin");
    let Check::Done(found) = check else {
        unreachable!()
    };
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].first, "Jean Martin");
    assert_eq!(found[0].second, "");

    // Leaving asks first: the text is not kept.
    view.update(&mut cx, |view, cx| view.leave(DocumentEvent::Close, cx));
    cx.run_until_parked();
    assert!(asked.lock().unwrap().1.is_empty());
    assert!(reading.read_with(&cx, |r, _| r.is_asking()));
    reading.update(&mut cx, |_, cx| cx.emit(ReadingEvent::Close));
    cx.run_until_parked();
    assert_eq!(asked.lock().unwrap().1, [DocumentEvent::Close]);
    assert!(view.read_with(&cx, |view, _| view.reading.is_none()));
}

/// The model is given the framed part only.
#[gpui::test]
fn only_the_framed_record_is_read(cx: &mut TestAppContext) {
    let dir = TempDir::new("reading-frame");
    let copy = dir.file("part.png");
    let body = format!("cp \"$image\" '{}'\n{ECHO}", copy.display());
    install(&dir, &body, cx);
    let (view, reading, asked, mut cx) = open(cx, &dir);
    view.update(&mut cx, |view, cx| {
        view.start_drawing(DrawTarget::Record, cx);
        view.drag_percent((10, 20), (60, 80), cx);
    });
    cx.run_until_parked();
    assert_eq!(
        reading.read_with(&cx, |r, _| r.area),
        Some([10, 20, 60, 80])
    );
    // It is no person's region: nothing is saved in the tree.
    assert!(asked.lock().unwrap().1.is_empty());
    start(&reading, &mut cx);
    wait(&reading, &mut cx, |r| matches!(r.check, Check::Done(_)));
    assert_eq!(image::image_dimensions(&copy).unwrap(), (100, 60));
}

#[gpui::test]
fn a_reading_is_stopped(cx: &mut TestAppContext) {
    let dir = TempDir::new("reading-stop");
    install(&dir, "exec sleep 60", cx);
    let (_, reading, _, mut cx) = open(cx, &dir);
    start(&reading, &mut cx);
    assert!(reading.read_with(&cx, |r, _| r.is_running()));
    reading.update(&mut cx, |r, cx| r.stop(cx));
    wait(&reading, &mut cx, |r| !r.is_running());
    reading.read_with(&cx, |r, cx| {
        assert_eq!(r.error(), None);
        assert!(!r.has_text(cx));
    });
}

#[gpui::test]
fn a_failure_and_a_missing_model_say_so(cx: &mut TestAppContext) {
    let dir = TempDir::new("reading-fails");
    install(&dir, "echo 'out of memory' >&2; exit 1", cx);
    let (_, reading, _, mut vcx) = open(cx, &dir);
    start(&reading, &mut vcx);
    wait(&reading, &mut vcx, |r| !r.is_running());
    let (_, text) = reading.read_with(&vcx, |r, _| r.error().cloned().unwrap());
    assert!(text.contains("out of memory"), "{text}");

    std::fs::remove_file(dir.file("model").join("a.gguf")).unwrap();
    start(&reading, &mut vcx);
    vcx.run_until_parked();
    let (_, text) = reading.read_with(&vcx, |r, _| r.error().cloned().unwrap());
    assert_eq!(text, "The model that reads records is not installed.");
}
