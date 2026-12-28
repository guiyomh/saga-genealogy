//! "Download the images" of the citations ticked in the sources screen (`saga_app::media::image_batch`, `Workspace::download_images`, a Saga addition). The order and the pace are tested in `crates/saga-calc/tests/recordimagebatch_test.rs`. No request is made: the answers are the test's, the clock is GPUI's test clock.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use saga_app::media::image_batch::{Report, Requests, Wanted, selection};
use saga_app::records::list::model::Row;
use saga_app::records::list::state::ListState;
use saga_app::records::list::view::{ListEvent, ListView};
use saga_app::records::source_list;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_calc::tool::recordimage::{ImageError, RecordImage};
use saga_calc::tool::recordimagebatch::Left;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::mediabase::MediaBase;
use saga_model::src::Source;
use saga_usecases::media::MediaPaths;
use saga_usecases::{edit, record_image};

fn row(handle: &str, depth: usize, has_children: bool, text: &str) -> Row {
    Row {
        handle: handle.into(),
        depth,
        has_children,
        cells: vec![text.into()],
        flags: 1,
        ..Row::default()
    }
}

/// A tick on a row takes the rows under it; the header takes what the filters keep, with what is under it.
#[test]
fn ticks_of_a_hierarchy() {
    let mut rows = vec![
        row("repo", 0, true, "archive"),
        row("s1", 1, true, "lille"),
        row("c1", 2, false, "one"),
        row("c2", 2, false, "two"),
        row("s2", 1, true, "douai"),
        row("c3", 2, false, "three"),
    ];
    for (i, parent) in [(1, "repo"), (2, "s1"), (3, "s1"), (4, "repo"), (5, "s2")] {
        rows[i].parent = Some(parent.into());
    }
    let mut state = ListState::default();
    state.set_rows(rows, true);
    let marks = |state: &ListState| -> Vec<Option<bool>> {
        state.rows.iter().map(|r| state.check_mark(r)).collect()
    };
    let (on, off, some) = (Some(true), Some(false), None);
    state.toggle_check("s1");
    assert_eq!(marks(&state), [some, on, on, on, off, off]);
    state.toggle_check("c1");
    assert_eq!(marks(&state), [some, some, off, on, off, off]);
    // Some are ticked: a click ticks them all, the next one none.
    state.toggle_check("repo");
    assert_eq!(marks(&state), [on; 6]);
    state.toggle_check("repo");
    assert_eq!(marks(&state), [off; 6]);
    // The source "douai" is kept, its citation is not named: it is ticked with it.
    state.set_text("douai");
    state.toggle_all_checks();
    assert_eq!(marks(&state), [some, off, off, off, on, on]);
    // The rows gone take their ticks with them.
    state.set_rows(vec![row("other", 0, false, "x")], true);
    state.sync_checks();
    assert!(state.checked.is_empty());
}

const AISNE: &str = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/";
const NORD: &str = "https://archivesdepartementales.lenord.fr/ark:/33518/zsynthetic01/01234567-89ab-4cde-8f01-2345678900";

/// The example with a source of its own, whose citations have these links; its media are in the test's folder.
fn tree(dir: &TempDir, links: &[String]) -> (std::path::PathBuf, String, Vec<String>) {
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.file("media").to_string_lossy()));
    let mut source = Source::new();
    source.title = "Synthetic register".into();
    edit::save_source(&mut db, &mut source).unwrap();
    let source = source.handle.unwrap();
    let citations = links
        .iter()
        .enumerate()
        .map(|(i, link)| {
            let mut note = saga_calc::tool::normalizesources::link_note(link, link);
            let mut trans = db.transaction_begin("link", false);
            db.add_note(&mut note, &mut trans, true).unwrap();
            db.transaction_commit(&mut trans).unwrap();
            let mut citation = Citation {
                page: format!("view {i}"),
                source_handle: Some(source.clone()),
                note_list: vec![note.handle.unwrap()],
                ..Default::default()
            };
            edit::save_citation(&mut db, &mut citation).unwrap();
            citation.handle.unwrap()
        })
        .collect();
    db.close().unwrap();
    (path, source, citations)
}

const JPEG: &[u8] = b"\xFF\xD8\xFFsynthetic";

/// A manifest of three views.
fn manifest() -> Vec<u8> {
    let canvases: Vec<String> = (1..=3)
        .map(|n| {
            format!(
                r#"{{"@id": "https://archives.example/canvas/{n}", "images": [{{"resource": {{"@id": "https://archives.example/view_{n}.jpg"}}}}]}}"#
            )
        })
        .collect();
    format!(
        r#"{{"sequences": [{{"canvases": [{}]}}]}}"#,
        canvases.join(",")
    )
    .into_bytes()
}

