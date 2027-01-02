//! The first family of parents of a child is the main one: the tree, the Sosa numbers and the reports follow it. Changing a family, or merging it, leaves it where it was in the list.

mod common;

use common::invented::{named, tables, tree};
use saga_db::DbGeneric;
use saga_model::childref::ChildRef;
use saga_model::family::Family;
use saga_model::ldsord::LdsOrd;
use saga_usecases::edit::save_family;
use saga_usecases::family_form::{FamilyForm, save};
use saga_usecases::merge::{FamilyMerge, PersonMerge};
use toml::Table;

/// Paul is a child of each of these couples, in this order.
fn child_of(couples: &[(&str, &str)]) -> DbGeneric {
    let couples: String = couples
        .iter()
        .map(|(father, mother)| {
            format!(
                "[[p]]\nname = \"{father}\"\nspouse = \"{mother}\"\nchildren = [\"Martin, Paul\"]\n"
            )
        })
        .collect();
    let file: Table = couples.parse().unwrap();
    tree(&tables(&file, "p"))
}

/// The birth parents, then the adoptive ones.
fn two_couples() -> DbGeneric {
    child_of(&[
        ("Martin, Jean", "Durand, Rose"),
        ("Petit, Luc", "Blanc, Anne"),
    ])
}

/// The families of parents of Paul.
fn parents(db: &DbGeneric) -> Vec<String> {
    let paul = named(db, "Martin, Paul");
    let paul = db.get_person_from_handle(&paul).unwrap();
    paul.parent_family_list
}

/// Paul's families of parents, by the name of the father.
fn fathers(db: &DbGeneric) -> Vec<String> {
    let father = |family: &String| {
        let family = db.get_family_from_handle(family).unwrap();
        let father = family.father_handle.unwrap();
        let father = db.get_person_from_handle(&father).unwrap();
        father.primary_name.first_name
    };
    parents(db).iter().map(father).collect()
}

/// Paul's main parents.
fn main_family(db: &DbGeneric) -> Family {
    db.get_family_from_handle(&parents(db)[0]).unwrap()
}

#[test]
fn changing_the_main_parents_leaves_them_first() {
    let mut db = two_couples();
    let paul = db
        .get_person_from_handle(&named(&db, "Martin, Paul"))
        .unwrap();
    let mut family = main_family(&db);
    family.private = true;
    saga_db::clock::set_fixed(Some(4_102_444_800.0));
    save_family(&mut db, &mut family).unwrap();
    saga_db::clock::set_fixed(None);
    assert_eq!(fathers(&db), ["Jean", "Luc"]);
    assert!(main_family(&db).private, "the change is saved");
    // Nothing of the child changed: their record is not written again, which would date it of the day of the change.
    let after = db.get_person_from_handle(paul.handle.as_ref().unwrap());
    assert_eq!(after.unwrap(), paul);
}

#[test]
fn so_does_the_page_of_the_family() {
    let mut db = two_couples();
    let mut family = main_family(&db);
    family.private = true;
    let form = FamilyForm {
        family,
        events: Vec::new(),
        notes: Vec::new(),
        wording: Default::default(),
    };
    save(&mut db, form).unwrap();
    assert_eq!(fathers(&db), ["Jean", "Luc"]);
    assert!(main_family(&db).private, "the change is saved");
}

#[test]
fn a_child_taken_out_or_added_follows() {
    let mut db = two_couples();
    let paul = named(&db, "Martin, Paul");
    let mut family = main_family(&db);
    family.remove_child_handle(&paul);
    save_family(&mut db, &mut family).unwrap();
    assert_eq!(fathers(&db), ["Luc"]);
    family.add_child_ref(ChildRef {
        r#ref: Some(paul),
        ..ChildRef::default()
    });
    save_family(&mut db, &mut family).unwrap();
    // New parents come after those already known.
    assert_eq!(fathers(&db), ["Luc", "Jean"]);
}

/// The birth parents, recorded twice, before and after the adoptive ones.
fn recorded_twice() -> DbGeneric {
    child_of(&[
        ("Martin, Jean", "Durand, Rose"),
        ("Petit, Luc", "Blanc, Anne"),
        ("Martin, Jeannot", "Durand, Rosette"),
    ])
}

#[test]
fn merging_the_main_parents_leaves_them_first() {
    for (kept, gone, expected) in [(0, 2, ["Jean", "Luc"]), (2, 0, ["Jeannot", "Luc"])] {
        let mut db = recorded_twice();
        let couples = parents(&db);
        let merge = FamilyMerge::new(&db, &couples[kept], &couples[gone]).unwrap();
        merge.execute(&mut db).unwrap();
        assert_eq!(fathers(&db), expected);
        assert!(db.undo().unwrap());
        assert_eq!(parents(&db), couples);
    }
}

/// Merging two records of the father, then of the mother, unites their families too.
#[test]
fn so_does_merging_the_parents_one_by_one() {
    for (kept, gone) in [
        (
            ["Martin, Jean", "Durand, Rose"],
            ["Martin, Jeannot", "Durand, Rosette"],
        ),
        (
            ["Martin, Jeannot", "Durand, Rosette"],
            ["Martin, Jean", "Durand, Rose"],
        ),
    ] {
        let mut db = recorded_twice();
        for (kept, gone) in kept.into_iter().zip(gone) {
            let (kept, gone) = (named(&db, kept), named(&db, gone));
            let merge = PersonMerge::new(&db, &kept, &gone).unwrap();
            merge.execute(&mut db).unwrap();
        }
        let father = kept[0].split_once(", ").unwrap().1;
        assert_eq!(fathers(&db), [father, "Luc"]);
    }
}

/// An ordinance that names the family that goes names the one that stays, as it does for a child of the first only.
#[test]
fn an_ordinance_follows_the_family_that_stays() {
    let mut db = recorded_twice();
    let couples = parents(&db);
    let paul = named(&db, "Martin, Paul");
    let mut child = db.get_person_from_handle(&paul).unwrap();
    child.lds_ord_list.push(LdsOrd {
        famc: Some(couples[2].clone()),
        ..LdsOrd::default()
    });
    let mut trans = db.transaction_begin("", true);
    db.commit(&mut child, &mut trans, None);
    db.transaction_commit(&mut trans).unwrap();
    let merge = FamilyMerge::new(&db, &couples[0], &couples[2]).unwrap();
    merge.execute(&mut db).unwrap();
    let child = db.get_person_from_handle(&paul).unwrap();
    assert_eq!(child.lds_ord_list[0].famc.as_ref(), Some(&couples[0]));
}
