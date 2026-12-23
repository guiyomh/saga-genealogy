//! Adding media files to a tree (`saga_usecases::media`), on Gramps' example.

mod common;

use std::path::{Path, PathBuf};

use common::example_db;
use saga_db::generic::DbGeneric;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_usecases::media;

/// A database of Gramps' example with its media directory set to the example's pictures.
fn example_with_media() -> DbGeneric {
    let mut db = example_db();
    let pictures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/example/gramps");
    let pictures = std::fs::canonicalize(pictures).unwrap();
    db.set_mediapath(Some(&pictures.to_string_lossy()));
    db
}

/// "+ Add files": one media object per file, the path relative to the media directory, the title from the file name, the MIME type and checksum; all in one transaction.
#[test]
fn add_media_files() {
    let mut db = example_with_media();
    let base = PathBuf::from(db.get_mediapath().unwrap());
    let before = db.get_number_of_media();
    let files = [base.join("O0.jpg"), base.join("AntoineClaudet.png")];
    let message = media::add_files(&mut db, &files).unwrap();
    assert_eq!(message.as_deref(), Some("Add 2 media objects"));
    assert_eq!(db.get_number_of_media(), before + 2);
    let added: Vec<_> = db
        .iter_media()
        .filter_map(Result::ok)
        .filter(|m| {
            m.path == "O0.jpg"
                || (m.path == "AntoineClaudet.png"
                    && m.desc == "AntoineClaudet"
                    && m.get_saga_id().is_some_and(|id| id != "O0011"))
        })
        .collect();
    assert_eq!(added.len(), 2);
    let o0 = added.iter().find(|m| m.path == "O0.jpg").unwrap();
    assert_eq!((o0.desc.as_str(), o0.mime.as_str()), ("O0", "image/jpeg"));
    assert_eq!(o0.checksum.len(), 32);
    assert!(db.undo().unwrap());
    assert_eq!(db.get_number_of_media(), before);

    let message = media::add_files(&mut db, &files[..1]).unwrap();
    assert_eq!(message.as_deref(), Some("Add Media Object (O0)"));
}

/// The other pages of a record: after the images of the citation, in one transaction; a file the tree has is not added twice.
#[test]
fn add_the_images_of_a_record() {
    use saga_model::mediabase::MediaBase;
    let mut db = example_with_media();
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
    std::fs::copy(base.join("AntoineClaudet.png"), &copy).unwrap();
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
    let message = media::save_region(&mut db, &handle, &media, Some(0), region).unwrap();
    assert!(message.unwrap().starts_with("Edit Person"));
    assert_eq!(list(&db)[0].rect, region);
    media::save_region(&mut db, &handle, &media, Some(0), Some([0, 0, 100, 100])).unwrap();
    assert_eq!(list(&db)[0].rect, None);
    // Another media at that index: nothing is saved.
    let other = media::save_region(&mut db, &handle, "other", Some(0), region).unwrap();
    assert_eq!(other, None);

    media::save_region(&mut db, &handle, &media, None, region).unwrap();
    assert_eq!(list(&db).len(), count + 1);
    assert_eq!(list(&db)[count].rect, region);
    assert!(db.undo().unwrap());
    assert_eq!(list(&db).len(), count);
}