type Log = Arc<Mutex<Vec<String>>>;

async fn open(
    cx: &mut TestAppContext,
    path: &std::path::Path,
    source: &str,
    answer: impl Fn(&str) -> Result<(), ImageError> + Send + Sync + 'static,
) -> (Entity<Workspace>, Entity<ListView>, VisualTestContext, Log) {
    cx.update(gpui_component::init);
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
    let log = Log::default();
    let tree = session::open_tree(path, false).unwrap();
    let (asked, asked_manifest) = (log.clone(), log.clone());
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.image_requests = Requests {
            manifest: Arc::new(move |_| {
                asked_manifest.lock().unwrap().push("manifest".into());
                Ok(manifest())
            }),
            image: Arc::new(move |address| {
                asked.lock().unwrap().push(address.file_name.clone());
                answer(&address.file_name).map(|()| RecordImage {
                    bytes: JPEG.to_vec(),
                    file_name: address.file_name.clone(),
                })
            }),
        };
        ws.set_tree(tree, window, cx);
        ws.set_section(Section::Sources, cx);
    });
    cx.run_until_parked();
    let view = workspace.read_with(&cx, |ws, _| ws.list(Section::Sources).unwrap().clone());
    let source = source.to_owned();
    view.update(&mut cx, |view, cx| {
        view.state.toggle_check(&source);
        cx.emit(ListEvent::Checked);
    });
    cx.run_until_parked();
    (workspace, view, cx, log)
}

