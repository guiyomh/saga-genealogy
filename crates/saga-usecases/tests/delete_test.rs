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
    let gainesville = db.get_place_from_gramps_id("P0860").unwrap().unwrap();
    let handle = gainesville.handle.clone().unwrap();
    let Some(DeleteQuestion::Ask {
        title,
        text,
        button,
        in_use,
    }) = delete::delete_question(&db, ObjKey::Place, &handle)
    else {
        panic!("no question");
    };
    assert_eq!(title, "Delete Place [P0860]?");
    assert!(text.starts_with("Deleting item will remove it from the database."));
    assert_eq!(button, "Delete");
    assert_eq!(in_use.0, "Delete P0860?");
    assert!(in_use.1.starts_with("This item is currently being used."));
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
        .get_source_from_gramps_id("S0000")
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
