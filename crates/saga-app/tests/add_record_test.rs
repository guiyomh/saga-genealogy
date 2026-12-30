//! "Add a record", "Records on this image" and "Tidy the transcriptions": three screens of Saga's own, on Gramps' example.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use image::{Rgb, RgbImage};
use saga_app::media::add_record::model::Image;
use saga_app::media::add_record::view::{AddRecord, Step};
use saga_app::media::document::Document;
use saga_app::media::document_view::{DocumentEvent, DocumentView, DrawTarget};
use saga_app::media::reading::ReadingEvent;
use saga_app::media::record_picture::PictureEvent;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::tools::model::ToolId;
use saga_app::tools::steps::ToolRequest;
use saga_calc::tool::normalizesources::Wording;
use saga_calc::tool::recordimage::{ImageError, RecordImage};
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::eventtype::EventType;
use saga_model::mediabase::MediaBase;
use saga_model::src::Source;
use saga_usecases::edit;
use saga_usecases::media::{MediaPaths, RecordFile, add_citation_files, save_region};
use saga_usecases::record_form::{FormImage, RecordEvent, RecordForm, RecordSource, add};
use saga_usecases::transcription::{Holder, keep, of_citation, records_on, transcript};

fn image_file(dir: &TempDir, name: &str, width: u32) -> PathBuf {
    let file = dir.file(name);
    RgbImage::from_pixel(width, 100, Rgb([250, 245, 230]))
        .save(&file)
        .unwrap();
    file
}

/// The example, its media in the test's folder, changed by `change` before it is opened.
async fn open(
    cx: &mut TestAppContext,
    dir: &TempDir,
    change: impl FnOnce(&mut DbGeneric),
) -> (Entity<Workspace>, VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    change(&mut db);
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
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.set_thumbnail_dir(dir.file("thumb"));
        ws.set_tree(
            session::open_tree(Path::new(&path), false).unwrap(),
            window,
            cx,
        );
    });
    cx.run_until_parked();
    (workspace, cx)
}

/// Two people whose birth has no source.
fn people(db: &DbGeneric) -> [(String, String); 2] {
    let found = db.iter_people().filter_map(Result::ok).filter_map(|p| {
        let birth = p.get_birth_ref()?.r#ref.clone()?;
        let event = db.get_event_from_handle(&birth).ok()?;
        event
            .citation_list
            .is_empty()
            .then_some((p.handle.clone()?, birth))
    });
    found.take(2).collect::<Vec<_>>().try_into().unwrap()
}

fn citations(db: &DbGeneric, event: &str) -> Vec<Citation> {
    let event = db.get_event_from_handle(event).unwrap();
    let list = event.citation_list.iter();
    list.map(|c| db.get_citation_from_handle(c).unwrap())
        .collect()
}

