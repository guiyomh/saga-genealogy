//! gramps/gen/sort.py against Gramps, on what `port/tools/oracle/sort_fixture.py` recorded on example.gramps: the order each key gives.

mod common;

use std::collections::BTreeMap;

use saga_calc::grampslocale::GrampsLocale;
use saga_calc::sort::Sort;
use serde_json::{Value, json};

/// Sort the handles by a key, stably, as Python's `sorted(handles, key=...)`.
fn sorted<K: Ord>(handles: &[String], key: impl Fn(&str) -> K) -> Value {
    let mut keyed: Vec<(K, &String)> = handles.iter().map(|h| (key(h), h)).collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    json!(keyed.into_iter().map(|(_, h)| h).collect::<Vec<_>>())
}

/// Where two orders first differ.
fn check(name: &str, want: &Value, got: &Value) {
    if want != got {
        let (w, g) = (want.as_array().unwrap(), got.as_array().unwrap());
        let at = w
            .iter()
            .zip(g)
            .position(|(a, b)| a != b)
            .unwrap_or(w.len().min(g.len()));
        panic!(
            "{name}: orders differ at {at}: gramps {:?}, saga {:?}",
            &w[at..(at + 5).min(w.len())],
            &g[at..(at + 5).min(g.len())]
        );
    }
}

#[test]
fn sort_keys_match_gramps() {
    let record = common::fixture("sort_oracle.json");
    let db = common::example_db();
    // The oracle runs Gramps with LANG=C.
    let locale = GrampsLocale::from_vars(&BTreeMap::from([("LANG".to_owned(), "C".to_owned())]));
    let sort = Sort::with_locale(&db, &locale);
    let people = db.get_person_handles();
    let events = db.get_event_handles();
    let places = db.get_place_handles();
    let media = db.get_media_handles();

    check(
        "by_last_name_key",
        &record["by_last_name_key"],
        &sorted(&people, |h| sort.by_last_name_key(h).unwrap()),
    );
    check(
        "by_sorted_name_key",
        &record["by_sorted_name_key"],
        &sorted(&people, |h| sort.by_sorted_name_key(h).unwrap()),
    );
    check(
        "by_birthdate_key",
        &record["by_birthdate_key"],
        &sorted(&people, |h| sort.by_birthdate_key(h).unwrap()),
    );
    let prefixes: BTreeMap<&String, String> = people
        .iter()
        .map(|h| (h, sort.by_birthdate_key(h).unwrap()[..8].to_owned()))
        .collect();
    assert_eq!(json!(prefixes), record["birthdate_prefix"]);
    let dates: BTreeMap<&String, i64> = events
        .iter()
        .map(|h| (h, sort.by_date_key(h).unwrap()))
        .collect();
    assert_eq!(json!(dates), record["by_date_key"]);
    check(
        "by_date_order",
        &record["by_date_order"],
        &sorted(&events, |h| sort.by_date_key(h).unwrap()),
    );
    check(
        "by_event_place_key",
        &record["by_event_place_key"],
        &sorted(&events, |h| sort.by_event_place_key(h).unwrap()),
    );
    check(
        "by_event_description_key",
        &record["by_event_description_key"],
        &sorted(&events, |h| sort.by_event_description_key(h).unwrap()),
    );
    check(
        "by_event_id_key",
        &record["by_event_id_key"],
        &sorted(&events, |h| sort.by_event_id_key(h).unwrap()),
    );
    check(
        "by_event_type_key",
        &record["by_event_type_key"],
        &sorted(&events, |h| sort.by_event_type_key(h).unwrap()),
    );
    check(
        "by_place_title_key",
        &record["by_place_title_key"],
        &sorted(&places, |h| sort.by_place_title_key(h).unwrap()),
    );
    check(
        "by_media_title_key",
        &record["by_media_title_key"],
        &sorted(&media, |h| sort.by_media_title_key(h).unwrap()),
    );

    // An empty handle: Gramps' 0 (False for media) is `None`, the date key 0.
    assert_eq!(
        sort.by_date_key("").unwrap(),
        record["empty"][0].as_i64().unwrap()
    );
    assert!(sort.by_place_title_key("").unwrap().is_none());
    assert!(sort.by_event_place_key("").unwrap().is_none());
    assert!(sort.by_event_description_key("").unwrap().is_none());
    assert!(sort.by_event_id_key("").unwrap().is_none());
    assert!(sort.by_event_type_key("").unwrap().is_none());
    assert!(sort.by_media_title_key("").unwrap().is_none());
}
