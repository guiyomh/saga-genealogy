//! The records to find: the levels, the score of a small tree, the searches kept in To Do notes, and what survives an export (`saga_calc::records`, `saga_usecases::records`).

#![allow(clippy::field_reassign_with_default)]

mod common;

use common::TempDir;
use saga_calc::records::score::{self, Board};
use saga_calc::records::search::{self, Look, Owner};
use saga_calc::records::{Act, Level, act_of, expected, first_record, is_record, wanted};
use saga_calc::sourcing::{Sourcing, sourcing};
use saga_date::Date;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_model::SagaType;
use saga_model::attribute::AttributeRoot;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::person::{Gender, Person};
use saga_model::src::Source;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcattrtype::SrcAttributeType;
use saga_model::surname::Surname;
use saga_usecases::records::{self as usecase, Entry};
use saga_usecases::transcription::{self, Holder};

/// Claire, her parents Paul and Hélène, and Paul's parents Henri and Marguerite: all invented.
struct Tree {
    db: DbGeneric,
    claire: Handle,
    paul: Handle,
    helene: Handle,
    henri: Handle,
    parents: Handle,
    /// The citation of Paul's birth.
    birth: Handle,
}

fn event(db: &mut DbGeneric, kind: i32, year: i64, cited: bool) -> EventRef {
    let mut event = Event::default();
    event.r#type = EventType::from_value(kind);
    event.date = Date::from_ymd(year, 1, 1);
    db.with_txn("event", |db, trans| {
        if cited {
            let mut source = Source::default();
            let source = db.add(&mut source, trans, true)?;
            let mut citation = Citation::new();
            citation.source_handle = Some(source);
            citation.page = format!("vue {year}");
            event
                .citation_list
                .push(db.add(&mut citation, trans, true)?);
        }
        db.add(&mut event, trans, true)
    })
    .unwrap();
    let mut event_ref = EventRef::default();
    event_ref.r#ref = event.handle;
    event_ref
}

