//! The form that edits a person on one page (`saga_usecases::person_form`), on example.gramps: everything in one transaction, taken back by one Undo.

mod common;

use common::example_db;
use saga_calc::tool::normalizesources::Wording;
use saga_db::generic::DbGeneric;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::placebase::PlaceBase;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::edit::{SaveError, delete_event, empty_person};
use saga_usecases::event_form::{
    DetachedMedia, EventForm, NewCitation, NewParticipant, NoteForm, Who, participants, split_name,
};
use saga_usecases::person_form::{
    BAPTISM_TYPES, BIRTH_TYPES, BURIAL_TYPES, DEATH_TYPES, PersonForm, find_event, save,
};

const LINK: &str = "https://archives.aisne.fr/ark:/63271/vta5241/daogrp/0/45";

fn named(given: &str, surname: &str) -> Person {
    let mut person = empty_person();
    person.primary_name.set_first_name(given.to_owned());
    let mut surnames = person.primary_name.get_surname_list().clone();
    surnames[0].set_surname(surname.to_owned());
    person.primary_name.set_surname_list(surnames);
    person.gender = Person::MALE;
    person
}

fn event(kind: i32, date: &str) -> EventForm {
    let mut event = Event::new();
    event.set_type(EventType::from_value(kind));
    saga_model::datebase::set_date(&mut event, date);
    EventForm {
        event,
        ..Default::default()
    }
}

fn form(person: Person, events: Vec<EventForm>) -> PersonForm {
    PersonForm {
        person,
        events,
        notes: Vec::new(),
        portrait: None,
        wording: Wording::default(),
    }
}

fn saved(db: &mut DbGeneric, form: PersonForm) -> Person {
    let (handle, result) = save(db, form);
    assert!(result.unwrap().is_some());
    db.get_person_from_handle(&handle.unwrap()).unwrap()
}

/// The numbers of people, events, places, sources, citations, repositories and notes.
fn counts(db: &DbGeneric) -> [usize; 7] {
    [
        db.get_number_of_people(),
        db.get_number_of_events(),
        db.get_number_of_places(),
        db.get_number_of_sources(),
        db.get_number_of_citations(),
        db.get_number_of_repositories(),
        db.get_number_of_notes(),
    ]
}