fn screen(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<AddRecord> {
    workspace.read_with(cx, |ws, _| {
        ws.add_record_view().cloned().expect("the screen")
    })
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    let at = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is shown"))
        .center();
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn with_db<R>(
    workspace: &Entity<Workspace>,
    cx: &VisualTestContext,
    read: impl FnOnce(&DbGeneric) -> R,
) -> R {
    workspace.read_with(cx, |ws, _| read(&ws.tree().unwrap().db))
}

/// The image, its frame, the source, the page and the number in one screen, then another record of the view for someone else; "Undo" of the toast takes the last one back.
#[gpui::test]
async fn two_records_of_one_view(cx: &mut TestAppContext) {
    let dir = TempDir::new("add-record");
    let file = image_file(&dir, "register.png", 200);
    let (workspace, mut cx) = open(cx, &dir, |_| {}).await;
    let [(one, birth), (two, second)] = with_db(&workspace, &cx, people);
    let media = with_db(&workspace, &cx, |db| db.get_number_of_media());
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.add_record(&one, &birth, window, cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("add-record-drop").is_some());

    let view = screen(&workspace, &cx);
    view.update_in(&mut cx, |v, window, cx| {
        v.choose_files(vec![file.clone()], window, cx);
        assert_eq!(v.step, Step::Fields);
        // The source used last is proposed.
        assert!(!v.fields(cx).0.is_empty());
        // Without a source, nothing is saved, and the screen says why.
        v.type_fields(Some(""), "page 3", "8", window, cx);
        v.save(true, cx);
        assert!(v.error.is_some());
        v.type_fields(
            Some("Register of Valbrune, births"),
            "page 3",
            "8",
            window,
            cx,
        );
    });
    let picture = view.read_with(&cx, |v, _| v.picture.clone());
    picture.update(&mut cx, |_, cx| {
        cx.emit(PictureEvent::Framed(0, [50, 0, 100, 30]))
    });
    cx.run_until_parked();
    click("add-record-save-again", &mut cx);

    let (first, image) = with_db(&workspace, &cx, |db| {
        let cited = citations(db, &birth).pop().expect("the birth is sourced");
        assert_eq!(cited.page, "page 3, record no. 8");
        let source = cited.source_handle.clone().unwrap();
        let source = db.get_source_from_handle(&source).unwrap();
        assert_eq!(source.title, "Register of Valbrune, births");
        assert_eq!(db.get_number_of_media(), media + 1);
        let image = cited.media_list[0].r#ref.clone().unwrap();
        let person = db.get_person_from_handle(&one).unwrap();
        let framed = person.get_media_list().iter();
        assert!(framed.clone().any(|r| {
            r.r#ref.as_ref() == Some(&image) && r.get_rectangle() == Some([50, 0, 100, 30])
        }));
        (cited, image)
    });

    // The next record: the same image, source and page; the person, the event and the number are asked.
    let view = screen(&workspace, &cx);
    view.update_in(&mut cx, |v, window, cx| {
        assert_eq!(v.given(), [Image::Tree(image.clone())]);
        assert_eq!(v.person, None);
        let (source, place, number) = v.fields(cx);
        assert_eq!(source, "Register of Valbrune, births");
        assert_eq!((place.as_str(), number.as_str()), ("page 3", ""));
        v.save(false, cx);
        assert!(v.error.is_some(), "the person is asked");
        v.choose_person(two.clone(), "Someone".to_owned(), cx);
        // The birth, as for the record before.
        assert!(v.event.is_some());
        v.type_fields(None, "page 3", "", window, cx);
        v.set_frame(0, [50, 60, 100, 95], cx);
    });
    cx.run_until_parked();
    click("add-record-save", &mut cx);
    with_db(&workspace, &cx, |db| {
        let cited = citations(db, &second)
            .pop()
            .expect("the second birth is sourced");
        assert_eq!(cited.page, "page 3");
        assert_eq!(cited.source_handle, first.source_handle);
        assert_eq!(records_on(db, &image).len(), 2);
        assert_eq!(db.get_number_of_media(), media + 1);
    });
    assert!(workspace.read_with(&cx, |ws, _| ws.add_record_view().is_none()));
    assert!(cx.debug_bounds("record-toast-another").is_some());
    click("record-toast-undo", &mut cx);
    assert!(cx.debug_bounds("record-toast").is_none());
    with_db(&workspace, &cx, |db| {
        assert!(citations(db, &second).is_empty());
        assert_eq!(citations(db, &birth).len(), 1);
    });
}

/// An image the tree has is recognised under another name, and is not added again; its source and page are proposed.
#[gpui::test]
async fn an_image_of_the_tree_is_recognised(cx: &mut TestAppContext) {
    let dir = TempDir::new("add-record-known");
    let file = image_file(&dir, "register.png", 200);
    let copy = dir.file("the same view.png");
    std::fs::copy(&file, &copy).unwrap();
    let mut source = String::new();
    let (workspace, mut cx) = open(cx, &dir, |db| {
        let cited = db.iter_sources().next().unwrap().unwrap();
        source = cited.title;
        let mut citation = Citation {
            page: "page 12, record no. 4".into(),
            source_handle: cited.handle,
            ..Default::default()
        };
        edit::save_citation(db, &mut citation).unwrap();
        add_citation_files(db, &citation.handle.unwrap(), &[file]).unwrap();
    })
    .await;
    let [(one, birth), _] = with_db(&workspace, &cx, people);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.add_record(&one, &birth, window, cx)
    });
    let view = screen(&workspace, &cx);
    view.update_in(&mut cx, |v, window, cx| {
        v.choose_files(vec![copy.clone()], window, cx);
        assert!(v.reused());
        assert!(matches!(v.given()[..], [Image::Tree(_)]));
        let (title, place, number) = v.fields(cx);
        assert_eq!(
            (title, place.as_str(), number.as_str()),
            (source, "page 12", "")
        );
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("add-record-reused").is_some());
}

/// The link of a record gives its source, its page and its image; when the image does not come, the record can be added without it.
#[gpui::test]
async fn a_record_from_its_link(cx: &mut TestAppContext) {
    const LINK: &str = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/3";
    let dir = TempDir::new("add-record-link");
    let file = image_file(&dir, "view.png", 220);
    let bytes = std::fs::read(&file).unwrap();
    let (workspace, mut cx) = open(cx, &dir, |_| {}).await;
    let [(one, birth), _] = with_db(&workspace, &cx, people);
    for comes in [false, true] {
        workspace.update_in(&mut cx, |ws, window, cx| {
            ws.add_record(&one, &birth, window, cx)
        });
        let view = screen(&workspace, &cx);
        let bytes = bytes.clone();
        view.update_in(&mut cx, |v, window, cx| {
            v.fetch = Arc::new(move |_| {
                if comes {
                    Ok(RecordImage {
                        bytes: bytes.clone(),
                        file_name: "view 3.png".to_owned(),
                    })
                } else {
                    Err(ImageError::Refused(403))
                }
            });
            v.type_link("not a link", window, cx);
            v.use_link(window, cx);
            assert!(v.error.is_some());
            v.type_link(LINK, window, cx);
            v.use_link(window, cx);
            assert!(v.error.is_none());
        });
        cx.run_until_parked();
        view.read_with(&cx, |v, cx| {
            assert_eq!(v.step, Step::Fields);
            assert_eq!(v.link.as_deref(), Some(LINK));
            assert!(!v.fields(cx).0.is_empty());
            assert_eq!(v.notice.is_some(), !comes);
            let downloaded = matches!(v.given()[..], [Image::Downloaded { .. }]);
            assert_eq!(downloaded, comes);
        });
    }
    click("add-record-save", &mut cx);
    with_db(&workspace, &cx, |db| {
        let cited = citations(db, &birth).pop().expect("a source");
        assert_eq!(cited.media_list.len(), 1);
        assert_eq!(cited.note_list.len(), 1, "its link");
    });
}

/// An image with two records of a source, whose people are framed on it.
fn two_records(db: &mut DbGeneric, file: &Path) -> (String, [String; 2]) {
    let source = db.iter_sources().next().unwrap().unwrap().handle;
    let people = people(db);
    let made = ["page 3, record no. 8", "page 3"].map(|page| {
        let mut citation = Citation {
            page: page.into(),
            source_handle: source.clone(),
            ..Default::default()
        };
        edit::save_citation(db, &mut citation).unwrap();
        let citation = citation.handle.unwrap();
        add_citation_files(db, &citation, &[file.to_owned()]).unwrap();
        citation
    });
    let image = db.get_citation_from_handle(&made[0]).unwrap().media_list[0]
        .r#ref
        .clone()
        .unwrap();
    for ((person, birth), (citation, rect)) in people
        .iter()
        .zip(made.iter().zip([[50, 0, 100, 30], [50, 60, 100, 95]]))
    {
        db.with_txn("test", |db, trans| {
            let mut event = db.get_event_from_handle(birth)?;
            event.citation_list.push(citation.clone());
            db.commit_event(&mut event, trans, None);
            Ok::<_, saga_db::generic::DbError>(())
        })
        .unwrap();
        save_region(db, person, &image, None, Some(rect), None).unwrap();
    }
    (image, made)
}

fn viewer(
    workspace: &Entity<Workspace>,
    image: &str,
    cx: &mut VisualTestContext,
) -> Entity<DocumentView> {
    workspace.update_in(cx, |ws, window, cx| ws.view_media(image, window, cx));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| ws.document().cloned().unwrap())
}

