//! Adding media files to a tree (`saga_usecases::media`), on Gramps' example.

mod common;

use std::path::{Path, PathBuf};

use common::example_db;
use saga_db::generic::DbGeneric;
use saga_usecases::media::{self, MediaPaths};

/// A database of Gramps' example with its media directory set to a copy of the example's pictures: what is added is written there.
fn example_with_media(tag: &str) -> (common::TempDir, DbGeneric) {
    let mut db = example_db();
    let dir = common::TempDir::new(tag);
    let pictures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/example/gramps");
    for file in std::fs::read_dir(pictures).unwrap().map(Result::unwrap) {
        if file
            .path()
            .extension()
            .is_some_and(|e| e == "jpg" || e == "png")
        {
            std::fs::copy(file.path(), dir.file("").join(file.file_name())).unwrap();
        }
    }
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    (dir, db)
}

/// "+ Add files": one media object per file, its copy in the media directory, the title from the file name, the MIME type and checksum; all in one transaction.
/// A GEDCOM import writes "unknown" in the user's language, as for the portraits of Geneanet, whose address ends with "?t=".
#[test]
fn an_unknown_type_is_fetched_in_every_language() {
    let url = "http://example.org/medium.jpg?t=1";
    for mime in [
        "unknown",
        "inconnu",
        "Unbekannt",
        "image/png",
        "application/http",
    ] {
        assert!(media::wants_image(url, mime), "{mime}");
    }
    for mime in ["", "application/pdf", "text/html"] {
        assert!(!media::wants_image(url, mime), "{mime}");
    }
    assert!(!media::wants_image("photos/a.jpg", "inconnu"));
}

#[test]
fn add_media_files() {
    let (_dir, mut db) = example_with_media("add-media");
    let base = PathBuf::from(db.get_mediapath().unwrap());
    let before = db.get_number_of_media();
    let files = [base.join("O0.jpg"), base.join("O1.jpg")];
    let message = media::add_files(&mut db, &files).unwrap();
    assert_eq!(message.as_deref(), Some("Add 2 media objects"));
    assert_eq!(db.get_number_of_media(), before + 2);
    let added: Vec<_> = db
        .iter_media()
        .filter_map(Result::ok)
        .filter(|m| m.path.starts_with("Other files/"))
        .collect();
    assert_eq!(added.len(), 2);
    let o0 = added.iter().find(|m| m.desc == "O0").unwrap();
    assert_eq!(
        o0.path,
        format!("Other files/O0 - {}.jpg", o0.saga_id.as_deref().unwrap())
    );
    assert!(base.join(&o0.path).is_file());
    assert_eq!((o0.desc.as_str(), o0.mime.as_str()), ("O0", "image/jpeg"));
    assert_eq!(o0.checksum.len(), 32);
    assert!(db.undo().unwrap());
    assert_eq!(db.get_number_of_media(), before);

    let message = media::add_files(&mut db, &files[..1]).unwrap();
    assert_eq!(message.as_deref(), Some("Add Media Object (O0)"));
}

