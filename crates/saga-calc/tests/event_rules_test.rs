//! Port of gramps/gen/filters/rules/test/event_rules_test.py: the event rules on the example database.
//!
//! The tests keep their Gramps names.

#![allow(non_snake_case)]

mod common;

use common::{args, filter_with_rule, set, shared_example_db};
use saga_calc::filters::Namespace;
use saga_calc::filters::rules::event;

/// `test_allevents`: Test AllEvents rule.
#[test]
fn test_allevents() {
    let db = shared_example_db();
    let rule = event::ALL_EVENTS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false).len(),
        db.get_number_of_events()
    );
}

/// `test_hasidof`: Test HasIdOf rule.
#[test]
fn test_hasidof() {
    let db = shared_example_db();
    let rule = event::HAS_ID_OF.new_rule(args(&["E0001"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&["a5af0eb696917232725"])
    );
}

/// `test_hasgallery`: Test HasGallery rule.
#[test]
fn test_hasgallery() {
    let db = shared_example_db();
    let rule = event::HAS_GALLERY.new_rule(args(&["0", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&["a5af0ecb107303354a0"])
    );
}

/// `test_regexpidof`: Test RegExpIdOf rule.
#[test]
fn test_regexpidof() {
    let db = shared_example_db();
    let rule = event::REG_EXP_ID_OF.new_rule(args(&["E000."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&[
            "a5af0eb69cf2d3fb615",
            "a5af0eb667015e355db",
            "a5af0eb6a016da2d6d1",
            "a5af0eb6a405acb126c",
            "a5af0eb698f29568502",
            "a5af0eb69b82a6cdc5a",
            "a5af0eb69f41bfb5a6a",
            "a5af0eb69c40c179441",
            "a5af0eb6a3229544ba2",
            "a5af0eb696917232725"
        ])
    );
}

/// `test_hascitation`: Test HasCitation rule.
#[test]
fn test_hascitation() {
    let db = shared_example_db();
    let rule = event::HAS_CITATION.new_rule(args(&["page 1", "", ""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&["a5af0ecb107303354a0"])
    );
}

/// `test_hasnote`: Test HasNote rule.
#[test]
fn test_hasnote() {
    let db = shared_example_db();
    let rule = event::HAS_NOTE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&["a5af0ecb11f5ac3110e"])
    );
}

/// `test_hasnoteregexp`: Test HasNoteRegexp rule.
#[test]
fn test_hasnoteregexp() {
    let db = shared_example_db();
    let rule = event::HAS_NOTE_REGEXP.new_rule(args(&["."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&["a5af0ecb11f5ac3110e"])
    );
}

/// `test_hasreferencecountof`: Test HasReferenceCountOf rule.
#[test]
fn test_hasreferencecountof() {
    let db = shared_example_db();
    let rule = event::HAS_REFERENCE_COUNT_OF.new_rule(args(&["greater than", "1"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&[
            "cc8205d86fc4e9706a5",
            "a5af0ed60de7a612b9e",
            "cc820604ef05cb67907"
        ])
    );
}

/// `test_hassourcecount`: Test HasSourceCount rule.
#[test]
fn test_hassourcecount() {
    let db = shared_example_db();
    let rule = event::HAS_SOURCE_COUNT.new_rule(args(&["1", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&["a5af0ecb107303354a0"])
    );
}

/// `test_eventprivate`: Test EventPrivate rule.
#[test]
fn test_eventprivate() {
    let db = shared_example_db();
    let rule = event::EVENT_PRIVATE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&[])
    );
}

/// `test_matchessourceconfidence`: Test MatchesSourceConfidence rule.
#[test]
fn test_matchessourceconfidence() {
    let db = shared_example_db();
    let rule = event::MATCHES_SOURCE_CONFIDENCE.new_rule(args(&["2"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&["a5af0ecb107303354a0"])
    );
}

/// `test_hasattribute`: Test HasAttribute rule.
#[test]
fn test_hasattribute() {
    let db = shared_example_db();
    let rule = event::HAS_ATTRIBUTE.new_rule(args(&["Cause", ""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&["a5af0ecb11f5ac3110e"])
    );
}

/// `test_changedsince`: Test ChangedSince rule.
#[test]
fn test_changedsince() {
    let db = shared_example_db();
    let rule = event::CHANGED_SINCE.new_rule(args(&["2011-01-01", "2014-01-01"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&[
            "a5af0ecb107303354a0",
            "a5af0ecb11f5ac3110e",
            "a5af0ed5df832ee65c1"
        ])
    );
}

/// `test_hastag`: Test HasTag rule.
#[test]
fn test_hastag() {
    let db = shared_example_db();
    let rule = event::HAS_TAG.new_rule(args(&["ToDo"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&[])
    );
}

/// `test_hastype`: Test HasType rule.
#[test]
fn test_hastype() {
    let db = shared_example_db();
    let rule = event::hastype::CLASS.new_rule(args(&["Burial"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false).len(),
        296
    );
}

/// `test_hasdata`: Test HasData rule.
#[test]
fn test_hasdata() {
    let db = shared_example_db();
    let rule =
        event::hasdata::CLASS.new_rule(args(&["Burial", "before 1800", "USA", ""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false),
        set(&[
            "a5af0ed4211095487d2",
            "a5af0ed36793c1d3e05",
            "a5af0ecfcc16ce7a96a"
        ])
    );
}

/// `test_hasdayofweek`: Test HasDayOfWeek rule.
#[test]
fn test_hasdayofweek() {
    let db = shared_example_db();
    let rule = event::hasdayofweek::CLASS.new_rule(args(&["2"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Event, rule, false).len(),
        185
    );
}