/// The panel of the viewer: each record with its frame, its page and number to correct in place, and its own transcription.
#[gpui::test]
async fn the_records_of_an_image(cx: &mut TestAppContext) {
    let dir = TempDir::new("image-records");
    let file = image_file(&dir, "register.png", 200);
    let mut made = None;
    let (workspace, mut cx) = open(cx, &dir, |db| made = Some(two_records(db, &file))).await;
    let (image, [first, second]) = made.unwrap();
    let view = viewer(&workspace, &image, &mut cx);
    view.read_with(&cx, |v, _| {
        let records: Vec<_> = v.document.records().collect();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].1.handle, first);
        assert_eq!(records[1].2.page.number, None);
        let frames = [0, 1].map(|i| v.document.people[v.document.frame_of(i).unwrap()].rect);
        assert_eq!(frames, [Some([50, 0, 100, 30]), Some([50, 60, 100, 95])]);
    });

    // A number is typed: leaving asks first, and saving goes on with what was asked.
    view.update_in(&mut cx, |v, window, cx| {
        assert!(!v.is_changed(cx));
        v.cards
            .update(cx, |c, cx| c.type_record(1, "page 3", "10", window, cx));
        assert!(v.is_changed(cx));
        v.leave(DocumentEvent::Close, cx);
    });
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.document().is_some()));
    view.update(&mut cx, |v, cx| v.save_records(cx));
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.document().is_none()));
    with_db(&workspace, &cx, |db| {
        let page = |c: &str| db.get_citation_from_handle(c).unwrap().page;
        assert_eq!(page(&second), "page 3, record no. 10");
        assert_eq!(page(&first), "page 3, record no. 8");
    });

    // The frame of a record is drawn again on the same reference.
    let view = viewer(&workspace, &image, &mut cx);
    view.update(&mut cx, |v, cx| {
        v.start_drawing(DrawTarget::Frame(1), cx);
        v.drag_percent((10, 60), (45, 95), cx);
    });
    cx.run_until_parked();
    view.read_with(&cx, |v, _| {
        assert_eq!(v.document.people.len(), 2);
        let frame = v.document.frame_of(1).unwrap();
        assert_eq!(v.document.people[frame].rect, Some([10, 60, 45, 95]));
    });

    // Each record is read in its frame, and keeps its own text.
    for (citation, area, text) in [
        (&first, [50, 0, 100, 30], "The first record"),
        (&second, [10, 60, 45, 95], "The second record"),
    ] {
        view.update_in(&mut cx, |v, window, cx| {
            // Several records: which one is said.
            v.open_reading(None, window, cx);
            assert!(v.reading.is_none());
            v.open_reading(Some(citation), window, cx);
            let reading = v.reading.clone().expect("the reading");
            assert_eq!(reading.read(cx).area(0), Some(area));
            cx.emit(ReadingEvent::Keep(vec![text.to_owned()]));
        });
        cx.run_until_parked();
        with_db(&workspace, &cx, |db| {
            assert_eq!(of_citation(db, citation).unwrap().get(), text);
        });
        view.update(&mut cx, |v, cx| {
            v.reading = None;
            cx.notify();
        });
    }
    with_db(&workspace, &cx, |db| {
        assert!(transcript(db, &image).is_none());
        assert_eq!(of_citation(db, &first).unwrap().get(), "The first record");
    });

    // "Another record on this view" keeps the image, the source and the page.
    view.update(&mut cx, |v, cx| v.leave(DocumentEvent::AnotherRecord, cx));
    cx.run_until_parked();
    screen(&workspace, &cx).read_with(&cx, |v, cx| {
        assert_eq!(v.given(), [Image::Tree(image.clone())]);
        let (source, place, number) = v.fields(cx);
        assert!(!source.is_empty());
        assert_eq!((place.as_str(), number.as_str()), ("page 3", ""));
    });
}

