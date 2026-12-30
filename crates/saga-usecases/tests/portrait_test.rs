//! The photo that stands for a person (`saga_usecases::portrait`), on example.gramps.

mod common;

use std::path::PathBuf;

use common::example_db;
use saga_calc::portrait::{candidates, is_passed_over};
use saga_calc::tool::normalizesources::Wording;
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::mediabase::MediaBase;
use saga_usecases::edit::empty_person;
use saga_usecases::media::{add_citation_files, add_person_files};
use saga_usecases::person_form::{self, PersonForm};
use saga_usecases::portrait::{Photo, PortraitChange, Refusal, photo_of, region_on, save};

/// Lewis Anderson Garner.
const GARNER: &str = "GNUJQCL9MD64AM56OH";
const FACE: [i32; 4] = [10, 20, 40, 60];

/// A tree beside a folder with the images `names`, each of its own content.
fn tree(name: &str, names: &[&str]) -> (DbGeneric, Vec<PathBuf>) {
    let mut db = example_db();
    let dir = std::env::temp_dir().join(format!("saga-portrait-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("media")).unwrap();
    db.set_mediapath(Some(&dir.join("media").to_string_lossy()));
    let files = names.iter().map(|name| {
        let file = dir.join(name);
        std::fs::write(&file, format!("the content of {name}")).unwrap();
        file
    });
    let files = files.collect();
    // Only the images of the tests.
    let mut person = db.get_person_from_handle(GARNER).unwrap();
    person.set_media_list(Vec::new());
    saga_usecases::edit::save_person(&mut db, &mut person).unwrap();
    (db, files)
}

/// The names of the photos that may stand for the person, the portrait first.
fn standing(db: &DbGeneric) -> Vec<String> {
    let person = db.get_person_from_handle(GARNER).unwrap();
    candidates(db, &person)
        .map(|r| {
            let media = db.get_media_from_handle(r.r#ref.as_ref().unwrap());
            media.unwrap().desc
        })
        .collect()
}

fn media_of(db: &DbGeneric, index: usize) -> String {
    let person = db.get_person_from_handle(GARNER).unwrap();
    person.media_list[index].r#ref.clone().unwrap()
}

#[test]
fn a_new_photo_goes_first_with_its_frame_and_one_undo_takes_it_back() {
    let (mut db, files) = tree("new", &["group.jpg", "wedding.jpg"]);
    add_person_files(&mut db, GARNER, &files[..1]).unwrap();
    let before = db.get_number_of_media();
    let photo = photo_of(&db, &files[1]).unwrap();
    assert_eq!(photo, Photo::File(files[1].clone()));
    let change = PortraitChange::Set(photo, Some(FACE));
    assert!(save(&mut db, GARNER, &change).unwrap().is_some());
    assert_eq!(standing(&db), ["wedding", "group"]);
    assert_eq!(db.get_number_of_media(), before + 1);
    let person = db.get_person_from_handle(GARNER).unwrap();
    assert_eq!(region_on(&person, &media_of(&db, 0)), Some(FACE));
    // The tree has a copy of its own.
    let media = db.get_media_from_handle(&media_of(&db, 0)).unwrap();
    assert!(
        media.path.contains("Garner") || media.path.contains("GARNER"),
        "{}",
        media.path
    );

    db.undo().unwrap();
    assert_eq!(standing(&db), ["group"]);
    assert_eq!(db.get_number_of_media(), before);
}

#[test]
fn a_photo_of_the_tree_is_used_again() {
    let (mut db, files) = tree("again", &["one.jpg", "two.jpg"]);
    add_person_files(&mut db, GARNER, &files).unwrap();
    let before = db.get_number_of_media();
    let two = media_of(&db, 1);
    assert_eq!(photo_of(&db, &files[1]), Ok(Photo::Tree(two.clone())));
    let change = PortraitChange::Set(Photo::Tree(two), None);
    assert!(save(&mut db, GARNER, &change).unwrap().is_some());
    assert_eq!(standing(&db), ["two", "one"]);
    assert_eq!(db.get_number_of_media(), before);
    // The same choice again changes nothing.
    assert_eq!(save(&mut db, GARNER, &change).unwrap(), None);
}

#[test]
fn without_a_portrait_the_photos_stay_and_none_takes_its_place() {
    let (mut db, files) = tree("off", &["one.jpg", "two.jpg", "three.jpg"]);
    add_person_files(&mut db, GARNER, &files[..2]).unwrap();
    assert!(
        save(&mut db, GARNER, &PortraitChange::TakeOff)
            .unwrap()
            .is_some()
    );
    assert!(standing(&db).is_empty());
    let person = db.get_person_from_handle(GARNER).unwrap();
    assert_eq!(person.media_list.len(), 2);
    assert_eq!(
        save(&mut db, GARNER, &PortraitChange::TakeOff).unwrap(),
        None
    );

    // One taken off may be chosen again, and then stands alone.
    let two = PortraitChange::Set(Photo::Tree(media_of(&db, 1)), None);
    save(&mut db, GARNER, &two).unwrap();
    assert_eq!(standing(&db), ["two"]);
    let person = db.get_person_from_handle(GARNER).unwrap();
    let passed: Vec<bool> = person.media_list.iter().map(is_passed_over).collect();
    assert_eq!(passed, [false, true]);
}

#[test]
fn the_image_of_a_record_and_a_text_are_refused() {
    let (mut db, files) = tree("refused", &["record.jpg", "notes.txt"]);
    let mut citation = Citation::new();
    let source = db
        .iter_handles(saga_db::dbconst::ObjKey::Source)
        .next()
        .unwrap();
    citation.source_handle = Some(source);
    saga_usecases::edit::save_citation(&mut db, &mut citation).unwrap();
    let handle = citation.handle.clone().unwrap();
    add_citation_files(&mut db, &handle, &files[..1]).unwrap();
    assert_eq!(photo_of(&db, &files[0]), Err(Refusal::Record));
    assert_eq!(photo_of(&db, &files[1]), Err(Refusal::NotAnImage));
}

#[test]
fn a_new_person_is_saved_with_their_portrait() {
    let (mut db, files) = tree("form", &["face.jpg"]);
    let mut person = empty_person();
    person.primary_name.set_first_name("Rosalie".to_owned());
    let form = PersonForm {
        person,
        events: Vec::new(),
        notes: Vec::new(),
        portrait: Some(PortraitChange::Set(
            Photo::File(files[0].clone()),
            Some(FACE),
        )),
        wording: Wording::default(),
    };
    let (handle, result) = person_form::save(&mut db, form);
    assert!(result.unwrap().is_some());
    let person = db.get_person_from_handle(&handle.unwrap()).unwrap();
    assert_eq!(person.get_media_list().len(), 1);
    assert_eq!(person.media_list[0].get_rectangle(), Some(FACE));
}
