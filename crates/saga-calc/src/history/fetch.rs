//! Asking Wikidata for the history of the areas the tables do not have yet, one area after the other, through a port: `saga_net::history` answers it with the network, the tests with answers written by hand.
//!
//! An area is asked once and its answer kept, even when it is empty; an answer is asked again after six months ([`super::store::MAX_AGE`]) or when the user asks. Wikidata never learns who lived there: a question holds the item of a place and nothing else.

use std::collections::BTreeSet;

use serde_json::Value;

use super::places::AreaRef;
use super::store::{Store, StoreError};
use super::wikidata::{
    COUNTRY_CLASSES, classes_query, country_query, pandemics_query, parse_classes, parse_events,
    region_query, wars_query,
};
use super::{AreaKind, Category, HistoryEvent};
use crate::tool::normalizeplaces::{Level, SEARCH_LANGUAGES, level};
use crate::tool::wikidata::{Entity, LookupError, LookupStatus};

/// Why Wikidata gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceError {
    /// The question was too heavy for the service, which cut it: this area has no answer, the next one may.
    TooHeavy(String),
    /// Wikidata cannot be reached or asks to slow down: nothing more is asked.
    Stopped(LookupError),
}

/// What [`fetch`] asks of Wikidata.
pub trait HistorySource {
    /// Where to say what it does: the requests, the one under way, the pauses.
    fn watch(&mut self, _status: LookupStatus) {}
    /// The answer of the query service to a question, as JSON.
    fn sparql(&mut self, query: &str) -> Result<Value, SourceError>;
    /// The items whose label or alias may be `name`, searched in `language`.
    fn by_name(&mut self, name: &str, language: &str) -> Result<Vec<String>, SourceError>;
    /// The items of these ids that exist.
    fn entities(&mut self, ids: &[String]) -> Result<Vec<Entity>, SourceError>;
}

/// What a run did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// The areas asked with success, and the events they have in all.
    pub asked: usize,
    pub events: usize,
    /// The areas the tables already had.
    pub known: usize,
    /// The areas whose question was too heavy, with what the service said.
    pub failed: Vec<(String, String)>,
    /// The names that are no country on Wikidata.
    pub unknown: Vec<String>,
    /// Why the run ended before its last area.
    pub stopped: Option<LookupError>,
}

/// The most classes in one question.
const CLASSES_AT_ONCE: usize = 150;

fn events_of(
    store: &mut Store,
    source: &mut dyn HistorySource,
    kind: AreaKind,
    id: &str,
) -> Result<Result<Vec<HistoryEvent>, SourceError>, StoreError> {
    let ask = |source: &mut dyn HistorySource, query: String, category| {
        source
            .sparql(&query)
            .map(|answer| parse_events(&answer, category))
    };
    let found = match kind {
        AreaKind::World => ask(source, pandemics_query(), Category::Pandemic),
        AreaKind::Country => ask(source, wars_query(id), Category::War).and_then(|mut wars| {
            // What is a war and a revolution stays a war, with its battles.
            let mut ids: BTreeSet<String> = wars.iter().map(|f| f.event.id.clone()).collect();
            for (class, category) in COUNTRY_CLASSES {
                let others = ask(source, country_query(id, class), category)?;
                wars.extend(
                    others
                        .into_iter()
                        .filter(|f| ids.insert(f.event.id.clone())),
                );
            }
            Ok(wars)
        }),
        AreaKind::Region => ask(source, region_query(id), Category::Local),
    };
    let mut found = match found {
        Ok(found) => found,
        Err(error) => return Ok(Err(error)),
    };
    if kind == AreaKind::Region {
        // Which classes are history is asked once, for all the regions.
        let mut unknown = BTreeSet::new();
        for class in found.iter().flat_map(|f| &f.classes) {
            if store.class(class)?.is_none() {
                unknown.insert(class.clone());
            }
        }
        let unknown: Vec<String> = unknown.into_iter().collect();
        for chunk in unknown.chunks(CLASSES_AT_ONCE) {
            let kept = match source.sparql(&classes_query(chunk)) {
                Ok(answer) => parse_classes(&answer),
                Err(error) => return Ok(Err(error)),
            };
            let verdicts: Vec<(String, bool)> = chunk
                .iter()
                .map(|class| (class.clone(), kept.contains(class)))
                .collect();
            store.save_classes(&verdicts)?;
        }
        let mut kept = Vec::new();
        for one in found {
            let mut history = false;
            for class in &one.classes {
                history = history || store.class(class)? == Some(true);
            }
            if history {
                kept.push(one);
            }
        }
        found = kept;
    }
    Ok(Ok(found
        .into_iter()
        .map(|f| f.event)
        .filter(|e| !(e.label_fr.is_empty() && e.label_en.is_empty()))
        .collect()))
}