/// A record on an image opens at the archives from its card when it has a link; without one, the card has a field for it.
#[gpui::test]
async fn a_record_opens_from_its_image(cx: &mut TestAppContext) {
    let dir = TempDir::new("image-record-link");
    let file = image_file(&dir, "register.png", 200);
    let mut made = None;
    let (workspace, mut cx) = open(cx, &dir, |db| made = Some(two_records(db, &file))).await;
    let (image, [_, second]) = made.unwrap();
    let view = viewer(&workspace, &image, &mut cx);
    let address = "https://archives.example.org/register/12";
    // One card is open at a time, the first one to begin with.
    assert!(cx.debug_bounds("document-record-frame-0").is_some());
    assert!(cx.debug_bounds("document-record-frame-1").is_none());
    click("document-record-head-1", &mut cx);
    assert!(cx.debug_bounds("document-record-frame-0").is_none());
    assert!(cx.debug_bounds("document-open-record-1-0").is_none());

    // A record is framed from its card, no more from the list of the people.
    assert!(cx.debug_bounds("document-record-frame-1").is_some());
    assert!(cx.debug_bounds("document-draw-1").is_none());
    click("document-record-link-1", &mut cx);

    // What is no address is refused, and stays in the field.
    view.update_in(&mut cx, |v, window, cx| {
        v.cards
            .update(cx, |c, cx| c.type_link(1, "view 12", window, cx));
        v.save_records(cx);
    });
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Close");
    view.read_with(&cx, |v, cx| assert!(v.is_changed(cx)));

    view.update_in(&mut cx, |v, window, cx| {
        v.cards
            .update(cx, |c, cx| c.type_link(1, address, window, cx));
        v.save_records(cx);
    });
    cx.run_until_parked();
    view.read_with(&cx, |v, cx| assert!(!v.is_changed(cx)));
    with_db(&workspace, &cx, |db| {
        let citation = db.get_citation_from_handle(&second).unwrap();
        assert_eq!(citation.page, "page 3");
        assert_eq!(saga_usecases::citation_links::of(db, &citation), [address]);
    });
    assert!(cx.debug_bounds("document-open-record-0-0").is_none());
    assert!(cx.debug_bounds("document-record-link-1").is_none());
    click("document-open-record-1-0", &mut cx);
    assert_eq!(cx.opened_url().as_deref(), Some(address));
    // The address is in the browser, the image still in Saga.
    assert!(workspace.read_with(&cx, |ws, _| ws.document().is_some()));
}

/// A record that goes on over the page: one button, one more frame, read after the first; each is drawn again or taken away apart. A click on a frame of the image opens its card. The rest may be on another image, framed at once.
#[gpui::test]
async fn a_record_goes_on_over_the_page(cx: &mut TestAppContext) {
    let dir = TempDir::new("image-record-pages");
    let file = image_file(&dir, "register.png", 200);
    let mut made = None;
    let (workspace, mut cx) = open(cx, &dir, |db| made = Some(two_records(db, &file))).await;
    let (image, [first, second]) = made.unwrap();
    let view = viewer(&workspace, &image, &mut cx);
    let frames = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.document.frames_of(1));
    let (start, end) = ([50, 60, 100, 95], [0, 0, 45, 25]);

    // A click on the frame of the second record, on the image.
    let opened = |cx: &VisualTestContext| view.read_with(cx, |v, cx| v.cards.read(cx).opened());
    assert_eq!(opened(&cx), Some(0));
    view.update(&mut cx, |v, cx| v.drag_percent((75, 80), (75, 80), cx));
    cx.run_until_parked();
    assert_eq!(opened(&cx), Some(1));

    // Given up, then drawn.
    click("document-record-extend-1", &mut cx);
    assert!(view.read_with(&cx, |v, _| v.drawing.is_some()));
    click("document-record-extend-1", &mut cx);
    assert!(view.read_with(&cx, |v, _| v.drawing.is_none()));
    click("document-record-extend-1", &mut cx);
    view.update(&mut cx, |v, cx| v.drag_percent((0, 0), (45, 25), cx));
    cx.run_until_parked();
    assert_eq!(frames(&cx), [start, end]);
    view.read_with(&cx, |v, _| {
        let labels = v.document.frames().into_iter().map(|f| f.label);
        let labels: Vec<_> = labels.filter(|l| l.contains(" · ")).collect();
        assert!(labels[0].ends_with(" · 1/2") && labels[1].ends_with(" · 2/2"));
    });
    // The person has one reference still: their gallery shows the image once.
    with_db(&workspace, &cx, |db| {
        let citation = db.get_citation_from_handle(&second).unwrap();
        assert_eq!(citation.media_list.len(), 2);
        let document = Document::build(db, &MediaPaths::of(db), &image).unwrap();
        assert_eq!(document.people.len(), 2);
    });

    // The new frame is the one drawn again; then the first one, chosen on the card.
    click("document-record-frame-1", &mut cx);
    let end = [0, 0, 45, 30];
    view.update(&mut cx, |v, cx| v.drag_percent((0, 0), (45, 30), cx));
    cx.run_until_parked();
    assert_eq!(frames(&cx), [start, end]);
    click("document-part-1-0", &mut cx);
    click("document-record-frame-1", &mut cx);
    let start = [50, 65, 100, 95];
    view.update(&mut cx, |v, cx| v.drag_percent((50, 65), (100, 95), cx));
    cx.run_until_parked();
    assert_eq!(frames(&cx), [start, end]);

    // Both are read, in their order, as one transcription.
    view.update_in(&mut cx, |v, window, cx| {
        v.open_reading(Some(&second), window, cx);
        let reading = v.reading.clone().expect("the reading");
        assert_eq!(reading.read(cx).areas(), [Some(start), Some(end)]);
        cx.emit(ReadingEvent::Keep(vec![
            "The start".into(),
            "the end".into(),
        ]));
    });
    cx.run_until_parked();
    with_db(&workspace, &cx, |db| {
        let text = of_citation(db, &second).unwrap().get();
        assert!(text.starts_with("The start") && text.ends_with("the end"));
    });
    view.update(&mut cx, |v, cx| {
        v.reading = None;
        cx.notify();
    });
    cx.run_until_parked();

    click("document-unframe-1-1", &mut cx);
    assert_eq!(frames(&cx), [start]);

    // The rest is on another image: it is added to the record, shown, and framed there.
    let next = image_file(&dir, "next.png", 90);
    view.update(&mut cx, |_, cx| {
        cx.emit(DocumentEvent::GoesOn(second.clone(), vec![next]))
    });
    cx.run_until_parked();
    let view = workspace.read_with(&cx, |ws, _| ws.document().cloned().unwrap());
    let other = view.read_with(&cx, |v, cx| {
        assert_ne!(v.document.handle, image);
        assert_eq!(v.strip.len(), 2);
        assert_eq!(v.back_label, "Close");
        assert_eq!(v.cards.read(cx).opened(), Some(0));
        assert_eq!(v.drawing, Some(DrawTarget::Frame(0)));
        v.document.handle.clone()
    });
    view.update(&mut cx, |v, cx| v.drag_percent((0, 0), (50, 30), cx));
    cx.run_until_parked();
    view.read_with(&cx, |v, _| {
        let parts = v.document.parts_of(0).into_iter();
        let parts: Vec<_> = parts.map(|p| (p.media, p.area)).collect();
        let (one, two) = (Some(start), Some([0, 0, 50, 30]));
        assert_eq!(parts, [(image.clone(), one), (other.clone(), two)]);
    });
    // Back to the first image, by its card.
    click("document-part-0-0", &mut cx);
    let view = workspace.read_with(&cx, |ws, _| ws.document().cloned().unwrap());
    view.read_with(&cx, |v, cx| {
        assert_eq!(v.document.handle, image);
        assert_eq!(v.cards.read(cx).opened(), Some(1));
    });
    // The first record has not changed.
    with_db(&workspace, &cx, |db| {
        let citation = db.get_citation_from_handle(&first).unwrap();
        assert_eq!(citation.media_list.len(), 1);
    });
}

