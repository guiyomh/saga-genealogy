//! The Wikidata lookup of "Normalise places": a Saga addition, Gramps has no such tool (`port/plans/normalize-places.md`, `port/notes.md`).
//!
//! [`PlaceLookup`] is what [`super::normalizeplaces::resolve`] asks: the items that hold a code, the items a name may be, and the items themselves ([`Entity`], read from Wikidata's JSON). `saga_net::wikidata::WikidataLookup` answers from Wikidata; the tests have their own. No request is made here.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime};

use serde_json::Value;

/// A statement's rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    Preferred,
    Normal,
    Deprecated,
}

/// A date of a qualifier (`P580` start time, `P582` end time): year, month and day, 0 when the precision does not reach them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ymd {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

/// A statement whose value is an item (`P31`, `P131`, `P17`), with its start and end times.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub item: String,
    pub rank: Rank,
    pub start: Option<Ymd>,
    pub end: Option<Ymd>,
}

/// What the tool reads of a Wikidata item.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Entity {
    pub id: String,
    /// Labels by language.
    pub labels: BTreeMap<String, String>,
    /// Aliases by language.
    pub aliases: BTreeMap<String, Vec<String>>,
    /// `P31`, instance of.
    pub instance_of: Vec<Claim>,
    /// `P131`, located in the administrative territorial entity.
    pub located_in: Vec<Claim>,
    /// `P17`, country.
    pub country: Vec<Claim>,
    /// String statements by property: `P374` INSEE municipality code, `P1567` NIS code, `P281` postal code, `P2586` INSEE department code, `P2585` INSEE region code, `P297` ISO 3166-1 alpha-2.
    pub codes: BTreeMap<String, Vec<String>>,
    /// `P625`, latitude and longitude.
    pub coordinates: Option<(f64, f64)>,
}

/// The properties whose string values [`Entity::codes`] keeps.
pub const CODE_PROPERTIES: [&str; 6] = ["P374", "P1567", "P281", "P2586", "P2585", "P297"];

/// The item properties [`Entity`] keeps.
const ITEM_PROPERTIES: [&str; 3] = ["P31", "P131", "P17"];

fn parse_time(value: &Value) -> Option<Ymd> {
    let time = value.get("time")?.as_str()?;
    let precision = value.get("precision").and_then(Value::as_i64).unwrap_or(11);
    let negative = time.starts_with('-');
    let body = time.trim_start_matches(['+', '-']);
    let date = body.split('T').next()?;
    let mut parts = date.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if precision < 9 {
        return None;
    }
    Some(Ymd {
        year: if negative { -year } else { year },
        month: if precision >= 10 { month } else { 0 },
        day: if precision >= 11 { day } else { 0 },
    })
}

fn rank(statement: &Value) -> Rank {
    match statement.get("rank").and_then(Value::as_str) {
        Some("preferred") => Rank::Preferred,
        Some("deprecated") => Rank::Deprecated,
        _ => Rank::Normal,
    }
}

fn qualifier(statement: &Value, property: &str) -> Option<Ymd> {
    statement
        .get("qualifiers")?
        .get(property)?
        .as_array()?
        .iter()
        .find_map(|q| parse_time(q.get("datavalue")?.get("value")?))
}

