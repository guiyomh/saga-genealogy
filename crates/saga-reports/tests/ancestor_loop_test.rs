//! Someone who is, by a mistake in the tree, among their own ancestors: the reports that go up the generations end all the same, and the Number of Ancestors says so.

mod common;

use std::rc::Rc;

use saga_calc::pyvalue::PyValue;
use saga_db::DbGeneric;
use saga_db::generic::DbError;
use saga_model::childref::ChildRef;
use saga_model::family::Family;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_reports::docgen::graphdoc::{GVOptions, RecordingGvDoc};
use saga_reports::graph::relgraph::{self, RelGraphOptions};
use saga_reports::report::options::ReportOptions;
use saga_reports::textreport::numberofancestorsreport::{NumberOfAncestorsOptions, write_report};
use serde_json::json;

/// A tree of these children, each with their father.
fn tree(links: &[(&str, &str)]) -> Rc<DbGeneric> {
    let mut db = DbGeneric::new();
    let mut names: Vec<&str> = links.iter().flat_map(|(c, f)| [*c, *f]).collect();
    names.sort_unstable();
    names.dedup();
    let family_of = |father: &str| format!("F{father}");
    db.with_txn("", |db, trans| -> Result<(), DbError> {
        for name in &names {
            let has_children = links.iter().any(|(_, father)| father == name);
            let parents = links.iter().filter(|(child, _)| child == name);
            let mut person = Person {
                handle: Some((*name).to_owned()),
                saga_id: Some((*name).to_owned()),
                gender: Person::MALE,
                primary_name: Name {
                    first_name: (*name).to_owned(),
                    ..Name::default()
                },
                family_list: Vec::from_iter(has_children.then(|| family_of(name))),
                parent_family_list: parents.map(|(_, father)| family_of(father)).collect(),
                ..Person::new()
            };
            db.commit(&mut person, trans, None);
            if has_children {
                let children = links.iter().filter(|(_, father)| father == name);
                let mut family = Family {
                    handle: Some(family_of(name)),
                    saga_id: Some(family_of(name)),
                    father_handle: Some((*name).to_owned()),
                    child_ref_list: children
                        .map(|(child, _)| ChildRef {
                            r#ref: Some((*child).to_owned()),
                            ..ChildRef::default()
                        })
                        .collect(),
                    ..Family::new()
                };
                db.commit(&mut family, trans, None);
            }
        }
        Ok(())
    })
    .unwrap();
    Rc::new(db)
}

fn number_of_ancestors(db: &Rc<DbGeneric>, of: &str) -> String {
    let run = common::run_text_report_on(
        db,
        &NumberOfAncestorsOptions,
        "number_of_ancestors",
        &json!({ "pid": of }),
        &write_report,
    );
    assert_eq!(run.error, None);
    run.txt.unwrap()
}

/// The people of the relationship graph of everyone, in its order.
fn graph(db: &Rc<DbGeneric>, center: &str) -> Vec<String> {
    let people = db.clone();
    let class = RelGraphOptions::new(Rc::new(move |id: &str| {
        people.get_person_from_saga_id(id).ok().flatten()
    }));
    let mut options = ReportOptions::menu_report("rel_graph", "Example", &class);
    GVOptions.add_menu_options(&mut options.menu);
    options
        .menu
        .set_value("pid", PyValue::Str(center.to_owned()));
    options.menu.set_value("filter", PyValue::Int(0));
    let mut doc = RecordingGvDoc::default();
    relgraph::run(&**db, &options.menu, &[], &|_, _| String::new(), &mut doc).unwrap();
    let calls = serde_json::to_value(&doc.calls).unwrap();
    let calls = calls.as_array().unwrap().iter();
    let nodes = calls.filter(|call| call[0] == "add_node");
    let ids = nodes.map(|call| call[1].as_str().unwrap().to_owned());
    ids.filter(|id| db.get_person_from_saga_id(id).unwrap().is_some())
        .collect()
}

#[test]
fn the_number_of_ancestors_stops_at_a_loop_and_says_so() {
    // Paul, his father Jean, his grandfather Luc, whose father is Jean again.
    let db = tree(&[("Paul", "Jean"), ("Jean", "Luc"), ("Luc", "Jean")]);
    let report = number_of_ancestors(&db, "Paul");
    assert!(
        report.contains("Generation 3 has 1 individual."),
        "{report}"
    );
    assert!(!report.contains("Generation 4"), "{report}");
    assert!(report.contains("generations 2 to 3 is 2."), "{report}");
    // The mistake may be on either record.
    for name in ["Jean", "Luc"] {
        let line = format!("Relationship loop detected: , {name}");
        assert!(report.contains(&line), "{report}");
    }
    assert!(!report.contains("detected: , Paul"), "{report}");
}

#[test]
fn someone_who_is_their_own_father_too() {
    let report = number_of_ancestors(&tree(&[("Jean", "Jean")]), "Jean");
    assert!(
        report.contains("Relationship loop detected: , Jean"),
        "{report}"
    );
}

#[test]
fn everyone_of_two_loops_that_meet_is_named() {
    // Jean is the son of Luc and Rose; Luc's mother is Rose, whose father is Jean.
    let db = common::invented::tree(
        &[
            ("Luc", "Rose", &["Jean"]),
            ("Marc", "Rose", &["Luc"]),
            ("Jean", "", &["Rose"]),
        ],
        &[],
    );
    for center in ["Jean", "Luc", "Rose"] {
        let report = number_of_ancestors(&db, center);
        for name in ["Jean", "Luc", "Rose"] {
            let line = format!("Relationship loop detected: , {name}");
            assert_eq!(report.matches(&line).count(), 1, "{center}: {report}");
        }
        assert!(!report.contains("detected: , Marc"), "{report}");
    }
}

#[test]
fn a_tree_without_a_loop_says_nothing_of_it() {
    let db = tree(&[("Paul", "Jean"), ("Jean", "Luc")]);
    let report = number_of_ancestors(&db, "Paul");
    assert!(report.contains("generations 2 to 3 is 2."), "{report}");
    assert!(!report.contains("loop"), "{report}");
}

#[test]
fn the_relationship_graph_shows_everyone_of_a_loop_once() {
    for links in [
        // Nobody is without parents, then Marc is, at the top of another line.
        vec![("Paul", "Jean"), ("Jean", "Luc"), ("Luc", "Jean")],
        vec![("Jean", "Luc"), ("Luc", "Jean"), ("Jean", "Marc")],
        vec![("Jean", "Jean"), ("Paul", "Jean")],
    ] {
        let db = tree(&links);
        let mut shown = graph(&db, "Jean");
        shown.sort();
        let mut everyone: Vec<String> = db.get_person_handles();
        everyone.sort();
        assert_eq!(shown, everyone, "{links:?}");
    }
}
