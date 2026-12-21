//! `FormattingHelper` (gramps/gen/utils/libformatting.py) against what Gramps gives on example.gramps (`port/tools/oracle/formatting_fixture.py`).

mod common;

use common::{example_db, fixture};
use saga_app::libformatting::FormattingHelper;

fn setup() {
    saga_app::i18n::init_language("en_US");
}

/// `format_person` with 1, 3 and 5 lines, for every person of example.gramps.
#[test]
fn format_person_matches_gramps() {
    setup();
    let db = example_db();
    let oracle = fixture("formatting_oracle.json");
    let helper = FormattingHelper::new();
    let people = oracle["people"].as_object().unwrap();
    assert_eq!(people.len(), 2128);
    for (gramps_id, expected) in people {
        let person = db.get_person_from_gramps_id(gramps_id).unwrap().unwrap();
        for (lines, text) in expected.as_object().unwrap() {
            let lines: usize = lines.parse().unwrap();
            assert_eq!(
                helper.format_person(&db, Some(&person), lines),
                text.as_str().unwrap(),
                "{gramps_id}, {lines} lines"
            );
        }
    }
    assert_eq!(helper.format_person(&db, None, 5), "");
}

/// `format_relation` with 0 to 3 lines, for every family.
#[test]
fn format_relation_matches_gramps() {
    setup();
    let db = example_db();
    let oracle = fixture("formatting_oracle.json");
    let helper = FormattingHelper::new();
    for (gramps_id, expected) in oracle["families"].as_object().unwrap() {
        let family = db.get_family_from_gramps_id(gramps_id).unwrap().unwrap();
        for (lines, text) in expected.as_object().unwrap() {
            let lines: usize = lines.parse().unwrap();
            assert_eq!(
                helper.format_relation(&db, Some(&family), lines),
                text.as_str().unwrap(),
                "{gramps_id}, {lines} lines"
            );
        }
    }
    assert_eq!(helper.format_relation(&db, None, 3), "");
}

/// `get_place_name` for every place: titles over 25 characters are cut.
#[test]
fn get_place_name_matches_gramps() {
    setup();
    let db = example_db();
    let oracle = fixture("formatting_oracle.json");
    let helper = FormattingHelper::new();
    for (gramps_id, expected) in oracle["places"].as_object().unwrap() {
        let place = db.get_place_from_gramps_id(gramps_id).unwrap().unwrap();
        let handle = place.handle.clone().unwrap();
        assert_eq!(
            helper.get_place_name(&db, &handle),
            expected.as_str().unwrap(),
            "{gramps_id}"
        );
    }
    assert_eq!(helper.get_place_name(&db, ""), "");
}

/// The cache keeps a text until `clear_cache`.
#[test]
fn clear_cache() {
    setup();
    let db = example_db();
    let helper = FormattingHelper::new();
    let person = db.get_person_from_gramps_id("I0044").unwrap().unwrap();
    let first = helper.format_person(&db, Some(&person), 1);
    assert_eq!(helper.format_person(&db, Some(&person), 1), first);
    helper.clear_cache();
    assert_eq!(helper.format_person(&db, Some(&person), 1), first);
}
