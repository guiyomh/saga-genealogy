//! The parts of the filter framework Gramps does not test: a custom filter that matches itself, parameter filters and deferred filters.

mod common;

use std::sync::{Arc, Mutex};

use common::{args, shared_example_db};
use saga_calc::filters::rules::person;
use saga_calc::filters::{self, Error, FilterList, GenericFilter, Namespace, ParamFilter};

/// The tests that set the custom filters of the process run one at a time.
static LOCK: Mutex<()> = Mutex::new(());

const LOOP_XML: &str = r#"<filters>
  <object type="Person">
    <filter name="self">
      <rule class="MatchesFilter"><arg value="self"/></rule>
    </filter>
    <filter name="a">
      <rule class="MatchesFilter"><arg value="b"/></rule>
    </filter>
    <filter name="b">
      <rule class="MatchesFilter"><arg value="a"/></rule>
    </filter>
  </object>
</filters>"#;

/// Gramps recurses until Python's recursion limit; Saga raises the `FilterError` of a loop.
#[test]
fn a_filter_that_matches_itself_is_a_loop() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let fl = Arc::new(FilterList::new(""));
    fl.load_string(LOOP_XML).unwrap();
    filters::set_custom_filters(Some(fl.clone()));
    for name in ["self", "a"] {
        let filter = fl.find("Person", name).unwrap();
        match filter.apply(shared_example_db(), None, false) {
            Err(Error::Filter(err)) => {
                assert_eq!(err.value, "The filter definition contains a loop.")
            }
            other => panic!("{name}: {other:?}"),
        }
    }
    filters::set_custom_filters(None);
}

/// `ParamFilter.apply` puts the parameter in the first argument of each rule.
#[test]
fn a_parameter_filter_sets_the_first_argument() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let db = shared_example_db();
    let mut source = GenericFilter::new(Namespace::Person);
    let rule = person::HAS_ID_OF.new_rule(args(&["I0000"]), false, false);
    source.add_rule(rule.clone());
    let mut filter = ParamFilter::new(Some(&source));
    filter.set_parameter("I0001");
    let expected = db
        .get_person_from_gramps_id("I0001")
        .unwrap()
        .unwrap()
        .handle
        .unwrap();
    assert_eq!(filter.apply(db, None).unwrap(), vec![expected]);
    assert_eq!(rule.list(), args(&["I0001"]));
    assert_eq!(rule.nrprepare(), 0);

    rule.requestprepare(db).unwrap();
    assert!(matches!(filter.apply(db, None), Err(Error::Filter(_))));
    rule.requestreset();
}

/// `DeferredFilter.get_name` formats its message with its name.
#[test]
fn a_deferred_filter_formats_its_name() {
    let filter = GenericFilter::deferred(Namespace::Person, "Descendants of %s", "Smith, John");
    assert_eq!(filter.get_name(), "Descendants of Smith, John");
    let filter = GenericFilter::deferred(Namespace::Family, "Everyone", "");
    assert_eq!(filter.get_name(), "Everyone");
}
