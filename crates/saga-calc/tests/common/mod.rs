//! The database of Gramps' rule, proxy and display tests: `data/tests/example.gramps` imported with `import_as_dict`, and the fixtures `port/tools/oracle/` records.

#![allow(dead_code)]

use std::path::Path;

use saga_db::generic::DbGeneric;
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::Value;

/// `import_as_dict(EXAMPLE, User())`.
pub(crate) fn example_db() -> DbGeneric {
    let example =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
    let mut db = DbGeneric::new();
    import_data(
        &mut db,
        &example.to_string_lossy(),
        &ImportOptions::default(),
    )
    .expect("import example.gramps");
    db
}

/// A fixture of `crates/saga-calc/tests/data/`.
pub(crate) fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    serde_json::from_str(&text).expect("fixture is JSON")
}

/// The example database, imported once per test thread: a `DbGeneric` is not `Sync` once its storage is a `Box<dyn Storage>` (stage 5), so it cannot be a shared static.
pub(crate) fn shared_example_db() -> &'static DbGeneric {
    thread_local! {
        static DB: &'static DbGeneric = Box::leak(Box::new(example_db()));
    }
    DB.with(|db| *db)
}

/// The arguments of a rule.
pub(crate) fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// A set of handles.
pub(crate) fn set(items: &[&str]) -> std::collections::BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// `filter_with_rule` of Gramps' rule tests: the handles a filter of the namespace with this one rule matches.
pub(crate) fn filter_with_rule(
    db: &DbGeneric,
    namespace: saga_calc::filters::Namespace,
    rule: std::sync::Arc<dyn saga_calc::filters::Rule>,
    tree: bool,
) -> std::collections::BTreeSet<String> {
    let mut filter = saga_calc::filters::GenericFilter::new(namespace);
    filter.add_rule(rule);
    filter
        .apply(db, None, tree)
        .expect("apply the filter")
        .into_iter()
        .collect()
}