/// A file the tree has already is not added a second time, under its name or another, whether the tree has its checksum or not; the person refers to the media object that is there.
#[test]
fn a_file_the_tree_has_is_used_again() {
    use saga_model::mediabase::MediaBase;
    let (_dir, mut db) = example_with_media("again");
    let base = PathBuf::from(db.get_mediapath().unwrap());
    let known = db
        .iter_media()
        .filter_map(Result::ok)
        .find(|m| m.path == "AntoineClaudet.png")
        .unwrap();
    let handle = known.handle.clone().unwrap();
    let copy = std::env::temp_dir().join(format!("saga-again-{}.png", std::process::id()));
    std::fs::copy(base.join(&known.path), &copy).unwrap();
    let person = db
        .iter_people()
        .filter_map(Result::ok)
        .find(|p| p.get_media_list().is_empty())
        .and_then(|p| p.handle)
        .unwrap();
    let before = db.get_number_of_media();
    for checksum in [
        saga_db::file::create_checksum(&copy.to_string_lossy()),
        String::new(),
    ] {
        let mut media = known.clone();
        media.checksum = checksum;
        db.with_txn::<_, saga_db::DbError>("checksum", |db, trans| {
            db.commit_media(&mut media, trans, None);
            Ok(())
        })
        .unwrap();
        assert_eq!(media::known_file(&db, &copy), Some(handle.clone()));
        assert_eq!(media::known_files(&db, [copy.as_path()].into_iter()), 1);
        assert_eq!(
            media::add_files(&mut db, std::slice::from_ref(&copy)).unwrap(),
            None
        );
        let files = [copy.clone(), copy.clone()];
        assert!(
            media::add_person_files(&mut db, &person, &files)
                .unwrap()
                .is_some()
        );
        let of_person = |db: &DbGeneric| -> Vec<_> {
            let person = db.get_person_from_handle(&person).unwrap();
            person
                .get_media_list()
                .iter()
                .map(|r| r.r#ref.clone().unwrap())
                .collect()
        };
        assert_eq!(of_person(&db), std::slice::from_ref(&handle));
        assert_eq!(
            media::add_person_files(&mut db, &person, &files).unwrap(),
            None
        );
        assert_eq!(db.get_number_of_media(), before);
        db.undo().unwrap();
        assert!(of_person(&db).is_empty());
    }
    std::fs::remove_file(copy).unwrap();
}

/// The other pages of a record: after the images of the citation, in one transaction; a file the tree has is not added twice.
#[test]
fn add_the_images_of_a_record() {
    use saga_model::mediabase::MediaBase;
    let (_dir, mut db) = example_with_media("record-pages");
    let base = PathBuf::from(db.get_mediapath().unwrap());
    let citation = db
        .iter_citations()
        .filter_map(Result::ok)
        .find(|c| c.get_media_list().is_empty())
        .and_then(|c| c.handle)
        .expect("a citation without images");
    let count = |db: &DbGeneric| {
        let citation = db.get_citation_from_handle(&citation).unwrap();
        (citation.get_media_list().len(), db.get_number_of_media())
    };
    let (_, before) = count(&db);
    let copy = std::env::temp_dir().join(format!("saga-record-{}.png", std::process::id()));
    std::fs::write(&copy, "a view the tree does not have").unwrap();
    let message = media::add_citation_files(&mut db, &citation, &[copy.clone(), copy.clone()]);
    assert!(message.unwrap().unwrap().starts_with("Add Media Object ("));
    assert_eq!(count(&db), (1, before + 1));
    // The same file again changes nothing.
    let again = media::add_citation_files(&mut db, &citation, std::slice::from_ref(&copy));
    assert_eq!(again.unwrap(), None);
    // A file the tree has: the citation refers to its media object.
    let known = db
        .iter_media()
        .filter_map(Result::ok)
        .find(|m| Path::new(&m.path).is_relative() && base.join(&m.path).is_file())
        .expect("a media object of the example");
    let file = base.join(&known.path);
    media::add_citation_files(&mut db, &citation, &[file]).unwrap();
    assert_eq!(count(&db), (2, before + 1));
    db.undo().unwrap();
    db.undo().unwrap();
    assert_eq!(count(&db), (0, before));
    std::fs::remove_file(copy).unwrap();
}

/// The PDF an archive prints in place of a download: its scan becomes a file and a media object, as a record's image. Another PDF of the same name does not replace it.
#[test]
fn the_scan_of_a_pdf_is_an_image_of_the_record() {
    use saga_model::mediabase::MediaBase;
    use saga_model::tagbase::TagBase;
    let dir = std::env::temp_dir().join(format!("saga-pdf-{}", std::process::id()));
    let base = dir.join("media");
    std::fs::create_dir_all(&base).unwrap();
    let mut db = example_db();
    db.set_mediapath(Some(&base.to_string_lossy()));
    let citation = db
        .iter_citations()
        .filter_map(Result::ok)
        .find(|c| c.get_media_list().is_empty())
        .and_then(|c| c.handle)
        .expect("a citation without images");
    let media_of = |db: &DbGeneric| -> Vec<saga_model::media::Media> {
        let citation = db.get_citation_from_handle(&citation).unwrap();
        let handles = citation.get_media_list().iter();
        handles
            .map(|r| db.get_media_from_handle(r.r#ref.as_ref().unwrap()).unwrap())
            .collect()
    };
    let print = |scan: &[u8]| {
        let file = dir.join("print.PDF");
        let mut pdf = format!(
            "%PDF-1.7\n1 0 obj\n<</Subtype /Image /Width 9 /Height 9 /Filter /DCTDecode /Length {}>>\nstream\n",
            scan.len()
        )
        .into_bytes();
        pdf.extend(scan);
        pdf.extend(b"\nendstream\nendobj\n");
        std::fs::write(&file, pdf).unwrap();
        file
    };
    let first = b"\xff\xd8 first \xff\xd9";
    let second = b"\xff\xd8 second \xff\xd9";
    let file = print(first);
    media::add_citation_files(&mut db, &citation, std::slice::from_ref(&file)).unwrap();
    // The same PDF again adds nothing.
    let again = media::add_citation_files(&mut db, &citation, &[file]);
    assert_eq!(again.unwrap(), None);
    media::add_citation_files(&mut db, &citation, &[print(second)]).unwrap();
    let found = media_of(&db);
    assert_eq!(found.len(), 2);
    for (media, scan) in found.iter().zip([&first[..], &second[..]]) {
        assert_eq!(std::fs::read(base.join(&media.path)).unwrap(), scan);
        assert_eq!(media.mime, "image/jpeg");
        assert_eq!(media.get_tag_list().len(), 1);
    }
    // A PDF without a scan is said, and changes nothing.
    let empty = dir.join("empty.pdf");
    std::fs::write(&empty, b"%PDF-1.7\n").unwrap();
    assert!(media::add_citation_files(&mut db, &citation, &[empty]).is_err());
    assert_eq!(media_of(&db).len(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

/// An empty rectangle or the whole image is no region.
#[test]
fn regions() {
    use media::valid_rectangle;
    assert_eq!(valid_rectangle(Some([0, 0, 100, 100])), None);
    assert_eq!(valid_rectangle(Some([20, 30, 20, 30])), None);
    assert_eq!(valid_rectangle(None), None);
    assert_eq!(valid_rectangle(Some([1, 2, 3, 4])), Some([1, 2, 3, 4]));
}

/// The region of a person's reference is changed, cleared by a rectangle that is no region, and a reference is added with one; each is one "Edit Person" to undo.
#[test]
fn save_a_region() {
    let mut db = example_db();
    let person = db
        .iter_people()
        .filter_map(Result::ok)
        .find(|p| !p.media_list.is_empty())
        .unwrap();
    let handle = person.handle.clone().unwrap();
    let media = person.media_list[0].r#ref.clone().unwrap();
    let count = person.media_list.len();
    let list = |db: &DbGeneric| db.get_person_from_handle(&handle).unwrap().media_list;

    let region = Some([10, 20, 30, 40]);
    let message = media::save_region(&mut db, &handle, &media, Some(0), region, None).unwrap();
    assert!(message.unwrap().starts_with("Edit Person"));
    assert_eq!(list(&db)[0].rect, region);
    media::save_region(
        &mut db,
        &handle,
        &media,
        Some(0),
        Some([0, 0, 100, 100]),
        None,
    )
    .unwrap();
    assert_eq!(list(&db)[0].rect, None);
    // Another media at that index: nothing is saved.
    let other = media::save_region(&mut db, &handle, "other", Some(0), region, None).unwrap();
    assert_eq!(other, None);

    media::save_region(&mut db, &handle, &media, None, region, None).unwrap();
    assert_eq!(list(&db).len(), count + 1);
    assert_eq!(list(&db)[count].rect, region);
    assert!(db.undo().unwrap());
    assert_eq!(list(&db).len(), count);
}

/// A file another computer sends: in the media folder whatever its name says, beside the ones there, never in their place.
#[test]
fn a_received_file_stays_in_the_media_folder() {
    let dir = common::TempDir::new("received");
    let base = dir.file("media");
    let paths = MediaPaths {
        mediapath: Some(base.to_string_lossy().into_owned()),
        ..MediaPaths::of(&DbGeneric::new())
    };
    let keep = |record, stem: &str, bytes: &[u8]| {
        let kept = media::keep_received(&paths, record, stem, "png", bytes).unwrap();
        assert!(
            kept.file.starts_with(&base) && kept.file.is_file(),
            "{stem}"
        );
        assert_eq!(std::fs::read(&kept.file).unwrap(), bytes);
        (kept.path, kept.new)
    };
    let received = |name: &str| format!("Received images/{name}.png");
    assert_eq!(keep(None, "a", b"1"), (received("a"), true));
    assert_eq!(keep(None, "a", b"1"), (received("a"), false));
    assert_eq!(keep(None, "a", b"2"), (received("a (2)"), true));
    assert_eq!(keep(None, "..", b"3"), (received("image"), true));
    assert_eq!(keep(None, "../../b", b"4"), (received("_.._b"), true));
    assert_eq!(keep(None, "/c", b"5"), (received("_c"), true));
    keep(None, &"é".repeat(300), b"6");
    let (path, _) = keep(Some("../../etc"), "view", b"7");
    assert_eq!(path, "Records/view.png");
    let outside: Vec<_> = std::fs::read_dir(&dir.0).unwrap().collect();
    assert_eq!(outside.len(), 1);
}

/// Images written at the same time under the same name: each is kept, whole, and none twice.
#[test]
fn images_of_one_name_are_written_together() {
    let dir = common::TempDir::new("together");
    let base = dir.file("media");
    let paths = MediaPaths {
        mediapath: Some(base.to_string_lossy().into_owned()),
        ..MediaPaths::of(&DbGeneric::new())
    };
    std::thread::scope(|scope| {
        for n in 0..16u8 {
            let paths = &paths;
            scope.spawn(move || {
                let bytes = vec![n / 2; 1 << 20];
                let kept = media::keep_received(paths, None, "photo", "png", &bytes).unwrap();
                assert!(std::fs::read(&kept.file).unwrap() == bytes);
            });
        }
    });
    let folder = std::fs::read_dir(base.join("Received images")).unwrap();
    assert_eq!(folder.count(), 8);
}

/// A record that goes on over the page: its citation has one more frame on the same image, read after the first, drawn again or taken away without the first one changing, and gone with the image.
#[test]
fn a_record_over_two_pages_of_an_image() {
    use saga_model::citation::Citation;
    let mut db = example_db();
    let image = db.iter_media().next().unwrap().unwrap().handle.unwrap();
    let person = db.iter_people().next().unwrap().unwrap().handle.unwrap();
    let mut citation = Citation {
        page: "view 3, record no. 7".into(),
        source_handle: db.iter_sources().next().unwrap().unwrap().handle,
        ..Default::default()
    };
    let mut media_ref = saga_model::mediaref::MediaRef::new();
    media_ref.r#ref = Some(image.clone());
    citation.media_list = vec![media_ref];
    saga_usecases::edit::save_citation(&mut db, &mut citation).unwrap();
    let citation = citation.handle.unwrap();
    let frames = |db: &DbGeneric| -> Vec<_> {
        let citation = db.get_citation_from_handle(&citation).unwrap();
        citation.media_list.iter().map(|r| r.rect).collect()
    };
    let (start, end) = ([0, 65, 50, 100], [50, 0, 100, 30]);
    media::save_region(&mut db, &person, &image, None, Some(start), Some(&citation)).unwrap();
    let said = media::frame_rest(&mut db, &citation, &image, None, Some(end)).unwrap();
    assert!(said.unwrap().contains("view 3, record no. 7"));
    assert_eq!(frames(&db), [Some(start), Some(end)]);
    let stored = db.get_citation_from_handle(&citation).unwrap();
    assert_eq!(media::rest_of_record(&stored, &image), [end]);
    assert_eq!(db.undo().ok(), Some(true));
    assert_eq!(frames(&db), [Some(start)]);
    media::frame_rest(&mut db, &citation, &image, None, Some(end)).unwrap();

    // Each is drawn again apart.
    let (start, end) = ([0, 60, 50, 100], [50, 0, 100, 35]);
    let list = db.get_person_from_handle(&person).unwrap().media_list;
    let place = list.len() - 1;
    media::save_region(
        &mut db,
        &person,
        &image,
        Some(place),
        Some(start),
        Some(&citation),
    )
    .unwrap();
    media::frame_rest(&mut db, &citation, &image, Some(0), Some(end)).unwrap();
    assert_eq!(frames(&db), [Some(start), Some(end)]);

    // No region, no such frame, or an image the record is not on: nothing is written.
    let whole = Some([0, 0, 100, 100]);
    let nothing = [
        media::frame_rest(&mut db, &citation, &image, None, whole),
        media::frame_rest(&mut db, &citation, &image, Some(1), Some(end)),
        media::frame_rest(&mut db, &citation, "other", None, Some(end)),
    ];
    assert!(nothing.into_iter().all(|saved| saved.unwrap().is_none()));

    media::frame_rest(&mut db, &citation, &image, Some(0), None).unwrap();
    assert_eq!(frames(&db), [Some(start)]);
    media::frame_rest(&mut db, &citation, &image, None, Some(end)).unwrap();
    media::take_off_citation(&mut db, &citation, &image).unwrap();
    assert!(frames(&db).is_empty());
}

/// The frames of a record written at once, as an AI assistant does, give the tree the window gives by drawing them one by one; one undo takes them all back.
#[test]
fn frames_saved_at_once_are_those_drawn_one_by_one() {
    use saga_model::citation::Citation;
    use saga_usecases::record_frame::{frame_alone, save_frames};
    let prepared = || {
        let mut db = example_db();
        let image = db.iter_media().next().unwrap().unwrap().handle.unwrap();
        let mut media_ref = saga_model::mediaref::MediaRef::new();
        media_ref.r#ref = Some(image.clone());
        let mut citation = Citation {
            handle: Some("RECORD".into()),
            media_list: vec![media_ref],
            ..Default::default()
        };
        let mut person = db
            .iter_people()
            .map(Result::unwrap)
            .find(|p| p.media_list.is_empty())
            .unwrap();
        person.citation_list.push("RECORD".into());
        db.with_txn("test", |db, trans| {
            db.commit_citation(&mut citation, trans, None);
            db.commit_person(&mut person, trans, None);
            Ok::<(), saga_db::DbError>(())
        })
        .unwrap();
        (db, image, person.handle.unwrap())
    };
    let lists = |db: &DbGeneric, person: &str| {
        let person = db.get_person_from_handle(person).unwrap();
        let citation = db.get_citation_from_handle("RECORD").unwrap();
        (person.media_list, citation.media_list)
    };
    let (start, end) = ([0, 65, 50, 100], [50, 0, 100, 30]);
    let (mut drawn, image, person) = prepared();
    media::save_region(
        &mut drawn,
        &person,
        &image,
        None,
        Some(start),
        Some("RECORD"),
    )
    .unwrap();
    media::frame_rest(&mut drawn, "RECORD", &image, None, Some(end)).unwrap();

    let (mut db, ..) = prepared();
    let before = lists(&db, &person);
    save_frames(&mut db, "RECORD", &image, &[start, end]).unwrap();
    assert_eq!(lists(&db, &person), lists(&drawn, &person));
    assert_eq!(db.undo().ok(), Some(true));
    assert_eq!(lists(&db, &person), before);

    // Fewer frames would take one away; the whole image is no frame; the record is on no other image.
    save_frames(&mut db, "RECORD", &image, &[start, end]).unwrap();
    let whole = [0, 0, 100, 100];
    let nothing = [
        save_frames(&mut db, "RECORD", &image, &[start]),
        save_frames(&mut db, "RECORD", &image, &[start, whole]),
        save_frames(&mut db, "RECORD", "other", &[start]),
    ];
    assert!(nothing.into_iter().all(|saved| saved.unwrap().is_none()));

    // Without its first frame, taken away in the window, the next one is drawn again where it is.
    media::save_region(&mut db, &person, &image, Some(0), None, Some("RECORD")).unwrap();
    save_frames(&mut db, "RECORD", &image, &[start]).unwrap();
    let (_, citation) = lists(&db, &person);
    let rects: Vec<_> = citation.iter().map(|r| r.rect).collect();
    assert_eq!(rects, [None, Some(start)]);

    // A record that names nobody has its frame on its citation alone, drawn again or taken away in the window.
    let mut nobody = db.get_person_from_handle(&person).unwrap();
    nobody.citation_list.retain(|c| c != "RECORD");
    saga_usecases::edit::save_person(&mut db, &mut nobody).unwrap();
    let people = lists(&db, &person).0;
    for rect in [Some(end), None] {
        frame_alone(&mut db, "RECORD", &image, rect).unwrap();
        let (of_person, citation) = lists(&db, &person);
        let rects: Vec<_> = citation.iter().map(|r| r.rect).collect();
        assert_eq!(rects, [rect, Some(start)]);
        assert_eq!(of_person, people);
    }

    // Another citation of the same record had the same frame: it follows.
    frame_alone(&mut db, "RECORD", &image, Some(end)).unwrap();
    let mut other = db.get_citation_from_handle("RECORD").unwrap();
    other.handle = Some("OTHER".into());
    other.saga_id = Some("OTHER".into());
    other.media_list.truncate(1);
    db.with_txn("test", |db, trans| {
        db.commit_citation(&mut other, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    let first = |db: &DbGeneric, id: &str| {
        let citation = db.get_citation_from_handle(id).unwrap();
        citation.media_list[0].rect
    };
    frame_alone(&mut db, "RECORD", &image, Some([1, 2, 30, 40])).unwrap();
    assert_eq!(first(&db, "OTHER"), Some([1, 2, 30, 40]));
    save_frames(&mut db, "OTHER", &image, &[start]).unwrap();
    assert_eq!(first(&db, "RECORD"), Some(start));
    assert_eq!(lists(&db, &person).0, people);

    // The other citation names someone, who has that frame too: they follow, when it is drawn again and when it is taken away.
    let mut named = db.get_person_from_handle(&person).unwrap();
    named.citation_list.push("OTHER".into());
    named.media_list[0].set_rectangle(Some(start));
    saga_usecases::edit::save_person(&mut db, &mut named).unwrap();
    for rect in [Some(end), None] {
        frame_alone(&mut db, "RECORD", &image, rect).unwrap();
        assert_eq!(first(&db, "OTHER"), rect);
        assert_eq!(lists(&db, &person).0[0].rect, rect);
    }
}
