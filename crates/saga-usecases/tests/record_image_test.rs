//! Keeping the image of a citation's record (`saga_usecases::record_image`, a Saga addition): the image fetched is kept under the media base path, in the archive's folder, as a media object the citation refers to, in one undoable transaction; a second time changes nothing. No request is made: the image is synthetic.

mod common;

use common::{TempDir, example_db};
use saga_calc::tool::recordimage::RecordImage;
use saga_db::dbconst::ObjKey;
use saga_usecases::media::MediaPaths;
use saga_usecases::record_image::{self, Kept};

const LINK: &str = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/12";

#[test]
fn attach_a_record_image() {
    let dir = TempDir::new("record-image");
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let citation = db.iter_citations().filter_map(Result::ok).next().unwrap();
    let handle = citation.handle.clone().unwrap();
    let media_before = db.get_number_of_media();
    let image = RecordImage {
        bytes: vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10, b'J', b'F', b'I', b'F'],
        file_name: "FRAD002_SYNTH_0012.jpg".into(),
    };
    let message = record_image::attach(&mut db, &handle, LINK, &image).unwrap();
    assert!(message.unwrap().starts_with("Add Media Object ("));
    let file = dir
        .0
        .join("Archives départementales de l'Aisne")
        .join("FRAD002_SYNTH_0012.jpg");
    assert_eq!(std::fs::read(&file).unwrap(), image.bytes);
    assert_eq!(db.get_number_of_media(), media_before + 1);
    let owner = db.get_citation_from_handle(&handle).unwrap();
    let media_handle = owner.media_list.last().unwrap().r#ref.clone().unwrap();
    let media = db.get_media_from_handle(&media_handle).unwrap();
    assert_eq!(
        media.path,
        "Archives départementales de l'Aisne/FRAD002_SYNTH_0012.jpg"
    );
    assert_eq!(media.mime, "image/jpeg");
    assert!(db.has_handle(ObjKey::Media, &media_handle));

    // A second time: refused, nothing added.
    assert!(record_image::attach(&mut db, &handle, LINK, &image).is_err());
    assert_eq!(db.get_number_of_media(), media_before + 1);

    // One transaction: undone at once.
    db.undo().unwrap();
    assert_eq!(db.get_number_of_media(), media_before);
    assert!(
        db.get_citation_from_handle(&handle)
            .unwrap()
            .media_list
            .iter()
            .all(|r| r.r#ref.as_deref() != Some(media_handle.as_str()))
    );
}

/// The image goes to its archive's folder, also when only the host of the link names the archive.
#[test]
fn the_folder_of_a_viewer_link_is_its_archives() {
    let db = example_db();
    let paths = MediaPaths::of(&db);
    let link = "https://archives-numerisees.loire-atlantique.fr/chercher/etat-civil?detail=1";
    let file = record_image::image_path(&paths, link, "456_0002.jpg");
    assert!(
        file.ends_with("Archives départementales de Loire-Atlantique/456_0002.jpg"),
        "{}",
        file.display()
    );
}

/// An image already on the disk is attached without its bytes; the file missing, nothing is attached.
#[test]
fn an_image_on_the_disk_is_attached_as_it_is() {
    let dir = TempDir::new("record-image-present");
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let handle = db.iter_citations().find_map(|c| c.ok()?.handle).unwrap();
    let before = db.get_number_of_media();
    assert!(record_image::keep(&mut db, &handle, LINK, "a.jpg", None).is_err());
    assert_eq!(db.get_number_of_media(), before);
    let file = record_image::image_path(&MediaPaths::of(&db), LINK, "a.jpg");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"\xFF\xD8\xFFkept").unwrap();
    let kept = record_image::keep(&mut db, &handle, LINK, "a.jpg", None).unwrap();
    assert!(matches!(kept, Kept::Added(_)));
    assert_eq!(std::fs::read(&file).unwrap(), b"\xFF\xD8\xFFkept");
    assert_eq!(
        record_image::keep(&mut db, &handle, LINK, "a.jpg", None).unwrap(),
        Kept::Already
    );
}

