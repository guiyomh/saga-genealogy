//! The window that edits one event (`saga_usecases::event_form::save_for`), on example.gramps: the event, its source, its note, a witness and the reference of the owner in one transaction, taken back by one Undo.

mod common;

use common::example_db;
use saga_calc::tool::normalizesources::Wording;
use saga_model::eventbase::EventBase;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::sagatype::SagaType;
use saga_usecases::edit::EventTarget;
use saga_usecases::event_form::{EventForm, NewCitation, NewParticipant, NoteForm, Who, save_for};

#[test]
fn a_new_event_with_its_source_note_and_witness() {
    let mut db = example_db();
    let owner = db.get_person_from_saga_id("I0044").unwrap().unwrap();
    let handle = owner.handle.clone().unwrap();
    let witness = db.get_person_from_saga_id("I0107").unwrap().unwrap();
    let before = (
        owner.get_event_ref_list().len(),
        witness.get_event_ref_list().len(),
    );
    let counts = (
        db.get_number_of_events(),
        db.get_number_of_sources(),
        db.get_number_of_notes(),
    );

    let mut event = saga_model::event::Event::new();
    event.set_type(EventType::from_value(EventType::CENSUS));
    saga_model::datebase::set_date(&mut event, "1880-06-01");
    let form = EventForm {
        event,
        citations: vec![NewCitation::Title {
            title: "Census of 1880".to_owned(),
            page: "sheet 12".to_owned(),
        }],
        notes: vec![NoteForm {
            handle: None,
            text: "Listed as a farmer.".to_owned(),
        }],
        participants: vec![NewParticipant {
            who: Who::Tree(witness.handle.clone().unwrap()),
            role: EventRoleType::WITNESS,
        }],
        ..Default::default()
    };
    let target = EventTarget::Person(handle.clone());
    let role = EventRoleType::from_value(EventRoleType::PRIMARY);
    let saved = save_for(&mut db, &target, role, form, &Wording::default()).unwrap();
    assert_eq!(saved.as_deref(), Some("Add Event"));

    let owner = db.get_person_from_handle(&handle).unwrap();
    assert_eq!(owner.get_event_ref_list().len(), before.0 + 1);
    let event_ref = owner.get_event_ref_list().last().unwrap().clone();
    let event = db
        .get_event_from_handle(event_ref.r#ref.as_deref().unwrap())
        .unwrap();
    assert_eq!(event.citation_list.len(), 1);
    assert_eq!(event.note_list.len(), 1);
    assert_eq!(db.get_number_of_sources(), counts.1 + 1);
    let witness = db.get_person_from_saga_id("I0107").unwrap().unwrap();
    assert_eq!(witness.get_event_ref_list().len(), before.1 + 1);

    // The same event again, with another role for its owner: "Modify Event", and nothing else moves.
    let form = EventForm {
        event: event.clone(),
        ..Default::default()
    };
    let role = EventRoleType::from_value(EventRoleType::WITNESS);
    let saved = save_for(&mut db, &target, role.clone(), form, &Wording::default()).unwrap();
    assert_eq!(saved.as_deref(), Some("Modify Event"));
    let owner = db.get_person_from_handle(&handle).unwrap();
    assert_eq!(*owner.get_event_ref_list().last().unwrap().get_role(), role);
    assert_eq!(owner.get_event_ref_list().len(), before.0 + 1);
    // Saved as it is: nothing to write.
    let form = EventForm {
        event,
        ..Default::default()
    };
    assert_eq!(
        save_for(&mut db, &target, role, form, &Wording::default()).unwrap(),
        None
    );

    // One Undo for each save that wrote something: the role, then the whole event.
    for _ in 0..2 {
        assert!(db.undo().unwrap());
    }
    assert_eq!(
        (
            db.get_number_of_events(),
            db.get_number_of_sources(),
            db.get_number_of_notes()
        ),
        counts
    );
    let owner = db.get_person_from_handle(&handle).unwrap();
    assert_eq!(owner.get_event_ref_list().len(), before.0);
}

/// An event of a person given to another, with the role Primary: one event on both sheets, taken off one of them, or deleted from both.
#[test]
fn an_event_of_two_people() {
    use saga_db::dbconst::ObjKey;
    use saga_usecases::delete::{DeleteQuestion, delete_question};
    use saga_usecases::event_sheets::{can_leave, leave, on_sheets};

    let mut db = example_db();
    let id = |db: &saga_db::DbGeneric, id: &str| {
        let person = db.get_person_from_saga_id(id).unwrap().unwrap();
        person.handle.unwrap()
    };
    let (owner, other) = (id(&db, "I0044"), id(&db, "I0107"));
    let primary = EventRoleType::from_value(EventRoleType::PRIMARY);
    let target = EventTarget::Person(owner.clone());
    let with = |event: saga_model::event::Event, role: i32| EventForm {
        event,
        participants: vec![NewParticipant {
            who: Who::Tree(other.clone()),
            role,
        }],
        ..Default::default()
    };
    let refs = |db: &saga_db::DbGeneric, person: &str, event: &str| -> Vec<i32> {
        let person = db.get_person_from_handle(person).unwrap();
        let refs = person.get_event_ref_list().iter();
        refs.filter(|r| r.r#ref.as_deref() == Some(event))
            .map(|r| r.get_role().value())
            .collect()
    };

    let mut event = saga_model::event::Event::new();
    event.set_type(EventType::from_value(EventType::CENSUS));
    let form = with(event, EventRoleType::WITNESS);
    save_for(&mut db, &target, primary.clone(), form, &Wording::default()).unwrap();
    let person = db.get_person_from_handle(&owner).unwrap();
    let event = person.get_event_ref_list().last().unwrap().r#ref.clone();
    let event = event.unwrap();
    assert_eq!(refs(&db, &other, &event), [EventRoleType::WITNESS]);
    // A witness can leave, but not the only person whose event it is.
    assert!(can_leave(&db, &event, &other));
    assert!(!can_leave(&db, &event, &owner));
    assert_eq!(leave(&mut db, &event, &owner).unwrap(), None);

    // The witness becomes a person concerned: one reference, with the new role.
    let object = db.get_event_from_handle(&event).unwrap();
    let form = with(object, EventRoleType::PRIMARY);
    save_for(&mut db, &target, primary, form, &Wording::default()).unwrap();
    assert_eq!(refs(&db, &other, &event), [EventRoleType::PRIMARY]);
    let sheets = on_sheets(&db, &event);
    assert_eq!(sheets.len(), 2);
    assert!(sheets.iter().all(|p| p.own));
    let Some(DeleteQuestion::Ask { text, .. }) = delete_question(&db, ObjKey::Event, &event) else {
        panic!("a question");
    };
    assert!(sheets.iter().all(|p| text.contains(&p.name)), "{text}");

    assert!(leave(&mut db, &event, &owner).unwrap().is_some());
    assert_eq!(refs(&db, &owner, &event), [0; 0]);
    assert_eq!(refs(&db, &other, &event), [EventRoleType::PRIMARY]);
    assert!(!can_leave(&db, &event, &other));
}
