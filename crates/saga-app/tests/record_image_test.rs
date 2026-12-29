//! "Download the record's image" (`saga_app::media::record_image`, a Saga addition) in the detail panel of a citation whose note links to an ARK permalink: the download is offered, then the image kept is listed and shown. Keeping it is tested in `crates/saga-usecases/tests/record_image_test.rs`. No request is made: the image is synthetic.

mod common;

use common::{TempDir, example_db};
use saga_app::media::record_image::download_link;
use saga_app::records::list::model::ListModel;
use saga_app::records::source_list::{self, SourceList};
use saga_calc::tool::recordimage::RecordImage;
use saga_db::dbconst::ObjKey;
use saga_usecases::record_image::attach;

const LINK: &str = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/12";

#[test]
fn detail_of_a_citation_with_a_record_image() {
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
    assert_eq!(download_link(&["https://example.org/x".into()]), None);
    // The Nord's permalinks name their image: offered for a view, not for a register.
    let register = "https://archivesdepartementales.lenord.fr/ark:/33518/zsynthetic01";
    let view = format!("{register}/01234567-89ab-4cde-8f01-23456789abcd");
    assert_eq!(download_link(&[register.into()]), None);
    assert_eq!(download_link(&[register.into(), view.clone()]), Some(view));

    let image = RecordImage {
        bytes: vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10, b'J', b'F', b'I', b'F'],
        file_name: "FRAD002_SYNTH_0012.jpg".into(),
    };
    attach(&mut db, &handle, LINK, &image).unwrap();
    let owner = db.get_citation_from_handle(&handle).unwrap();
    let media_handle = owner.media_list.last().unwrap().r#ref.clone().unwrap();
    // The image is under the name Saga gives it, in the folder of the tree's images.
    let media = db.get_media_from_handle(&media_handle).unwrap();
    let file = dir.0.join(&media.path);
    assert!(media.path.starts_with("Records/") && file.is_file());
    // The citation's detail lists its media.
    let detail = model.detail(&db, &handle).unwrap();
    let section = detail.sections.iter().find(|s| s.title == "Media").unwrap();
    assert_eq!(
        section.lines[0].target,
        Some((ObjKey::Media, media_handle.clone()))
    );

    // The panel shows the image, and a click opens its media object.
    assert_eq!(detail.image, Some((file.clone(), media_handle.clone())));
}

/// The editor of a citation shows the whole record: the images of the citations of the same source for the same event too, in the order of the views, starting on its own. Another source's image is another record.
#[test]
fn the_pages_of_a_record_across_its_citations() {
    use saga_model::citation::Citation;
    use saga_model::mediaref::MediaRef;

    let dir = TempDir::new("record-pages");
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let sources: Vec<String> = db
        .iter_sources()
        .filter_map(|s| s.ok()?.handle)
        .take(2)
        .collect();
    let mut event = db.iter_events().filter_map(Result::ok).next().unwrap();
    event.citation_list.clear();
    let mut handles = Vec::new();
    db.with_txn("test", |db, trans| {
        for (view, source) in [("view 63", 0), ("view 9", 0), ("view 1", 1)] {
            let name = format!("{view}.png");
            image::DynamicImage::new_rgb8(4, 2)
                .save(dir.file(&name))
                .unwrap();
            let mut media = saga_model::media::Media::new();
            media.path = name;
            media.mime = "image/png".to_owned();
            let mut reference = MediaRef::new();
            reference.r#ref = Some(db.add_media(&mut media, trans, true)?);
            let mut citation = Citation::new();
            citation.source_handle = Some(sources[source].clone());
            citation.page = view.to_owned();
            citation.media_list.push(reference);
            handles.push(db.add_citation(&mut citation, trans, true)?);
        }
        event.citation_list.extend(handles.iter().cloned());
        db.commit_event(&mut event, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    let pages = |handle: &String| {
        let citation = db.get_citation_from_handle(handle).unwrap();
        let (pages, at) = saga_app::media::record_image::pages(&db, &citation);
        let names: Vec<_> = pages
            .iter()
            .map(|(file, _)| file.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        (names, at)
    };
    let record = vec!["view 9".to_owned(), "view 63".to_owned()];
    assert_eq!(pages(&handles[0]), (record.clone(), 1));
    assert_eq!(pages(&handles[1]), (record, 0));
    assert_eq!(pages(&handles[2]), (vec!["view 1".to_owned()], 0));
}