/// "Edit the media" has the same cards: a frame is saved at once, what is typed goes with Save, and the records and the people of the cards are not said again under "Used by".
#[gpui::test]
async fn the_media_editor_has_the_cards(cx: &mut TestAppContext) {
    use saga_app::records::editor::frame::EditorEvent;
    use saga_app::shell::open_editor::OpenEditor;
    let dir = TempDir::new("image-record-editor");
    let file = image_file(&dir, "register.png", 200);
    let mut made = None;
    let (workspace, mut cx) = open(cx, &dir, |db| made = Some(two_records(db, &file))).await;
    let (image, [_, second]) = made.unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(saga_db::dbconst::ObjKey::Media, &image, window, cx)
    });
    cx.run_until_parked();
    let editor = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| match ws.editor() {
            Some(OpenEditor::Media(editor)) => Some(editor.clone()),
            _ => None,
        })
    };
    let save = |cx: &mut VisualTestContext| {
        let shown = workspace.read_with(cx, |ws, _| ws.editor().cloned());
        let event = EditorEvent::Save { another: false };
        match shown {
            Some(OpenEditor::Media(e)) => e.update(cx, |_, cx| cx.emit(event)),
            Some(OpenEditor::Record(e)) => e.update(cx, |_, cx| cx.emit(event)),
            _ => panic!("another editor"),
        }
        cx.run_until_parked();
    };
    let media = editor(&cx).expect("the media editor");
    assert!(cx.debug_bounds("section-media-backrefs").is_none());
    click("document-record-head-1", &mut cx);
    click("document-record-extend-1", &mut cx);
    media.read_with(&cx, |e, cx| assert!(e.picture.read(cx).is_framing()));
    let picture = media.read_with(&cx, |e, _| e.picture.clone());
    picture.update(&mut cx, |p, cx| {
        p.stop_framing(cx);
        cx.emit(PictureEvent::Framed(0, [0, 0, 45, 25]));
    });
    cx.run_until_parked();
    with_db(&workspace, &cx, |db| {
        let citation = db.get_citation_from_handle(&second).unwrap();
        let frames: Vec<_> = citation.media_list.iter().map(|r| r.rect).collect();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[1], Some([0, 0, 45, 25]));
        let document = Document::build(db, &MediaPaths::of(db), &image).unwrap();
        assert_eq!(document.frames_of(1), [[50, 60, 100, 95], [0, 0, 45, 25]]);
    });

    // The number typed waits for Save, and goes with it.
    media.update_in(&mut cx, |e, window, cx| {
        let cards = e.cards.clone();
        cards.update(cx, |c, cx| c.type_record(1, "page 3", "10", window, cx));
    });
    cx.run_until_parked();
    let page = |cx: &VisualTestContext| {
        with_db(&workspace, cx, |db| {
            db.get_citation_from_handle(&second).unwrap().page
        })
    };
    assert_eq!(page(&cx), "page 3");

    // The citation opens over it, and comes back to it.
    click("document-citation-1", &mut cx);
    assert!(editor(&cx).is_none());
    save(&mut cx);
    assert_eq!(editor(&cx).as_ref(), Some(&media));
    save(&mut cx);
    assert_eq!(page(&cx), "page 3, record no. 10");
    with_db(&workspace, &cx, |db| {
        let media = db.get_media_from_handle(&image).unwrap();
        assert!(media.citation_list.is_empty());
    });
}

