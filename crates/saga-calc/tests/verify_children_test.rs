//! Too many children, when a child is in two unions of the same person; the other cases are in `docs/specs/examples/verify.toml`.

use saga_calc::tool::verify::{Verify, VerifyOptions};
use saga_db::{DbError, DbGeneric};
use saga_model::childref::ChildRef;
use saga_model::family::Family;
use saga_model::person::Person;

/// Whether the father of two children is said to have too many of them, the second union holding this many of the same children.
fn too_many(limit: i64) -> bool {
    let mut db = DbGeneric::new();
    db.with_txn("add", |db, trans| {
        let mut father = Person {
            gender: Person::MALE,
            ..Person::default()
        };
        let father_handle = db.add_person(&mut father, trans, true)?;
        let mut children = Vec::new();
        for _ in 0..2 {
            children.push(ChildRef {
                r#ref: Some(db.add_person(&mut Person::default(), trans, true)?),
                ..ChildRef::default()
            });
        }
        for shared in [&children[..], &children[..1]] {
            let mut family = Family {
                father_handle: Some(father_handle.clone()),
                child_ref_list: shared.to_vec(),
                ..Family::default()
            };
            let family = db.add_family(&mut family, trans, true)?;
            father.family_list.push(family);
        }
        db.commit_person(&mut father, trans, None);
        Ok::<_, DbError>(())
    })
    .unwrap();
    let options = VerifyOptions {
        mxchilddad: limit,
        ..VerifyOptions::default()
    };
    let results = Verify::run_the_tool(&db, options).unwrap();
    results.iter().any(|r| r.rule_id.0 == 12)
}

#[test]
fn a_child_of_two_unions_counts_once() {
    assert!(!too_many(2));
    assert!(too_many(1));
}
