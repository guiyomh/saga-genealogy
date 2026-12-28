//! The Relationship Calculator's result (`saga_app::person::relcalc`) on example.gramps, in English and in French: the calculator follows the language Saga speaks (`saga_app::i18n::init_language`). One test, as the language is global to the process.

mod common;

use common::example_db;
use saga_app::person::relcalc::{ancestor_line, compute};
use saga_calc::relationship::get_relationship_calculator;

#[test]
fn relationship_lines_in_both_languages() {
    let db = example_db();
    let home = db
        .get_person_from_handle(&db.get_default_handle().unwrap())
        .unwrap();
    // The father of the home person's father: a direct line of two generations.
    let parents = |person: &saga_model::person::Person| {
        let family = db
            .get_family_from_handle(person.get_parent_family_handle_list().first().unwrap())
            .unwrap();
        db.get_person_from_handle(family.get_father_handle().unwrap())
            .unwrap()
    };
    let father = parents(&home);
    let grandfather = parents(&father);

    saga_app::i18n::init_language("en_US");
    let mut calculator = get_relationship_calculator(false, None);
    let result = compute(&db, &mut calculator, &home, &grandfather).unwrap();
    assert_eq!(result.lines.len(), 1);
    let line = &result.lines[0];
    assert!(
        line.relationship.ends_with("grandfather"),
        "{}",
        line.relationship
    );
    let names: Vec<_> = line.line_a.iter().map(|c| c.handle.clone()).collect();
    assert_eq!(
        names,
        vec![
            home.handle.clone().unwrap(),
            father.handle.clone().unwrap(),
            grandfather.handle.clone().unwrap()
        ]
    );
    assert_eq!(line.line_b.len(), 1);
    assert!(result.text.contains("grandfather"));
    assert_eq!(
        ancestor_line(
            &db,
            grandfather.handle.as_deref().unwrap(),
            home.handle.as_deref().unwrap()
        ),
        None
    );

    saga_app::i18n::init_language("fr_FR");
    let mut calculator = get_relationship_calculator(false, None);
    let result = compute(&db, &mut calculator, &home, &grandfather).unwrap();
    let french = &result.lines[0].relationship;
    assert!(french.contains("grand-père"), "{french}");
    saga_app::i18n::init_language("en_US");
}
