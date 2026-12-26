//! The tags of a person or a family, set and taken off from their sheet (`saga_usecases::tags`), on Gramps' example.

mod common;

use common::example_db;
use saga_usecases::tags::{self, TagOwner};

/// A new tag is made and set in one transaction, a tag of the tree is found whatever its case and set once, a tag taken off stays in the tree, an empty name is refused; a family bears tags as a person does.
#[test]
fn set_and_take_off() {
    let mut db = example_db();
    let person = db.get_person_from_saga_id("I0001").unwrap().unwrap();
    let owner = TagOwner::Person(person.handle.clone().unwrap());
    let before = tags::of(&db, &owner).len();
    let known = db.get_number_of_tags();

    assert_eq!(
        tags::set(&mut db, &owner, " To check ").unwrap().as_deref(),
        Some("Add the tag “To check”")
    );
    assert_eq!(db.get_number_of_tags(), known + 1);
    let mine = tags::of(&db, &owner);
    assert_eq!(mine.len(), before + 1);
    assert_eq!(mine.last().unwrap().1, "To check");

    // The same tag, typed otherwise: nothing changes, no second tag.
    assert_eq!(tags::set(&mut db, &owner, "to CHECK").unwrap(), None);
    assert_eq!(db.get_number_of_tags(), known + 1);
    assert_eq!(tags::of(&db, &owner).len(), before + 1);

    // Undo takes the tag off the person and out of the tree at once.
    db.undo().unwrap();
    assert_eq!(db.get_number_of_tags(), known);
    assert_eq!(tags::of(&db, &owner).len(), before);
    db.redo().unwrap();

    // A family takes the tag of the tree.
    let family = db.iter_families().next().unwrap().unwrap();
    let union = TagOwner::Family(family.handle.clone().unwrap());
    let had = tags::of(&db, &union).len();
    tags::set(&mut db, &union, "To check").unwrap();
    assert_eq!(db.get_number_of_tags(), known + 1);
    assert_eq!(tags::of(&db, &union).len(), had + 1);

    // Taken off the person, it stays in the tree and on the family.
    let tag = tags::of(&db, &owner).last().unwrap().0.clone();
    assert_eq!(
        tags::take_off(&mut db, &owner, &tag).unwrap().as_deref(),
        Some("Take off the tag “To check”")
    );
    assert_eq!(tags::of(&db, &owner).len(), before);
    assert_eq!(db.get_number_of_tags(), known + 1);
    assert_eq!(tags::of(&db, &union).len(), had + 1);
    assert_eq!(tags::take_off(&mut db, &owner, &tag).unwrap(), None);

    assert!(tags::set(&mut db, &owner, "  ").is_err());
}
