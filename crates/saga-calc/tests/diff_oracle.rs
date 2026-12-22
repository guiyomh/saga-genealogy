//! `diff_dbs` of gramps/gen/merge/diff.py between example.gramps and a copy changed in known ways, against Gramps (`port/tools/oracle/diff_fixture.py`), and its helpers on small cases.

mod common;

use saga_calc::merge::diff::{diff_dates, diff_db_to_file, diff_dbs, diff_items};
use saga_db::generic::DbGeneric;
use saga_model::person::Person;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_model::tag::Tag;
use serde_json::{Value, json};

/// The changes of `diff_fixture.py`'s `change`, in one transaction.
fn change(db: &mut DbGeneric) {
    let mut trans = db.transaction_begin("diff", false);
    let mut event = db.get_event_from_gramps_id("E0000").unwrap().unwrap();
    event.date.text = "29 Aug 1987, typed again".to_owned();
    db.commit_event(&mut event, &mut trans, None);
    let mut event = db.get_event_from_gramps_id("E0002").unwrap().unwrap();
    event.date.set_yr_mon_day(1928, 7, 10, None).unwrap();
    db.commit_event(&mut event, &mut trans, None);
    let mut event = db.get_event_from_gramps_id("E0003").unwrap().unwrap();
    event.description = "Another description".to_owned();
    db.commit_event(&mut event, &mut trans, None);
    let mut event = db.get_event_from_gramps_id("E0004").unwrap().unwrap();
    db.commit_event(&mut event, &mut trans, Some(1000.0));
    let mut person = db.get_person_from_gramps_id("I0001").unwrap().unwrap();
    person.primary_name.first_name = "Changed".to_owned();
    db.commit_person(&mut person, &mut trans, None);
    let note = db.get_note_from_gramps_id("N0003").unwrap().unwrap();
    db.remove_note(note.handle.as_deref().unwrap(), &mut trans);
    let mut person = Person {
        handle: Some("SAGADIFF0001".to_owned()),
        gramps_id: Some("I9999".to_owned()),
        ..Default::default()
    };
    let mut surname = Surname::default();
    surname.set_surname("Diff");
    person.primary_name.add_surname(surname);
    db.add_person(&mut person, &mut trans, false).unwrap();
    let mut tag = Tag {
        handle: Some("SAGADIFFTAG1".to_owned()),
        ..Default::default()
    };
    tag.set_name("DiffTag");
    db.add_tag(&mut tag, &mut trans);
    db.transaction_commit(&mut trans).unwrap();
}

fn handle(state: &Value) -> Value {
    state["handle"].clone()
}

#[test]
fn diff_dbs_matches_gramps() {
    let fixture = common::fixture("diff_oracle.json");
    let db1 = common::example_db();
    let mut db2 = common::example_db();
    change(&mut db2);
    let result = diff_dbs(&db1, &db2).unwrap();
    let diffs: Vec<Value> = result
        .diffs
        .iter()
        .map(|(item, o1, o2)| json!([item, handle(o1), o1, o2]))
        .collect();
    let expected = fixture["diffs"].as_array().unwrap();
    assert_eq!(diffs.len(), expected.len());
    for (ours, theirs) in diffs.iter().zip(expected) {
        assert_eq!(ours[0], theirs[0]);
        assert_eq!(ours[1], theirs[1]);
        // The change times are the clock's; the rest is Gramps' state.
        let strip = |v: &Value| {
            let mut v = v.clone();
            v.as_object_mut().unwrap().remove("change");
            v
        };
        assert_eq!(strip(&ours[2]), strip(&theirs[2]));
        assert_eq!(strip(&ours[3]), strip(&theirs[3]));
    }
    let missing = |list: &[(&str, Value)]| -> Value {
        list.iter()
            .map(|(item, obj)| json!([item, handle(obj)]))
            .collect()
    };
    assert_eq!(
        missing(&result.missing_from_old),
        fixture["missing_from_old"]
    );
    assert_eq!(
        missing(&result.missing_from_new),
        fixture["missing_from_new"]
    );
}

#[test]
fn diff_of_a_database_with_itself_is_empty() {
    let db = common::shared_example_db();
    let result = diff_dbs(db, db).unwrap();
    assert!(result.diffs.is_empty() && result.missing_from_old.is_empty());
    assert!(result.missing_from_new.is_empty());
}

#[test]
fn diff_dates_compares_values_then_texts() {
    let date = |calendar: i64, dateval: Value, text: &str| json!({"calendar": calendar, "modifier": 0, "quality": 0, "dateval": dateval, "text": text});
    let d = date(0, json!([1, 2, 1900, false]), "a");
    assert!(!diff_dates(&d, &d));
    assert!(diff_dates(&d, &date(1, json!([1, 2, 1900, false]), "a")));
    assert!(!diff_dates(&d, &date(0, json!([1, 2, 1900, false]), "b")));
    assert!(!diff_dates(&d, &date(0, json!([1, 3, 1900, false]), "a")));
    assert!(diff_dates(&d, &date(0, json!([1, 3, 1900, false]), "b")));
    assert!(diff_dates(&d, &json!(null)));
}

#[test]
fn diff_items_ignores_change_times() {
    assert!(!diff_items(
        "x",
        &json!({"change": 1, "a": [1]}),
        &json!({"change": 2, "a": [1]})
    ));
    assert!(diff_items("x", &json!({"a": [1]}), &json!({"a": [1, 2]})));
    assert!(diff_items("x", &json!({"a": "b"}), &json!({"a": "c"})));
}

#[test]
fn diff_db_to_file_without_a_file_is_none() {
    let db = DbGeneric::new();
    let result = diff_db_to_file(&db, "missing.gramps", |_, _| Err(())).unwrap();
    assert!(result.is_none());
}
