//! Port of gramps/gen/filters/test/filter_optimizer_test.py: custom filters that match each other, applied with the optimizer on the example database.
//!
//! The tests of the filters made of rules still to port are ignored until those rules are ported. The tests keep their Gramps names.

#![allow(non_snake_case)]

mod common;

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use common::shared_example_db;
use saga_calc::filters::{self, Error, FilterList, GenericFilter};

/// `custom_filters_xml`.
const CUSTOM_FILTERS_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<filters>
  <object type="Person">
    <filter name="Ancestors of" function="and">
      <rule class="IsAncestorOf" use_regex="False" use_case="False">
        <arg value="I0044"/>
        <arg value="1"/>
      </rule>
    </filter>
    <filter name="Family and their Spouses" function="or">
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="Ancestors of"/>
      </rule>
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="Siblings of Ancestors"/>
      </rule>
    </filter>
    <filter name="Siblings of Ancestors" function="and">
      <rule class="IsSiblingOfFilterMatch" use_regex="False" use_case="False">
        <arg value="Ancestors of"/>
      </rule>
    </filter>
    <filter name="Everyone" function="or">
      <rule class="Everyone" use_regex="False" use_case="False">
      </rule>
    </filter>
    <filter name="F1" function="or">
      <rule class="Everyone" use_regex="False" use_case="False">
      </rule>
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="F2"/>
      </rule>
    </filter>
    <filter name="F2" function="and">
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="F3"/>
      </rule>
    </filter>
    <filter name="F3" function="and">
      <rule class="IsAncestorOf" use_regex="False" use_case="False">
        <arg value="I0041"/>
        <arg value="0"/>
      </rule>
    </filter>
    <filter name="I0001 xor I0002" function="one">
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0001"/>
      </rule>
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0002"/>
      </rule>
    </filter>
    <filter name="I0001 or I0002" function="or">
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0001"/>
      </rule>
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0002"/>
      </rule>
    </filter>
    <filter name="I0001 and I0002" function="and">
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0001"/>
      </rule>
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0002"/>
      </rule>
    </filter>
    <filter name="I0001" function="or">
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0001"/>
      </rule>
    </filter>
    <filter name="I0002" function="or">
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0002"/>
      </rule>
    </filter>
    <filter name="not I0001" function="or" invert="1">
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0001"/>
      </rule>
    </filter>
    <filter name="not I0002" function="or" invert="1">
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I0002"/>
      </rule>
    </filter>
    <filter name="(not I0001) and (not I0002)" function="and">
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="not I0001"/>
      </rule>
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="not I0002"/>
      </rule>
    </filter>
    <filter name="(not I0001) or (not I0002)" function="or">
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="not I0001"/>
      </rule>
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="not I0002"/>
      </rule>
    </filter>

    <filter name="not ((not I0001) and (not I0002))" function="and" invert="1">
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="not I0001"/>
      </rule>
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="not I0002"/>
      </rule>
    </filter>

    <filter name="not (I0001 and I0002)" function="and" invert="1">
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="I0001"/>
      </rule>
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="I0002"/>
      </rule>
    </filter>
    <filter name="Empty Filter and" function="and">
    </filter>
    <filter name="Empty Filter and invert" function="and" invert="1">
    </filter>
    <filter name="Empty Filter or" function="or">
    </filter>
    <filter name="Empty Filter or invert" function="or" invert="1">
    </filter>
    <filter name="Empty Filter one" function="one">
    </filter>
    <filter name="Empty Filter one invert" function="one" invert="1">
    </filter>
    <filter name="Tag = ToDo" function="and">
      <rule class="HasTag" use_regex="False" use_case="False">
        <arg value="ToDo"/>
      </rule>
    </filter>
    <filter name="Tag = ToDo Invert" function="and" invert="1">
      <rule class="HasTag" use_regex="False" use_case="False">
        <arg value="ToDo"/>
      </rule>
    </filter>
    <filter name="Family Name" function="and">
      <rule class="HasNameOf" use_regex="False" use_case="False">
        <arg value=""/>
        <arg value=""/>
        <arg value=""/>
        <arg value=""/>
        <arg value=""/>
        <arg value=""/>
        <arg value=""/>
        <arg value="Garner"/>
        <arg value=""/>
        <arg value=""/>
        <arg value=""/>
      </rule>
    </filter>
    <filter name="NOT Family Name" function="and" invert="1">
      <rule class="MatchesFilter" use_regex="False" use_case="False">
        <arg value="Family Name"/>
      </rule>
    </filter>
    <filter name="Person I1041" function="and">
      <rule class="HasIdOf" use_regex="False" use_case="False">
        <arg value="I1041"/>
      </rule>
    </filter>
    <filter name="Parents of Person I1041" function="or">
      <rule class="IsParentOfFilterMatch" use_regex="False" use_case="False">
        <arg value="Person I1041"/>
      </rule>
    </filter>
    <filter name="not Parents of Person I1041" function="or" invert="1">
      <rule class="IsParentOfFilterMatch" use_regex="False" use_case="False">
        <arg value="Person I1041"/>
      </rule>
    </filter>
    <filter name="Home Person" function="and">
      <rule class="IsDefaultPerson" use_regex="False" use_case="False">
      </rule>
    </filter>
    <filter name="Person of Events of Home Person" function="and">
      <rule class="MatchesEventFilter" use_regex="False" use_case="False">
        <arg value="Events of Home Person"/>
      </rule>
    </filter>
    <filter name="Regex Test" function="and">
      <rule class="RegExpName" use_regex="True" use_case="False">
        <arg value="Edwards|Daniels"/>
      </rule>
    </filter>
  </object>
  <object type="Event">
    <filter name="Events of Home Person" function="and">
      <rule class="MatchesPersonFilter" use_regex="False" use_case="False">
        <arg value="Home Person"/>
        <arg value="0"/>
      </rule>
    </filter>
  </object>