/// Someone with two records on one view, the second with the smaller number: each keeps its own frame, on the image and on the sheet, and a frame drawn again stays with its record.
#[test]
fn two_records_of_one_person() {
    let dir = TempDir::new("one-person");
    let file = image_file(&dir, "register.png", 200);
    let mut db = common::example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let [(person, birth), _] = people(&db);
    let mut form = RecordForm {
        person: person.clone(),
        event: RecordEvent::Known(birth.clone()),
        source: RecordSource::Title("Register of Valbrune".to_owned()),
        link: None,
        page: "page 3, record no. 8".to_owned(),
        confidence: Citation::CONF_NORMAL,
        note: String::new(),
        images: vec![FormImage::File(RecordFile::Chosen(file))],
        frames: vec![(0, [50, 0, 100, 30])],
    };
    let first = add(&mut db, &form, &Wording::default()).unwrap().unwrap();
    let image = first.media[0].clone();
    form.images = first.media.into_iter().map(FormImage::Tree).collect();
    form.event = RecordEvent::New(EventType::BAPTISM);
    form.page = "page 3, record no. 3".to_owned();
    form.frames = vec![(0, [0, 40, 50, 60])];
    let second = add(&mut db, &form, &Wording::default()).unwrap().unwrap();
    let frame = |db: &DbGeneric, record: &str| {
        let document = Document::build(db, &MediaPaths::of(db), &image).unwrap();
        let at = document.records().find(|(_, c, _)| c.handle == record);
        let framed = &document.people[document.frame_of(at.unwrap().0).unwrap()];
        (framed.ref_index, framed.rect.unwrap())
    };
    assert_eq!(frame(&db, &first.citation).1, [50, 0, 100, 30]);
    let (index, rect) = frame(&db, &second.citation);
    assert_eq!(rect, [0, 40, 50, 60]);
    // The frame is drawn again from the list of the people.
    let wider = [0, 40, 50, 70];
    save_region(&mut db, &person, &image, Some(index), Some(wider), None).unwrap();
    assert_eq!(frame(&db, &second.citation), (index, wider));
    assert_eq!(frame(&db, &first.citation).1, [50, 0, 100, 30]);
}

/// A record over two images has a frame on each: framing the second one leaves the first, before the record is saved and after.
#[gpui::test]
async fn a_record_is_framed_on_each_of_its_images(cx: &mut TestAppContext) {
    let dir = TempDir::new("two-frames");
    let files = [("one.png", 200), ("two.png", 210)].map(|(n, w)| image_file(&dir, n, w));
    let mut wedding = None;
    let (workspace, mut cx) = open(cx, &dir, |db| {
        // A wedding both spouses are in, as the record of a union.
        let family = db.iter_families().filter_map(Result::ok).find_map(|f| {
            let spouse = f.father_handle.clone()?;
            f.mother_handle.as_ref()?;
            let (event, _) = saga_usecases::record_form::events_of(db, &spouse)
                .into_iter()
                .find(|(_, of)| of.as_ref() == f.handle.as_ref())?;
            Some((spouse, event.handle?))
        });
        wedding = family;
    })
    .await;
    let (spouse, event) = wedding.expect("a union with an event");
    let (first, second) = ([50, 60, 100, 95], [0, 5, 45, 25]);
    let add = |frames: &[(usize, [i32; 4])], cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, window, cx| {
            ws.add_record(&spouse, &event, window, cx)
        });
        cx.run_until_parked();
        let view = screen(&workspace, cx);
        view.update_in(cx, |v, window, cx| {
            v.choose_files(files.to_vec(), window, cx);
            v.type_fields(
                Some("Register of Valbrune"),
                "views 5 and 6",
                "8",
                window,
                cx,
            );
        });
        let picture = view.read_with(cx, |v, _| v.picture.clone());
        for (index, rect) in frames {
            click(["add-record-view-0", "add-record-view-1"][*index], cx);
            if !picture.read_with(cx, |p, _| p.is_framing()) {
                click("add-record-frame", cx);
            }
            picture.update(cx, |p, cx| {
                assert_eq!(p.index(), *index);
                p.stop_framing(cx);
                cx.emit(PictureEvent::Framed(*index, *rect));
            });
            cx.run_until_parked();
        }
        click("add-record-save", cx);
        with_db(&workspace, cx, |db| citations(db, &event).pop().unwrap())
    };
    let framed = |record: &Citation, cx: &VisualTestContext| {
        with_db(&workspace, cx, |db| {
            let record = db.get_citation_from_handle(record.handle.as_ref().unwrap());
            let record = record.unwrap();
            let images: Vec<_> = record
                .media_list
                .iter()
                .map(|r| r.r#ref.clone().unwrap())
                .collect();
            let shown = images.iter().map(|image| {
                let document = Document::build(db, &MediaPaths::of(db), image).unwrap();
                let at = document.records().next().unwrap().0;
                document.frames_of(at)
            });
            (images.clone(), shown.collect::<Vec<_>>())
        })
    };

    let record = add(&[(0, first), (1, second)], &mut cx);
    assert_eq!(framed(&record, &cx).1, [vec![first], vec![second]]);
    click("record-toast-undo", &mut cx);

    // Only the first one is framed: the second one is, later, from its card beside the image.
    let record = add(&[(0, first)], &mut cx);
    let (images, frames) = framed(&record, &cx);
    assert_eq!(frames, [vec![first], vec![]]);
    viewer(&workspace, &images[0], &mut cx);
    click("document-part-0-1", &mut cx);
    let view = workspace.read_with(&cx, |ws, _| ws.document().cloned().unwrap());
    view.read_with(&cx, |v, _| assert_eq!(v.document.handle, images[1]));
    click("document-record-frame-0", &mut cx);
    view.update(&mut cx, |v, cx| v.drag_percent((0, 5), (45, 25), cx));
    cx.run_until_parked();
    assert_eq!(framed(&record, &cx).1, [vec![first], vec![second]]);
}

