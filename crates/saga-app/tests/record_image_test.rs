//! "Download the record's image" (`saga_app::record_image`, a Saga addition): a citation whose note links to an ARK permalink offers the download; the image fetched is kept under the media base path, in the archive's folder, as a media object the citation refers to, in one undoable transaction; a second time changes nothing. No request is made: the image is synthetic.

mod common;

use common::{TempDir, example_db};
use saga_app::list_view::ListModel;
use saga_app::record_image;
use saga_app::source_list::{self, SourceList};
use saga_calc::tool::recordimage::RecordImage;
use saga_db::dbconst::ObjKey;

const LINK: &str = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/12";

#[test]
fn download_and_attach_a_record_image() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("record-image");
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let citation = db.iter_citations().filter_map(Result::ok).next().unwrap();
    let handle = citation.handle.clone().unwrap();
    // The record's link in a note of the citation, as "Normalise sources from web links" stores it.
    let note = saga_calc::tool::normalizesources::link_note(LINK, LINK);
    let mut trans = db.transaction_begin("link", false);
    let mut note = note;
    db.add_note(&mut note, &mut trans, true).unwrap();
    let mut owner = citation.clone();
    owner.note_list.push(note.handle.clone().unwrap());
    db.commit_citation(&mut owner, &mut trans, None);
    db.transaction_commit(&mut trans).unwrap();

    let mut model = SourceList::default();
    model.set_tab(source_list::CITATIONS);
    let detail = model.detail(&db, &handle).unwrap();
    assert_eq!(detail.download.as_deref(), Some(LINK));
    assert_eq!(
        record_image::download_link(&["https://example.org/x".into()]),
        None
    );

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
    // The citation's detail lists its media.
    let detail = model.detail(&db, &handle).unwrap();
    let section = detail.sections.iter().find(|s| s.title == "Media").unwrap();
    assert_eq!(
        section.lines[0].target,
        Some((ObjKey::Media, media_handle.clone()))
    );

    // The panel shows the image, and a click opens its media object.
    assert_eq!(detail.image, Some((file.clone(), media_handle.clone())));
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