</filters>
"#;

/// `setUpClass`: the custom filters of `custom_filters_xml`. The filters share their rules, whose preparation is counted, so the tests run one at a time, as Gramps runs them.
fn setup() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    static LIST: OnceLock<Arc<FilterList>> = OnceLock::new();
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let list = LIST.get_or_init(|| {
        let fl = FilterList::new("");
        fl.load_string(CUSTOM_FILTERS_XML).unwrap();
        Arc::new(fl)
    });
    filters::set_custom_filters(Some(list.clone()));
    guard
}

/// `self.filters[name]` and `self.event_filters[name]`.
fn filter(namespace: &str, name: &str) -> Arc<GenericFilter> {
    filters::custom_filters()
        .unwrap()
        .find(namespace, name)
        .unwrap()
}

/// `test_ancestors_of`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_ancestors_of() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Ancestors of");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 7);
}

/// `test_siblings_of_ancestors`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_siblings_of_ancestors() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Siblings of Ancestors");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 18);
}

/// `test_family_and_their_spouses`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_family_and_their_spouses() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Family and their Spouses");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 25);
}

/// `test_everyone`.
#[test]
fn test_everyone() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Everyone");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128);
}

/// `test_everyone_with_id_list`.
#[test]
fn test_everyone_with_id_list() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Everyone");
    let id_list = vec![db.get_default_handle().unwrap()];
    let results = filter.apply(db, Some(&id_list), false).unwrap();
    assert_eq!(results.len(), 1);
}

/// `test_everyone_with_id_list_tupleind_0`.
#[test]
fn test_everyone_with_id_list_tupleind_0() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Everyone");
    let default_person = db.get_default_person().unwrap().unwrap();
    let handle = default_person.handle.clone().unwrap();
    let id_list = vec![vec![handle, default_person.gramps_id.clone().unwrap()]];
    let results = filter.apply_tuples(db, &id_list, 0).unwrap();
    assert_eq!(results[0], id_list[0]);
    assert_eq!(results.len(), 1);
}

/// `test_everyone_with_id_list_tupleind_1`.
#[test]
fn test_everyone_with_id_list_tupleind_1() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Everyone");
    let default_person = db.get_default_person().unwrap().unwrap();
    let handle = default_person.handle.clone().unwrap();
    let id_list = vec![vec![default_person.gramps_id.clone().unwrap(), handle]];
    let results = filter.apply_tuples(db, &id_list, 1).unwrap();
    assert_eq!(results[0], id_list[0]);
    assert_eq!(results.len(), 1);
}

/// `test_everyone_with_id_list_tupleind_3`.
#[test]
fn test_everyone_with_id_list_tupleind_3() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Everyone");
    let default_person = db.get_default_person().unwrap().unwrap();
    let handle = default_person.handle.clone().unwrap();
    let id_list = vec![vec![default_person.gramps_id.clone().unwrap(), handle]];
    assert!(matches!(
        filter.apply_tuples(db, &id_list, 3),
        Err(Error::Raise("IndexError", _))
    ));
}

/// `test_everyone_with_id_list_empty`.
#[test]
fn test_everyone_with_id_list_empty() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Everyone");
    let id_list: Vec<String> = vec![];
    let results = filter.apply(db, Some(&id_list), false).unwrap();
    assert_eq!(results.len(), 0);
}