/// One view of a register for two records: the second citation refers to the media object the first one has, whatever the name of the file, and nothing more is written.
#[test]
fn a_view_with_two_records_is_kept_once() {
    let dir = TempDir::new("record-image-twice");
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let citations: Vec<String> = db
        .iter_citations()
        .filter_map(|c| c.ok()?.handle)
        .take(2)
        .collect();
    let view = Some(b"\xFF\xD8\xFFview".as_slice());
    let first = record_image::keep(&mut db, &citations[0], LINK, "a.jpg", view).unwrap();
    assert!(matches!(first, Kept::Added(_)));
    let count = db.get_number_of_media();
    let last = |db: &saga_db::DbGeneric, citation: &str| {
        let citation = db.get_citation_from_handle(citation).unwrap();
        citation.media_list.last().unwrap().r#ref.clone()
    };
    let second = record_image::keep(&mut db, &citations[1], LINK, "b.jpg", view).unwrap();
    assert!(matches!(second, Kept::Reused(_)));
    assert_eq!(db.get_number_of_media(), count);
    assert_eq!(last(&db, &citations[0]), last(&db, &citations[1]));
    assert!(!record_image::image_path(&MediaPaths::of(&db), LINK, "b.jpg").exists());
    assert_eq!(
        record_image::keep(&mut db, &citations[1], LINK, "b.jpg", view).unwrap(),
        Kept::Already
    );
}

/// The image kept has the tag "Record", made once, or the tree's own tag of that name in another case; undone with the image.
#[test]
fn a_kept_image_has_the_tag_of_records() {
    let dir = TempDir::new("record-image-tag");
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let citations: Vec<String> = db
        .iter_citations()
        .filter_map(|c| c.ok()?.handle)
        .take(2)
        .collect();
    let before = db.get_number_of_tags();
    for (citation, name) in citations.iter().zip(["a.jpg", "b.jpg"]) {
        record_image::keep(&mut db, citation, LINK, name, Some(name.as_bytes())).unwrap();
        let owner = db.get_citation_from_handle(citation).unwrap();
        let media = owner.media_list.last().unwrap().r#ref.clone().unwrap();
        let tag = db.get_tag_from_name("Record").unwrap().unwrap();
        let tags = db.get_media_from_handle(&media).unwrap().tag_list;
        assert_eq!(tags, [tag.handle.unwrap()]);
    }
    assert_eq!(db.get_number_of_tags(), before + 1);
    db.undo().unwrap();
    db.undo().unwrap();
    assert_eq!(db.get_number_of_tags(), before);

    let mut own = saga_usecases::edit::new_tag(&db, "record");
    saga_usecases::edit::save_new_tag(&mut db, &mut own).unwrap();
    record_image::keep(&mut db, &citations[0], LINK, "a.jpg", None).unwrap();
    assert_eq!(db.get_number_of_tags(), before + 1);
}

/// The media of the citations of events get the tag at once, and those of the citations of other objects do not; one transaction, undone at once; a second time changes nothing.
#[test]
fn the_records_of_the_tree_are_tagged_at_once() {
    let mut db = example_db();
    let citation_of = |db: &saga_db::DbGeneric, event: bool| {
        db.iter_citations()
            .filter_map(Result::ok)
            .find(|c| {
                let h = c.handle.as_deref().unwrap();
                c.media_list.is_empty()
                    && event != db.find_backlink_handles(h, Some(&["Event"])).is_empty()
            })
            .unwrap()
    };
    let media: Vec<String> = db
        .iter_media()
        .filter_map(|m| m.ok()?.handle)
        .filter(|h| db.find_backlink_handles(h, Some(&["Citation"])).is_empty())
        .take(2)
        .collect();
    let mut owners = [citation_of(&db, true), citation_of(&db, false)];
    let before = record_image::untagged_records(&db);
    db.with_txn("test", |db, trans| {
        for (owner, media) in owners.iter_mut().zip(&media) {
            let mut media_ref = saga_model::mediaref::MediaRef::new();
            media_ref.r#ref = Some(media.clone());
            owner.media_list.push(media_ref);
            db.commit_citation(owner, trans, None);
        }
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    let records = record_image::untagged_records(&db);
    assert_eq!(records.len(), before.len() + 1);
    assert!(records.contains(&media[0]) && !records.contains(&media[1]));

    assert!(record_image::tag_records(&mut db).unwrap().is_some());
    let tag = db.get_tag_from_name("Record").unwrap().unwrap();
    let tag = tag.handle.unwrap();
    let tags =
        |db: &saga_db::DbGeneric, i: usize| db.get_media_from_handle(&media[i]).unwrap().tag_list;
    assert!(tags(&db, 0).contains(&tag) && !tags(&db, 1).contains(&tag));
    assert_eq!(record_image::tag_records(&mut db).unwrap(), None);
    db.undo().unwrap();
    assert!(!tags(&db, 0).contains(&tag));
    assert!(db.get_tag_from_name("Record").unwrap().is_none());
}
