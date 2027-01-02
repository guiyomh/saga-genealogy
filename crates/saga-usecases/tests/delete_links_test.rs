//! The links that an example of `delete.toml` cannot write: a citation on the address of a repository or on the image of a source or of a citation, and the family named by an LDS ordinance. Nothing leads to what is deleted (`docs/specs/supprimer.md`).

mod common;

use common::actions;
use common::invented::{named, tables, tree};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::generic::{DbError, DbObject};
use saga_model::address::Address;
use saga_model::attribute::Attribute;
use saga_model::citation::Citation;
use saga_model::ldsord::LdsOrd;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_usecases::edit::{delete_family, delete_person};
use toml::Table;

/// Two couples, each with a child.
fn two_couples() -> DbGeneric {
    let people = r#"
[[p]]
name = "Martin, Jean"
spouse = "Durand, Rose"
children = ["Martin, Paul"]
[[p]]
name = "Petit, Luc"
spouse = "Blanc, Anne"
children = ["Petit, Marie"]
"#;
    let people: Table = people.parse().unwrap();
    tree(&tables(&people, "p"))
}

fn write<T: DbObject>(db: &mut DbGeneric, mut object: T) {
    db.with_txn("", |db, trans| -> Result<(), DbError> {
        db.commit(&mut object, trans, None);
        Ok(())
    })
    .unwrap();
}

/// The family of this couple, by one of them.
fn couple(db: &DbGeneric, who: &str) -> String {
    let person = db.get_person_from_handle(&named(db, who)).unwrap();
    person.family_list[0].clone()
}

fn some(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[test]
fn a_citation_leaves_an_address_and_an_image() {
    let mut db = DbGeneric::new();
    let cited = || vec!["cited".to_owned(), "kept".to_owned()];
    for citation in cited() {
        write(
            &mut db,
            Citation {
                handle: Some(citation),
                source_handle: some("book"),
                ..Citation::default()
            },
        );
    }
    write(
        &mut db,
        Media {
            handle: some("image"),
            ..Media::default()
        },
    );
    let image = MediaRef {
        r#ref: some("image"),
        citation_list: cited(),
        attribute_list: vec![Attribute {
            citation_list: cited(),
            ..Attribute::default()
        }],
        ..MediaRef::default()
    };
    write(
        &mut db,
        Citation {
            handle: some("citing"),
            source_handle: some("book"),
            media_list: vec![image.clone()],
            ..Citation::default()
        },
    );
    write(
        &mut db,
        Repository {
            handle: some("archives"),
            address_list: vec![Address {
                citation_list: cited(),
                ..Address::default()
            }],
            ..Repository::default()
        },
    );
    write(
        &mut db,
        Source {
            handle: some("book"),
            media_list: vec![image],
            ..Source::default()
        },
    );
    assert_eq!(actions::astray(&db), Vec::<String>::new());

    actions::delete_record(&mut db, ObjKey::Citation, "cited").unwrap();

    assert_eq!(actions::astray(&db), Vec::<String>::new());
    let archives = db.get_repository_from_handle("archives").unwrap();
    assert_eq!(archives.address_list[0].citation_list, ["kept"]);
    let source = db.get_source_from_handle("book").unwrap();
    let citation = db.get_citation_from_handle("citing").unwrap();
    for image in source.media_list.iter().chain(&citation.media_list) {
        assert_eq!(image.citation_list, ["kept"]);
        assert_eq!(image.attribute_list[0].citation_list, ["kept"]);
    }

    assert!(db.undo().unwrap());
    let archives = db.get_repository_from_handle("archives").unwrap();
    assert_eq!(archives.address_list[0].citation_list, cited());
}

#[test]
fn a_family_leaves_the_ordinance_of_another() {
    let mut db = two_couples();
    let gone = couple(&db, "Petit, Luc");
    let handle = couple(&db, "Martin, Jean");
    let mut family = db.get_family_from_handle(&handle).unwrap();
    family.lds_ord_list.push(LdsOrd {
        famc: Some(gone.clone()),
        ..LdsOrd::default()
    });
    write(&mut db, family);
    delete_family(&mut db, &gone).unwrap();
    let family = db.get_family_from_handle(&handle).unwrap();
    assert_eq!(family.lds_ord_list[0].famc, None);
    assert_eq!(actions::astray(&db), Vec::<String>::new());
}

/// The record of a person may name, after a bad import, a family that does not know them: its mother stays.
#[test]
fn a_person_does_not_take_the_mother_of_a_family_they_are_not_in() {
    let mut db = two_couples();
    let family = couple(&db, "Martin, Jean");
    let luc = named(&db, "Petit, Luc");
    let mut stray = db.get_person_from_handle(&luc).unwrap();
    stray.family_list.push(family.clone());
    write(&mut db, stray);
    delete_person(&mut db, &luc).unwrap();
    let family = db.get_family_from_handle(&family).unwrap();
    assert_eq!(family.father_handle, Some(named(&db, "Martin, Jean")));
    assert_eq!(family.mother_handle, Some(named(&db, "Durand, Rose")));
}