/// `test_f1`.
#[test]
fn test_f1() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "F1");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128);
}

/// `test_f2`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_f2() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "F2");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 16);
}

/// `test_f3`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_f3() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "F3");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 16);
}

/// `test_I0001xorI0002`.
#[test]
fn test_I0001xorI0002() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "I0001 xor I0002");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2);
}

/// `test_I0001orI0002`.
#[test]
fn test_I0001orI0002() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "I0001 or I0002");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2);
}

/// `test_I0001andI0002`.
#[test]
fn test_I0001andI0002() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "I0001 and I0002");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 0);
}

/// `test_EmptyFilter_and`.
#[test]
fn test_EmptyFilter_and() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Empty Filter and");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128);
}

/// `test_EmptyFilter_and_invert`.
#[test]
fn test_EmptyFilter_and_invert() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Empty Filter and invert");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 0);
}

/// `test_EmptyFilter_or`.
#[test]
fn test_EmptyFilter_or() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Empty Filter or");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 0);
}

/// `test_EmptyFilter_or_invert`.
#[test]
fn test_EmptyFilter_or_invert() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Empty Filter or invert");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128);
}

/// `test_EmptyFilter_one`.
#[test]
fn test_EmptyFilter_one() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Empty Filter one");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 0);
}

/// `test_EmptyFilter_one_invert`.
#[test]
fn test_EmptyFilter_one_invert() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Empty Filter one invert");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128);
}

/// `test_TagToDo`.
#[test]
fn test_TagToDo() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Tag = ToDo");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 1);
}

/// `test_TagToDo_invert`.
#[test]
fn test_TagToDo_invert() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Tag = ToDo Invert");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2127);
}

/// `test_family_name`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_family_name() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Family Name");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 71);
}

/// `test_not_family_name`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_not_family_name() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "NOT Family Name");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128 - 71);
}

/// `test_not_i0001_and_not_i0002`.
#[test]
fn test_not_i0001_and_not_i0002() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "(not I0001) and (not I0002)");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128 - 2);
}

/// `test_not_i0001_or_not_i0002`.
#[test]
fn test_not_i0001_or_not_i0002() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "(not I0001) or (not I0002)");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128);
}

/// `test_not_not_i0001_and_not_i0002`.
#[test]
fn test_not_not_i0001_and_not_i0002() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "not ((not I0001) and (not I0002))");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2);
}

/// `test_not_i0001_and_i0002`.
#[test]
fn test_not_i0001_and_i0002() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "not (I0001 and I0002)");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128);
}

/// `test_i0001`.
#[test]
fn test_i0001() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "I0001");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 1);
}

/// `test_not_i0001`.
#[test]
fn test_not_i0001() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "not I0001");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2127);
}

/// `test_i0002`.
#[test]
fn test_i0002() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "I0002");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 1);
}

/// `test_not_i0002`.
#[test]
fn test_not_i0002() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "not I0002");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2127);
}

/// `test_person_I1041`.
#[test]
fn test_person_I1041() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Person I1041");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 1);
}

/// `test_parents_of_person_I1041`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_parents_of_person_I1041() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Parents of Person I1041");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2);
}

/// `test_not_parents_of_person_I1041`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_not_parents_of_person_I1041() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "not Parents of Person I1041");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 2128 - 2);
}

/// `test_home_person`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_home_person() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Home Person");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0], "GNUJQCL9MD64AM56OH");
}

/// `test_events_of_home_person`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_events_of_home_person() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Event", "Events of Home Person");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 3);
}

/// `test_person_of_events_of_home_person`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_person_of_events_of_home_person() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Person of Events of Home Person");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0], "GNUJQCL9MD64AM56OH");
}

/// `test_regex_person_name`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_regex_person_name() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Regex Test");
    let results = filter.apply(db, None, false).unwrap();
    assert_eq!(results.len(), 3);
}

/// `test_regex_person_name_match`.
#[test]
#[ignore = "needs the person or event rules that are still to port"]
fn test_regex_person_name_match() {
    let _guard = setup();
    let db = shared_example_db();
    let filter = filter("Person", "Regex Test");
    assert!(filter.matches("W2DKQCV4H3EZUJ35DX", db).unwrap());
    assert!(filter.matches("XZLKQCRQA9EHPBNZPT", db).unwrap());
    assert!(!filter.matches("GNUJQCL9MD64AM56OH", db).unwrap());
    assert!(filter.matches("44WJQCLCQIPZUB0UH", db).unwrap());
}
