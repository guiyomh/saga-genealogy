//! The living and cache proxies against Gramps: `port/tools/oracle/proxy_living_fixture.py` builds `LivingProxyDb` in every mode, and a `CacheProxyDb` over one, on the example database, with the fixtures' clock.

mod common;

use std::collections::BTreeMap;

use common::{fixture, shared_example_db};
use saga_calc::ReadDb;
use saga_calc::proxy::{CacheProxyDb, LivingProxyDb};
use saga_model::baseobj::BaseObject;
use serde_json::{Value, json};

/// `gramps_cli.FIXED_TIME`: 2026-04-09, Gramps' `Today()` in the oracle.
const FIXED_TIME: f64 = 1775692800.0;

/// The first and last `SHOWN` of a list, as the fixture records them.
const SHOWN: usize = 4;

fn data<T: BaseObject>(obj: Result<T, saga_db::DbError>) -> Value {
    obj.map_or(Value::Null, |obj| obj.serialize())
}

fn data_opt<T: BaseObject>(obj: Option<T>) -> Value {
    obj.map_or(Value::Null, |obj| obj.serialize())
}

fn sorted(mut handles: Vec<String>) -> Vec<String> {
    handles.sort();
    handles
}

/// `describe` of the fixture.
fn describe(db: &dyn ReadDb, proxy: &dyn ReadDb, expected: &Value) -> Value {
    let mut changed_people = Vec::new();
    for handle in sorted(db.get_person_handles()) {
        let base = db.get_person_from_handle(&handle).unwrap().serialize();
        match proxy.get_person_from_handle(&handle) {
            Ok(obj) if obj.serialize() == base => {}
            _ => changed_people.push(handle),
        }
    }
    let mut changed_families = Vec::new();
    for handle in sorted(db.get_family_handles()) {
        let base = db.get_family_from_handle(&handle).unwrap().serialize();
        match proxy.get_family_from_handle(&handle) {
            Ok(obj) if obj.serialize() == base => {}
            _ => changed_families.push(handle),
        }
    }
    let ends = |list: &[String]| -> Vec<String> {
        let mut out: Vec<String> = list.iter().take(SHOWN).cloned().collect();
        out.extend(list.iter().skip(list.len().saturating_sub(SHOWN)).cloned());
        out
    };
    let people_data: BTreeMap<String, Value> = ends(&changed_people)
        .into_iter()
        .map(|h| {
            let d = data(proxy.get_person_from_handle(&h));
            (h, d)
        })
        .collect();
    let family_data: BTreeMap<String, Value> = ends(&changed_families)
        .into_iter()
        .map(|h| {
            let d = data(proxy.get_family_from_handle(&h));
            (h, d)
        })
        .collect();
    let has_person: BTreeMap<String, bool> = changed_people
        .iter()
        .take(SHOWN)
        .map(|h| (h.clone(), proxy.has_person_handle(h)))
        .collect();
    let backlinks: BTreeMap<String, Value> = expected["backlinks"]
        .as_object()
        .unwrap()
        .keys()
        .map(|h| {
            let mut links: Vec<Vec<String>> = proxy
                .find_backlink_handles(h, None)
                .into_iter()
                .map(|(c, h)| vec![c, h])
                .collect();
            links.sort();
            (h.clone(), json!(links))
        })
        .collect();
    let by_gramps_id: BTreeMap<String, Value> = expected["by_gramps_id"]
        .as_object()
        .unwrap()
        .keys()
        .map(|i| {
            (
                i.clone(),
                data_opt(proxy.get_person_from_gramps_id(i).unwrap()),
            )
        })
        .collect();
    let family_by_gramps_id: BTreeMap<String, Value> = expected["family_by_gramps_id"]
        .as_object()
        .unwrap()
        .keys()
        .map(|i| {
            (
                i.clone(),
                data_opt(proxy.get_family_from_gramps_id(i).unwrap()),
            )
        })
        .collect();
    let iter_people: Vec<String> = sorted(
        proxy
            .iter_people()
            .map(|p| p.unwrap().handle.unwrap())
            .collect(),
    );
    json!({
        "number_of_people": proxy.get_number_of_people(),
        "people": sorted(proxy.get_person_handles()),
        "iter_people": iter_people,
        "number_of_families": proxy.get_number_of_families(),
        "changed_people": changed_people,
        "changed_families": changed_families,
        "people_data": people_data,
        "family_data": family_data,
        "has_person": has_person,
        "backlinks": backlinks,
        "default_handle": proxy.get_default_handle(),
        "default_person": data_opt(proxy.get_default_person().unwrap()),
        "by_gramps_id": by_gramps_id,
        "family_by_gramps_id": family_by_gramps_id,
    })
}

#[test]
fn living_proxy_matches_gramps() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let expected = fixture("proxy_living_oracle.json");
    let db = shared_example_db();
    for case in expected["modes"].as_array().unwrap() {
        let mode = case["mode"].as_i64().unwrap();
        let years = case["years_after_death"].as_i64().unwrap();
        let proxy = LivingProxyDb::new(db, mode, Some(2006), years, None);
        let got = describe(db, &proxy, &case["result"]);
        for (key, value) in case["result"].as_object().unwrap() {
            assert_eq!(&got[key], value, "mode {mode}, years {years}: {key}");
        }
    }
    saga_db::clock::set_fixed(None);
}

#[test]
fn cache_proxy_matches_gramps() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let expected = &fixture("proxy_living_oracle.json")["cache"];
    let db = shared_example_db();
    let living = LivingProxyDb::new(
        db,
        LivingProxyDb::MODE_INCLUDE_LAST_NAME_ONLY,
        Some(2006),
        10,
        None,
    );
    let cache = CacheProxyDb::new(&living);
    assert_eq!(
        json!(cache.get_number_of_people()),
        expected["number_of_people"]
    );
    for (handle, value) in expected["people"].as_object().unwrap() {
        let twice = json!([
            data(cache.get_person_from_handle(handle)),
            data(cache.get_person_from_handle(handle)),
        ]);
        assert_eq!(&twice, value, "{handle}");
    }
    for (handle, value) in expected["families"].as_object().unwrap() {
        assert_eq!(
            &data(cache.get_family_from_handle(handle)),
            value,
            "{handle}"
        );
    }
    assert_eq!(json!(cache.cached()), expected["cached"]);
    cache.clear_cache(None);
    assert_eq!(cache.cached(), 0);
    saga_db::clock::set_fixed(None);
}