/// The item a name of a title is: the first country, or département or province, among those that bear the name.
fn item_of_name(
    source: &mut dyn HistorySource,
    kind: AreaKind,
    name: &str,
) -> Result<Option<String>, SourceError> {
    for language in SEARCH_LANGUAGES {
        let mut ids = source.by_name(name, language)?;
        ids.truncate(10);
        if ids.is_empty() {
            continue;
        }
        let entities = source.entities(&ids)?;
        // In the order of the search, which puts the best known first.
        for id in &ids {
            let Some(entity) = entities.iter().find(|e| &e.id == id) else {
                continue;
            };
            let fits = matches!(
                (kind, level(entity)),
                (AreaKind::Country, Some(Level::Country))
                    | (AreaKind::Region, Some(Level::Department | Level::Province))
            );
            if fits {
                return Ok(Some(id.clone()));
            }
        }
    }
    Ok(None)
}

/// Ask Wikidata for the history of `areas` and keep it in the tables. An area the tables have a good answer for is not asked, unless `again`. `progress` is told each area before it is asked, with its place in the list, and stops the run by answering `false`. `now` is the time, in seconds since 1970.
pub fn fetch(
    store: &mut Store,
    source: &mut dyn HistorySource,
    areas: &[AreaRef],
    again: bool,
    now: i64,
    progress: &mut dyn FnMut(usize, &AreaRef) -> bool,
) -> Result<Outcome, StoreError> {
    let mut outcome = Outcome::default();
    let mut done: BTreeSet<String> = BTreeSet::new();
    for (index, area) in areas.iter().enumerate() {
        if !progress(index, area) {
            break;
        }
        let kind = area.kind();
        let id = match area {
            AreaRef::Item { id, .. } => Some(id.clone()),
            AreaRef::Name { name, .. } => match store.name(kind, &area.name_key())? {
                Some(id) => id,
                None => match item_of_name(source, kind, name) {
                    Ok(id) => {
                        store.save_name(kind, &area.name_key(), id.as_deref(), now)?;
                        if id.is_none() && kind == AreaKind::Country {
                            outcome.unknown.push(name.clone());
                        }
                        id
                    }
                    Err(SourceError::TooHeavy(error)) => {
                        outcome.stopped = Some(LookupError::Other(error));
                        break;
                    }
                    Err(SourceError::Stopped(error)) => {
                        outcome.stopped = Some(error);
                        break;
                    }
                },
            },
        };
        let Some(id) = id else {
            continue;
        };
        if !done.insert(id.clone()) {
            continue;
        }
        let fresh = store.request(&id)?.is_some_and(|r| !r.stale(now));
        if fresh && !again {
            outcome.known += 1;
            continue;
        }
        match events_of(store, source, kind, &id)? {
            Ok(events) => {
                store.save_area(&id, kind, &events, now)?;
                outcome.asked += 1;
                outcome.events += events.len();
            }
            Err(SourceError::TooHeavy(error)) => {
                store.save_failure(&id, kind, &error, now)?;
                outcome.failed.push((area.name().to_owned(), error));
            }
            Err(SourceError::Stopped(error)) => {
                outcome.stopped = Some(error);
                break;
            }
        }
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::history::WORLD;
    use crate::tool::wikidata::{Claim, Rank};

    /// Wikidata, as answers written by hand: each question is noted.
    #[derive(Default)]
    struct Fake {
        asked: Vec<String>,
        heavy: Vec<&'static str>,
        down: bool,
    }

    fn row(id: &str, extra: Value) -> Value {
        let uri = |id: &str| json!({"value": format!("http://www.wikidata.org/entity/{id}")});
        let mut row = json!({
            "i": uri(id),
            "n": {"value": "40"},
            "s": {"value": "1914-07-28T00:00:00Z"},
            "e": {"value": "1918-11-11T00:00:00Z"},
            "en": {"value": format!("event {id}")},
        });
        for (name, value) in extra.as_object().unwrap() {
            row[name] = match value.as_str() {
                Some(id) if id.starts_with('Q') => uri(id),
                _ => json!({"value": value}),
            };
        }
        row
    }

    impl HistorySource for Fake {
        fn sparql(&mut self, query: &str) -> Result<Value, SourceError> {
            self.asked.push(query.to_owned());
            if self.down {
                return Err(SourceError::Stopped(LookupError::Unreachable(
                    "no network".to_owned(),
                )));
            }
            if self
                .heavy
                .iter()
                .any(|id| query.contains(&format!("wd:{id}.")))
            {
                return Err(SourceError::TooHeavy("cut after 60 s".to_owned()));
            }
            let rows = if query.contains("Q12184") {
                vec![row("Q178275", json!({}))]
            } else if query.contains("Q198.") {
                vec![row("Q361", json!({"m": "122"}))]
            } else if query.contains("wd:Q44512.") {
                vec![row("Q7", json!({}))]
            } else if query.contains("wd:Q10931.") {
                vec![row("Q361", json!({})), row("Q8", json!({}))]
            } else if query.contains("VALUES ?t") {
                vec![json!({"t": {"value": "http://www.wikidata.org/entity/Q178561"}})]
            } else {
                vec![
                    row("Q10", json!({"t": "Q178561", "pl": "Q3093", "up": "Q361"})),
                    row("Q11", json!({"t": "Q34442", "pl": "Q3093"})),
                ]
            };
            Ok(json!({"results": {"bindings": rows}}))
        }

        fn by_name(&mut self, name: &str, language: &str) -> Result<Vec<String>, SourceError> {
            self.asked.push(format!("name {name} {language}"));
            Ok(match (name, language) {
                ("France" | "FRANCE", "fr") => vec!["Q999".to_owned(), "Q142".to_owned()],
                _ => Vec::new(),
            })
        }

        fn entities(&mut self, ids: &[String]) -> Result<Vec<Entity>, SourceError> {
            Ok(ids
                .iter()
                .map(|id| Entity {
                    id: id.clone(),
                    instance_of: if id == "Q142" {
                        vec![Claim {
                            item: "Q6256".to_owned(),
                            rank: Rank::Normal,
                            start: None,
                            end: None,
                        }]
                    } else {
                        Vec::new()
                    },
                    ..Entity::default()
                })
                .collect())
        }
    }

    fn item(id: &str, kind: AreaKind) -> AreaRef {
        AreaRef::Item {
            id: id.to_owned(),
            kind,
            name: id.to_owned(),
        }
    }

    fn name(name: &str, kind: AreaKind) -> AreaRef {
        AreaRef::Name {
            kind,
            name: name.to_owned(),
        }
    }

    fn run(
        store: &mut Store,
        fake: &mut Fake,
        areas: &[AreaRef],
        again: bool,
        now: i64,
    ) -> Outcome {
        fetch(store, fake, areas, again, now, &mut |_, _| true).unwrap()
    }

    #[test]
    fn each_area_is_asked_once() {
        let mut store = Store::in_memory().unwrap();
        let mut fake = Fake::default();
        let areas = [
            AreaRef::world(),
            item("Q142", AreaKind::Country),
            item("Q3093", AreaKind::Region),
        ];
        let outcome = run(&mut store, &mut fake, &areas, false, 100);
        assert_eq!((outcome.asked, outcome.events, outcome.known), (3, 5, 0));
        // The world: one question; the country: three; the region: its events, then its classes.
        assert_eq!(fake.asked.len(), 6);
        assert_eq!(store.events(WORLD).unwrap()[0].category, Category::Pandemic);
        let country = store.events("Q142").unwrap();
        assert_eq!(country.len(), 3);
        // A war that is also a revolution stays a war, with its battles.
        let war = country.iter().find(|e| e.id == "Q361").unwrap();
        assert_eq!((war.category, war.battles), (Category::War, 122));
        let other = country.iter().find(|e| e.id == "Q7").unwrap();
        assert_eq!(other.category, Category::Epidemic);
        let other = country.iter().find(|e| e.id == "Q8").unwrap();
        assert_eq!(other.category, Category::Revolution);
        // Of the region, the battle is kept and the sports season is not.
        let region = store.events("Q3093").unwrap();
        assert_eq!(region.len(), 1);
        assert_eq!(region[0].parents, ["Q361"]);
        assert_eq!(region[0].places, ["Q3093"]);
        assert_eq!(store.class("Q34442").unwrap(), Some(false));

        // A second run sends no request.
        let outcome = run(&mut store, &mut fake, &areas, false, 200);
        assert_eq!((outcome.asked, outcome.known), (0, 3));
        assert_eq!(fake.asked.len(), 6);
        // After six months, or when the user asks, an area is asked again; the classes are not.
        let later = 200 + crate::history::store::MAX_AGE;
        let outcome = run(&mut store, &mut fake, &areas[2..], false, later);
        assert_eq!(outcome.asked, 1);
        assert_eq!(fake.asked.len(), 7);
        let outcome = run(&mut store, &mut fake, &areas[..1], true, later);
        assert_eq!(outcome.asked, 1);
    }

    #[test]
    fn a_name_is_looked_up_once() {
        let mut store = Store::in_memory().unwrap();
        let mut fake = Fake::default();
        let areas = [
            name("France", AreaKind::Country),
            name("FRANCE", AreaKind::Country),
            name("Syldavie", AreaKind::Country),
            name("Picardie", AreaKind::Region),
        ];
        let outcome = run(&mut store, &mut fake, &areas, false, 100);
        // The second item of the search is the country; the same name in capitals is the same area.
        assert_eq!(outcome.asked, 1);
        assert_eq!(outcome.unknown, ["Syldavie"]);
        let found = |store: &Store, kind, name: &str| store.name(kind, name).unwrap();
        assert_eq!(
            found(&store, AreaKind::Country, "france"),
            Some(Some("Q142".to_owned()))
        );
        assert_eq!(found(&store, AreaKind::Country, "syldavie"), Some(None));
        assert_eq!(found(&store, AreaKind::Region, "picardie"), Some(None));
        let questions = fake.asked.len();
        let outcome = run(&mut store, &mut fake, &areas, false, 200);
        assert_eq!(fake.asked.len(), questions);
        assert_eq!(outcome.known, 1);
    }

    #[test]
    fn a_heavy_area_fails_alone_and_a_refusal_stops_the_run() {
        let mut store = Store::in_memory().unwrap();
        let mut fake = Fake {
            heavy: vec!["Q90"],
            ..Fake::default()
        };
        let areas = [
            item("Q90", AreaKind::Region),
            item("Q3093", AreaKind::Region),
        ];
        let outcome = run(&mut store, &mut fake, &areas, false, 100);
        assert_eq!(outcome.asked, 1);
        assert_eq!(
            outcome.failed,
            [("Q90".to_owned(), "cut after 60 s".to_owned())]
        );
        assert!(store.request("Q90").unwrap().unwrap().result.is_err());
        // A failed area is asked again at the next run.
        fake.heavy.clear();
        let outcome = run(&mut store, &mut fake, &areas, false, 200);
        assert_eq!((outcome.asked, outcome.known), (1, 1));

        let mut fake = Fake {
            down: true,
            ..Fake::default()
        };
        let areas = [
            item("Q31", AreaKind::Country),
            item("Q183", AreaKind::Country),
        ];
        let outcome = run(&mut store, &mut fake, &areas, false, 300);
        assert_eq!(
            outcome.stopped,
            Some(LookupError::Unreachable("no network".to_owned()))
        );
        assert_eq!(fake.asked.len(), 1);
        // Nothing is kept of an area that was not answered: it is still to ask.
        assert_eq!(store.request("Q31").unwrap(), None);
    }

    #[test]
    fn the_user_stops_a_run() {
        let mut store = Store::in_memory().unwrap();
        let mut fake = Fake::default();
        let areas = [
            item("Q142", AreaKind::Country),
            item("Q31", AreaKind::Country),
        ];
        let mut seen = Vec::new();
        let outcome = fetch(
            &mut store,
            &mut fake,
            &areas,
            false,
            100,
            &mut |index, _| {
                seen.push(index);
                index < 1
            },
        )
        .unwrap();
        assert_eq!(seen, [0, 1]);
        assert_eq!(outcome.asked, 1);
        assert_eq!(store.request("Q31").unwrap(), None);
    }
}
