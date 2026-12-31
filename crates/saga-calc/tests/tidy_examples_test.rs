//! What tidying the places and the sources does: the examples of `docs/specs/examples/tidy-places.toml` and `tidy-sources.toml`, which the user reads. The specification is `docs/specs/rangement.md`.
//!
//! No network: a gazetteer invented in the file takes the place of Wikidata, and the links are only read.

use std::collections::{BTreeMap, BTreeSet};

use saga_calc::tool::normalizeplaces::{
    self, Options, Parsed, build_plan, collect, key, resolve, split_title,
};
use saga_calc::tool::normalizesources::{
    self, LinkSource, Wording, find_urls, link_note, link_source,
};
use saga_calc::tool::wikidata::{Claim, Entity, LookupError, LookupStatus, PlaceLookup, Rank};
use saga_db::DbGeneric;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::src::Source;
use toml::{Table, Value};

const PLACES: &str = include_str!("../../../docs/specs/examples/tidy-places.toml");
const SOURCES: &str = include_str!("../../../docs/specs/examples/tidy-sources.toml");

fn tables(table: &Table, key: &str) -> Vec<Table> {
    let list = table[key].as_array().expect("a list");
    assert!(!list.is_empty(), "{key} is empty");
    let table = |value: &Value| value.as_table().expect("a table").clone();
    list.iter().map(table).collect()
}

/// The texts of a list, empty when the key is absent.
fn texts<'a>(table: &'a Table, key: &str) -> Vec<&'a str> {
    let list = table.get(key).map(|v| v.as_array().expect("a list"));
    let text = |v: &'a Value| v.as_str().expect("a text");
    list.into_iter().flatten().map(text).collect()
}

fn text<'a>(table: &'a Table, key: &str) -> &'a str {
    let text = |v: &'a Value| v.as_str().expect("a text");
    table.get(key).map(text).unwrap_or_default()
}

fn known_keys(table: &Table, keys: &[&str]) {
    for key in table.keys() {
        assert!(keys.contains(&key.as_str()), "unknown key {key}: {table}");
    }
}

#[test]
fn a_title_is_read_as_expected() {
    let file: Table = PLACES.parse().expect("the examples are TOML");
    known_keys(&file, &["known", "title", "tree"]);
    for rule in tables(&file, "title") {
        for example in tables(&rule, "examples") {
            known_keys(
                &example,
                &["typed", "localities", "commune", "codes", "around"],
            );
            let list = |key| {
                texts(&example, key)
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            };
            let expected = Parsed {
                localities: list("localities"),
                commune: text(&example, "commune").to_owned(),
                codes: list("codes"),
                context: list("around"),
            };
            let found = split_title(text(&example, "typed"));
            assert_eq!(found, Some(expected), "{}", rule["name"]);
        }
    }
}

/// The places that the file says are known, in the place of Wikidata.
struct Gazetteer(BTreeMap<String, Entity>);

impl Gazetteer {
    fn new(known: &[Table]) -> Self {
        let mut places: BTreeMap<String, Entity> = BTreeMap::new();
        for (number, about) in (1..).zip(known) {
            known_keys(about, &["name", "kind", "inside", "insee", "postal"]);
            let claim = |item: &str| Claim {
                item: item.to_owned(),
                rank: Rank::Normal,
                start: None,
                end: None,
            };
            let class = match text(about, "kind") {
                "country" => "Q6256",
                "region" => "Q36784",
                "department" => "Q6465",
                "commune" => "Q484170",
                other => panic!("unknown kind {other}"),
            };
            let mut place = Entity {
                id: format!("Q{number}"),
                instance_of: vec![claim(class)],
                ..Entity::default()
            };
            let name = text(about, "name").to_owned();
            place.labels.insert("fr".to_owned(), name);
            let around = text(about, "inside");
            if !around.is_empty() {
                let around = places.values().find(|p| p.labels["fr"] == around);
                place.located_in = vec![claim(&around.expect("a place already known").id)];
            }
            for (key, property) in [("insee", "P374"), ("postal", "P281")] {
                let code = text(about, key);
                if !code.is_empty() {
                    place
                        .codes
                        .insert(property.to_owned(), vec![code.to_owned()]);
                }
            }
            places.insert(place.id.clone(), place);
        }
        Gazetteer(places)
    }

