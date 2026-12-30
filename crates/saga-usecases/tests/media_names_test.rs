//! What the media screen calls a media (`saga_usecases::media_names`), its tags (`tag_media`) and deleting several (`delete::delete_media`): Saga additions, on an invented family.

use saga_date::date::Date;
use saga_db::DbError;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::attribute::Attribute;
use saga_model::citation::Citation;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;
use saga_usecases::delete::{DeleteQuestion, delete_media, delete_media_question};
use saga_usecases::media_names::{Kind, MediaNames, added, page, uses};
use saga_usecases::tag_media::tag_media;

fn shown(media: &str) -> MediaRef {
    let mut one = MediaRef::new();
    one.r#ref = Some(media.to_owned());
    one
}

fn media(path: &str, mime: &str, title: &str) -> Media {
    let mut media = Media::new();
    media.path = path.to_owned();
    media.mime = mime.to_owned();
    media.desc = title.to_owned();
    media
}

fn add(db: &mut DbGeneric, mut media: Media) -> String {
    db.with_txn::<_, DbError>("media", |db, trans| db.add_media(&mut media, trans, true))
        .unwrap()
}

/// Louis Moreau, with the images of his gallery and a birth in 1871, whose record is `record`.
fn louis(db: &mut DbGeneric, gallery: &[&str], record: &str) -> String {
    db.with_txn::<_, DbError>("louis", |db, trans| {
        let mut citation = Citation::new();
        citation.media_list.push(shown(record));
        let citation = db.add_citation(&mut citation, trans, true)?;
        let mut birth = Event::new();
        birth.r#type = EventType::from_value(EventType::BIRTH);
        birth.set_date_object(Date::from_ymd(1871, 3, 2));
        birth.citation_list.push(citation);
        let mut event_ref = EventRef::new();
        event_ref.r#ref = Some(db.add_event(&mut birth, trans, true)?);
        let mut person = Person::new();
        person.primary_name.first_name = "Louis".to_owned();
        let mut surname = Surname::new();
        surname.surname = "Moreau".to_owned();
        person.primary_name.surname_list = vec![surname];
        person.event_ref_list.push(event_ref);
        person.media_list = gallery.iter().map(|media| shown(media)).collect();
        db.add_person(&mut person, trans, true)
    })
    .unwrap()
}

#[test]
fn a_media_is_called_after_who_and_what_it_is_of() {
    let mut db = DbGeneric::new();
    let url = "https://photos.example/medium.jpg?t=1";
    let portrait = add(&mut db, media(url, "inconnu", url));
    let mut house = media("a/scan_12.jpg", "image/jpeg", "The house");
    house.set_date_object(Date::from_ymd(1912, 0, 0));
    let house = add(&mut db, house);
    let record = add(&mut db, media("a/v4.jpg", "image/jpeg", "Lanvézec, view 4"));
    let loose = add(&mut db, media("b/letter.pdf", "application/pdf", "letter"));
    let web = add(&mut db, media(url, "inconnu", url));
    let person = louis(&mut db, &[&portrait, &house], &record);

    let names = MediaNames::of(&db);
    let name = |handle: &str| {
        let name = names.name(&db.get_media_from_handle(handle).unwrap());
        (name.kind, name.name, name.note, name.surname, name.year)
    };
    let own = |kind, note: &str, year| {
        let (name, surname) = ("Louis MOREAU".to_owned(), "MOREAU".to_owned());
        (kind, name, note.to_owned(), surname, year)
    };
    assert_eq!(name(&portrait), own(Kind::Photo, "Photo", None));
    assert_eq!(
        name(&house),
        own(Kind::Photo, "The house · 1912", Some(1912))
    );
    assert_eq!(name(&record), own(Kind::Record, "Birth · 1871", Some(1871)));
    let none = String::new;
    let other = (Kind::Other, "letter".to_owned(), "Document".to_owned());
    assert_eq!(name(&loose), (other.0, other.1, other.2, none(), None));
    let photo = (Kind::Photo, "Web image".to_owned(), "Photo".to_owned());
    assert_eq!(name(&web), (photo.0, photo.1, photo.2, none(), None));

    // Who it illustrates: the person, through the event of the record.
    let used = uses(&db, &record);
    assert_eq!(used.len(), 1);
    assert_eq!(used[0].who, "Louis MOREAU");
    assert_eq!(used[0].what, "Birth · 1871");
    assert_eq!(used[0].target, (ObjKey::Person, person));
    assert_eq!(uses(&db, &portrait)[0].what, "");
    assert!(uses(&db, &loose).is_empty());
}

