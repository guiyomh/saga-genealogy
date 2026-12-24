//! "Download the web images" of the media screen (`saga_app::web_media`, a Saga addition), and the reports on images still on the web. No request leaves the computer: the images are in the cache already, and the addresses are those of a closed port.

mod common;

use std::path::{Path, PathBuf};

use common::{TempDir, example_saga};
use gpui::{AppContext, TestAppContext, VisualTestContext};
use saga_app::list_view::ListEvent;
use saga_app::shell::{Section, Workspace};
use saga_app::thumbnails::Thumbnails;
use saga_app::{remote_media, session};
use saga_db::generic::DbGeneric;
use saga_model::media::Media;
use saga_reports::report::utils::process_media_path_full;
use saga_usecases::media::{MediaPaths, web_media};

/// Put an image in the cache as the copy of `url`.
fn cache(url: &str, red: u8) -> PathBuf {
    let dir = remote_media::remote_dir(&Thumbnails::from_config().thumb_dir);
    std::fs::create_dir_all(&dir).unwrap();
    let name = saga_db::file::md5_hex(url.as_bytes());
    let path = dir.join(format!("{name}.png"));
    image::RgbImage::from_pixel(4, 3, image::Rgb([red, 30, 30]))
        .save(&path)
        .unwrap();
    path
}

/// Gramps' example with media at these addresses: `(title, URL)`.
fn tree(dir: &TempDir, media: &[(&str, &str)]) -> PathBuf {
    let path = dir.file("tree.saga");
    example_saga(&path);
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.file("photos").to_string_lossy()));
    db.with_txn("web", |db, trans| {
        for (title, url) in media {
            let mut m = Media::new();
            m.path = (*url).to_owned();
            m.mime = "unknown".to_owned();
            m.desc = (*title).to_owned();
            db.add_media(&mut m, trans, true)?;
        }
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    db.close().unwrap();
    path
}

fn by_title(db: &DbGeneric, title: &str) -> Vec<Media> {
    db.iter_media()
        .filter_map(Result::ok)
        .filter(|m| m.desc == title)
        .collect()
}

#[gpui::test]
async fn web_images_become_files(cx: &mut TestAppContext) {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("web-media");
    let (one, two, gone) = (
        "http://127.0.0.1:1/medium.jpg?t=1",
        "http://127.0.0.1:1/medium.jpg?t=2",
        "http://127.0.0.1:1/gone.jpg",
    );
    let copies = [cache(one, 200), cache(two, 90)];
    let path = tree(
        &dir,
        &[
            ("Portrait", one),
            ("Portrait", one),
            ("Portrait", two),
            ("Gone", gone),
        ],
    );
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
    let opened = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.set_tree(opened, window, cx);
        ws.set_section(Section::Media, cx);
    });
    cx.run_until_parked();
    let view = workspace.read_with(&cx, |ws, _| ws.list(Section::Media).unwrap().clone());
    assert_eq!(view.read_with(&cx, |v, _| v.model().web_images()), 4);

    view.update(&mut cx, |_, cx| cx.emit(ListEvent::DownloadWebImages));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        let batch = ws.web_batch.as_ref().unwrap();
        assert!(batch.ended);
        assert_eq!((batch.done, batch.kept), (4, 3));
        assert_eq!(batch.problems.len(), 1);
        assert_eq!(batch.problems[0].label, "Gone");
        let db = &ws.tree().unwrap().db;
        let portraits = by_title(db, "Portrait");
        let mut files: Vec<String> = Vec::new();
        for media in &portraits {
            assert_eq!(media.mime, "image/png");
            assert_eq!(media.checksum.len(), 32);
            assert!(!Path::new(&media.path).is_absolute(), "{}", media.path);
            let full = MediaPaths::of(db).full_path(&media.path).unwrap();
            assert!(Path::new(&full).is_file(), "{full}");
            // The address is not lost.
            assert_eq!(media.attribute_list.len(), 1);
            assert!(media.attribute_list[0].value.starts_with("http://"));
            files.push(media.path.clone());
        }
        // The media of one address share a file; another image of the same title has its own.
        files.sort();
        files.dedup();
        assert_eq!(files.len(), 2);
        // What failed keeps its address.
        assert_eq!(by_title(db, "Gone")[0].path, gone);
        assert_eq!(web_media(db).len(), 1);
    });
    // The cache is clean.
    assert!(copies.iter().all(|c| !c.exists()));
    assert_eq!(view.read_with(&cx, |v, _| v.model().web_images()), 1);

    // One undo gives the addresses back.
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(web_media(&ws.tree().unwrap().db).len(), 4)
    });
}

/// A report reads the copy of an image on the web, when Saga has it.
#[test]
fn reports_read_the_cache() {
    let dir = TempDir::new("web-report");
    let url = "https://photos.example/report.jpg";
    let db = DbGeneric::load(&tree(&dir, &[("Report", url)]), true).unwrap();
    assert_eq!(process_media_path_full(&db, url), url);
    let copy = cache(url, 10);
    assert_eq!(process_media_path_full(&db, url), copy.to_string_lossy());
}