/// The card of the record being added is that of a saved one: whom and what it is about, its images, and its actions. An image is added after the others, the frame is extended to the next one without a frame, then on the same image, and an image taken off goes with its frames.
#[gpui::test]
async fn the_card_of_a_record_being_added(cx: &mut TestAppContext) {
    let dir = TempDir::new("add-record-card");
    let [one, two, three] = [("one.png", 200), ("two.png", 210), ("three.png", 220)]
        .map(|(n, w)| image_file(&dir, n, w));
    let (workspace, mut cx) = open(cx, &dir, |_| {}).await;
    let [(person, birth), _] = with_db(&workspace, &cx, people);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.add_record(&person, &birth, window, cx)
    });
    cx.run_until_parked();
    let view = screen(&workspace, &cx);
    let give = |file: &Path, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            v.choose_files(vec![file.to_owned()], window, cx);
        });
        cx.run_until_parked();
    };
    let picture = view.read_with(&cx, |v, _| v.picture.clone());
    let state = |cx: &VisualTestContext| picture.read_with(cx, |p, _| (p.index(), p.is_framing()));
    let draw = |rect: [i32; 4], cx: &mut VisualTestContext| {
        picture.update(cx, |p, cx| {
            assert!(p.stop_framing(cx), "a frame is being drawn");
            cx.emit(PictureEvent::Framed(p.index(), rect));
        });
        cx.run_until_parked();
    };
    let frames = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.frames.all());
    let (a, b, c) = ([50, 60, 100, 95], [0, 5, 45, 25], [0, 30, 45, 40]);

    give(&one, &mut cx);
    assert!(cx.debug_bounds("add-record-view-0").is_none());
    assert_eq!(state(&cx), (0, true));
    // Nothing to extend yet; giving up leaves the image as it was.
    assert!(cx.debug_bounds("add-record-extend").is_none());
    click("add-record-stop", &mut cx);
    assert_eq!(state(&cx), (0, false));
    click("add-record-frame", &mut cx);
    draw(a, &mut cx);

    // The second image comes after the first one, which keeps its frame, and is ready to be framed. The same file again changes nothing.
    give(&two, &mut cx);
    assert_eq!(state(&cx), (1, true));
    give(&two, &mut cx);
    assert_eq!(view.read_with(&cx, |v, _| v.given().len()), 2);
    // A click on the line of the first one shows it, without drawing.
    click("add-record-part-0", &mut cx);
    assert_eq!(state(&cx), (0, false));
    click("add-record-extend", &mut cx);
    assert_eq!(state(&cx), (1, true));
    draw(b, &mut cx);
    assert_eq!(frames(&cx), [(0, a), (1, b)]);

    // Every image is framed: the record goes on over the page shown.
    click("add-record-extend", &mut cx);
    assert_eq!(state(&cx), (1, true));
    draw(c, &mut cx);
    assert_eq!(frames(&cx), [(0, a), (1, b), (1, c)]);
    // The frame drawn last is the current one: it is drawn again.
    let c = [0, 30, 45, 45];
    click("add-record-frame", &mut cx);
    draw(c, &mut cx);
    assert_eq!(frames(&cx), [(0, a), (1, b), (1, c)]);
    // It can be taken away alone.
    click("add-record-unframe-2", &mut cx);
    assert_eq!(frames(&cx), [(0, a), (1, b)]);
    click("add-record-extend", &mut cx);
    draw(c, &mut cx);

    // An image added by mistake is taken off, the others stay.
    give(&three, &mut cx);
    draw(a, &mut cx);
    click("add-record-part-0", &mut cx);
    give(&three, &mut cx);
    click("add-record-view-2", &mut cx);
    click("add-record-take-off", &mut cx);
    assert_eq!(view.read_with(&cx, |v, _| v.given().len()), 2);
    assert_eq!(frames(&cx), [(0, a), (1, b), (1, c)]);

    // The link is given on the card: what is no address is refused there.
    let address = "https://archives.example.org/register/12";
    click("add-record-add-link", &mut cx);
    for link in ["view 12", address] {
        view.update_in(&mut cx, |v, window, cx| {
            v.write_link(link, window, cx);
            v.add_link(cx);
            assert_eq!(v.error.is_none(), link == address);
        });
    }
    cx.run_until_parked();
    assert!(cx.debug_bounds("add-record-add-link").is_none());
    click("add-record-open", &mut cx);
    assert_eq!(cx.opened_url().as_deref(), Some(address));

    click("add-record-save", &mut cx);
    with_db(&workspace, &cx, |db| {
        let record = citations(db, &birth).pop().expect("the record");
        let areas: Vec<_> = record.media_list.iter().map(|r| r.rect).collect();
        assert_eq!(areas, [Some(a), Some(b), Some(c)]);
        assert_eq!(record.media_list[1].r#ref, record.media_list[2].r#ref);
        assert_eq!(saga_usecases::citation_links::of(db, &record), [address]);
        // The person has each image once.
        let person = db.get_person_from_handle(&person).unwrap();
        let images = person.get_media_list().iter();
        let own = images.filter(|r| r.r#ref == record.media_list[1].r#ref);
        assert_eq!(own.count(), 1);
    });
}

/// An image put by mistake on the source that names someone else's tree: that source is not a record of the image, does not take the frame, and the image is taken off it in one click.
#[gpui::test]
async fn the_tree_of_someone_is_not_a_record(cx: &mut TestAppContext) {
    let dir = TempDir::new("tree-not-record");
    let file = image_file(&dir, "register.png", 200);
    let mut made = None;
    let (workspace, mut cx) = open(cx, &dir, |db| {
        let (image, [first, second]) = two_records(db, &file);
        let source = db.get_citation_from_handle(&first).unwrap().source_handle;
        // The first one, whose person is framed, is of the tree of Paul.
        let mut source = Source {
            handle: None,
            saga_id: None,
            title: "Arbre de Paul".into(),
            author: "Paul".into(),
            ..db.get_source_from_handle(&source.unwrap()).unwrap()
        };
        edit::save_source(db, &mut source).unwrap();
        let mut citation = db.get_citation_from_handle(&first).unwrap();
        citation.source_handle = source.handle;
        citation.page = "Louis Moreau".into();
        edit::save_citation(db, &mut citation).unwrap();
        made = Some((image, first, second));
    })
    .await;
    let (image, tree, record) = made.unwrap();
    let view = viewer(&workspace, &image, &mut cx);
    let at = view.read_with(&cx, |v, _| {
        let records: Vec<_> = v.document.records().collect();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].1.handle, record);
        let mut citations = v.document.citations.iter();
        citations
            .position(|c| c.handle == tree)
            .expect("it is shown")
    });
    assert!(cx.debug_bounds("document-take-off-0").is_some());
    assert_eq!(at, 1);
    click("document-take-off-1", &mut cx);
    with_db(&workspace, &cx, |db| {
        assert!(
            db.get_citation_from_handle(&tree)
                .unwrap()
                .media_list
                .is_empty()
        );
        assert_eq!(records_on(db, &image), std::slice::from_ref(&record));
    });
    assert!(cx.debug_bounds("document-take-off-1").is_none());
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    with_db(&workspace, &cx, |db| {
        assert_eq!(
            db.get_citation_from_handle(&tree).unwrap().media_list.len(),
            1
        );
    });
}

