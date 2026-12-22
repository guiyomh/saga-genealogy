//! The sorted handle lists of gramps/plugins/db/dbapi/dbapi.py (`get_*_handles(sort_handles=True)`) and of gramps/gen/proxy/proxybase.py against Gramps, and the place tree iteration (`_iter_raw_place_tree_data`), on what `port/tools/oracle/dbsort_fixture.py` recorded on example.gramps with PyICU.

mod common;

use std::collections::BTreeMap;

use saga_calc::ReadDb;
use saga_calc::grampslocale::GrampsLocale;
use saga_calc::proxy::LivingProxyDb;
use saga_db::dbconst::ObjKey;
use serde_json::{Value, json};

const SORTED: [(&str, ObjKey); 7] = [
    ("person", ObjKey::Person),
    ("family", ObjKey::Family),
    ("citation", ObjKey::Citation),
    ("source", ObjKey::Source),
    ("place", ObjKey::Place),
    ("media", ObjKey::Media),
    ("tag", ObjKey::Tag),
];

/// Where two orders first differ.
fn check(name: &str, want: &Value, got: &[String]) {
    let got = json!(got);
    if *want != got {
        let (w, g) = (want.as_array().unwrap(), got.as_array().unwrap());
        let at = w
            .iter()
            .zip(g)
            .position(|(a, b)| a != b)
            .unwrap_or(w.len().min(g.len()));
        panic!(
            "{name}: orders differ at {at} (lengths {} and {}): gramps {:?}, saga {:?}",
            w.len(),
            g.len(),
            &w[at..(at + 5).min(w.len())],
            &g[at..(at + 5).min(g.len())]
        );
    }
}

#[test]
fn sorted_handles_match_gramps() {
    let record = common::fixture("dbsort_oracle.json");
    let db = common::shared_example_db();
    // The oracle runs Gramps with LANG=C.
    let locale = GrampsLocale::from_vars(&BTreeMap::from([("LANG".to_owned(), "C".to_owned())]));
    for (name, key) in SORTED {
        check(
            name,
            &record["base"][name],
            &ReadDb::get_handles_sorted(db, key, &locale),
        );
    }
    // The same lists over SQLite, whose rows are read in rowid order.
    let mut sqlite = saga_db::DbGeneric::with_storage(Box::new(
        saga_db::sqlite::SqliteStorage::in_memory().expect("SQLite in memory"),
    ));
    let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/data/tests/example.gramps");
    saga_xml::importxml::import_data(
        &mut sqlite,
        &example.to_string_lossy(),
        &saga_xml::importxml::ImportOptions::default(),
    )
    .expect("import example.gramps");
    for (name, base) in [("memory", db), ("sqlite", &sqlite)] {
        let tree: Vec<String> = base.iter_raw_place_tree_data().map(|(h, _)| h).collect();
        check(&format!("{name} place tree"), &record["place_tree"], &tree);
    }
    for (name, key) in SORTED {
        check(
            &format!("sqlite {name}"),
            &record["base"][name],
            &ReadDb::get_handles_sorted(&sqlite, key, &locale),
        );
    }
    let proxy = LivingProxyDb::new(db, LivingProxyDb::MODE_EXCLUDE_ALL, Some(2006), 10, None);
    for (name, key) in SORTED {
        check(
            &format!("proxy {name}"),
            &record["proxy"][name],
            &proxy.get_handles_sorted(key, &locale),
        );
    }
}