impl Entity {
    /// An item from `wbgetentities`' JSON, or from the cache (the same JSON, trimmed by [`trim`]).
    pub fn from_json(value: &Value) -> Option<Entity> {
        let id = value.get("id")?.as_str()?.to_owned();
        if value.get("missing").is_some() {
            return None;
        }
        let mut entity = Entity {
            id,
            ..Entity::default()
        };
        if let Some(labels) = value.get("labels").and_then(Value::as_object) {
            for (lang, label) in labels {
                if let Some(text) = label.get("value").and_then(Value::as_str) {
                    entity.labels.insert(lang.clone(), text.to_owned());
                }
            }
        }
        if let Some(aliases) = value.get("aliases").and_then(Value::as_object) {
            for (lang, list) in aliases {
                let names: Vec<String> = list
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|a| a.get("value").and_then(Value::as_str))
                    .map(str::to_owned)
                    .collect();
                entity.aliases.insert(lang.clone(), names);
            }
        }
        let claims = value.get("claims").and_then(Value::as_object);
        let statements = |property: &str| -> Vec<&Value> {
            claims
                .and_then(|c| c.get(property))
                .and_then(Value::as_array)
                .map(|a| a.iter().collect())
                .unwrap_or_default()
        };
        let items = |property: &str| -> Vec<Claim> {
            statements(property)
                .into_iter()
                .filter_map(|s| {
                    let item = s
                        .get("mainsnak")?
                        .get("datavalue")?
                        .get("value")?
                        .get("id")?
                        .as_str()?
                        .to_owned();
                    Some(Claim {
                        item,
                        rank: rank(s),
                        start: qualifier(s, "P580"),
                        end: qualifier(s, "P582"),
                    })
                })
                .collect()
        };
        entity.instance_of = items("P31");
        entity.located_in = items("P131");
        entity.country = items("P17");
        for property in CODE_PROPERTIES {
            let values: Vec<String> = statements(property)
                .into_iter()
                .filter(|s| rank(s) != Rank::Deprecated)
                .filter_map(|s| {
                    s.get("mainsnak")?
                        .get("datavalue")?
                        .get("value")?
                        .as_str()
                        .map(str::to_owned)
                })
                .collect();
            if !values.is_empty() {
                entity.codes.insert(property.to_owned(), values);
            }
        }
        entity.coordinates = statements("P625")
            .into_iter()
            .filter(|s| rank(s) != Rank::Deprecated)
            .find_map(|s| {
                let value = s.get("mainsnak")?.get("datavalue")?.get("value")?;
                Some((
                    value.get("latitude")?.as_f64()?,
                    value.get("longitude")?.as_f64()?,
                ))
            });
        Some(entity)
    }

    /// Every label and alias, in every language.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.labels
            .values()
            .map(String::as_str)
            .chain(self.aliases.values().flatten().map(String::as_str))
    }

    /// The label in the first of `languages` that has one, with its language, else any label.
    pub fn label(&self, languages: &[String]) -> Option<(&str, &str)> {
        languages
            .iter()
            .find_map(|lang| {
                self.labels
                    .get_key_value(lang)
                    .map(|(l, v)| (v.as_str(), l.as_str()))
            })
            .or_else(|| {
                self.labels
                    .iter()
                    .next()
                    .map(|(l, v)| (v.as_str(), l.as_str()))
            })
    }

    /// The first value of a string property.
    pub fn code(&self, property: &str) -> Option<&str> {
        self.codes
            .get(property)
            .and_then(|v| v.first())
            .map(String::as_str)
    }

    /// Whether one of its classes is in `classes`, whatever the statement's dates.
    pub fn is_a(&self, classes: &[&str]) -> bool {
        self.instance_of
            .iter()
            .any(|c| c.rank != Rank::Deprecated && classes.contains(&c.item.as_str()))
    }
}

/// `wbgetentities`' JSON of an item, less the statements the tool does not read: what the cache keeps.
pub fn trim(value: &Value) -> Value {
    let mut out = serde_json::Map::new();
    for key in ["id", "labels", "aliases"] {
        if let Some(v) = value.get(key) {
            out.insert(key.to_owned(), v.clone());
        }
    }
    let mut claims = serde_json::Map::new();
    if let Some(all) = value.get("claims").and_then(Value::as_object) {
        for property in ITEM_PROPERTIES
            .iter()
            .chain(CODE_PROPERTIES.iter())
            .chain(["P625"].iter())
        {
            if let Some(v) = all.get(*property) {
                claims.insert((*property).to_owned(), v.clone());
            }
        }
    }
    out.insert("claims".to_owned(), Value::Object(claims));
    Value::Object(out)
}

/// Why a lookup failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupError {
    /// Wikidata refuses every question until then.
    Refused { until: SystemTime },
    /// The HTTP status that ended the lookup.
    Status(u16),
    /// Wikidata's servers are too busy, attempt after attempt.
    Busy,
    /// No answer came: no network, a time limit, an answer cut short.
    Unreachable(String),
    /// Anything else, in words.
    Other(String),
}