    fn matching(&self, fits: impl Fn(&Entity) -> bool) -> Vec<String> {
        let fitting = self.0.values().filter(|place| fits(place));
        fitting.map(|place| place.id.clone()).collect()
    }
}

impl PlaceLookup for Gazetteer {
    fn by_code(&mut self, property: &str, code: &str) -> Result<Vec<String>, LookupError> {
        Ok(self.matching(|p| p.codes.get(property).is_some_and(|c| c[0] == code)))
    }
    fn by_name(&mut self, name: &str, _language: &str) -> Result<Vec<String>, LookupError> {
        Ok(self.matching(|p| key(&p.labels["fr"]) == key(name)))
    }
    fn entities(&mut self, ids: &[String]) -> Result<Vec<Entity>, LookupError> {
        Ok(ids
            .iter()
            .filter_map(|id| self.0.get(id).cloned())
            .collect())
    }
}

/// A place and those that enclose it: "Le Moulin < Villeneuve < Dept X".
fn path(db: &DbGeneric, handle: &str) -> String {
    let mut names = Vec::new();
    let mut next = Some(handle.to_owned());
    while let Some(place) = next.and_then(|h| db.get_place_from_handle(&h).ok()) {
        names.push(place.name.value.clone());
        next = place.placeref_list.first().and_then(|r| r.r#ref.clone());
    }
    names.join(" < ")
}

#[test]
fn the_places_are_tidied_as_expected() {
    let file: Table = PLACES.parse().expect("the examples are TOML");
    known_keys(&file, &["known", "title", "tree"]);
    let mut gazetteer = Gazetteer::new(&tables(&file, "known"));
    for example in tables(&file, "tree") {
        known_keys(&example, &["name", "before", "after", "left", "doubtful"]);
        let name = text(&example, "name");
        let mut db = DbGeneric::new();
        let mut trans = db.transaction_begin("", true);
        let mut events = Vec::new();
        for title in texts(&example, "before") {
            let mut place = Place {
                name: PlaceName {
                    value: title.to_owned(),
                    ..PlaceName::new()
                },
                ..Place::new()
            };
            let mut event = Event::new();
            event.place = db.add_place(&mut place, &mut trans, true).unwrap();
            events.push(db.add_event(&mut event, &mut trans, true).unwrap());
        }
        db.transaction_commit(&mut trans).unwrap();
        let collected = collect(&db).unwrap();
        let found = resolve(
            &collected.candidates,
            &mut gazetteer,
            &LookupStatus::default(),
        )
        .unwrap();
        let plan = build_plan(&collected, &found, &Options::default());
        let mut doubtful = Vec::new();
        for original in plan.nodes.iter().flat_map(|node| &node.originals) {
            if original.doubtful {
                doubtful.push(original.original.text.as_str());
            }
        }
        doubtful.sort_unstable();
        let left = plan.left_alone.iter().map(|l| l.original.text.as_str());
        assert_eq!(doubtful, texts(&example, "doubtful"), "{name}: doubtful");
        assert_eq!(left.collect::<Vec<_>>(), texts(&example, "left"), "{name}");

        // As the screen does: what is doubtful starts unticked.
        let ticked = plan.without(&plan.doubtful());
        normalizeplaces::apply(&mut db, &ticked, "tidy").unwrap();
        let events = events.iter().map(|h| db.get_event_from_handle(h).unwrap());
        let after: Vec<String> = events.map(|event| path(&db, &event.place)).collect();
        assert_eq!(after, texts(&example, "after"), "{name}");
        // The places that the events use, and those that enclose them: no other is left behind.
        let used: BTreeSet<&str> = after
            .iter()
            .flat_map(|path| {
                path.match_indices(" < ")
                    .map(|(at, _)| &path[at + 3..])
                    .chain([path.as_str()])
            })
            .collect();
        assert_eq!(db.get_number_of_places(), used.len(), "{name}: places");
    }
}

#[test]
fn a_link_is_read_as_expected() {
    let file: Table = SOURCES.parse().expect("the examples are TOML");
    known_keys(&file, &["link", "tree"]);
    for rule in tables(&file, "link") {
        for example in tables(&rule, "examples") {
            known_keys(&example, &["url", "site", "register", "page"]);
            let url = text(&example, "url");
            let expected = LinkSource {
                site: text(&example, "site").to_owned(),
                register: Some(text(&example, "register").to_owned()).filter(|r| !r.is_empty()),
                page: text(&example, "page").to_owned(),
            };
            let found = link_source(url, &Wording::default());
            assert_eq!(found, Some(expected), "{url}");
        }
    }
}

/// "Geneanet > Geneanet, tree of someuser > jean martin": where a citation leads, without what is not known.
fn cited(db: &DbGeneric, citation: &Citation) -> String {
    let source = db.get_source_from_handle(citation.source_handle.as_ref().unwrap());
    let source = source.unwrap();
    let site = source.reporef_list.first().map(|reference| {
        let site = db.get_repository_from_handle(reference.r#ref.as_ref().unwrap());
        site.unwrap().name
    });
    [
        site.unwrap_or_default(),
        source.title,
        citation.page.clone(),
    ]
    .into_iter()
    .filter(|text| !text.is_empty())
    .collect::<Vec<_>>()
    .join(" > ")
}

#[test]
fn the_sources_are_tidied_as_expected() {
    let file: Table = SOURCES.parse().expect("the examples are TOML");
    known_keys(&file, &["link", "tree"]);
    for example in tables(&file, "tree") {
        known_keys(&example, &["name", "before", "after"]);
        let name = text(&example, "name");
        let mut db = DbGeneric::new();
        let mut trans = db.transaction_begin("", true);
        let mut sources: BTreeMap<String, String> = BTreeMap::new();
        let mut events = Vec::new();
        for about in tables(&example, "before") {
            known_keys(&about, &["source", "page", "link"]);
            let title = text(&about, "source");
            if !sources.contains_key(title) {
                let mut source = Source::new();
                source.title = title.to_owned();
                let source = db.add_source(&mut source, &mut trans, true).unwrap();
                sources.insert(title.to_owned(), source);
            }
            let mut citation = Citation::new();
            citation.source_handle = sources.get(title).cloned();
            citation.page = text(&about, "page").to_owned();
            let link = text(&about, "link");
            if !link.is_empty() {
                let note = db.add_note(&mut link_note(link, link), &mut trans, true);
                citation.note_list.push(note.unwrap());
            }
            let mut event = Event::new();
            let citation = db.add_citation(&mut citation, &mut trans, true);
            event.citation_list.push(citation.unwrap());
            events.push(db.add_event(&mut event, &mut trans, true).unwrap());
        }
        db.transaction_commit(&mut trans).unwrap();

        let plan = normalizesources::build_plan(&db, Wording::default()).unwrap();
        normalizesources::apply(&mut db, &plan, "tidy").unwrap();
        let mut after = Vec::new();
        let mut kept = String::new();
        // Two citations of a register lead to one source, not to two of the same title.
        let mut registers: BTreeMap<String, String> = BTreeMap::new();
        for event in &events {
            for citation in db.get_event_from_handle(event).unwrap().citation_list {
                let citation = db.get_citation_from_handle(&citation).unwrap();
                let source = citation.source_handle.clone().unwrap();
                let title = db.get_source_from_handle(&source).unwrap().title;
                let known = registers.entry(title).or_insert(source.clone());
                assert_eq!(*known, source, "{name}");
                after.push(cited(&db, &citation));
                kept.push_str(after.last().unwrap());
                for note in &citation.note_list {
                    kept.push_str(&db.get_note_from_handle(note).unwrap().get());
                }
            }
        }
        assert_eq!(after, texts(&example, "after"), "{name}");
        // No link is lost: each is in a note, or still the title of its source.
        for about in tables(&example, "before") {
            for text in [text(&about, "source"), text(&about, "link")] {
                for (start, end) in find_urls(text) {
                    assert!(kept.contains(&text[start..end]), "{name}: {text}");
                }
            }
        }
    }
}
