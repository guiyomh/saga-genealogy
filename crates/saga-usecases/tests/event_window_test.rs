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

    // One Undo for each save: the empty one, the role, then the whole event.
    for _ in 0..3 {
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
