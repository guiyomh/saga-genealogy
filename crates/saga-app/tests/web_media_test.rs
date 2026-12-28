//! "Download the web images" of the media screen (`saga_app::media::web_media`, a Saga addition), and the reports on images still on the web. No request leaves the computer: the images are in the cache already, and the addresses are those of a closed port.

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{TempDir, example_saga};
use gpui::{AppContext, TestAppContext, VisualTestContext};
use saga_app::media::media_list::MediaList;
use saga_app::media::remote_media;
use saga_app::media::thumbnails::Thumbnails;
use saga_app::records::list::model::ListModel;
use saga_app::records::list::view::ListEvent;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_calc::tool::recordimage::ImageError;
use saga_calc::tool::recordimagebatch::Left;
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
    assert_eq!(
        process_media_path_full(&db, url),
        saga_model::path::text(&copy)
    );
}

/// Ask for the web images of a tree, the network being `answer`; the addresses asked with the second of each, and the batch at its end. The media screen, which makes thumbnails, is not opened.
async fn batch(
    cx: &mut TestAppContext,
    path: &Path,
    answer: impl Fn(&str) -> Result<Vec<u8>, ImageError> + Send + Sync + 'static,
) -> (Vec<(u64, String)>, saga_app::media::web_media::WebBatch) {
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
    let opened = session::open_tree(path, false).unwrap();
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = asked.clone();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.web_request = Arc::new(move |url| {
            log.lock().unwrap().push(url.to_owned());
            answer(url)
        });
        ws.set_tree(opened, window, cx);
        ws.download_web_images(window, cx);
    });
    let mut times = Vec::new();
    for second in 0..600 {
        cx.run_until_parked();
        times.extend(asked.lock().unwrap().drain(..).map(|url| (second, url)));
        let batch = workspace.read_with(&cx, |ws, _| ws.web_batch.clone().unwrap());
        if batch.ended {
            return (times, batch);
        }
        cx.executor().advance_clock(Duration::from_secs(1));
    }
    panic!("the batch does not end");
}

/// Two archives: the Nord, 10 images at most, and the Aisne, 5 s between two requests.
const NORD: &str = "https://archivesdepartementales.lenord.fr/image";
const AISNE: &str = "https://archives.aisne.fr/image";

fn numbered(site: &str, count: usize) -> Vec<(String, String)> {
    (1..=count)
        .map(|n| (format!("Page {n}"), format!("{site}/{n}.png")))
        .collect()
}

fn tree_of(dir: &TempDir, media: &[(String, String)]) -> PathBuf {
    let media: Vec<(&str, &str)> = media.iter().map(|(t, u)| (&**t, &**u)).collect();
    tree(dir, &media)
}

fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(2, 2, image::Rgb([1, 2, 3]))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

/// The archives are spared as by the batch of record images: a wait between two requests, longer when their robots.txt asks, and at most 10 images from the Nord.
#[gpui::test]
async fn web_images_spare_the_archives(cx: &mut TestAppContext) {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("web-pace");
    let mut media = numbered(NORD, 12);
    media.extend(numbered(AISNE, 3));
    let (asked, batch) = batch(cx, &tree_of(&dir, &media), |_| Ok(png())).await;
    let seconds = |site: &str| -> Vec<u64> {
        asked
            .iter()
            .filter(|(_, url)| url.starts_with(site))
            .map(|(second, _)| *second)
            .collect()
    };
    let (nord, aisne) = (seconds(NORD), seconds(AISNE));
    assert_eq!((nord.len(), aisne.len()), (10, 3));
    assert!(nord.windows(2).all(|w| w[1] > w[0]), "{nord:?}");
    assert!(aisne.windows(2).all(|w| w[1] - w[0] >= 5), "{aisne:?}");
    assert_eq!(batch.kept, 13);
    assert_eq!(batch.left, [Left::Limit, Left::Limit]);
    let line = batch.line();
    assert!(
        line.note
            .contains("left for another batch, to spare the archive: 2")
    );
}

/// A site that refuses is not asked again.
#[gpui::test]
async fn web_images_leave_a_site_that_refuses(cx: &mut TestAppContext) {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("web-refused");
    let site = "https://photos.example";
    let path = tree_of(&dir, &numbered(site, 3));
    let (asked, batch) = batch(cx, &path, |_| Err(ImageError::Refused(403))).await;
    assert_eq!(asked.len(), 1);
    assert_eq!((batch.kept, batch.problems.len()), (0, 1));
    assert_eq!(batch.left, [Left::Stopped, Left::Stopped]);
}

/// The thumbnails of the media screen ask nothing of an archive: they come from the cache.
#[test]
fn thumbnails_do_not_ask_the_archives() {
    let missing = |name: &str, url: &str| {
        let dir = TempDir::new(name);
        let db = DbGeneric::load(&tree(&dir, &[("Page", url)]), true).unwrap();
        let mut list = MediaList::new(Thumbnails::from_config());
        list.load(&db);
        assert_eq!(list.web_images(), 1);
        list.missing_thumbs().is_some()
    };
    let archive = format!("{NORD}/thumbnail.png");
    assert!(!missing("web-thumb-archive", &archive));
    assert!(missing("web-thumb-other", "https://photos.example/t.png"));
    cache(&archive, 50);
    assert!(missing("web-thumb-cached", &archive));
}
