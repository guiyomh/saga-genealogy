//! Media (batch 7): `saga_app::media::imageutil` (gramps/gen/utils/image.py), `saga_app::media::thumbnails` (gramps/gen/utils/thumbnails.py) and `saga_app::media::selection` (the rules of gramps/gui/widgets/selectionwidget.py) on small images made here and on the images of Gramps' example; then the document view (D5) on example.gramps: a missing file, the picture, zoom, black and white, previous and next, and drawing a region that is saved in a transaction.
//!
//! Gramps has no test of image.py nor thumbnails.py; these tests are Saga's.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::{TempDir, example_saga};
use gpui::{
    AppContext, Modifiers, PinchEvent, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase,
    VisualTestContext, point, px,
};
use image::codecs::jpeg::{JpegEncoder, PixelDensity};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use saga_app::media::document::{Document, FileState};
use saga_app::media::imageutil::{
    DEFAULT_DPI, crop_percentage_to_pixel, crop_percentage_to_subpixel, image_actual_size,
    image_dpi, image_size, resize_to_buffer, resize_to_jpeg, resize_to_jpeg_buffer,
};
use saga_app::media::selection::{
    MAX_SCALE, can_zoom_in, can_zoom_out, drag_region, find_region, minimum_region,
    order_coordinates, real_to_proportional, scale_to_fit,
};
use saga_app::media::thumbnails::{SIZE_LARGE, SIZE_NORMAL, Thumb, Thumbnails};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_model::mediabase::MediaBase;
use saga_usecases::media::MediaPaths;

/// The example's media directory.
fn example_media() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/example/gramps")
        .canonicalize()
        .unwrap()
}

/// A picture of `w` × `h` with a gradient, so that scaling and cropping change it.
fn picture(w: u32, h: u32) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
        Rgb([(x * 255 / w) as u8, (y * 255 / h) as u8, 128])
    }))
}

fn save(dir: &TempDir, name: &str, img: &DynamicImage, format: ImageFormat) -> PathBuf {
    let path = dir.file(name);
    img.save_with_format(&path, format).unwrap();
    path
}

/// CRC-32 of PNG chunks.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn crop_percentages_to_pixels() {
    assert_eq!(
        crop_percentage_to_subpixel(200, 100, [10, 20, 55, 90]),
        // Python gives the same rounding error: 55 / 100.0 * 200.
        [20.0, 20.0, 110.00000000000001, 90.0]
    );
    // Truncated, as Python's int.
    assert_eq!(
        crop_percentage_to_pixel(333, 77, [10, 33, 51, 99]),
        [33, 25, 169, 76]
    );
}

#[test]
fn actual_size_keeps_the_ratio() {
    // A wide image in a square box: full width.
    assert_eq!(image_actual_size(100., 100., 200., 100.), (100., 50.));
    // A tall image: full height.
    assert_eq!(image_actual_size(100., 100., 100., 400.), (25., 100.));
}

#[test]
fn size_and_dpi() {
    let dir = TempDir::new("media-size");
    let png = save(&dir, "a.png", &picture(200, 100), ImageFormat::Png);
    assert_eq!(image_size(&png), (200, 100));
    assert_eq!(image_size(&dir.file("none.png")), (0, 0));
    assert_eq!(image_size(&dir.file("recent-files.json")), (0, 0));
    // No resolution in the header: 96 dpi.
    assert_eq!(image_dpi(&png), DEFAULT_DPI);
    assert_eq!(image_dpi(&dir.file("none.png")), DEFAULT_DPI);

    // A PNG with a pHYs chunk: 5906 dots per metre is 150 dpi.
    let mut bytes = std::fs::read(&png).unwrap();
    let mut chunk = b"pHYs".to_vec();
    chunk.extend(5906u32.to_be_bytes());
    chunk.extend(3937u32.to_be_bytes());
    chunk.push(1);
    let mut full = 9u32.to_be_bytes().to_vec();
    full.extend(&chunk);
    full.extend(crc32(&chunk).to_be_bytes());
    bytes.splice(33..33, full);
    let phys = dir.file("phys.png");
    std::fs::write(&phys, bytes).unwrap();
    let (x, y) = image_dpi(&phys);
    assert!(
        (x - 150.01).abs() < 0.01 && (y - 100.0).abs() < 0.01,
        "{x} {y}"
    );
    assert_eq!(image_size(&phys), (200, 100));

    // A JPEG with a JFIF density in dots per inch.
    let jpeg = dir.file("a.jpg");
    let mut out = std::fs::File::create(&jpeg).unwrap();
    let mut encoder = JpegEncoder::new_with_quality(&mut out, 90);
    encoder.set_pixel_density(PixelDensity::dpi(200));
    encoder.encode_image(&picture(64, 32)).unwrap();
    drop(out);
    assert_eq!(image_dpi(&jpeg), (200.0, 200.0));
    assert_eq!(image_size(&jpeg), (64, 32));

    // Gramps' own example image: 500 × 347 at 300 dpi.
    let example = example_media().join("1897_expeditionsmannschaft_rio_a.jpg");
    assert_eq!(image_size(&example), (500, 347));
    assert_eq!(image_dpi(&example), (300.0, 300.0));
}

