//! The family view of the D6 mockup on example.gramps (`saga_app::family::model`).

mod common;

use common::example_db;
use saga_app::family::model::{FamilySheet, family_of};

fn setup() {
    saga_app::i18n::init_language("en_US");
}

/// The home person's family: both spouses with their parents and unions, the relationship, the marriage, the events and the children with their relationship to each parent.
#[test]
fn home_person_family() {
    setup();
    let db = example_db();
    let home = db
        .get_person_from_handle(&db.get_default_handle().unwrap())
        .unwrap();
    let handle = family_of(&home).unwrap();
    let family = FamilySheet::build(&db, &handle).unwrap();
    assert_eq!(family.saga_id, "F0017");
    let father = family.father.as_ref().unwrap();
    assert_eq!(father.card.name, "Garner von Zieliński, Lewis Anderson Sr");
    assert_eq!(father.father.as_ref().unwrap().name, "Garner, Robert W.");
    assert_eq!(
        father.mother.as_ref().unwrap().name,
        "Zieliński, Phoebe Emily"
    );
    assert_eq!((father.rank, father.unions), (1, 1));
    assert!(father.other_unions.is_empty());
    let mother = family.mother.as_ref().unwrap();
    assert_eq!(mother.card.name, "Martel, Luella Jacques");
    assert_eq!(mother.mother.as_ref().unwrap().years, "?–1843");
    assert_eq!(family.relationship, "Married");
    assert_eq!(family.marriage, "1875-04-01, Paragould, Greene, AR, USA");
    assert_eq!((family.fill, family.border), (0xeeeeee, 0xcccccc));
    assert_eq!(family.events.len(), 1);
    assert_eq!(family.events[0].type_name, "Marriage");
    assert_eq!(family.events[0].role, None);
    // The children in the family's order, which is not the order of birth.
    let children: Vec<(&str, &str, &str, bool)> = family
        .children
        .iter()
        .map(|c| {
            (
                c.card.years.as_str(),
                c.father_relation.as_str(),
                c.mother_relation.as_str(),
                c.birth,
            )
        })
        .collect();
    assert_eq!(children.len(), 8);
    assert_eq!(children[0], ("1895–1984", "Birth", "Birth", true));
    assert_eq!(children[2], ("1878–1921", "Birth", "Adopted", false));
    assert_eq!(children[3], ("1880–1964", "Adopted", "Birth", false));
    assert_eq!(family.media.len(), 1);
}

/// A spouse's other unions, with their rank; the family view of a person without union is the family they are a child of.
#[test]
fn other_unions_and_family_of() {
    setup();
    let db = example_db();
    let mut found = false;
    for family in db.iter_families().collect::<Vec<_>>() {
        let family = family.unwrap();
        let sheet = FamilySheet::build(&db, family.handle.as_deref().unwrap()).unwrap();
        for spouse in [&sheet.father, &sheet.mother].into_iter().flatten() {
            assert_eq!(spouse.other_unions.len() + 1, spouse.unions);
            assert!(spouse.rank >= 1 && spouse.rank <= spouse.unions);
            assert!(spouse.other_unions.iter().all(|u| u.handle != sheet.handle));
            found |= !spouse.other_unions.is_empty();
        }
        for (person, _) in &sheet.witnesses {
            assert!(
                sheet
                    .father
                    .as_ref()
                    .is_none_or(|f| f.card.handle != person.handle)
            );
        }
    }
    assert!(found);
    let child = db.get_person_from_saga_id("I0147").unwrap().unwrap();
    assert_eq!(
        family_of(&child),
        child.get_family_handle_list().first().cloned()
    );
    let without = db
        .iter_people()
        .map(Result::unwrap)
        .find(|p| {
            p.get_family_handle_list().is_empty() && !p.get_parent_family_handle_list().is_empty()
        })
        .unwrap();
    assert_eq!(
        family_of(&without),
        without.get_parent_family_handle_list().first().cloned()
    );
}

/// The family view's arrows: up from each grandparent to their parents' family when it has a parent, down from each child to their first union.
#[test]
fn arrows_to_the_families_above_and_below() {
    setup();
    let db = example_db();
    let parents_family = |handle: Option<&String>| {
        let person = db.get_person_from_handle(handle?).ok()?;
        let family = db
            .get_family_from_handle(person.get_parent_family_handle_list().first()?)
            .ok()?;
        (family.get_father_handle().is_some() || family.get_mother_handle().is_some())
            .then(|| family.handle.clone())
            .flatten()
    };
    let (mut ups, mut downs) = (0, 0);
    for family in db.iter_families().collect::<Vec<_>>() {
        let family = family.unwrap();
        let sheet = FamilySheet::build(&db, family.handle.as_deref().unwrap()).unwrap();
        for spouse in [&sheet.father, &sheet.mother].into_iter().flatten() {
            let up = |card: &Option<saga_app::person::sheet::model::PersonCard>| {
                parents_family(card.as_ref().map(|c| &c.handle))
            };
            assert_eq!(spouse.father_up, up(&spouse.father));
            assert_eq!(spouse.mother_up, up(&spouse.mother));
            ups +=
                usize::from(spouse.father_up.is_some()) + usize::from(spouse.mother_up.is_some());
        }
        for child in &sheet.children {
            let person = db.get_person_from_handle(&child.card.handle).unwrap();
            assert_eq!(
                child.family.as_ref(),
                person.get_family_handle_list().first()
            );
            downs += usize::from(child.family.is_some());
        }
    }
    assert!(ups > 0 && downs > 0);
}

/// The tags and the private mark of a family, for its page.
#[test]
fn tags_and_privacy_of_a_family() {
    setup();
    let mut db = example_db();
    let mut family = db.get_family_from_saga_id("F0017").unwrap().unwrap();
    let handle = family.handle.clone().unwrap();
    assert!(!FamilySheet::build(&db, &handle).unwrap().private);
    let tag = db
        .with_txn("tag", |db, trans| {
            let mut tag = saga_model::tag::Tag::new();
            tag.set_name("To check");
            tag.set_color("#00ff00");
            Ok::<_, saga_db::DbError>(db.add_tag(&mut tag, trans))
        })
        .unwrap();
    family.tag_list = vec![tag];
    family.private = true;
    saga_usecases::edit::save_family(&mut db, &mut family).unwrap();
    let sheet = FamilySheet::build(&db, &handle).unwrap();
    assert!(sheet.private);
    assert_eq!(sheet.tags, [("To check".to_owned(), Some(0x00ff00))]);
}