fn person(
    db: &mut DbGeneric,
    first: &str,
    last: &str,
    gender: Gender,
    events: Vec<EventRef>,
) -> Handle {
    let mut person = Person::default();
    person.gender = gender;
    person.primary_name.first_name = first.into();
    let mut surname = Surname::new();
    surname.surname = last.into();
    person.primary_name.surname_list = vec![surname];
    for event in events {
        let kind = db
            .get_event_from_handle(event.r#ref.as_deref().unwrap())
            .unwrap()
            .get_type()
            .value();
        match kind {
            EventType::BIRTH => person.set_birth_ref(Some(event)),
            EventType::DEATH => person.set_death_ref(Some(event)),
            _ => person.event_ref_list.push(event),
        }
    }
    db.with_txn("person", |db, trans| db.add(&mut person, trans, true))
        .unwrap()
}

fn family(
    db: &mut DbGeneric,
    father: &str,
    mother: &str,
    child: &str,
    marriage: Option<EventRef>,
) -> Handle {
    let mut family = Family::new();
    family.father_handle = Some(father.to_owned());
    family.mother_handle = Some(mother.to_owned());
    family.event_ref_list.extend(marriage);
    let mut child_ref = ChildRef::default();
    child_ref.r#ref = Some(child.to_owned());
    family.child_ref_list.push(child_ref);
    db.with_txn("family", |db, trans| {
        let handle = db.add(&mut family, trans, true)?;
        for parent in [father, mother] {
            let mut person = db.get_person_from_handle(parent)?;
            person.family_list.push(handle.clone());
            db.commit(&mut person, trans, None);
        }
        let mut person = db.get_person_from_handle(child)?;
        person.parent_family_list.push(handle.clone());
        db.commit(&mut person, trans, None);
        Ok::<_, saga_db::DbError>(handle)
    })
    .unwrap()
}

fn tree() -> Tree {
    let mut db = DbGeneric::new();
    let birth = event(&mut db, EventType::BIRTH, 1860, true);
    let citation = db
        .get_event_from_handle(birth.r#ref.as_deref().unwrap())
        .unwrap()
        .citation_list[0]
        .clone();
    let death = event(&mut db, EventType::DEATH, 1931, false);
    let claire = person(&mut db, "Claire", "Moreau", Person::FEMALE, vec![]);
    let paul = person(&mut db, "Paul", "Moreau", Person::MALE, vec![birth, death]);
    let baptism = event(&mut db, EventType::BAPTISM, 1864, true);
    let helene = person(&mut db, "Hélène", "Dubois", Person::FEMALE, vec![baptism]);
    let old = event(&mut db, EventType::BIRTH, 1828, false);
    let henri = person(&mut db, "Henri", "Moreau", Person::MALE, vec![old]);
    let marguerite = person(&mut db, "Marguerite", "Lefèvre", Person::FEMALE, vec![]);
    let wedding = event(&mut db, EventType::MARRIAGE, 1888, true);
    let parents = family(&mut db, &paul, &helene, &claire, Some(wedding));
    family(&mut db, &henri, &marguerite, &paul, None);
    Tree {
        db,
        claire,
        paul,
        helene,
        henri,
        parents,
        birth: citation,
    }
}

fn birth_of(t: &Tree) -> Handle {
    let paul = t.db.get_person_from_handle(&t.paul).unwrap();
    paul.get_birth_ref().unwrap().r#ref.clone().unwrap()
}

/// Add the citation of Paul's birth to another event.
fn cite(t: &mut Tree, event: &str) {
    let mut event = t.db.get_event_from_handle(event).unwrap();
    event.citation_list.push(t.birth.clone());
    saga_usecases::edit::save_event(&mut t.db, &mut event).unwrap();
}

/// What Saga 0.4.0 wrote on a citation that is not the record of `act`.
fn old_mark(t: &mut Tree, act: Act) {
    let mut citation = t.db.get_citation_from_handle(&t.birth).unwrap();
    let mut mark = SrcAttribute::default();
    mark.set_type(SrcAttributeType::from_string("Pas l'acte"));
    mark.set_value(search::title_word(act).fr.to_owned());
    citation.attribute_list.push(mark);
    saga_usecases::edit::save_citation(&mut t.db, &mut citation).unwrap();
}

/// Whether the citation of Paul's birth is the record of an event.
fn is(t: &Tree, event: &str) -> bool {
    let event = t.db.get_event_from_handle(event).unwrap();
    let citation = t.db.get_citation_from_handle(&t.birth).unwrap();
    is_record(&t.db, &event, &citation, act_of(&event.r#type).unwrap())
}

fn light(db: &DbGeneric, handle: &str) -> Sourcing {
    sourcing(db, &db.get_person_from_handle(handle).unwrap())
}

fn searches(db: &DbGeneric, handle: &str) -> Vec<search::Search> {
    search::of_person(db, &db.get_person_from_handle(handle).unwrap())
}

fn look(date: &str, text: &str) -> Look {
    Look {
        date: date.into(),
        text: text.into(),
    }
}

/// Eleven records: three each but one marriage per couple. Paul's birth, Hélène's baptism and their marriage have a source.
#[test]
fn the_score_counts_what_is_expected_of_the_ancestors() {
    let t = tree();
    let board: Board = score::board(&t.db, &t.claire);
    let sosa: Vec<u128> = board.ancestors.iter().map(|a| a.sosa).collect();
    assert_eq!(sosa, [2, 3, 4, 5]);
    let records: Vec<(u128, Act, bool)> = board
        .records
        .iter()
        .map(|r| (board.ancestor(r).sosa, r.act, r.reached.level.is_some()))
        .collect();
    assert_eq!(
        records,
        [
            (2, Act::Birth, true),
            (2, Act::Marriage, true),
            (2, Act::Death, false),
            (3, Act::Birth, true),
            (3, Act::Death, false),
            (4, Act::Birth, false),
            (4, Act::Marriage, false),
            (4, Act::Death, false),
            (5, Act::Birth, false),
            (5, Act::Death, false),
        ]
    );
    assert_eq!(board.count(Level::Sourced), 3);
    assert_eq!(board.count(Level::Image), 0);
    assert_eq!(board.missing().len(), 7);
    assert!(board.unfinished().is_empty());
    let branches: Vec<_> = board
        .branches
        .iter()
        .map(|b| (b.sosa, b.surname.as_str(), b.complete, b.total, b.since))
        .collect();
    assert_eq!(
        branches,
        [(4, "Moreau", 0, 3, Some(1828)), (5, "Lefèvre", 0, 2, None)]
    );
    let ends: Vec<u128> = board.ends().iter().map(|a| a.sosa).collect();
    assert_eq!(ends, [3, 4, 5]);
}

/// Someone who may be alive has no death to find; a couple the tree says unmarried has no marriage to find.
#[test]
fn nothing_is_expected_that_did_not_happen() {
    let mut t = tree();
    let recent = event(&mut t.db, EventType::BIRTH, 2001, true);
    let young = person(&mut t.db, "Léa", "Moreau", Person::FEMALE, vec![recent]);
    let acts = |db: &DbGeneric, h: &str| -> Vec<Act> {
        expected(db, &db.get_person_from_handle(h).unwrap())
            .iter()
            .map(|e| e.act)
            .collect()
    };
    assert_eq!(acts(&t.db, &young), [Act::Birth]);
    assert_eq!(light(&t.db, &young), Sourcing::Complete);

    let person = t.db.get_person_from_handle(&t.henri).unwrap();
    let handle = person.family_list[0].clone();
    let mut union = t.db.get_family_from_handle(&handle).unwrap();
    union.r#type = saga_model::familyreltype::FamilyRelType::from_value(
        saga_model::familyreltype::FamilyRelType::UNMARRIED,
    );
    t.db.with_txn("family", |db, trans| {
        db.commit(&mut union, trans, None);
        Ok::<_, saga_db::DbError>(())
    })
    .unwrap();
    assert_eq!(acts(&t.db, &t.henri), [Act::Birth, Act::Death]);
}

/// A record goes up one level at a time: an image at a web address is not kept, a transcription without an image does not count, and the light follows the level the tree wants.
#[test]
fn a_record_goes_up_level_by_level() {
    let mut t = tree();
    let level = |t: &Tree| {
        let paul = t.db.get_person_from_handle(&t.paul).unwrap();
        expected(&t.db, &paul)[0]
            .reached(&t.db, Level::People)
            .level
    };
    assert_eq!(level(&t), Some(Level::Sourced));

    let mut media = Media::default();
    media.path = "https://example.org/vue122.jpg".into();
    let handle =
        t.db.with_txn("media", |db, trans| {
            let handle = db.add(&mut media, trans, true)?;
            let mut citation = db.get_citation_from_handle(&t.birth)?;
            let mut media_ref = MediaRef::default();
            media_ref.r#ref = Some(handle.clone());
            citation.media_list.push(media_ref);
            db.commit(&mut citation, trans, None);
            Ok::<_, saga_db::DbError>(handle)
        })
        .unwrap();
    let image = Holder::Media(handle.clone());
    transcription::keep(&mut t.db, &image, "L'an mil huit cent soixante").unwrap();
    assert_eq!(level(&t), Some(Level::Sourced));

    let mut media = t.db.get_media_from_handle(&handle).unwrap();
    media.path = "actes/vue122.jpg".into();
    t.db.with_txn("media", |db, trans| {
        db.commit(&mut media, trans, None);
        Ok::<_, saga_db::DbError>(())
    })
    .unwrap();
    assert_eq!(level(&t), Some(Level::Transcribed));

    assert!(
        usecase::set_people_identified(&mut t.db, &t.birth, true)
            .unwrap()
            .is_some()
    );
    assert_eq!(level(&t), Some(Level::People));
    assert_eq!(
        usecase::set_people_identified(&mut t.db, &t.birth, true).unwrap(),
        None
    );
    usecase::set_people_identified(&mut t.db, &t.birth, false).unwrap();
    assert_eq!(level(&t), Some(Level::Transcribed));

    // Hélène's baptism is all the tree has of her with her marriage: her death is missing.
    assert_eq!(wanted(&t.db), Level::Sourced);
    assert_eq!(light(&t.db, &t.helene), Sourcing::Partial);
    assert_eq!(light(&t.db, &t.henri), Sourcing::None);
    usecase::set_level(&mut t.db, Level::Image);
    assert_eq!(wanted(&t.db), Level::Image);
    let board = score::board(&t.db, &t.claire);
    assert_eq!(board.count(board.wanted), 1);
    assert_eq!(board.unfinished().len(), 2);
}

/// The text on an image that shows two records may be of the other one: neither is transcribed until its citation has its own.
#[test]
fn a_record_is_not_transcribed_because_another_on_its_image_is() {
    let mut t = tree();
    let mut media = Media::default();
    media.path = "actes/vue122.jpg".into();
    let mut other = Citation::new();
    t.db.with_txn("media", |db, trans| {
        let handle = db.add(&mut media, trans, true)?;
        let mut media_ref = MediaRef::default();
        media_ref.r#ref = Some(handle);
        let mut citation = db.get_citation_from_handle(&t.birth)?;
        other.source_handle = citation.source_handle.clone();
        other.media_list.push(media_ref.clone());
        citation.media_list.push(media_ref);
        db.commit(&mut citation, trans, None);
        db.add(&mut other, trans, true)
    })
    .unwrap();
    let level = |t: &Tree| {
        let paul = t.db.get_person_from_handle(&t.paul).unwrap();
        expected(&t.db, &paul)[0]
            .reached(&t.db, Level::People)
            .level
    };
    let image = Holder::Media(media.handle.unwrap());
    transcription::keep(&mut t.db, &image, "Un acte").unwrap();
    assert_eq!(level(&t), Some(Level::Image));
    let other = Holder::Citation(other.handle.unwrap());
    transcription::keep(&mut t.db, &other, "L'autre").unwrap();
    assert_eq!(level(&t), Some(Level::Image));
    let own = Holder::Citation(t.birth.clone());
    transcription::keep(&mut t.db, &own, "Le sien").unwrap();
    assert_eq!(level(&t), Some(Level::Transcribed));
}

/// "Not needed" lets a record go up without what it cannot have.
#[test]
fn a_record_does_without_an_image() {
    let mut t = tree();
    usecase::set_level(&mut t.db, Level::Image);
    assert_eq!(score::board(&t.db, &t.claire).unfinished().len(), 3);
    usecase::set_not_needed(&mut t.db, &t.birth, Level::Image, true).unwrap();
    assert_eq!(score::board(&t.db, &t.claire).unfinished().len(), 2);
    t.db.undo().unwrap();
    assert_eq!(score::board(&t.db, &t.claire).unfinished().len(), 3);
}

/// Where one has looked is kept on the person, or on the family for a marriage; "not found" sends the record last; a search that says nothing leaves no note.
#[test]
fn the_searches_are_kept_and_taken_back() {
    let mut t = tree();
    let owner = Owner::Person(t.paul.clone());
    let mut entry = Entry {
        owner: owner.clone(),
        act: Some(Act::Death),
        title: String::new(),
        looks: vec![],
        not_found: false,
        event: None,
        done: false,
    };
    assert_eq!(usecase::save_search(&mut t.db, None, &entry).unwrap(), None);

    entry.looks = vec![
        look("2026-12-03", "Décès de Vervins : rien\nregistre abîmé"),
        look("", "  "),
    ];
    usecase::save_search(&mut t.db, None, &entry)
        .unwrap()
        .unwrap();
    let found = searches(&t.db, &t.paul);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].act, Some(Act::Death));
    assert_eq!(found[0].looks, [entry.looks[0].clone()]);
    assert!(!found[0].not_found);
    let note = t.db.get_note_from_handle(&found[0].note).unwrap();
    assert_eq!(
        note.get_type().value(),
        saga_model::notetype::NoteType::TODO
    );

    entry.looks.truncate(1);
    entry.not_found = true;
    usecase::save_search(&mut t.db, Some(&found[0]), &entry)
        .unwrap()
        .unwrap();
    let lost = searches(&t.db, &t.paul);
    assert!(lost[0].not_found);
    assert_eq!(
        usecase::save_search(&mut t.db, Some(&lost[0]), &entry).unwrap(),
        None
    );
    let board = score::board(&t.db, &t.claire);
    let last = *board.missing().last().unwrap();
    assert_eq!((board.ancestor(last).sosa, last.act), (2, Act::Death));

    entry.not_found = false;
    usecase::save_search(&mut t.db, Some(&lost[0]), &entry)
        .unwrap()
        .unwrap();
    assert!(!searches(&t.db, &t.paul)[0].not_found);

    // A marriage is the couple's: both have it.
    let marriage = Entry {
        owner: Owner::Family(t.parents.clone()),
        act: Some(Act::Marriage),
        title: String::new(),
        looks: vec![look("2026-12-04", "Geneanet")],
        not_found: false,
        event: None,
        done: false,
    };
    usecase::save_search(&mut t.db, None, &marriage)
        .unwrap()
        .unwrap();
    assert_eq!(searches(&t.db, &t.helene).len(), 1);
    assert_eq!(searches(&t.db, &t.paul).len(), 2);
    assert!(score::board(&t.db, &t.claire).others.is_empty());

    // A task needs a name; when it is deleted, the user may undo.
    let mut free = Entry {
        owner,
        act: None,
        title: " ".into(),
        looks: vec![],
        not_found: false,
        event: None,
        done: false,
    };
    assert!(usecase::save_search(&mut t.db, None, &free).is_err());
    free.title = "Contrat de\nmariage".into();
    usecase::save_search(&mut t.db, None, &free)
        .unwrap()
        .unwrap();
    let board = score::board(&t.db, &t.claire);
    assert_eq!(board.others.len(), 1);
    assert_eq!(board.others[0].1.title, "Contrat de mariage");
    let note = board.others[0].1.note.clone();
    usecase::delete_search(&mut t.db, &note).unwrap();
    assert_eq!(searches(&t.db, &t.paul).len(), 2);
    t.db.undo().unwrap();
    assert_eq!(searches(&t.db, &t.paul).len(), 3);
}

/// A source that is not the record stays, and the record is to be found again; the same source can be the record of another event. Nothing is written for what Saga thinks by itself.
#[test]
fn a_source_may_not_be_the_record() {
    let mut t = tree();
    let reached = |t: &Tree, act: Act| {
        let paul = t.db.get_person_from_handle(&t.paul).unwrap();
        expected(&t.db, &paul)
            .into_iter()
            .find(|e| e.act == act)
            .unwrap()
            .reached(&t.db, Level::People)
    };
    let event = birth_of(&t);
    let attributes = |t: &Tree| {
        let event = t.db.get_event_from_handle(&event).unwrap();
        event.attribute_list.len()
    };
    usecase::set_is_record(&mut t.db, &event, &t.birth, false)
        .unwrap()
        .unwrap();
    let birth = reached(&t, Act::Birth);
    assert_eq!((birth.level, birth.other), (None, true));
    assert_eq!(attributes(&t), 1);
    assert_eq!(score::board(&t.db, &t.claire).missing().len(), 8);
    // A source is there all the same: with a marriage or without, the light is not the one of "no source".
    assert_eq!(light(&t.db, &t.paul), Sourcing::Partial);
    assert_eq!(
        usecase::set_is_record(&mut t.db, &event, &t.birth, false).unwrap(),
        None
    );

    // The same citation, on the death: it is that record.
    let death = t.db.get_person_from_handle(&t.paul).unwrap();
    let death = death.get_death_ref().unwrap().r#ref.clone().unwrap();
    cite(&mut t, &death);
    assert_eq!(reached(&t, Act::Death).level, Some(Level::Sourced));
    assert_eq!(reached(&t, Act::Birth).level, None);

    usecase::set_is_record(&mut t.db, &event, &t.birth, true).unwrap();
    assert_eq!(reached(&t, Act::Birth).level, Some(Level::Sourced));
    assert_eq!(attributes(&t), 0);
}

/// Someone else's tree is not a record, without anything written; the user may say that it is.
#[test]
fn a_tree_of_someone_else_is_not_a_record() {
    let mut t = tree();
    let citation = t.db.get_citation_from_handle(&t.birth).unwrap();
    let source = citation.source_handle.clone().unwrap();
    let mut source = t.db.get_source_from_handle(&source).unwrap();
    source.title = "Arbre de Paul Girard".into();
    source.author = "Paul Girard".into();
    saga_usecases::edit::save_source(&mut t.db, &mut source).unwrap();
    let event = birth_of(&t);
    let missing = |t: &Tree| score::board(&t.db, &t.claire).missing().len();
    assert_eq!(missing(&t), 8);
    usecase::set_is_record(&mut t.db, &event, &t.birth, true).unwrap();
    assert_eq!(missing(&t), 7);
    usecase::set_is_record(&mut t.db, &event, &t.birth, false).unwrap();
    assert_eq!(missing(&t), 8);
    let event = t.db.get_event_from_handle(&event).unwrap();
    assert!(event.attribute_list.is_empty());
}

/// A task is on its person and on its event; it moves to another one, is done, is taken up again, and outlives its event.
#[test]
fn a_task_is_kept_when_it_is_done() {
    let mut t = tree();
    let paul = t.db.get_person_from_handle(&t.paul).unwrap();
    let birth = paul.get_birth_ref().unwrap().r#ref.clone();
    let death = paul.get_death_ref().unwrap().r#ref.clone();
    let mut entry = Entry {
        owner: Owner::Person(t.paul.clone()),
        act: None,
        title: "Demander l'acte à la mairie".into(),
        looks: vec![],
        not_found: false,
        event: birth.clone(),
        done: false,
    };
    usecase::save_search(&mut t.db, None, &entry)
        .unwrap()
        .unwrap();
    let task = searches(&t.db, &t.paul).remove(0);
    assert_eq!((task.event.clone(), task.done), (birth.clone(), false));

    entry.event = death.clone();
    usecase::save_search(&mut t.db, Some(&task), &entry)
        .unwrap()
        .unwrap();
    let task = searches(&t.db, &t.paul).remove(0);
    assert_eq!(task.event, death);
    let notes = |t: &Tree, event: &Option<Handle>| {
        let event = event.as_deref().unwrap();
        t.db.get_event_from_handle(event).unwrap().note_list
    };
    assert!(notes(&t, &birth).is_empty());
    assert_eq!(notes(&t, &death), std::slice::from_ref(&task.note));

    usecase::set_done(&mut t.db, &task, true).unwrap().unwrap();
    let done = searches(&t.db, &t.paul).remove(0);
    assert!(done.done);
    assert_eq!((&done.title, &done.event), (&task.title, &death));
    usecase::set_done(&mut t.db, &done, false).unwrap();
    assert_eq!(searches(&t.db, &t.paul), [task]);

    let event = death.unwrap();
    saga_usecases::delete::delete_object(&mut t.db, saga_db::dbconst::ObjKey::Event, &event)
        .unwrap();
    let left = searches(&t.db, &t.paul);
    assert_eq!((left.len(), &left[0].event), (1, &None));
}

/// What is noted about someone who is not an ancestor is found too: the person the tree starts from, a cousin; a note of a couple once.
#[test]
fn the_tasks_of_the_others_are_found() {
    let mut t = tree();
    let cousin = person(&mut t.db, "Jules", "Aubry", Person::MALE, vec![]);
    let wife = person(&mut t.db, "Rose", "Petit", Person::FEMALE, vec![]);
    let child = person(&mut t.db, "Luc", "Aubry", Person::MALE, vec![]);
    let couple = family(&mut t.db, &cousin, &wife, &child, None);
    let mut entry = Entry {
        owner: Owner::Person(t.claire.clone()),
        act: None,
        title: "Une tâche".into(),
        looks: vec![],
        not_found: false,
        event: None,
        done: false,
    };
    for owner in [
        Owner::Person(t.claire.clone()),
        Owner::Person(t.paul.clone()),
        Owner::Person(wife.clone()),
        Owner::Family(couple),
    ] {
        entry.owner = owner;
        usecase::save_search(&mut t.db, None, &entry).unwrap();
    }
    entry.owner = Owner::Person(cousin.clone());
    entry.act = Some(Act::Birth);
    entry.looks = vec![look("2026-12-03", "Laon : rien")];
    usecase::save_search(&mut t.db, None, &entry).unwrap();
    let board = score::board(&t.db, &t.claire);
    assert_eq!(board.others.len(), 1);
    let found: Vec<_> = score::elsewhere(&t.db, &board)
        .into_iter()
        .map(|e| (e.person.handle.unwrap(), e.records.len(), e.tasks.len()))
        .collect();
    assert_eq!(found, [(cousin, 1, 1), (t.claire, 0, 1), (wife, 0, 1)]);
}

/// An export to Gramps and back keeps the searches, "not found" and what a record does without.
#[test]
fn an_export_to_gramps_keeps_them() {
    let mut t = tree();
    let entry = Entry {
        owner: Owner::Person(t.paul.clone()),
        act: Some(Act::Death),
        title: String::new(),
        looks: vec![look("2026-12-03", "Vervins : rien")],
        not_found: true,
        event: None,
        done: false,
    };
    usecase::save_search(&mut t.db, None, &entry).unwrap();
    usecase::set_not_needed(&mut t.db, &t.birth, Level::Image, true).unwrap();
    let before = searches(&t.db, &t.paul);
    old_mark(&mut t, Act::Marriage);
    let wedding = t.db.get_family_from_handle(&t.parents).unwrap();
    let wedding = wedding.event_ref_list[0].r#ref.clone().unwrap();
    cite(&mut t, &wedding);
    let birth = birth_of(&t);
    usecase::set_is_record(&mut t.db, &birth, &t.birth, false).unwrap();
    let death = t.db.get_person_from_handle(&t.paul).unwrap();
    let task = Entry {
        act: None,
        title: "Relancer la mairie".into(),
        looks: vec![],
        not_found: false,
        event: death.get_death_ref().unwrap().r#ref.clone(),
        done: true,
        ..entry
    };
    usecase::save_search(&mut t.db, None, &task).unwrap();

    let dir = TempDir::new("records");
    let file = dir.file("tree.gramps");
    saga_xml::exportxml::export_data(&t.db, &file.to_string_lossy(), false).unwrap();
    let mut back = DbGeneric::new();
    saga_xml::importxml::import_data(
        &mut back,
        &file.to_string_lossy(),
        &saga_xml::importxml::ImportOptions::default(),
    )
    .unwrap();
    let id =
        t.db.get_person_from_handle(&t.paul)
            .unwrap()
            .saga_id
            .unwrap();
    let paul = back.get_person_from_saga_id(&id).unwrap().unwrap();
    let after = search::of_person(&back, &paul);
    assert_eq!(after.len(), 2);
    assert!(after[1].done);
    assert_eq!(after[1].title, "Relancer la mairie");
    assert_eq!(after[1].event, paul.get_death_ref().unwrap().r#ref);
    assert_eq!(after[0].looks, before[0].looks);
    assert_eq!(after[0].act, Some(Act::Death));
    assert!(after[0].not_found);
    assert_eq!(
        expected(&back, &paul)[0]
            .reached(&back, Level::People)
            .level,
        None
    );
    let birth = paul.get_birth_ref().unwrap().r#ref.clone().unwrap();
    let birth = back.get_event_from_handle(&birth).unwrap();
    let citation = back
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    assert!(!is_record(&back, &birth, &citation, Act::Birth));
    let union = back.get_family_from_handle(&paul.family_list[0]).unwrap();
    let wedding = union.event_ref_list[0].r#ref.clone().unwrap();
    let wedding = back.get_event_from_handle(&wedding).unwrap();
    assert_eq!(wedding.citation_list.len(), 2);
    assert!(!is_record(&back, &wedding, &citation, Act::Marriage));

    // Into a tree that has its own records, and numbers alike.
    let mut full = tree().db;
    saga_xml::importxml::import_data(
        &mut full,
        &file.to_string_lossy(),
        &saga_xml::importxml::ImportOptions::default(),
    )
    .unwrap();
    let marked: Vec<Event> = full
        .iter_events()
        .map(Result::unwrap)
        .filter(|event| !event.attribute_list.is_empty())
        .collect();
    assert_eq!(marked.len(), 1);
    assert_eq!(first_record(&full, &marked[0]), None);
    assert_eq!(
        marked[0].attribute_list[0].citation_list,
        marked[0].citation_list
    );
}

/// One record told by several events of the same type is the record of those the user says, each apart; an older mark, on the citation, is about them all until an event says otherwise.
#[test]
fn a_mark_is_about_one_event() {
    let mut t = tree();
    let paul = t.db.get_person_from_handle(&t.paul).unwrap();
    let his = paul.get_death_ref().unwrap().r#ref.clone().unwrap();
    let hers = event(&mut t.db, EventType::BURIAL, 1899, false);
    let hers = hers.r#ref.unwrap();
    cite(&mut t, &his);
    cite(&mut t, &hers);
    usecase::set_is_record(&mut t.db, &hers, &t.birth, false)
        .unwrap()
        .unwrap();
    assert!(is(&t, &his) && !is(&t, &hers) && is(&t, &birth_of(&t)));
    let citation = t.db.get_citation_from_handle(&t.birth).unwrap();
    assert!(citation.attribute_list.is_empty());
    usecase::set_is_record(&mut t.db, &hers, &t.birth, true).unwrap();

    old_mark(&mut t, Act::Death);
    assert!(!is(&t, &his) && !is(&t, &hers) && is(&t, &birth_of(&t)));
    usecase::set_is_record(&mut t.db, &his, &t.birth, true).unwrap();
    assert!(is(&t, &his) && !is(&t, &hers));
    t.db.undo().unwrap();
    assert!(!is(&t, &his));
}

/// The mark goes with its citation, and comes back with it.
#[test]
fn the_mark_goes_with_its_citation() {
    let mut t = tree();
    let birth = birth_of(&t);
    usecase::set_is_record(&mut t.db, &birth, &t.birth, false).unwrap();
    let marks = |t: &Tree| {
        let event = t.db.get_event_from_handle(&birth).unwrap();
        event.attribute_list.len()
    };
    let source = t.db.get_citation_from_handle(&t.birth).unwrap();
    let source = source.source_handle.unwrap();
    for (key, handle) in [
        (ObjKey::Citation, t.birth.clone()),
        (ObjKey::Source, source),
    ] {
        saga_usecases::delete::delete_object(&mut t.db, key, &handle).unwrap();
        assert_eq!(marks(&t), 0);
        t.db.undo().unwrap();
        assert_eq!(marks(&t), 1);
        assert!(!is(&t, &birth));
    }
}

/// What a merge keeps never makes a record found by mistake.
#[test]
fn a_merge_does_not_find_a_record() {
    let mut t = tree();
    let birth = birth_of(&t);
    let wedding = t.db.get_family_from_handle(&t.parents).unwrap();
    let wedding = wedding.event_ref_list[0].r#ref.clone().unwrap();
    let other = t.db.get_event_from_handle(&wedding).unwrap().citation_list[0].clone();
    usecase::set_is_record(&mut t.db, &birth, &t.birth, false).unwrap();
    let kept = t.db.get_citation_from_handle(&other).unwrap();
    let gone = t.db.get_citation_from_handle(&t.birth).unwrap();
    saga_calc::merge::MergeCitationQuery::new(&mut t.db, kept, gone)
        .execute()
        .unwrap();
    t.birth = other;
    assert!(!is(&t, &birth) && is(&t, &wedding));

    // So do two older marks, on the citations.
    let mut citation = t.db.get_citation_from_handle(&t.birth).unwrap();
    for (kind, act) in [
        ("C'est l'acte", "Acte de mariage"),
        ("Pas l'acte", "Acte de mariage"),
    ] {
        let mut mark = SrcAttribute::default();
        mark.set_type(SrcAttributeType::from_string(kind));
        mark.set_value(act.to_owned());
        citation.attribute_list.push(mark);
    }
    saga_usecases::edit::save_citation(&mut t.db, &mut citation).unwrap();
    assert!(!is(&t, &wedding));
}

/// Nobody who does not see a private citation learns from the event that it is there.
#[test]
fn a_private_citation_leaves_no_mark() {
    let mut t = tree();
    let birth = birth_of(&t);
    usecase::set_is_record(&mut t.db, &birth, &t.birth, false).unwrap();
    let mut citation = t.db.get_citation_from_handle(&t.birth).unwrap();
    citation.private = true;
    saga_usecases::edit::save_citation(&mut t.db, &mut citation).unwrap();
    let event = t.db.get_event_from_handle(&birth).unwrap();
    assert_eq!(event.attribute_list.len(), 1);
    // Nor is it an attribute of the event for the reports.
    assert_eq!(saga_calc::records::event_attributes(&event).count(), 0);
    let shown = saga_calc::proxy::private::sanitize_event(&t.db, &event);
    assert!(shown.citation_list.is_empty() && shown.attribute_list.is_empty());
    assert_eq!(first_record(&t.db, &event), None);
}

/// A citation whose ID was cleared gets the next one, also when its window changes a mark.
#[test]
fn a_citation_keeps_an_id_with_its_mark() {
    let mut t = tree();
    let birth = birth_of(&t);
    let mut citation = t.db.get_citation_from_handle(&t.birth).unwrap();
    citation.saga_id = None;
    let marks = [(birth.clone(), false)];
    saga_usecases::edit::save_citation_with(&mut t.db, &mut citation, "", "", &marks).unwrap();
    let citation = t.db.get_citation_from_handle(&t.birth).unwrap();
    assert!(citation.saga_id.is_some_and(|id| !id.is_empty()));
    assert!(!is(&t, &birth));
}

/// A private mark, as a file of another program may bring, says nothing to who does not see it: saying the same again writes it for everyone.
#[test]
fn a_private_mark_is_said_again_for_everyone() {
    let mut t = tree();
    let birth = birth_of(&t);
    usecase::set_is_record(&mut t.db, &birth, &t.birth, false).unwrap();
    let mut event = t.db.get_event_from_handle(&birth).unwrap();
    event.attribute_list[0].private = true;
    saga_usecases::edit::save_event(&mut t.db, &mut event).unwrap();
    usecase::set_is_record(&mut t.db, &birth, &t.birth, false)
        .unwrap()
        .unwrap();
    let event = t.db.get_event_from_handle(&birth).unwrap();
    let citation = t.db.get_citation_from_handle(&t.birth).unwrap();
    let shown = saga_calc::proxy::private::sanitize_event(&t.db, &event);
    assert!(!is_record(&t.db, &shown, &citation, Act::Birth));
    assert_eq!(event.attribute_list.len(), 1);
}