#[test]
fn resize_and_crop() {
    let dir = TempDir::new("media-resize");
    let png = save(&dir, "a.png", &picture(200, 100), ImageFormat::Png);
    let out = dir.file("out.jpg");
    resize_to_jpeg(&png, &out, 50, 50, None).unwrap();
    assert_eq!(
        image::guess_format(&std::fs::read(&out).unwrap()).unwrap(),
        ImageFormat::Jpeg
    );
    assert_eq!(image_size(&out), (50, 25));
    // The left half is a square: 50 × 50.
    resize_to_jpeg(&png, &out, 50, 50, Some([0, 0, 50, 100])).unwrap();
    assert_eq!(image_size(&out), (50, 50));
    // An empty crop is ignored.
    resize_to_jpeg(&png, &out, 50, 50, Some([30, 30, 30, 60])).unwrap();
    assert_eq!(image_size(&out), (50, 25));
    let scaled = resize_to_buffer(&png, [40, 40], Some([50, 0, 100, 100])).unwrap();
    assert_eq!((scaled.width(), scaled.height()), (40, 40));
    // The right half of the gradient is red.
    assert!(scaled.to_rgb8().get_pixel(20, 20)[0] > 150);
    let data = resize_to_jpeg_buffer(&png, [100, 100], None).unwrap();
    assert!(data.starts_with(&[0xff, 0xd8]));
    assert!(resize_to_jpeg(&dir.file("none.png"), &out, 10, 10, None).is_err());
}

#[test]
fn thumbnail_paths() {
    let thumbs = Thumbnails::new("/cache/thumb");
    // The MD5 of the path, and of the path with Python's str of the rectangle.
    assert_eq!(
        thumbs.build_thumb_path("/a/b.jpg", None, SIZE_NORMAL),
        PathBuf::from("/cache/thumb/normal/13b7cf79c88a1e69c00837221ab2ea93.png")
    );
    assert_eq!(
        thumbs.build_thumb_path("/a/b.jpg", Some(&[15, 27, 25, 43]), SIZE_LARGE),
        PathBuf::from("/cache/thumb/large/073625a80c806706e6fc1a9b6a63b9d2.png")
    );
}

#[test]
fn thumbnail_cache() {
    let dir = TempDir::new("media-thumbs");
    let thumbs = Thumbnails::new(dir.file("thumb"));
    let png = save(&dir, "a.png", &picture(200, 100), ImageFormat::Png);
    let src = png.to_string_lossy().into_owned();

    assert_eq!(
        thumbs.get_thumbnail_path(
            &dir.file("none.png").to_string_lossy(),
            None,
            None,
            SIZE_NORMAL
        ),
        Thumb::Missing
    );
    assert_eq!(
        thumbs.get_thumbnail_path("https://example.org/a.png", None, None, SIZE_NORMAL),
        Thumb::Url
    );
    let text = dir.file("a.txt");
    std::fs::write(&text, "not an image").unwrap();
    assert_eq!(
        thumbs.get_thumbnail_path(&text.to_string_lossy(), None, None, SIZE_NORMAL),
        Thumb::Document
    );

    assert!(thumbs.cached(&src, None, SIZE_NORMAL).is_none());
    // The longest side is 96 pixels (normal) or 180 (large); the mime type is guessed from the name.
    let normal = thumbs.get_thumbnail_path(&src, None, None, SIZE_NORMAL);
    let normal = normal.file().unwrap();
    assert_eq!(normal, thumbs.build_thumb_path(&src, None, SIZE_NORMAL));
    assert_eq!(image::open(normal).unwrap().width(), 96);
    assert_eq!(image_size(normal), (96, 48));
    assert_eq!(
        thumbs.cached(&src, None, SIZE_NORMAL).as_deref(),
        Some(normal)
    );
    let large = thumbs.get_thumbnail_path(&src, Some("image/png"), None, SIZE_LARGE);
    assert_eq!(image_size(large.file().unwrap()), (180, 90));
    // A region: the left half, corners in any order.
    let region = thumbs.get_thumbnail_path(&src, None, Some(&[50, 100, 0, 0]), SIZE_NORMAL);
    assert_eq!(image_size(region.file().unwrap()), (96, 96));

    // A source newer than its thumbnail: the cache does not give it, and it is made again.
    let file = std::fs::File::options().write(true).open(&png).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(60))
        .unwrap();
    drop(file);
    assert!(thumbs.cached(&src, None, SIZE_NORMAL).is_none());
    std::fs::remove_file(normal).unwrap();
    save(&dir, "a.png", &picture(100, 200), ImageFormat::Png);
    let again = thumbs.get_thumbnail_path(&src, None, None, SIZE_NORMAL);
    assert_eq!(image_size(again.file().unwrap()), (48, 96));
}