/// The old transcriptions: listed first, moved where the user says after a copy of the tree, and all back with Undo.
#[gpui::test]
async fn the_transcriptions_are_tidied(cx: &mut TestAppContext) {
    let dir = TempDir::new("tidy-transcriptions");
    let file = image_file(&dir, "register.png", 200);
    let mut made = None;
    let (workspace, mut cx) = open(cx, &dir, |db| {
        let (image, records) = two_records(db, &file);
        keep(db, &Holder::Media(image.clone()), "An old text").unwrap();
        made = Some((image, records));
    })
    .await;
    let (image, [first, second]) = made.unwrap();
    // The viewer still shows it, and leads to the tool.
    let view = viewer(&workspace, &image, &mut cx);
    view.read_with(&cx, |v, _| {
        assert_eq!(
            v.document.transcription.as_ref().unwrap().original,
            "An old text"
        );
    });
    view.update(&mut cx, |v, cx| {
        v.leave(DocumentEvent::TidyTranscriptions, cx)
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let model = tools.read_with(&cx, |v, _| v.transcriptions.clone().expect("the list"));
    assert_eq!(model.lines.len(), 1);
    assert_eq!(model.lines[0].names.len(), 2);
    // Two records: the user says which.
    assert!(model.moves().is_empty());
    assert!(cx.debug_bounds("transcriptions-line-0").is_some());
    tools.update(&mut cx, |v, cx| v.choose_transcription(0, 1, cx));
    let moves = tools.read_with(&cx, |v, _| v.transcriptions.as_ref().unwrap().moves());
    let copies = || {
        let files = std::fs::read_dir(&dir.0).unwrap().flatten();
        let names = files
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == "saga"));
        names.collect::<Vec<_>>()
    };
    assert_eq!(copies().len(), 1);
    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::TranscriptionsApply(moves), cx)
    });
    cx.run_until_parked();
    tools.read_with(&cx, |v, _| {
        assert!(v.errors.is_empty(), "{:?}", v.errors);
        assert!(v.messages.contains_key(&ToolId::Transcriptions));
        assert!(v.transcriptions.as_ref().unwrap().lines.is_empty());
    });
    with_db(&workspace, &cx, |db| {
        assert_eq!(of_citation(db, &second).unwrap().get(), "An old text");
        assert!(of_citation(db, &first).is_none());
        assert!(transcript(db, &image).is_none());
    });
    let original = dir.file("example.saga");
    let copy = copies()
        .into_iter()
        .find(|p| *p != original)
        .expect("a copy");
    let mut before = DbGeneric::load(&copy, true).unwrap();
    assert_eq!(transcript(&before, &image).unwrap().get(), "An old text");
    before.close().unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    with_db(&workspace, &cx, |db| {
        assert_eq!(transcript(db, &image).unwrap().get(), "An old text");
        assert!(of_citation(db, &second).is_none());
    });
}
