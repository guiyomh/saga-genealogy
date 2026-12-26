//! Deleting an object from its list (`saga_usecases::delete`), on Gramps' example.

mod common;

use common::example_db;
use saga_db::dbconst::ObjKey;
use saga_usecases::delete::{self, DeleteQuestion};

/// A place that encloses others is not deleted (`PlaceBaseView.remove`); one that does not is, with every reference to it, in one transaction that undo takes back.
#[test]
fn delete_place() {
    let mut db = example_db();
    let usa = db
        .iter_places()
        .filter_map(Result::ok)
        .find(|p| p.name.get_value() == "USA" && p.placeref_list.is_empty())
        .unwrap();
    let usa_handle = usa.handle.clone().unwrap();
    assert!(matches!(
        delete::delete_question(&db, ObjKey::Place, &usa_handle),
        Some(DeleteQuestion::Refused { .. })
    ));
    let gainesville = db.get_place_from_saga_id("P0860").unwrap().unwrap();
    let handle = gainesville.handle.clone().unwrap();
    // One question, which names the place and says what uses it.
    let Some(DeleteQuestion::Ask {
        title,
        text,
        button,
    }) = delete::delete_question(&db, ObjKey::Place, &handle)
    else {
        panic!("no question");
    };
    assert_eq!(title, "Delete “Gainesville”?");
    assert_eq!(
        text,
        "Place P0860. It is used by: Event 4. Deleting it also takes it out of them. Undo brings it back."
    );
    assert_eq!(button, "Delete");
    let users = db.find_backlink_handles(&handle, None);
    assert_eq!(users.len(), 4);
    let message = delete::delete_object(&mut db, ObjKey::Place, &handle).unwrap();
    assert_eq!(message.as_deref(), Some("Delete Place [P0860]"));
    assert!(!db.has_handle(ObjKey::Place, &handle));
    for (_, event) in &users {
        assert!(db.get_event_from_handle(event).unwrap().place.is_empty());
    }
    assert!(db.undo().unwrap());
    assert!(db.has_handle(ObjKey::Place, &handle));
    assert_eq!(db.get_event_from_handle(&users[0].1).unwrap().place, handle);
}

/// A source is deleted with its citations (`LibSourceView.remove_object_from_handle`), undone as one.
#[test]
fn delete_source_with_its_citations() {
    let mut db = example_db();
    let source = db
        .get_source_from_saga_id("S0000")
        .unwrap()
        .unwrap()
        .handle
        .unwrap();
    let citations: Vec<String> = db
        .find_backlink_handles(&source, Some(&["Citation"]))
        .into_iter()
        .map(|(_, h)| h)
        .collect();
    assert_eq!(citations.len(), 2);
    let cited_by = db.find_backlink_handles(&citations[0], None);
    let message = delete::delete_object(&mut db, ObjKey::Source, &source).unwrap();
    assert_eq!(message.as_deref(), Some("Delete Source [S0000]"));
    assert!(!db.has_handle(ObjKey::Source, &source));
    assert!(
        citations
            .iter()
            .all(|c| !db.has_handle(ObjKey::Citation, c))
    );
    for (class, h) in &cited_by {
        assert!(
            db.find_backlink_handles(&citations[0], None).is_empty(),
            "{class} {h}"
        );
    }
    assert!(db.undo().unwrap());
    assert!(db.has_handle(ObjKey::Source, &source));
    assert!(citations.iter().all(|c| db.has_handle(ObjKey::Citation, c)));
    assert_eq!(db.find_backlink_handles(&citations[0], None), cited_by);
}

/// The question names each kind of object as the user knows it, and says when nothing uses it.
#[test]
fn the_question_names_the_object() {
    let db = example_db();
    let source = db.get_source_from_saga_id("S0000").unwrap().unwrap();
    let handle = source.handle.clone().unwrap();
    let Some(DeleteQuestion::Ask { title, text, .. }) =
        delete::delete_question(&db, ObjKey::Source, &handle)
    else {
        panic!("no question");
    };
    assert_eq!(title, format!("Delete “{}”?", source.get_title()));
    assert!(text.contains("Citation 2"), "{text}");
    assert!(text.contains("Its citations are deleted with it"), "{text}");

    let event = db
        .iter_events()
        .filter_map(Result::ok)
        .find(|e| {
            !db.find_backlink_handles(e.handle.as_ref().unwrap(), Some(&["Person"]))
                .is_empty()
        })
        .unwrap();
    let handle = event.handle.clone().unwrap();
    let name = delete::object_name(&db, ObjKey::Event, &handle);
    assert!(
        name.starts_with(&format!("{}, ", event.get_type())),
        "{name}"
    );

    let unused = db.iter_notes().filter_map(Result::ok).find(|n| {
        db.find_backlink_handles(n.handle.as_ref().unwrap(), None)
            .is_empty()
    });
    if let Some(note) = unused {
        let handle = note.handle.clone().unwrap();
        let Some(DeleteQuestion::Ask { text, .. }) =
            delete::delete_question(&db, ObjKey::Note, &handle)
        else {
            panic!("no question");
        };
        assert!(text.contains("Nothing in the tree uses it."), "{text}");
    }
}