#[test]
fn selection_rules() {
    assert_eq!(scale_to_fit(200., 100., 100., 100.), 0.5);
    assert_eq!(scale_to_fit(100., 200., 100., 100.), 0.5);
    assert_eq!(order_coordinates((30, 5), (10, 40)), [10, 5, 30, 40]);
    assert!(minimum_region((0., 0.), (10., 10.)));
    assert!(!minimum_region((0., 0.), (9., 50.)));
    // Python rounds halves to even.
    assert_eq!(real_to_proportional((200, 200), (5., 7.)), (2, 4));
    // The smallest region under the point.
    let regions = [[0, 0, 100, 100], [10, 10, 40, 40], [20, 20, 30, 30]];
    assert_eq!(find_region(&regions, 25, 25), Some(2));
    assert_eq!(find_region(&regions, 15, 15), Some(1));
    assert_eq!(find_region(&regions[1..], 80, 80), None);
    // Zoom limits: up to eight screen pixels for one of the image (Saga's, not Gramps' 2000 pixels), and over 50 pixels.
    assert!(can_zoom_in(7.9));
    assert!(!can_zoom_in(MAX_SCALE));
    assert!(can_zoom_out((100, 100), 1.0));
    assert!(!can_zoom_out((100, 30), 0.5));
    // A drag: ordered, kept in the image, in percent; too short on screen is no region.
    assert_eq!(
        drag_region((200, 100), (150., 80.), (-20., 10.), (0., 0.), (50., 50.)),
        Some([0, 10, 75, 80])
    );
    assert_eq!(
        drag_region((200, 100), (0., 0.), (100., 50.), (0., 0.), (5., 50.)),
        None
    );
}

/// example.gramps as a `.saga` file; with its media directory set to the example's directory when `media` is true.
fn example_tree(dir: &TempDir, media: bool) -> PathBuf {
    let path = example_saga(&dir.file("example.saga"));
    if media {
        let mut db = saga_db::DbGeneric::load(&path, false).unwrap();
        db.set_mediapath(Some(&example_media().to_string_lossy()));
        db.close().unwrap();
    }
    path
}

/// Lewis Anderson Garner, who has two media, the second with a region.
const GARNER: &str = "GNUJQCL9MD64AM56OH";
/// O0010, the expedition photograph, with two people's regions.
const EXPEDITION: &str = "238CGQ939HG18SS5MG";

#[test]
fn document_of_example() {
    let dir = TempDir::new("media-document");
    let path = example_tree(&dir, false);
    let tree = session::open_tree(&path, false).unwrap();
    let paths = MediaPaths::of(&tree.db);
    let doc = Document::build(&tree.db, &paths, EXPEDITION).unwrap();
    assert_eq!(doc.saga_id, "O0010");
    assert_eq!(doc.mime, "image/jpeg");
    // The example's media path is `{GRAMPS_RESOURCES}/example/gramps`, which Saga does not set.
    assert_eq!(
        doc.file,
        FileState::Unresolved {
            variable: "SAGA_RESOURCES".to_owned()
        }
    );
    assert!(doc.no_image_reason().unwrap().contains("SAGA_RESOURCES"));
    assert!(doc.image_path().is_none());
    let mut regions: Vec<_> = doc.people.iter().map(|p| p.rect).collect();
    regions.sort();
    assert_eq!(regions, [Some([15, 27, 25, 43]), Some([51, 19, 59, 33])]);
    assert!(
        doc.people
            .iter()
            .any(|p| p.person.handle == GARNER && p.ref_index == 1)
    );
    assert!(
        doc.used_by.iter().any(|u| u.note == "Place"),
        "{:?}",
        doc.used_by
    );
    // O0000, the scanned birth record: its source's citation, nobody's picture.
    let microfilm = Document::build(&tree.db, &paths, "b39fe1cfc1305ac4a21").unwrap();
    assert!(microfilm.people.is_empty());
    assert!(microfilm.used_by.iter().any(|u| u.note == "Source"));
    tree.close();

    let dir = TempDir::new("media-document-found");
    let path = example_tree(&dir, true);
    let tree = session::open_tree(&path, false).unwrap();
    let paths = MediaPaths::of(&tree.db);
    let doc = Document::build(&tree.db, &paths, EXPEDITION).unwrap();
    assert_eq!(doc.size(), (500, 347));
    assert!(
        doc.image_path()
            .unwrap()
            .ends_with("1897_expeditionsmannschaft_rio_a.jpg")
    );
    assert_eq!(doc.no_image_reason(), None);
    assert_eq!(doc.details(), "image/jpeg · 500 × 347 · 1897 · O0010");
    tree.close();
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

async fn workspace(
    cx: &mut TestAppContext,
    path: &Path,
    thumbs: PathBuf,
) -> (gpui::Entity<Workspace>, VisualTestContext) {
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut vcx).unwrap();
    let tree = session::open_tree(path, false).unwrap();
    workspace.update_in(&mut vcx, |ws, window, cx| {
        ws.set_thumbnail_dir(thumbs);
        ws.set_tree(tree, window, cx);
        ws.select(GARNER, cx);
    });
    vcx.run_until_parked();
    (workspace, vcx)
}

