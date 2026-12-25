//! "Add the images from Geneanet", a Saga addition: where the images of a recording go (`saga_calc::tool::geneanet::plan`), and adding them (`saga_usecases::geneanet::add`). The recording and the tree are of an invented family (`crates/saga-calc/tests/data/geneanet.tar` and `geneanet.ged`).

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use saga_calc::tool::geneanet::{Action, Place, PlannedPerson, Recording, plan};
use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_model::attrbase::AttributeRootBase;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::person::Person;
use saga_model::tagbase::TagBase;
use saga_usecases::geneanet::{Choice, add};

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../saga-calc/tests/data")
        .join(name)
}

fn recording() -> Recording {
    Recording::read(std::fs::read(data("geneanet.tar")).unwrap()).unwrap()
}

fn tree(dir: &TempDir) -> DbGeneric {
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    let ged = data("geneanet.ged");
    saga_usecases::exchange::import_into_tree(&path, &ged, Box::new(NoUser)).unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    db
}

fn person(db: &DbGeneric, id: &str) -> Person {
    db.get_from_saga_id::<Person>(id).unwrap().unwrap()
}

fn media(db: &DbGeneric, list: &[MediaRef]) -> Vec<Media> {
    list.iter()
        .map(|r| {
            db.get_media_from_handle(r.r#ref.as_deref().unwrap())
                .unwrap()
        })
        .collect()
}

fn titles(db: &DbGeneric, list: &[MediaRef]) -> Vec<String> {
    media(db, list).into_iter().map(|m| m.desc).collect()
}

/// Every image of the people surely found, but those to look at first.
fn sure(plan: &[PlannedPerson]) -> Vec<Choice> {
    let people = plan.iter().filter(|p| p.sure);
    people
        .flat_map(|p| {
            let person = &p.candidates[0];
            let clear = person.images.iter().filter(|i| !i.is_doubtful());
            clear.map(|image| Choice {
                seen: p.seen,
                person: person.person.clone(),
                image: image.clone(),
            })
        })
        .collect()
}

#[test]
fn finds_the_people_and_where_their_images_go() {
    let dir = TempDir::new("geneanet-plan");
    let db = tree(&dir);
    let recording = recording();
    let plan = plan(&db, &recording);
    // Paul has no image; the others are there, found or not.
    let found: Vec<(usize, bool, Vec<&str>)> = plan
        .iter()
        .map(|p| {
            let ids = p.candidates.iter().map(|c| c.saga_id.as_str()).collect();
            (p.seen, p.sure, ids)
        })
        .collect();
    assert_eq!(
        found,
        [
            // Of the two Jean Durand, the one born that year.
            (0, true, vec!["I0001"]),
            (1, true, vec!["I0003"]),
            // Nothing tells the two Zoé Durand apart: the user chooses.
            (2, false, vec!["I0005", "I0006"]),
            (3, false, vec![]),
        ]
    );
    let jean = &plan[0].candidates[0];
    assert_eq!((jean.name.as_str(), jean.years), ("Jean Durand", (1872, 0)));
    let portrait = media(&db, &person(&db, "I0001").media_list)[0]
        .handle
        .clone()
        .unwrap();
    // The portrait comes first, then the order of Geneanet.
    let images: Vec<usize> = jean.images.iter().map(|i| i.image).collect();
    assert_eq!(images, [3, 0, 1, 2, 4]);
    assert_eq!(jean.images[0].action, Action::Replace(portrait));
    assert!(matches!(
        &jean.images[1].place,
        Place::Event {
            citation: Some(_),
            ..
        }
    ));
    assert!(matches!(
        &jean.images[2].place,
        Place::Event { citation: None, .. }
    ));
    assert_eq!(
        (&jean.images[3].place, &jean.images[3].action),
        (&Place::Person, &Action::Add)
    );
    assert_eq!(jean.images[4].action, Action::NoFile);
}

#[test]
fn adds_the_images_in_one_change() {
    let dir = TempDir::new("geneanet-add");
    let mut db = tree(&dir);
    let recording = recording();
    let before = db.get_number_of_media();
    let choices = sure(&plan(&db, &recording));
    let (count, _) = add(&mut db, &recording, &choices).unwrap().unwrap();
    // Four for Jean and two for Léa, which are two of his.
    assert_eq!(count, 6);
    assert_eq!(db.get_number_of_media(), before + 3);

    let files = std::fs::read_dir(dir.0.join("Geneanet")).unwrap();
    assert_eq!(files.count(), 4);

    let jean = person(&db, "I0001");
    assert_eq!(titles(&db, &jean.media_list), ["Portrait", "IMAG1"]);
    let lea = person(&db, "I0003");
    assert_eq!(titles(&db, &lea.media_list), ["IMAG1"]);
    // The file took the place of the small image on the web, whose address is kept.
    let portrait = &media(&db, &jean.media_list)[0];
    assert_eq!(portrait.path, "Geneanet/Jean en 1900.jpg");
    assert_eq!(
        std::fs::read(dir.0.join(&portrait.path)).unwrap(),
        b"JPEG of 12-200"
    );
    assert_eq!(portrait.get_date_object().get_ymd(), (1900, 0, 0));
    assert!(
        portrait.attribute_list()[0]
            .value
            .ends_with("/200/medium.jpg?t=1")
    );

    // A record goes to its event's citation, or to the event without one, once for both spouses.
    let birth = db
        .get_event_from_handle(jean.get_birth_ref().unwrap().r#ref.as_deref().unwrap())
        .unwrap();
    let citation = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    assert_eq!(
        titles(&db, &citation.media_list),
        ["Acte de naissance, Jean DURAND"]
    );
    assert!(birth.media_list.is_empty());
    let family = db.get_family_from_handle(&jean.family_list[0]).unwrap();
    let marriage = db
        .get_event_from_handle(family.event_ref_list[0].r#ref.as_deref().unwrap())
        .unwrap();
    let act = media(&db, &marriage.media_list);
    assert_eq!(act.len(), 1);
    assert_eq!(act[0].desc, "Acte de mariage, Jean DURAND");
    let tag = db.get_tag_from_handle(&act[0].get_tag_list()[0]).unwrap();
    assert_eq!(tag.get_name(), "Record");

    // A second time, there is nothing to do.
    let again = sure(&plan(&db, &recording));
    assert!(again.iter().all(|c| !c.image.is_open()));
    assert_eq!(add(&mut db, &recording, &again).unwrap(), None);

    // One change, undone at once.
    db.undo().unwrap();
    assert_eq!(db.get_number_of_media(), before);
    assert!(
        media(&db, &person(&db, "I0001").media_list)[0]
            .path
            .starts_with("https://")
    );
}

/// Geneanet gives a record of the only marriage another year: it goes there, and says so.
#[test]
fn a_record_of_another_year_says_so() {
    let dir = TempDir::new("geneanet-year");
    let db = tree(&dir);
    let plan = plan(&db, &recording());
    let lea = &plan[1].candidates[0];
    let others: Vec<bool> = lea.images.iter().map(|i| i.other_date).collect();
    assert_eq!(others, [false, false, true]);
    assert_eq!(lea.images[2].place, lea.images[0].place);
}

/// A record whose event has an image already, perhaps the archives', says so.
#[test]
fn a_record_that_has_an_image_says_so() {
    let dir = TempDir::new("geneanet-other");
    let mut db = tree(&dir);
    let recording = recording();
    let jean = person(&db, "I0001");
    let birth = jean.get_birth_ref().unwrap().r#ref.clone().unwrap();
    let citation = db.get_event_from_handle(&birth).unwrap().citation_list[0].clone();
    let file = dir.file("archives.jpg");
    std::fs::write(&file, b"another scan").unwrap();
    saga_usecases::media::add_citation_files(&mut db, &citation, &[file]).unwrap();
    let plan = plan(&db, &recording);
    let others: Vec<usize> = plan[0].candidates[0]
        .images
        .iter()
        .filter(|i| i.other_image)
        .map(|i| i.image)
        .collect();
    assert_eq!(others, [0]);
}
