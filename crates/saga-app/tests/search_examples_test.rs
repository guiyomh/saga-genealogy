//! What a search finds: the examples of `docs/specs/examples/search.toml`, which the user reads. The specification is `docs/specs/rechercher.md`.

#[path = "../../saga-usecases/tests/common/invented.rs"]
#[allow(dead_code)]
mod invented;

use invented::{label, tables, texts, tree};
use saga_app::search::model::{Kind, RuleKind, SearchIndex, SearchRule, apply_rules};
use saga_app::session;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/search.toml");

/// The examples, and the tree they search.
fn examples() -> (Table, DbGeneric) {
    saga_app::i18n::init_language("en_US");
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 3, "person, search and list");
    let db = tree(&tables(&file, "person"));
    (file, db)
}

fn known(example: &Table, keys: &[&str]) {
    for key in example.keys() {
        assert!(keys.contains(&key.as_str()), "unknown key {key}");
    }
}

fn key(kind: Kind) -> ObjKey {
    match kind {
        Kind::Person => ObjKey::Person,
        Kind::Family => ObjKey::Family,
        Kind::Event => ObjKey::Event,
        Kind::Place => ObjKey::Place,
        Kind::Source => ObjKey::Source,
        Kind::Note => ObjKey::Note,
    }
}

/// The rules of an example, as the screen writes them: `["Date between", "1870", "1879"]`.
fn rules(example: &Table) -> Vec<SearchRule> {
    let list = example.get("rules").and_then(Value::as_array);
    let rule = |rule: &Value| {
        let words: Vec<&str> = rule
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let mut kinds = RuleKind::ALL.into_iter();
        let kind = kinds.find(|kind| kind.label() == words[0]);
        let kind = kind.unwrap_or_else(|| panic!("no rule {}", words[0]));
        SearchRule::new(kind, words[1], words.get(2).unwrap_or(&""))
    };
    list.into_iter().flatten().map(rule).collect()
}

/// What differs from the example, with what Saga finds written as the example writes it.
fn differs(example: &Table, found: &[String]) -> Option<String> {
    let found: Vec<&str> = found.iter().map(String::as_str).collect();
    assert!(example.contains_key("finds"), "{}", example["name"]);
    (texts(example, "finds") != found).then(|| format!("{}\nfinds = {found:?}", example["name"]))
}

#[test]
fn each_search_finds_what_is_expected() {
    let (file, db) = examples();
    let index = SearchIndex::build(&db);
    let mut wrong = Vec::new();
    for example in tables(&file, "search") {
        known(&example, &["name", "text", "sounds_like", "rules", "finds"]);
        let text = texts(&example, "text").first().copied().unwrap_or_default();
        let sounds_like = example.get("sounds_like") == Some(&Value::Boolean(true));
        let rules = rules(&example);
        assert!(
            rules.iter().all(SearchRule::is_complete),
            "{}",
            example["name"]
        );
        let people = (!rules.is_empty()).then(|| apply_rules(&db, &rules).unwrap());
        let results = index.search_with(text, &Kind::ALL, sounds_like, usize::MAX, people.as_ref());
        let mut found = Vec::new();
        for group in &results.groups {
            let hits = group.hits.iter().map(|hit| {
                let entry = &index.entries[hit.entry];
                let label = label(&db, key(entry.kind), &entry.handle);
                match hit.why.as_str() {
                    "" => label,
                    why => format!("{label} [{}]", why.replace('\u{a0}', " ")),
                }
            });
            // The order in a group is that of the tree.
            let mut hits: Vec<String> = hits.collect();
            hits.sort();
            found.extend(hits);
        }
        wrong.extend(differs(&example, &found));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_list_of_the_people_keeps_what_is_expected() {
    let (file, db) = examples();
    let people = session::person_list(&db);
    let mut wrong = Vec::new();
    for example in tables(&file, "list") {
        known(&example, &["name", "text", "finds"]);
        let kept = people
            .iter()
            .filter(|row| row.matches(texts(&example, "text")[0]));
        let found: Vec<String> = kept.map(|row| row.label.clone()).collect();
        wrong.extend(differs(&example, &found));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