#[gpui::test]
async fn document_view_missing_file(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("media-view-missing");
    let path = example_tree(&dir, false);
    let (workspace, mut cx) = workspace(cx, &path, dir.file("thumb")).await;
    let lines = workspace.read_with(&cx, |ws, _| ws.sheet().unwrap().media.clone());
    assert_eq!(lines.len(), 2);
    // No thumbnail can be made: the files are not found.
    assert!(!dir.file("thumb").exists());
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_document(lines, 1, Some(GARNER.to_owned()), window, cx)
    });
    cx.run_until_parked();
    let view = workspace.read_with(&cx, |ws, _| ws.document().cloned().unwrap());
    view.read_with(&cx, |v, _| {
        assert!(!v.has_image());
        assert!(!v.loading);
        assert!(v.document.no_image_reason().is_some());
    });
    // Drawing needs the picture.
    view.update(&mut cx, |v, cx| {
        v.start_drawing(saga_app::media::document_view::DrawTarget::Person(0), cx)
    });
    assert!(view.read_with(&cx, |v, _| v.drawing.is_none()));
    // Escape closes it.
    view.update(&mut cx, |_, cx| {
        cx.emit(saga_app::media::document_view::DocumentEvent::Close)
    });
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.document().is_none()));
}

/// The frame drawn for one spouse on the record of their marriage stands for both: one line, one label, no "Frame" left for the other. On a photograph of the wedding each has their own, until it gets the tag "Record".
#[test]
fn a_frame_on_the_record_of_a_union_is_of_both_spouses() {
    use saga_app::media::document::DocPerson;
    use saga_model::media::Media;
    use saga_model::mediaref::MediaRef;
    use saga_usecases::media::save_region;

    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("media-union");
    let path = example_tree(&dir, false);
    let mut tree = session::open_tree(&path, false).unwrap();
    let paths = MediaPaths::of(&tree.db);
    let db = &mut tree.db;
    let family = db.get_person_from_handle(GARNER).unwrap().family_list[0].clone();
    let family = db.get_family_from_handle(&family).unwrap();
    let wife = family
        .get_father_handle()
        .into_iter()
        .chain(family.get_mother_handle())
        .find(|h| *h != GARNER)
        .cloned()
        .unwrap();
    let mut event = family
        .event_ref_list
        .iter()
        .find_map(|r| db.get_event_from_handle(r.r#ref.as_deref()?).ok())
        .unwrap();
    let mut citation = saga_model::citation::Citation::new();
    citation.source_handle = db.iter_sources().find_map(|s| s.ok()?.handle);
    let (mut record, mut photo) = (Media::new(), Media::new());
    record.mime = "image/jpeg".to_owned();
    photo.mime = "image/jpeg".to_owned();
    db.with_txn("test", |db, trans| {
        let mut reference = MediaRef::new();
        reference.r#ref = Some(db.add_media(&mut record, trans, true)?);
        citation.media_list.push(reference);
        let handle = db.add_citation(&mut citation, trans, true)?;
        event.citation_list.push(handle);
        let mut reference = MediaRef::new();
        reference.r#ref = Some(db.add_media(&mut photo, trans, true)?);
        event.media_list.push(reference);
        db.commit_event(&mut event, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    let (record, photo) = (record.handle.unwrap(), photo.handle.unwrap());
    let people = |db: &saga_db::DbGeneric, media: &str| -> Vec<DocPerson> {
        Document::build(db, &paths, media).unwrap().people
    };
    let handles = |p: &DocPerson| -> Vec<String> { p.cards().map(|c| c.handle.clone()).collect() };

    // Drawn from the sheet of either.
    save_region(db, &wife, &record, None, Some([40, 30, 95, 90]), None).unwrap();
    let on_record = people(db, &record);
    assert_eq!(on_record.len(), 1);
    assert_eq!(handles(&on_record[0]), [wife.clone(), GARNER.to_owned()]);
    let names: Vec<&str> = on_record[0].cards().map(|c| c.name.as_str()).collect();
    assert_eq!(on_record[0].label(), names.join(" and "));
    // The other refers to it without a region: still one line.
    save_region(db, GARNER, &record, None, None, None).unwrap();
    assert_eq!(people(db, &record), on_record);
    // With a region of their own, each has their line.
    save_region(db, GARNER, &record, None, Some([1, 2, 30, 40]), None).unwrap();
    let apart = people(db, &record);
    assert_eq!(apart.iter().filter(|p| p.rect.is_some()).count(), 2);
    assert!(apart.iter().all(|p| p.spouse.is_none()));

    save_region(db, &wife, &photo, None, Some([40, 30, 95, 90]), None).unwrap();
    assert_eq!(handles(&people(db, &photo)[0]), std::slice::from_ref(&wife));
    let mut tag = saga_model::tag::Tag::new();
    tag.set_name("Record");
    let mut media = db.get_media_from_handle(&photo).unwrap();
    db.with_txn("test", |db, trans| {
        media.tag_list.push(db.add_tag(&mut tag, trans));
        db.commit_media(&mut media, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    assert_eq!(handles(&people(db, &photo)[0]), [wife, GARNER.to_owned()]);
}

#[gpui::test]
async fn document_view_and_regions(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("media-view");
    let path = example_tree(&dir, true);
    let (workspace, mut cx) = workspace(cx, &path, dir.file("thumb")).await;

    // The sheet's thumbnails were made in the cache, the second cropped to Garner's region.
    let lines = workspace.read_with(&cx, |ws, _| ws.sheet().unwrap().media.clone());
    assert_eq!(lines[1].rect, Some([51, 19, 59, 33]));
    let (thumbs, full) = workspace.read_with(&cx, |ws, _| {
        let paths = MediaPaths::of(&ws.tree().unwrap().db);
        (
            ws.thumbnails().clone(),
            paths.full_path(&lines[1].path).unwrap(),
        )
    });
    let thumb = thumbs
        .cached(&full, lines[1].rect.as_ref(), SIZE_NORMAL)
        .unwrap();
    // 8 % × 14 % of 500 × 347: a tall crop, 96 pixels high.
    assert_eq!(image_size(&thumb).1, 96);

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_document(lines.clone(), 1, Some(GARNER.to_owned()), window, cx)
    });
    cx.run_until_parked();
    let view = workspace.read_with(&cx, |ws, _| ws.document().cloned().unwrap());
    view.read_with(&cx, |v, _| {
        assert!(v.has_image(), "{:?}", v.load_error);
        assert_eq!(v.document.saga_id, "O0010");
        assert_eq!(v.document.people.len(), 2);
    });

    // Zoom by Gramps' steps, then fit again.
    let fit = view.read_with(&cx, |v, _| v.current_scale());
    view.update(&mut cx, |v, cx| v.zoom_in(cx));
    let zoomed = view.read_with(&cx, |v, _| v.current_scale());
    assert!((zoomed / fit - 1.5).abs() < 1e-9);
    // Far past 2000 pixels on screen, where Gramps stops, up to eight screen pixels for one of the image.
    view.update(&mut cx, |v, cx| {
        for _ in 0..12 {
            v.zoom_in(cx);
        }
        assert_eq!(v.current_scale(), MAX_SCALE);
        assert!(f32::from(v.image_frame().size.width) > 3900.);
        v.zoom_out(cx);
        v.fit(cx);
    });
    cx.run_until_parked();
    // ⌘ with the wheel, then a pinch: the point of the picture under the pointer stays there.
    let pointer = view.read_with(&cx, |v, _| {
        let frame = v.image_frame();
        frame.origin + point(frame.size.width * 0.25, frame.size.height * 0.75)
    });
    let under = |cx: &VisualTestContext| {
        view.read_with(cx, |v, _| {
            let frame = v.image_frame();
            let at = pointer - frame.origin;
            (at.x / frame.size.width, at.y / frame.size.height)
        })
    };
    cx.simulate_event(ScrollEvent {
        position: pointer,
        delta: ScrollDelta::Pixels(point(px(0.), px(50.))),
        modifiers: Modifiers {
            platform: true,
            ..Modifiers::default()
        },
        ..ScrollEvent::default()
    });
    let wheeled = view.read_with(&cx, |v, _| v.current_scale());
    assert!(wheeled > fit * 1.5, "{fit} then {wheeled}");
    cx.simulate_event(PinchEvent {
        position: pointer,
        delta: 0.5,
        modifiers: Modifiers::default(),
        phase: TouchPhase::Moved,
    });
    let pinched = view.read_with(&cx, |v, _| v.current_scale());
    assert!((pinched / wheeled - 1.5).abs() < 1e-6);
    let (x, y) = under(&cx);
    assert!(
        (x - 0.25).abs() < 1e-3 && (y - 0.75).abs() < 1e-3,
        "{x} {y}"
    );
    view.update(&mut cx, |v, cx| v.fit(cx));
    assert_eq!(view.read_with(&cx, |v, _| v.scale), None);

    // Black and white decodes the picture again.
    view.update(&mut cx, |v, cx| v.toggle_black_and_white(cx));
    cx.run_until_parked();
    view.read_with(&cx, |v, _| assert!(v.black_and_white && v.has_image()));

    // Next goes round the person's media: the first one.
    view.update(&mut cx, |v, cx| v.step(true, cx));
    cx.run_until_parked();
    view.read_with(&cx, |v, _| {
        assert_eq!(v.index, 0);
        assert_eq!(v.document.saga_id, "O0008");
        assert!(v.has_image());
    });
    view.update(&mut cx, |v, cx| v.step(false, cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(&cx, |v, _| v.index), 1);

    // Redraw Garner's region: one transaction, undone as one.
    let garner = view.read_with(&cx, |v, _| {
        v.document
            .people
            .iter()
            .position(|p| p.person.handle == GARNER)
            .unwrap()
    });
    view.update(&mut cx, |v, cx| {
        v.start_drawing(
            saga_app::media::document_view::DrawTarget::Person(garner),
            cx,
        );
        v.drag_percent((40, 30), (20, 10), cx);
    });
    cx.run_until_parked();
    let rect = |ws: &Workspace| {
        ws.tree()
            .unwrap()
            .db
            .get_person_from_handle(GARNER)
            .unwrap()
            .get_media_list()[1]
            .get_rectangle()
    };
    assert_eq!(
        workspace.read_with(&cx, |ws, _| rect(ws)),
        Some([20, 10, 40, 30])
    );
    let (undo, _) = workspace.read_with(&cx, |ws, _| ws.undo_labels());
    assert!(undo.unwrap().contains("Edit Person"));
    // The view follows the change.
    view.read_with(&cx, |v, _| {
        assert!(v.drawing.is_none());
        assert_eq!(v.document.people[garner].rect, Some([20, 10, 40, 30]));
    });
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(&cx, |ws, _| rect(ws)),
        Some([51, 19, 59, 33])
    );

    // A click is no region: drawing goes on.
    view.update(&mut cx, |v, cx| {
        v.start_drawing(
            saga_app::media::document_view::DrawTarget::Person(garner),
            cx,
        );
        v.drag_percent((40, 30), (40, 30), cx);
    });
    assert!(view.read_with(&cx, |v, _| v.drawing.is_some()));

    // Draw Garner's region on the first media, which has none yet.
    view.update(&mut cx, |v, cx| v.step(true, cx));
    cx.run_until_parked();
    let first = view.read_with(&cx, |v, _| {
        assert_eq!(v.document.saga_id, "O0008");
        v.document
            .people
            .iter()
            .position(|p| p.person.handle == GARNER)
            .unwrap()
    });
    view.update(&mut cx, |v, cx| {
        v.start_drawing(
            saga_app::media::document_view::DrawTarget::Person(first),
            cx,
        );
        v.drag_percent((10, 10), (60, 70), cx);
    });
    cx.run_until_parked();
    let rect0 = workspace.read_with(&cx, |ws, _| {
        ws.tree()
            .unwrap()
            .db
            .get_person_from_handle(GARNER)
            .unwrap()
            .get_media_list()[0]
            .get_rectangle()
    });
    assert_eq!(rect0, Some([10, 10, 60, 70]));

    // "Frame a person": someone not on the photograph gets a new reference with the region.
    let other = workspace.read_with(&cx, |ws, _| {
        ws.tree()
            .unwrap()
            .people
            .iter()
            .map(|p| p.row.handle.clone())
            .find(|h| h != GARNER)
            .unwrap()
    });
    view.update(&mut cx, |v, cx| {
        v.start_drawing(
            saga_app::media::document_view::DrawTarget::New(other.clone()),
            cx,
        );
        v.drag_percent((5, 5), (25, 45), cx);
    });
    cx.run_until_parked();
    let refs = workspace.read_with(&cx, |ws, _| {
        ws.tree()
            .unwrap()
            .db
            .get_person_from_handle(&other)
            .unwrap()
            .get_media_list()
            .clone()
    });
    let last = refs.last().unwrap();
    assert_eq!(last.r#ref.as_deref(), Some("B1AUFQV7H8R9NR4SZM"));
    assert_eq!(last.get_rectangle(), Some([5, 5, 25, 45]));
    view.read_with(&cx, |v, _| {
        assert!(v.document.people.iter().any(|p| p.person.handle == other));
    });
}

/// From a media object to its transcription, in the tree: the reading opens with what the tree knows, and the text kept is a note of type Transcript, shown in place of the reading.
#[gpui::test]
async fn a_text_read_is_kept_in_the_tree(cx: &mut TestAppContext) {
    use saga_app::media::reading::ReadingEvent;
    init(cx);
    let dir = TempDir::new("media-read");
    let path = example_tree(&dir, true);
    let (workspace, mut cx) = workspace(cx, &path, dir.file("thumb")).await;
    let media = workspace.read_with(&cx, |ws, _| ws.sheet().unwrap().media[0].handle.clone());
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.read_image(&media, None, window, cx)
    });
    cx.run_until_parked();
    let view = workspace.read_with(&cx, |ws, _| ws.document().cloned().unwrap());
    view.read_with(&cx, |v, _| {
        assert!(v.reading.is_some());
        assert!(v.known.people.contains("Garner"), "{:?}", v.known);
    });
    let kept = "L'an mil huit cent cinquante".to_owned();
    view.update(&mut cx, |_, cx| {
        cx.emit(ReadingEvent::Keep(vec![kept.clone()]))
    });
    cx.run_until_parked();
    let shown = view.read_with(&cx, |v, _| v.document.transcription.clone().unwrap());
    assert_eq!(shown.original, kept);
    workspace.read_with(&cx, |ws, _| {
        let note = ws
            .tree()
            .unwrap()
            .db
            .get_note_from_handle(&shown.note)
            .unwrap();
        assert_eq!(note.get_type().to_string(), "Transcript");
    });
    // Without the model, the reading leads to the Preferences.
    view.update(&mut cx, |_, cx| cx.emit(ReadingEvent::Preferences));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.document().is_none());
        assert!(ws.preferences().is_some());
    });
}

/// The image of the birth's citation is on the sheet, under "Records", with its thumbnail, and opens after the person's own media; the media screen tags it, once.
#[gpui::test]
async fn the_records_of_a_person_open_and_are_tagged(cx: &mut TestAppContext) {
    use saga_app::records::list::view::ListEvent;
    use saga_app::shell::section::Section;

    init(cx);
    let dir = TempDir::new("media-records");
    let path = example_tree(&dir, true);
    let mut db = saga_db::DbGeneric::load(&path, false).unwrap();
    let birth = saga_app::person::sheet::model::PersonSheet::build(&db, GARNER)
        .unwrap()
        .vitals[0]
        .event
        .handle
        .clone();
    let birth = db.get_event_from_handle(&birth).unwrap();
    let mut citation = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    let own = db.get_person_from_handle(GARNER).unwrap().media_list;
    let image = db
        .iter_media()
        .filter_map(Result::ok)
        .find(|m| {
            m.mime.starts_with("image")
                && own.iter().all(|r| r.r#ref != m.handle)
                && example_media().join(&m.path).is_file()
        })
        .and_then(|m| m.handle)
        .unwrap();
    let mut media_ref = saga_model::mediaref::MediaRef::new();
    media_ref.r#ref = Some(image.clone());
    citation.add_media_reference(media_ref);
    let cited = citation.handle.clone().unwrap();
    db.with_txn("test", |db, trans| {
        db.commit_citation(&mut citation, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    db.close().unwrap();

    let (workspace, mut cx) = workspace(cx, &path, dir.file("thumb")).await;
    assert!(cx.debug_bounds("sheet-records").is_some());
    let (lines, own) = workspace.read_with(&cx, |ws, _| {
        let sheet = ws.sheet().unwrap();
        assert!(sheet.media.iter().all(|line| line.handle != image));
        (sheet.all_media(), sheet.media.len())
    });
    let at = lines.iter().position(|l| l.handle == image).unwrap();
    assert!(at >= own);
    let paths = workspace.read_with(&cx, |ws, _| MediaPaths::of(&ws.tree().unwrap().db));
    let thumbs = workspace.read_with(&cx, |ws, _| ws.thumbnails().clone());
    assert!(saga_app::media::document::thumb(&paths, &thumbs, &lines[at]).is_some());
    // A click on the record opens it alone, not among the other records and photos.
    let card: &'static str = Box::leak(format!("sheet-media-{at}").into_boxed_str());
    let middle = cx.debug_bounds("sheet-records").unwrap().center();
    let window = cx.update(|window, _| window.viewport_size());
    if middle.y > window.height {
        cx.simulate_event(gpui::ScrollEvent {
            position: gpui::point(window.width / 2., window.height / 2.),
            delta: gpui::ScrollDelta::Pixels(gpui::point(
                gpui::px(0.),
                window.height / 2. - middle.y,
            )),
            ..Default::default()
        });
        cx.run_until_parked();
    }
    let place = cx.debug_bounds(card).unwrap().center();
    cx.simulate_click(place, gpui::Modifiers::default());
    let view = workspace.read_with(&cx, |ws, _| ws.document().cloned().unwrap());
    view.read_with(&cx, |v, _| {
        assert_eq!(v.document.handle, image);
        assert_eq!(v.strip.len(), 1);
        // The panel shows the citation the record is the image of, and the birth it proves.
        let citations = &v.document.citations;
        let shown = citations.iter().find(|c| c.handle == cited).unwrap();
        assert!(shown.subjects.iter().any(|s| s.note.starts_with("Birth")));
        assert!(v.document.used_by.iter().all(|u| u.note != "Citation"));
    });
    // A click on the citation opens its editor over the document.
    assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_none()));
    let place = cx.debug_bounds("document-citation-0").unwrap().center();
    cx.simulate_click(place, gpui::Modifiers::default());
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_some());
        assert!(ws.document().is_some());
    });
    view.update(&mut cx, |_, cx| {
        cx.emit(saga_app::media::document_view::DocumentEvent::Close)
    });

    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Media, cx));
    cx.run_until_parked();
    let list = workspace.read_with(&cx, |ws, _| ws.list(Section::Media).unwrap().clone());
    assert!(list.read_with(&cx, |v, _| v.model().records_to_tag()) > 0);
    list.update(&mut cx, |_, cx| cx.emit(ListEvent::TagRecords));
    cx.run_until_parked();
    assert_eq!(list.read_with(&cx, |v, _| v.model().records_to_tag()), 0);
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let tag = db
            .get_tag_from_name("Record")
            .unwrap()
            .unwrap()
            .handle
            .unwrap();
        let media = db.get_media_from_handle(&image).unwrap();
        assert!(media.tag_list.contains(&tag));
    });
}