/// Let the test's clock run until the batch ends; the seconds it took.
fn finish(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> u64 {
    for second in 0..600 {
        cx.run_until_parked();
        if workspace.read_with(cx, |ws, _| ws.image_batch().unwrap().ended) {
            return second;
        }
        cx.executor().advance_clock(Duration::from_secs(1));
    }
    panic!("the batch does not end");
}

/// Two archives in turn, the manifest of a register read once, an image on the disk not downloaded, a failure told with its citation.
#[gpui::test]
async fn a_batch_downloads_the_images_of_a_source(cx: &mut TestAppContext) {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("image-batch");
    let links = [
        format!("{AISNE}1"),
        format!("{AISNE}2"),
        format!("{AISNE}3"),
        format!("{NORD}01"),
        format!("{NORD}02"),
        "https://www.geneanet.org/registres/view/1000001/12".into(),
    ];
    let (path, source, citations) = tree(&dir, &links);
    // The second view of the Aisne is on the disk already.
    let mut db = DbGeneric::load(&path, false).unwrap();
    let chosen = selection(&db, &[(ObjKey::Source, source.clone())]);
    assert_eq!(
        (chosen.wanted.len(), chosen.have, chosen.no_link),
        (5, 0, 1)
    );
    assert!(chosen.wanted.contains(&Wanted {
        citation: citations[0].clone(),
        link: links[0].clone()
    }));
    let present = record_image::image_path(&MediaPaths::of(&db), &links[1], "view_2.jpg");
    std::fs::create_dir_all(present.parent().unwrap()).unwrap();
    std::fs::write(&present, b"\xFF\xD8\xFFkept").unwrap();
    db.close().unwrap();

    let (workspace, view, mut cx, log) = open(cx, &path, &source, |name| {
        if name.ends_with("02.jpg") {
            Err(ImageError::Network("http status: 404".into()))
        } else {
            Ok(())
        }
    })
    .await;
    assert_eq!(view.read_with(&cx, |v, _| v.images_ready), 5);
    view.update(&mut cx, |_, cx| cx.emit(ListEvent::DownloadImages));
    let took = finish(&workspace, &mut cx);
    // The Aisne: its manifest, then two images; the Nord meanwhile.
    assert_eq!(took, 10);

    let log = log.lock().unwrap().clone();
    let count = |name: &str| log.iter().filter(|l| l.ends_with(name)).count();
    assert_eq!(count("manifest"), 1);
    assert_eq!(count("view_1.jpg") + count("view_3.jpg"), 2);
    assert_eq!(count("view_2.jpg"), 0);
    assert_eq!(log.len(), 5);
    workspace.read_with(&cx, |ws, _| {
        let batch = ws.image_batch().unwrap();
        let count = |r: &Report| batch.reports.iter().filter(|x| *x == r).count();
        assert_eq!((count(&Report::Added), count(&Report::OnDisk)), (3, 1));
        assert_eq!(batch.problems.len(), 1);
        assert_eq!(batch.problems[0].object, citations[4]);
        assert_eq!(batch.problems[0].label, "Synthetic register, view 4");
    });
    assert_eq!(std::fs::read(&present).unwrap(), b"\xFF\xD8\xFFkept");
    let line = view.read_with(&cx, |v, _| v.batch.clone().unwrap());
    assert_eq!(line.title, "Images downloaded: 3");
    assert_eq!(
        line.note,
        "already on the disk: 1 · failed: 1 · without a link Saga can download: 1"
    );
    // Only the one that failed is left to download.
    assert_eq!(view.read_with(&cx, |v, _| v.images_ready), 1);
    view.update(&mut cx, |_, cx| cx.emit(ListEvent::CloseImages));
    cx.run_until_parked();
    assert!(view.read_with(&cx, |v, _| v.batch.is_none()));

    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    let db = DbGeneric::load(&path, false).unwrap();
    let media = |i: usize| {
        let citation = db.get_citation_from_handle(&citations[i]).unwrap();
        citation.get_media_list().len()
    };
    assert_eq!([0, 1, 2, 3, 4, 5].map(media), [1, 1, 1, 1, 0, 0]);
}

/// "Stop" keeps what is done; a site that refuses is asked once.
#[gpui::test]
async fn a_batch_stops(cx: &mut TestAppContext) {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("image-batch-stop");
    let links: Vec<String> = (1..=4).map(|n| format!("{NORD}{n:02}")).collect();
    let (path, source, _) = tree(&dir, &links);
    let refuse = Arc::new(Mutex::new(false));
    let refusing = refuse.clone();
    let (workspace, view, mut cx, log) = open(cx, &path, &source, move |_| {
        if *refusing.lock().unwrap() {
            Err(ImageError::Refused(403))
        } else {
            Ok(())
        }
    })
    .await;
    workspace.update(&mut cx, |ws, _| {
        ws.image_pace.site = Duration::from_secs(5)..=Duration::from_secs(5);
    });
    view.update(&mut cx, |_, cx| cx.emit(ListEvent::DownloadImages));
    cx.run_until_parked();
    assert_eq!(log.lock().unwrap().len(), 1);
    let line = view.read_with(&cx, |v, _| v.batch.clone().unwrap());
    assert_eq!(line.note, "Next request in 5 s, to spare the archive");
    assert!(line.hint.unwrap().starts_with("This is slow on purpose"));
    view.update(&mut cx, |_, cx| cx.emit(ListEvent::StopImages));
    assert!(finish(&workspace, &mut cx) <= 1);
    assert_eq!(log.lock().unwrap().len(), 1);
    let line = view.read_with(&cx, |v, _| v.batch.clone().unwrap());
    assert_eq!(line.title, "Images downloaded: 1");
    assert_eq!(line.note, "not asked for, the batch being stopped: 3");
    assert_eq!(line.hint, None);

    // Another batch takes the three left; the archive refuses the first.
    *refuse.lock().unwrap() = true;
    view.update(&mut cx, |_, cx| cx.emit(ListEvent::DownloadImages));
    finish(&workspace, &mut cx);
    assert_eq!(log.lock().unwrap().len(), 2);
    workspace.read_with(&cx, |ws, _| {
        let batch = ws.image_batch().unwrap();
        assert_eq!(
            batch.problems[0].reason,
            "The archive refuses the request (HTTP 403)."
        );
        assert_eq!(
            batch.reports[1..],
            [Report::Left(Left::Stopped), Report::Left(Left::Stopped)]
        );
    });

    // The tree closed, its batch goes with it.
    *refuse.lock().unwrap() = false;
    view.update(&mut cx, |_, cx| cx.emit(ListEvent::DownloadImages));
    cx.run_until_parked();
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    cx.executor().advance_clock(Duration::from_secs(20));
    cx.run_until_parked();
    assert_eq!(log.lock().unwrap().len(), 3);
    assert!(view.read_with(&cx, |v, _| v.batch.is_none()));
}

/// The boxes are for the citations: the flat list of the repositories has none.
#[test]
fn the_lists_with_boxes() {
    let mut model = source_list::model().unwrap();
    let mut boxes = Vec::new();
    for tab in 0..4 {
        model.set_tab(tab);
        boxes.push(model.checkable());
    }
    assert_eq!(boxes, [true, true, true, false]);
}