/// A new person with everything the form can add, in one transaction; one Undo takes it all back.
#[test]
fn a_new_person_is_one_transaction() {
    let mut db = example_db();
    let before = counts(&db);
    let mut birth = event(EventType::BIRTH, "9 June 1893");
    birth.new_place = Some("Laon Synthetic".to_owned());
    birth.citations = vec![NewCitation::Link(LINK.to_owned())];
    birth.notes = vec![NoteForm {
        handle: None,
        text: "Born at home.".to_owned(),
    }];
    let mut baptism = event(EventType::BAPTISM, "11 June 1893");
    baptism.participants = vec![NewParticipant {
        who: Who::New {
            given: "Paul".to_owned(),
            surname: "Synthetic".to_owned(),
            gender: Person::MALE,
        },
        role: EventRoleType::GODPARENT,
    }];
    let mut new = form(
        named("Henri", "Synthetic"),
        vec![birth, baptism, event(EventType::DEATH, "17 January 1967")],
    );
    new.notes = vec![NoteForm {
        handle: None,
        text: "A cabinetmaker.".to_owned(),
    }];
    let person = saved(&mut db, new);
    let after = counts(&db);
    // The person and the godfather; the notes of the person, of the birth and of the link.
    assert_eq!(
        after,
        [
            before[0] + 2,
            before[1] + 3,
            before[2] + 1,
            before[3] + 1,
            before[4] + 1,
            before[5] + 1,
            before[6] + 3
        ]
    );
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let place = db.get_place_from_handle(birth.get_place_handle()).unwrap();
    assert_eq!(place.get_name().get_value(), "Laon Synthetic");
    let citation = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    assert_eq!(citation.page, "view 45");
    let source = db
        .get_source_from_handle(citation.source_handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(
        source.title,
        "Archives départementales de l'Aisne — Laon Synthetic, 1893"
    );
    let death = find_event(&db, &person, DEATH_TYPES).unwrap();
    assert_eq!(death.get_date_object().get_year(), 1967);
    let baptism = find_event(&db, &person, BAPTISM_TYPES).unwrap();
    let present = participants(
        &db,
        baptism.handle.as_ref().unwrap(),
        person.handle.as_ref().unwrap(),
    );
    assert_eq!(present.len(), 1);
    assert_eq!(present[0].name, "Synthetic, Paul");
    assert_eq!(present[0].role.value(), EventRoleType::GODPARENT);

    assert!(db.undo().unwrap());
    assert_eq!(counts(&db), before);
}

/// The register and the archive of a link the tree has are used again.
#[test]
fn a_known_register_is_used_again() {
    let mut db = example_db();
    let mut birth = event(EventType::BIRTH, "1893");
    birth.citations = vec![NewCitation::Link(LINK.to_owned())];
    let person = saved(&mut db, form(named("Henri", "Synthetic"), vec![birth]));
    let before = counts(&db);
    let mut death = event(EventType::DEATH, "1967");
    death.citations = vec![NewCitation::Link(LINK.replace("/45", "/46"))];
    saved(&mut db, form(person, vec![death]));
    let after = counts(&db);
    assert_eq!(after[3], before[3], "the source");
    assert_eq!(after[5], before[5], "the repository");
    assert_eq!(after[4], before[4] + 1, "the citation");
}

/// A link of a site Saga does not know is cited too, under the name of its host; a text that is no link is not.
#[test]
fn an_unknown_link_is_kept() {
    let mut db = example_db();
    let mut birth = event(EventType::BIRTH, "1893");
    birth.citations = vec![NewCitation::Link("https://records.example/7".to_owned())];
    let person = saved(&mut db, form(named("Henri", "Synthetic"), vec![birth]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let citation = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    let source = db
        .get_source_from_handle(citation.source_handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(source.title, "records.example");
    let note: Note = db.get_note_from_handle(&citation.note_list[0]).unwrap();
    assert_eq!(note.get(), "https://records.example/7");
}

/// Nothing changed: nothing is written. A person without data is refused, and so is a half-written form: nothing stays of it.
#[test]
fn nothing_is_written_without_a_change() {
    let mut db = example_db();
    let person = db
        .get_person_from_handle(&db.get_default_handle().unwrap())
        .unwrap();
    let event = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let same = EventForm {
        event,
        ..Default::default()
    };
    let (_, result) = save(&mut db, form(person, vec![same]));
    assert_eq!(result.unwrap(), None);

    let before = counts(&db);
    let (_, result) = save(&mut db, form(empty_person(), Vec::new()));
    assert!(matches!(result, Err(SaveError::Dialog { .. })));
    let mut birth = self::event(EventType::BIRTH, "1893");
    birth.participants = vec![NewParticipant {
        who: Who::Tree("no such person".to_owned()),
        role: EventRoleType::WITNESS,
    }];
    let (_, result) = save(&mut db, form(named("Henri", "Synthetic"), vec![birth]));
    assert!(matches!(result, Err(SaveError::Db(_))));
    assert_eq!(counts(&db), before);
}

/// An event removed goes with the references to it; a witness taken off keeps the rest of their events; a note emptied is taken off.
#[test]
fn what_is_taken_off() {
    let mut db = example_db();
    let mut burial = event(EventType::BURIAL, "1967");
    burial.notes = vec![NoteForm {
        handle: None,
        text: "In the family grave.".to_owned(),
    }];
    let witness = db.get_default_handle().unwrap();
    let refs = |db: &DbGeneric| {
        db.get_person_from_handle(&witness)
            .unwrap()
            .get_event_ref_list()
            .len()
    };
    let events = refs(&db);
    burial.participants = vec![NewParticipant {
        who: Who::Tree(witness.clone()),
        role: EventRoleType::WITNESS,
    }];
    let person = saved(
        &mut db,
        form(
            named("Henri", "Synthetic"),
            vec![burial, event(EventType::DEATH, "1967")],
        ),
    );
    assert_eq!(refs(&db), events + 1);
    let burial = find_event(&db, &person, BURIAL_TYPES).unwrap();
    let note = burial.note_list[0].clone();
    let off = EventForm {
        event: burial,
        notes: vec![NoteForm {
            handle: Some(note),
            text: String::new(),
        }],
        removed_participants: vec![witness.clone()],
        ..Default::default()
    };
    let gone = EventForm {
        event: find_event(&db, &person, DEATH_TYPES).unwrap(),
        remove: true,
        ..Default::default()
    };
    let total = db.get_number_of_events();
    let person = saved(&mut db, form(person, vec![off, gone]));
    assert_eq!(refs(&db), events);
    assert_eq!(db.get_number_of_events(), total - 1);
    assert!(person.get_death_ref().is_none());
    assert_eq!(person.get_event_ref_list().len(), 1);
    assert!(
        find_event(&db, &person, BURIAL_TYPES)
            .unwrap()
            .note_list
            .is_empty()
    );
}

/// The image of a record goes with its source.
#[test]
fn an_image_goes_with_the_new_source() {
    let mut db = example_db();
    let dir = common::TempDir::new("person-form-image");
    let file = dir.file("record.png");
    std::fs::write(&file, b"\x89PNG\r\n\x1a\n").unwrap();
    let mut birth = event(EventType::BIRTH, "1893");
    birth.citations = vec![NewCitation::Title {
        title: "A family book".to_owned(),
        page: "p. 3".to_owned(),
    }];
    birth.images = vec![file.into()];
    let person = saved(&mut db, form(named("Henri", "Synthetic"), vec![birth]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    assert!(birth.media_list.is_empty());
    let citation = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    assert_eq!(citation.page, "p. 3");
    assert_eq!(citation.media_list.len(), 1);
}

/// The source that says an event comes from someone else's tree is not its record: the image goes to the record when the event has one, else to the event.
#[test]
fn an_image_does_not_go_with_the_tree_of_someone() {
    use saga_model::src::Source;
    let mut db = example_db();
    let dir = common::TempDir::new("person-form-tree");
    let file = dir.file("record.png");
    std::fs::write(&file, b"\x89PNG\r\n\x1a\n").unwrap();
    let mut source = Source::new();
    source.title = "Arbre de Paul Girard".to_owned();
    source.author = "Paul Girard".to_owned();
    saga_usecases::edit::save_source(&mut db, &mut source).unwrap();
    let mut birth = event(EventType::BIRTH, "1765");
    birth.citations = vec![NewCitation::Source {
        handle: source.handle.unwrap(),
        page: "Louis Moreau".to_owned(),
    }];
    let person = saved(&mut db, form(named("Louis", "Synthetic"), vec![birth]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let tree = birth.citation_list[0].clone();
    let with_image = EventForm {
        event: birth,
        images: vec![file.into()],
        ..Default::default()
    };
    let person = saved(&mut db, form(person, vec![with_image]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    assert!(media_of(&db, &tree).is_empty());
    assert_eq!(birth.media_list.len(), 1);
}

/// The PDF of an archive gives its scan, with a source or without one, and never the PDF itself; one without a scan is said, and nothing is saved.
#[test]
fn the_scan_of_a_pdf_goes_with_the_event() {
    use saga_model::tagbase::TagBase;
    let mut db = example_db();
    let dir = common::TempDir::new("person-form-pdf");
    db.set_mediapath(Some(&dir.file("").to_string_lossy()));
    let scan = b"\xff\xd8 scan \xff\xd9";
    let mut pdf = format!(
        "%PDF-1.3\n5 0 obj\n<</Subtype /Image /Width 9 /Height 9 /Filter /DCTDecode /Length {}>>\nstream\n",
        scan.len()
    )
    .into_bytes();
    pdf.extend(scan);
    pdf.extend(b"\nendstream\nendobj\n");
    let file = dir.file("print.pdf");
    std::fs::write(&file, pdf).unwrap();

    let mut birth = event(EventType::BIRTH, "1810");
    birth.citations = vec![NewCitation::Title {
        title: "A register".to_owned(),
        page: "view 3".to_owned(),
    }];
    birth.images = vec![file.clone().into()];
    let person = saved(&mut db, form(named("Henri", "Synthetic"), vec![birth]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let citation = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    assert_eq!(citation.media_list.len(), 1);
    let handle = citation.media_list[0].r#ref.clone().unwrap();
    let media = db.get_media_from_handle(&handle).unwrap();
    assert_eq!(media.mime, "image/jpeg");
    assert_eq!(media.desc, "A register, view 3");
    assert_eq!(media.get_tag_list().len(), 1);

    // The same PDF for an event without a source: the media object of its scan is there already.
    let mut birth = event(EventType::BIRTH, "1810");
    birth.images = vec![file.into()];
    let person = saved(&mut db, form(named("Paul", "Synthetic"), vec![birth]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    assert_eq!(birth.media_list.len(), 1);
    assert_eq!(birth.media_list[0].r#ref.as_ref(), Some(&handle));

    let empty = dir.file("empty.pdf");
    std::fs::write(&empty, b"%PDF-1.3\n").unwrap();
    let mut birth = event(EventType::BIRTH, "1810");
    birth.images = vec![empty.into()];
    let people = db.get_number_of_people();
    let refused = form(named("Louis", "Synthetic"), vec![birth]);
    assert!(save(&mut db, refused).1.is_err());
    assert_eq!(db.get_number_of_people(), people);
}

#[test]
fn a_typed_name_is_split() {
    let split = |text: &str| {
        let (given, surname) = split_name(text);
        format!("{given}|{surname}")
    };
    assert_eq!(split("Paul Louis Delattre"), "Paul Louis|Delattre");
    assert_eq!(split("Paul DE LA TOUR"), "Paul|DE LA TOUR");
    assert_eq!(split("Delattre, Paul Louis"), "Paul Louis|Delattre");
    assert_eq!(split("Delattre"), "|Delattre");
    assert_eq!(split(" "), "|");
}

/// A birth and a death with the same image, each through a source of its own: the birth, the death and the image.
fn two_events_with_an_image(db: &mut DbGeneric, dir: &common::TempDir) -> (Person, String) {
    let file = dir.file("record.png");
    std::fs::write(&file, b"\x89PNG\r\n\x1a\n").unwrap();
    let with_image = |kind, date| {
        let mut form = event(kind, date);
        form.citations = vec![NewCitation::Title {
            title: "A register".to_owned(),
            page: "view 319".to_owned(),
        }];
        form.images = vec![file.clone().into()];
        form
    };
    let events = vec![
        with_image(EventType::BIRTH, "1815"),
        with_image(EventType::DEATH, "1900"),
    ];
    let person = saved(db, form(named("Jeanne", "Synthetic"), events));
    let birth = find_event(db, &person, BIRTH_TYPES).unwrap();
    let media = media_of(db, &birth.citation_list[0]);
    assert_eq!(media.len(), 1);
    (person, media[0].clone())
}

fn media_of(db: &DbGeneric, citation: &str) -> Vec<String> {
    let citation = db.get_citation_from_handle(citation).unwrap();
    citation
        .media_list
        .into_iter()
        .filter_map(|r| r.r#ref)
        .collect()
}

/// `event` without `media` on its first source.
fn without(event: Event, media: &str) -> EventForm {
    EventForm {
        detached: vec![DetachedMedia {
            citation: event.citation_list[0].clone(),
            media: media.to_owned(),
        }],
        event,
        ..Default::default()
    }
}

/// An image put on the wrong event is taken off it: the source and the image stay, and so does the image of the other event. One Undo brings it back.
#[test]
fn an_image_is_taken_off_an_event() {
    let mut db = example_db();
    let dir = common::TempDir::new("person-form-detach");
    let (person, media) = two_events_with_an_image(&mut db, &dir);
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let death = find_event(&db, &person, DEATH_TYPES).unwrap();
    let before = counts(&db);

    let off = without(death.clone(), &media);
    let person = saved(&mut db, form(person, vec![off.clone()]));
    let now = find_event(&db, &person, DEATH_TYPES).unwrap();
    assert_eq!(now.citation_list, death.citation_list);
    assert!(media_of(&db, &death.citation_list[0]).is_empty());
    assert_eq!(
        media_of(&db, &birth.citation_list[0]),
        std::slice::from_ref(&media)
    );
    assert!(db.get_media_from_handle(&media).is_ok());
    assert_eq!(counts(&db), before);

    // Taken off already: nothing to save.
    assert!(save(&mut db, form(person, vec![off])).1.unwrap().is_none());
    assert!(db.undo().unwrap());
    assert_eq!(media_of(&db, &death.citation_list[0]), [media]);
}

/// A source that proves two events keeps its image for the other one: the event gets a copy of the source without it.
#[test]
fn an_image_of_a_shared_source_stays_on_the_other_event() {
    let mut db = example_db();
    let dir = common::TempDir::new("person-form-detach-shared");
    let (person, media) = two_events_with_an_image(&mut db, &dir);
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let mut death = find_event(&db, &person, DEATH_TYPES).unwrap();
    let shared = birth.citation_list[0].clone();
    death.citation_list = vec![shared.clone()];
    let together = EventForm {
        event: death,
        ..Default::default()
    };
    let person = saved(&mut db, form(person, vec![together]));
    let death = find_event(&db, &person, DEATH_TYPES).unwrap();

    let person = saved(&mut db, form(person, vec![without(death, &media)]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let death = find_event(&db, &person, DEATH_TYPES).unwrap();
    assert_eq!(birth.citation_list, std::slice::from_ref(&shared));
    assert_eq!(media_of(&db, &shared), [media]);
    assert_eq!(death.citation_list.len(), 1);
    assert_ne!(death.citation_list[0], shared);
    assert!(media_of(&db, &death.citation_list[0]).is_empty());
    let (old, new) = (
        db.get_citation_from_handle(&shared).unwrap(),
        db.get_citation_from_handle(&death.citation_list[0])
            .unwrap(),
    );
    assert_eq!(
        (new.source_handle, &new.page),
        (old.source_handle, &old.page)
    );
    assert_ne!(new.saga_id, old.saga_id);
}

/// A sheet still open when an event it shows is deleted, on the same computer: it is saved, without a link to what is no longer in the tree.
#[test]
fn an_event_deleted_meanwhile_leaves_no_broken_link() {
    let mut db = DbGeneric::new();
    let person = saved(
        &mut db,
        form(
            named("Jean", "Martin"),
            vec![
                event(EventType::OCCUPATION, "1880"),
                event(EventType::BIRTH, "1850"),
            ],
        ),
    );
    let gone = person
        .event_ref_list
        .iter()
        .filter_map(|r| r.r#ref.clone())
        .find(|h| {
            let event = db.get_event_from_handle(h).unwrap();
            event.get_type().value() == EventType::OCCUPATION
        })
        .unwrap();
    delete_event(&mut db, &gone).unwrap();
    let mut sheet = person;
    sheet.primary_name.set_nick_name("Jeannot".to_owned());
    let person = saved(&mut db, form(sheet, Vec::new()));
    assert_eq!(person.primary_name.nick, "Jeannot");
    assert_eq!(person.event_ref_list.len(), 1);
    let birth = find_event(&db, &person, BIRTH_TYPES).expect("the birth");
    assert_ne!(birth.handle, Some(gone));
}

/// A source that only mentions an event gets no image of its record. What the event says of it follows the copy made for the event, and goes when the source is taken off.
#[test]
fn a_mention_gets_no_image() {
    use saga_calc::records::{Act, is_record};
    let mut db = example_db();
    let dir = common::TempDir::new("person-form-mention");
    let (person, media) = two_events_with_an_image(&mut db, &dir);
    let mut birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let source = birth.citation_list[0].clone();
    // The same source for the death: a change of one leaves the other as it is.
    let mut death = find_event(&db, &person, DEATH_TYPES).unwrap();
    death.citation_list = vec![source.clone()];
    saga_usecases::edit::save_event(&mut db, &mut death).unwrap();
    let event = birth.handle.clone().unwrap();
    saga_usecases::records::set_is_record(&mut db, &event, &source, false).unwrap();
    birth = db.get_event_from_handle(&event).unwrap();

    let other = dir.file("other.png");
    std::fs::write(&other, b"\x89PNG\r\n\x1a\n other").unwrap();
    let with_image = EventForm {
        event: birth,
        images: vec![other.into()],
        ..Default::default()
    };
    let person = saved(&mut db, form(person, vec![with_image]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    assert_eq!(media_of(&db, &source), std::slice::from_ref(&media));
    assert_eq!(birth.media_list.len(), 1);

    let person = saved(&mut db, form(person, vec![without(birth, &media)]));
    let mut birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    assert_ne!(birth.citation_list[0], source);
    let copy = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    assert!(!is_record(&db, &birth, &copy, Act::Birth));

    birth.citation_list.clear();
    let off = EventForm {
        event: birth,
        ..Default::default()
    };
    let person = saved(&mut db, form(person, vec![off]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    assert!(birth.attribute_list.is_empty());
}

/// A form opened before the window of a citation said that it is not the record does not take that back.
#[test]
fn a_form_keeps_the_mark_made_meanwhile() {
    use saga_calc::records::{Act, is_record};
    let mut db = example_db();
    let dir = common::TempDir::new("person-form-meanwhile");
    let (person, _) = two_events_with_an_image(&mut db, &dir);
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let event = birth.handle.clone().unwrap();
    let source = birth.citation_list[0].clone();
    let opened = EventForm {
        event: birth,
        ..Default::default()
    };
    saga_usecases::records::set_is_record(&mut db, &event, &source, false).unwrap();
    let (_, result) = save(&mut db, form(person, vec![opened]));
    result.unwrap();
    let birth = db.get_event_from_handle(&event).unwrap();
    let citation = db.get_citation_from_handle(&source).unwrap();
    assert!(!is_record(&db, &birth, &citation, Act::Birth));
}

/// An event of the form that cannot be read any more stops the save: the marks of the form may be older than those of the tree.
#[test]
fn an_event_that_cannot_be_read_stops_the_save() {
    use saga_db::dbconst::ObjKey;
    use saga_db::sqlite::SqliteStorage;
    use saga_db::storage::Storage;
    use serde_json::json;
    let dir = common::TempDir::new("person-form-unread");
    let path = dir.file("tree.saga");
    let storage = SqliteStorage::create(&path).unwrap();
    let mut db = DbGeneric::with_storage(Box::new(storage));
    let birth = event(EventType::BIRTH, "1850");
    let person = saved(&mut db, form(named("Jean", "Martin"), vec![birth]));
    let birth = find_event(&db, &person, BIRTH_TYPES).unwrap();
    let handle = birth.handle.clone().unwrap();
    let broken = json!("broken");
    let mut storage = SqliteStorage::open(std::path::Path::new(&path), false).unwrap();
    storage.put(ObjKey::Event, &handle, &broken).unwrap();
    drop(storage);

    let opened = EventForm {
        event: birth,
        ..Default::default()
    };
    let (_, result) = save(&mut db, form(person, vec![opened]));
    assert!(matches!(result, Err(SaveError::Db(_))));
    assert_eq!(db.get_raw_data(ObjKey::Event, &handle), Some(broken));
}