/// The page is the address of the media, or the one it was downloaded from.
#[test]
fn a_media_has_a_page() {
    let db = DbGeneric::new();
    let mut one = media("https://photos.example/1.jpg", "image/jpeg", "");
    let own = Some(("https://photos.example/1.jpg".to_owned(), false));
    assert_eq!(page(&db, &one), own);
    one.path = "Records/1.jpg".to_owned();
    assert_eq!(page(&db, &one), None);
    let archive = "https://archives.aisne.fr/ark:/63271/1";
    let mut address = Attribute::new();
    address.value = archive.to_owned();
    one.attribute_list.push(address);
    assert_eq!(page(&db, &one), Some((archive.to_owned(), true)));
}

/// `create_id` begins a handle with the time, in ten thousandths of a second.
#[test]
fn a_handle_says_when_a_media_was_added() {
    let mut one = Media::new();
    one.change = 1_800_000_000;
    for time in [1_260_000_000_i64, 1_790_000_000] {
        one.handle = Some(format!("{:08x}{:08x}", time * 10_000, 0x1234_5678_9abc_i64));
        assert_eq!(added(&one), time);
    }
    // Another program's handle, or none, says nothing.
    for handle in ["media-1", "1", "", "é1234567890"] {
        one.handle = Some(handle.to_owned());
        assert_eq!(added(&one), one.change, "{handle}");
    }
}

#[test]
fn several_media_are_tagged_and_deleted_at_once() {
    let mut db = DbGeneric::new();
    let all: Vec<String> = (0..3)
        .map(|n| add(&mut db, media(&format!("{n}.jpg"), "image/jpeg", "")))
        .collect();
    let person = louis(&mut db, &[&all[0], &all[2]], &all[1]);
    let tags = |db: &DbGeneric| -> Vec<usize> {
        let of = |h: &String| db.get_media_from_handle(h).unwrap().tag_list.len();
        all.iter().map(of).collect()
    };
    // A new tag, then the same one whatever its case.
    assert!(
        tag_media(&mut db, &all[..1], "Portrait", true)
            .unwrap()
            .is_some()
    );
    assert!(
        tag_media(&mut db, &all[..2], "portrait", true)
            .unwrap()
            .is_some()
    );
    assert_eq!((tags(&db), db.get_number_of_tags()), (vec![1, 1, 0], 1));
    assert_eq!(
        tag_media(&mut db, &all[..2], "Portrait", true).unwrap(),
        None
    );
    // One undo takes it back from all.
    tag_media(&mut db, &all, "Portrait", false).unwrap();
    assert_eq!(tags(&db), [0, 0, 0]);
    db.undo().unwrap();
    assert_eq!(tags(&db), [1, 1, 0]);
    assert_eq!(tag_media(&mut db, &all, "Unknown", false).unwrap(), None);
    assert!(tag_media(&mut db, &all, " ", true).is_err());

    let Some(DeleteQuestion::Ask { title, text, .. }) = delete_media_question(&db, &all) else {
        panic!("a question");
    };
    assert_eq!(title, "Delete 3 media?");
    assert!(
        text.starts_with("Used by something in the tree: 3."),
        "{text}"
    );
    delete_media(&mut db, &all).unwrap();
    assert_eq!(db.get_number_of_media(), 0);
    let gallery = |db: &DbGeneric| db.get_person_from_handle(&person).unwrap().media_list.len();
    assert_eq!(gallery(&db), 0);
    assert_eq!(delete_media_question(&db, &all), None);
    db.undo().unwrap();
    assert_eq!((db.get_number_of_media(), gallery(&db)), (3, 2));
}
