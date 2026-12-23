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
