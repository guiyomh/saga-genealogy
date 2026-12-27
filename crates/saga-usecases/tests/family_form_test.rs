//! The page that edits a union (`saga_usecases::family_form`), on example.gramps: everything in one transaction, taken back by one Undo.

mod common;

use common::example_db;
use saga_calc::tool::normalizesources::Wording;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::person::Gender;
use saga_model::sagatype::SagaType;
use saga_usecases::edit::{SaveError, empty_person, save_person};
use saga_usecases::event_form::{EventForm, NewCitation, NewParticipant, NoteForm, Who};
use saga_usecases::family_form::{
    FamilyForm, UnionKind, event_type_of, events_of, kind_of, relation_of, save, union_event,
};

fn person(db: &mut DbGeneric, given: &str) -> Handle {
    let mut person = empty_person();
    person.primary_name.set_first_name(given.to_owned());
    person.handle = Some(saga_db::id::create_id());
    save_person(db, &mut person).unwrap();
    person.handle.unwrap()
}

fn event(kind: EventType, date: &str) -> EventForm {
    let mut event = Event::new();
    event.set_type(kind);
    saga_model::datebase::set_date(&mut event, date);
    EventForm {
        event,
        ..Default::default()
    }
}

fn form(family: Family, events: Vec<EventForm>) -> FamilyForm {
    FamilyForm {
        family,
        events,
        notes: Vec::new(),
        wording: Wording::default(),
    }
}

fn new_family(father: Option<Handle>, mother: Option<Handle>, child: Option<Handle>) -> Family {
    let mut family = Family {
        handle: Some(saga_db::id::create_id()),
        ..Default::default()
    };
    family.set_father_handle(father);
    family.set_mother_handle(mother);
    if let Some(child) = child {
        let mut child_ref = ChildRef::new();
        child_ref.r#ref = Some(child);
        family.add_child_ref(child_ref);
    }
    family
}

fn counts(db: &DbGeneric) -> [usize; 6] {
    [
        db.get_number_of_people(),
        db.get_number_of_families(),
        db.get_number_of_events(),
        db.get_number_of_places(),
        db.get_number_of_citations(),
        db.get_number_of_notes(),
    ]
}

/// The parents of someone with their union, in one transaction; one Undo takes it all back.
#[test]
fn new_parents_are_one_transaction() {
    let mut db = example_db();
    let [father, mother, child] = ["Paul", "Rose", "Henri"].map(|n| person(&mut db, n));
    let before = counts(&db);
    let mut family = new_family(
        Some(father.clone()),
        Some(mother.clone()),
        Some(child.clone()),
    );
    family.set_relationship(relation_of(UnionKind::CivilUnion, ""));
    let handle = family.handle.clone().unwrap();
    let mut union = event(event_type_of(UnionKind::CivilUnion, ""), "10 April 1920");
    union.new_place = Some("Laon Synthetic".to_owned());
    union.citations = vec![NewCitation::Title {
        title: "Synthetic register".to_owned(),
        page: "12".to_owned(),
    }];
    union.participants = vec![NewParticipant {
        who: Who::New {
            given: "Luc".to_owned(),
            surname: "Synthetic".to_owned(),
            gender: Gender::Male,
        },
        role: EventRoleType::WITNESS,
    }];
    let mut page = form(family, vec![union]);
    page.notes = vec![NoteForm {
        handle: None,
        text: "They met in Laon.".to_owned(),
    }];
    assert_eq!(save(&mut db, page).unwrap().as_deref(), Some("Add Family"));

    let after = counts(&db);
    let added: Vec<usize> = after.iter().zip(before).map(|(a, b)| a - b).collect();
    assert_eq!(added, [1, 1, 1, 1, 1, 1]);
    let saved = db.get_family_from_handle(&handle).unwrap();
    assert_eq!(saved.get_relationship().value(), FamilyRelType::CIVIL_UNION);
    assert_eq!(
        saved.get_event_ref_list()[0].get_role().value(),
        EventRoleType::FAMILY
    );
    let events = events_of(&db, &saved);
    assert_eq!(union_event(&saved, &events), Some(0));
    assert_eq!(kind_of(&saved, events.first()).0, UnionKind::CivilUnion);
    for parent in [&father, &mother] {
        let parent = db.get_person_from_handle(parent).unwrap();
        assert_eq!(
            parent.get_family_handle_list(),
            std::slice::from_ref(&handle)
        );
    }
    let of = db.get_person_from_handle(&child).unwrap();
    assert_eq!(
        of.get_parent_family_handle_list(),
        std::slice::from_ref(&handle)
    );

    db.undo().unwrap();
    assert_eq!(counts(&db), before);
    let of = db.get_person_from_handle(&child).unwrap();
    assert!(of.get_parent_family_handle_list().is_empty());
}

