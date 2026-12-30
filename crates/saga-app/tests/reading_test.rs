//! Reading the handwriting of a record in the document view (`saga_app::media::reading`, a Saga addition), headless, with a script in place of llama.cpp's program: it answers with the context it was given, so the reading without the names differs.
#![cfg(unix)]
#![allow(clippy::await_holding_lock)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::TempDir;
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use image::{Rgb, RgbImage};
use saga_app::media::document::{Document, FileState};
use saga_app::media::document_view::{DocumentEvent, DocumentView, DrawTarget};
use saga_app::media::media_editor::MediaRequest;
use saga_app::media::reading::{Check, Reading, ReadingEvent};
use saga_app::media::reading_model::Installation;
use saga_app::media::record_picture::PictureEvent;
use saga_app::records::editor::frame::EditorEvent;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::open_editor::OpenEditor;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_transcribe::install::{InstallError, Offer};
use saga_usecases::edit;
use saga_usecases::media::add_citation_files;
use saga_usecases::transcription::{Known, of_citation, transcript};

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
        saga_app::start::app::init(cx);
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
        saga_id: "O0001".to_owned(),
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
    view.update_in(&mut cx, |view, window, cx| {
        view.open_reading(None, window, cx)
    });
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
    let (text, check) = reading.read_with(&cx, |r, cx| (r.texts(cx).concat(), r.check.clone()));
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
        reading.read_with(&cx, |r, _| r.area(0)),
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

/// The media editor on a record over two images: both are shown and read, their texts become the one transcription of the record, and the editor, which had a change of its own, keeps both when it is saved.
#[gpui::test]
async fn a_record_over_two_images_is_read_in_the_media_editor(cx: &mut TestAppContext) {
    let dir = TempDir::new("reading-two-images");
    install(
        &dir,
        r#"printf '<output>%s</output>' "$(cksum < "$image")""#,
        cx,
    );
    let path = common::example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let mut citation = Citation {
        page: "views 12 and 13".into(),
        source_handle: db.iter_sources().next().unwrap().unwrap().handle,
        ..Default::default()
    };
    edit::save_citation(&mut db, &mut citation).unwrap();
    let citation = citation.handle.unwrap();
    let files: Vec<_> = [("Register, view 12", 200), ("Register, view 13", 220)]
        .into_iter()
        .map(|(name, width)| {
            let file = dir.file(&format!("{name}.png"));
            RgbImage::from_pixel(width, 100, Rgb([250, 245, 230]))
                .save(&file)
                .unwrap();
            file
        })
        .collect();
    add_citation_files(&mut db, &citation, &files[..1]).unwrap();
    let images = |db: &DbGeneric| -> Vec<String> {
        db.get_citation_from_handle(&citation)
            .unwrap()
            .media_list
            .into_iter()
            .filter_map(|r| r.r#ref)
            .collect()
    };
    let first = images(&db)[0].clone();
    db.close().unwrap();
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut cx).unwrap();
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.set_tree(tree, window, cx);
        ws.open_object(ObjKey::Media, &first, window, cx)
    });
    let editor = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Media(e)) => e.clone(),
        _ => panic!("no media editor"),
    });
    let picture = editor.read_with(&cx, |e, _| e.picture.clone());
    assert_eq!(picture.read_with(&cx, |p, _| p.files().len()), 1);

    // "Add an image" attaches the rest of the record, and the editor shows it.
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_description("Register, view 12, corrected", window, cx);
        cx.emit(MediaRequest::AddImages(
            citation.clone(),
            files[1..].to_vec(),
        ));
    });
    cx.run_until_parked();
    let handles = workspace.read_with(&cx, |ws, _| images(&ws.tree().unwrap().db));
    assert_eq!(handles.len(), 2);
    assert_eq!(
        editor.read_with(&cx, |e, _| e.page_handles()),
        handles.iter().cloned().map(Some).collect::<Vec<_>>()
    );
    assert_eq!(
        picture.read_with(&cx, |p, _| (p.files().len(), p.index())),
        (2, 0)
    );

    // A part is framed on the second image, which is shown for it; Escape gives the framing up, not the reading.
    editor.update_in(&mut cx, |e, window, cx| e.open_reading(window, cx));
    cx.run_until_parked();
    let reading = editor.read_with(&cx, |e, _| e.reading.clone().unwrap());
    reading.update(&mut cx, |_, cx| cx.emit(ReadingEvent::Frame(1)));
    cx.run_until_parked();
    assert_eq!(picture.read_with(&cx, |p, _| p.index()), 1);
    editor.update(&mut cx, |_, cx| cx.emit(EditorEvent::Dismiss));
    cx.run_until_parked();
    assert!(editor.read_with(&cx, |e, _| e.reading.is_some()));
    reading.update(&mut cx, |_, cx| cx.emit(ReadingEvent::Frame(1)));
    cx.run_until_parked();
    picture.update(&mut cx, |p, cx| {
        // The end of a drag.
        p.stop_framing(cx);
        cx.emit(PictureEvent::Framed(1, [10, 20, 60, 80]))
    });
    cx.run_until_parked();
    assert_eq!(
        reading.read_with(&cx, |r, _| r.areas()),
        [None, Some([10, 20, 60, 80])]
    );

    start(&reading, &mut cx);
    wait(&reading, &mut cx, |r| !r.is_running());
    let texts = reading.read_with(&cx, |r, cx| r.texts(cx));
    assert_eq!(texts.len(), 2);
    assert!(texts.iter().all(|t| !t.is_empty()));
    assert_ne!(texts[0], texts[1]);

    // Escape asks first, and saving waits: the texts are not kept yet.
    for event in [EditorEvent::Dismiss, EditorEvent::Save { another: false }] {
        editor.update(&mut cx, |_, cx| cx.emit(event));
        cx.run_until_parked();
        assert!(reading.read_with(&cx, |r, _| r.is_asking()));
        assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_some()));
    }
    reading.update(&mut cx, |_, cx| cx.emit(ReadingEvent::Keep(texts.clone())));
    cx.run_until_parked();
    assert!(editor.read_with(&cx, |e, _| e.reading.is_none()));
    // The enlarged image is no obstacle to the Save button.
    picture.update(&mut cx, |_, cx| cx.emit(PictureEvent::Expand));
    cx.run_until_parked();
    editor.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        let db = &ws.tree().unwrap().db;
        let media = db.get_media_from_handle(&first).unwrap();
        assert_eq!(media.get_description(), "Register, view 12, corrected");
        // One text for the record, over its two images; none with the images.
        let text = of_citation(db, &citation).unwrap().get();
        assert_eq!(text, texts.join("\n\n"));
        assert!(handles.iter().all(|h| transcript(db, h).is_none()));
    });
}