impl std::fmt::Display for LookupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused { until } => {
                let left = until.duration_since(SystemTime::now()).unwrap_or_default();
                let minutes = left.as_secs().div_ceil(60);
                write!(f, "Wikidata: asks to wait {minutes} min")
            }
            Self::Status(status) => write!(f, "Wikidata: HTTP {status}"),
            Self::Busy => f.write_str("Wikidata: server too busy"),
            Self::Unreachable(error) => write!(f, "Wikidata: {error}"),
            Self::Other(error) => f.write_str(error),
        }
    }
}

impl std::error::Error for LookupError {}

/// The stage of a lookup, for its progress line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    Codes,
    Enclosing,
    Communes,
}

/// Why a lookup waits before its next request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseReason {
    /// `429`: Wikidata asks to slow down.
    SlowDown,
    /// `502`, `503`, `504`: Wikidata is unavailable for a moment.
    Unavailable(u16),
    /// `maxlag` or "too busy": Wikidata's servers are busy.
    Busy,
    /// Saga rests after a question that took long, to stay within what Wikidata allows.
    Rest,
}

/// Where a lookup stands, for the progress line: shared between the thread that looks up and the window.
#[derive(Debug, Clone, Default)]
pub struct LookupState {
    pub stage: Stage,
    /// The readings done and to do, in [`Stage::Communes`].
    pub done: usize,
    pub total: usize,
    /// The commune being looked up.
    pub current: String,
    /// Requests sent to Wikidata, and answers read from the cache.
    pub requests: usize,
    pub cached: usize,
    /// The pause under way: until when, and why.
    pub pause: Option<(Instant, PauseReason)>,
    /// The attempt the pause is before, from 2.
    pub attempt: u64,
    /// When the request under way was sent; none between two requests.
    pub asked: Option<Instant>,
}

/// A [`LookupState`] to share.
#[derive(Debug, Clone, Default)]
pub struct LookupStatus(Arc<Mutex<LookupState>>);

impl LookupStatus {
    /// The state, to read or change.
    pub fn lock(&self) -> MutexGuard<'_, LookupState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the tool asks of a reference. The core and the tests use it without network.
pub trait PlaceLookup {
    /// Where to say what it does: requests, answers from the cache, pauses.
    fn watch(&mut self, _status: LookupStatus) {}
    /// Ask at once for every code [`PlaceLookup::by_code`] will be asked, when that is quicker: Wikidata's query service takes seconds per query, whatever its size.
    fn prefetch_codes(&mut self, _codes: &[String]) -> Result<(), LookupError> {
        Ok(())
    }
    /// The items whose string property `property` has the value `code`.
    fn by_code(&mut self, property: &str, code: &str) -> Result<Vec<String>, LookupError>;
    /// The items whose label or alias may be `name`, searched in `language`.
    fn by_name(&mut self, name: &str, language: &str) -> Result<Vec<String>, LookupError>;
    /// The items of these ids that exist.
    fn entities(&mut self, ids: &[String]) -> Result<Vec<Entity>, LookupError>;
    /// The items a full-text search finds, which forgives a misspelling ("Avernes le Comte" finds Avesnes-le-Comte): asked when [`PlaceLookup::by_name`] finds nothing.
    fn search_text(&mut self, _text: &str) -> Result<Vec<String>, LookupError> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_times_at_their_precision() {
        assert_eq!(
            parse_time(&json!({"time": "+1790-03-04T00:00:00Z", "precision": 11})),
            Some(Ymd {
                year: 1790,
                month: 3,
                day: 4
            })
        );
        assert_eq!(
            parse_time(&json!({"time": "+1795-00-00T00:00:00Z", "precision": 9})),
            Some(Ymd {
                year: 1795,
                month: 0,
                day: 0
            })
        );
        assert_eq!(
            parse_time(&json!({"time": "+1800-00-00T00:00:00Z", "precision": 7})),
            None
        );
    }
}