/// A family of the tree saved as it is writes nothing; a divorce is added to it, then taken off.
#[test]
fn an_event_is_added_then_deleted() {
    let mut db = example_db();
    let family = db
        .iter_families()
        .filter_map(Result::ok)
        .find(|f| f.get_event_ref_list().len() == 1 && f.get_child_ref_list().len() > 1)
        .unwrap();
    let before = counts(&db);
    assert!(
        save(&mut db, form(family.clone(), Vec::new()))
            .unwrap()
            .is_none()
    );

    let divorce = event(EventType::from_value(EventType::DIVORCE), "1930");
    let saved = save(&mut db, form(family.clone(), vec![divorce])).unwrap();
    assert_eq!(saved.as_deref(), Some("Edit Family"));
    let with = db
        .get_family_from_handle(family.handle.as_ref().unwrap())
        .unwrap();
    let events = events_of(&db, &with);
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].get_date_object().get_year(), 1930);
    assert_eq!(with.get_child_ref_list(), family.get_child_ref_list());

    let gone = EventForm {
        event: events[1].clone(),
        remove: true,
        ..Default::default()
    };
    save(&mut db, form(with, vec![gone])).unwrap();
    let without = db
        .get_family_from_handle(family.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(without.get_event_ref_list(), family.get_event_ref_list());
    assert_eq!(counts(&db), before);
}

/// The refusals of `EditFamily.save` hold, and nothing of the page is written.
#[test]
fn what_is_refused() {
    let mut db = example_db();
    let father = person(&mut db, "Paul");
    let before = counts(&db);
    let own_child = new_family(Some(father.clone()), None, Some(father));
    let marriage = event(EventType::from_value(EventType::MARRIAGE), "1920");
    for page in [
        form(own_child, vec![marriage]),
        form(new_family(None, None, None), Vec::new()),
    ] {
        assert!(matches!(save(&mut db, page), Err(SaveError::Dialog { .. })));
    }
    assert_eq!(counts(&db), before);
}

/// Each type of union is read as it was written.
#[test]
fn the_types_of_union() {
    for kind in UnionKind::ALL {
        let mut family = Family::default();
        family.set_relationship(relation_of(kind, "Handfasting"));
        let mut event = Event::new();
        event.set_type(event_type_of(kind, "Handfasting"));
        let events = [Event::new(), event];
        assert_eq!(union_event(&family, &events), Some(1), "{kind:?}");
        let (read, name) = kind_of(&family, Some(&events[1]));
        assert_eq!(read, kind);
        assert_eq!(name == "Handfasting", kind == UnionKind::Other);
    }
    // The banns of a married couple are not its union, nor is its engagement.
    let mut family = Family::default();
    family.set_relationship(relation_of(UnionKind::Marriage, ""));
    let of = |kind| event(EventType::from_value(kind), "1920").event;
    let events = [of(EventType::MARR_BANNS), of(EventType::ENGAGEMENT)];
    assert_eq!(union_event(&family, &events), None);
}