/// One viewer for every image: a double click in the list of media opens the view the sheet opens, which "Close" leaves; the picture turns by quarter turns for the eye, its regions with it, and comes back upright to draw a region; "Edit the media" opens the editor over it.
#[gpui::test]
async fn the_viewer_from_the_list_turns_and_edits(cx: &mut TestAppContext) {
    use saga_app::media::document_view::{DrawTarget, turned};
    use saga_app::records::list::view::ListEvent;
    use saga_app::shell::section::Section;
    // A quarter turn clockwise: the left of the picture is its top, and four turns bring a region back.
    assert_eq!(turned([10, 20, 30, 40], 1), [60, 10, 80, 30]);
    assert_eq!(turned([10, 20, 30, 40], 4), [10, 20, 30, 40]);
    assert_eq!(turned(turned([10, 20, 30, 40], 3), 1), [10, 20, 30, 40]);

    init(cx);
    let dir = TempDir::new("media-viewer");
    let path = example_tree(&dir, true);
    let (workspace, mut cx) = workspace(cx, &path, dir.file("thumb")).await;
    let media = workspace.read_with(&cx, |ws, _| ws.sheet().unwrap().media[1].handle.clone());
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Media, cx));
    cx.run_until_parked();
    let list = workspace.read_with(&cx, |ws, _| ws.list(Section::Media).unwrap().clone());
    assert!(workspace.read_with(&cx, |ws, _| ws.document().is_none()));
    list.update(&mut cx, |_, cx| cx.emit(ListEvent::View(media.clone())));
    cx.run_until_parked();
    let view = workspace.read_with(&cx, |ws, _| ws.document().cloned().expect("the viewer"));
    let upright = view.read_with(&cx, |v, _| {
        assert_eq!(v.document.handle, media);
        assert!(v.has_image(), "{:?}", v.load_error);
        assert_eq!(v.back_label, "Close");
        assert_eq!(v.turns, 0);
        v.size()
    });
    assert_ne!(upright.0, upright.1);

    view.update(&mut cx, |v, cx| v.rotate(cx));
    cx.run_until_parked();
    view.read_with(&cx, |v, _| {
        assert_eq!(v.turns, 1);
        assert_eq!(v.size(), (upright.1, upright.0));
        assert!(v.has_image(), "{:?}", v.load_error);
        // The file and its regions are as they were.
        assert_eq!(v.document.size(), upright);
    });

    // A region is drawn on the picture as the file has it.
    view.update(&mut cx, |v, cx| v.start_drawing(DrawTarget::Person(0), cx));
    cx.run_until_parked();
    view.read_with(&cx, |v, _| {
        assert_eq!(v.turns, 0);
        assert_eq!(v.size(), upright);
        assert!(v.drawing.is_some());
    });

    let edit = cx.debug_bounds("document-edit-media").unwrap().center();
    cx.simulate_click(edit, gpui::Modifiers::default());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert!(matches!(
            ws.editor(),
            Some(saga_app::shell::open_editor::OpenEditor::Media(_))
        ));
        assert!(ws.document().is_some());
    });
}
