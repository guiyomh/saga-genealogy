//! The Wikidata lookup of "Normalise places": a Saga addition, Gramps has no such tool (`port/plans/normalize-places.md`, `port/notes.md`).
//!
//! [`PlaceLookup`] is what [`super::normalizeplaces::resolve`] asks: the items that hold a code, the items a name may be, and the items themselves. [`WikidataLookup`] answers from Wikidata's API (the query service `query.wikidata.org/sparql` for the items that hold a code; the API `www.wikidata.org/w/api.php`, `wbsearchentities` and `wbgetentities`, for the rest), one request at a time, and keeps every answer in a cache directory, so that a second run works offline. Only place names and codes are sent, never people.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use saga_db::file::md5_hex;
use serde_json::{Value, json};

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
pub struct LookupError(pub String);

impl std::fmt::Display for LookupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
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

/// The languages whose labels and aliases are asked for.
pub const LANGUAGES: &str = "fr|nl|de|en";

/// Wikidata's API, with a cache directory. `offline` answers from the cache only: what is not there is not found.
pub struct WikidataLookup {
    pub cache: Option<PathBuf>,
    pub offline: bool,
    agent: Option<ureq::Agent>,
    /// How Wikidata can reach the user, in the User-Agent: the researcher's email of the preferences, when there is one.
    contact: Option<String>,
    last: Option<Instant>,
    /// The number of requests sent, for the progress line.
    pub requests: usize,
    status: LookupStatus,
}

/// The API's address.
const API: &str = "https://www.wikidata.org/w/api.php";
/// The query service, for the items that hold a code.
const SPARQL: &str = "https://query.wikidata.org/sparql";
/// The least time between two requests.
const SPACING: Duration = Duration::from_millis(400);
/// How long an answer is kept: after six months it is asked again, so that a correction on Wikidata reaches the tree. Offline, an older answer still serves.
pub const MAX_AGE: Duration = Duration::from_secs(183 * 24 * 3600);
/// The most items in one `wbgetentities`.
const BATCH: usize = 50;

/// An email fit for a User-Agent: one word with an `@`, without the characters that would end the comment it goes in.
pub fn contact(email: &str) -> Option<String> {
    let email = email.trim();
    let fits = email.contains('@')
        && email
            .chars()
            .all(|c| c.is_ascii_graphic() && !matches!(c, '(' | ')' | ';' | '\\'));
    fits.then(|| email.to_owned())
}

/// The User-Agent Wikimedia's policy asks for: the client, its version, what it does, how to reach its user, the library.
pub fn user_agent(contact: Option<&str>) -> String {
    let contact = contact.map(|c| format!("; {c}")).unwrap_or_default();
    format!(
        "Saga/{} (genealogy software; place normalisation{contact}) ureq/3",
        env!("CARGO_PKG_VERSION")
    )
}

impl WikidataLookup {
    /// A lookup that caches in `cache` (none: no cache).
    pub fn new(cache: Option<PathBuf>, offline: bool) -> Self {
        WikidataLookup {
            cache,
            offline,
            agent: None,
            contact: contact(crate::utils_config::get_researcher().get_email()),
            last: None,
            requests: 0,
            status: LookupStatus::default(),
        }
    }

    /// The cache under Saga's user cache directory: `<USER_CACHE>/wikidata`.
    pub fn default_cache() -> PathBuf {
        PathBuf::from(&crate::config::user_dirs().user_cache).join("wikidata")
    }

    /// Empty the cache directory.
    pub fn clear_cache(&self) -> std::io::Result<()> {
        match &self.cache {
            Some(dir) if dir.exists() => std::fs::remove_dir_all(dir),
            _ => Ok(()),
        }
    }

    fn read(&self, name: &str) -> Option<Value> {
        let path = self.cache.as_ref()?.join(name);
        if !self.offline {
            let age = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())?;
            if age > MAX_AGE {
                return None;
            }
        }
        let text = std::fs::read_to_string(path).ok()?;
        let value = serde_json::from_str(&text).ok();
        if value.is_some() {
            self.status.lock().cached += 1;
        }
        value
    }

    fn write(&self, name: &str, value: &Value) {
        let Some(dir) = &self.cache else {
            return;
        };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let part = dir.join(format!("{name}.part"));
        if std::fs::write(&part, value.to_string()).is_ok() {
            let _ = std::fs::rename(&part, dir.join(name));
        }
    }

    fn agent(&mut self) -> &ureq::Agent {
        let contact = self.contact.clone();
        self.agent.get_or_insert_with(|| {
            use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
            ureq::Agent::config_builder()
                .tls_config(
                    TlsConfig::builder()
                        .provider(TlsProvider::NativeTls)
                        .root_certs(RootCerts::PlatformVerifier)
                        .build(),
                )
                .timeout_connect(Some(Duration::from_secs(15)))
                .timeout_global(Some(Duration::from_secs(120)))
                .http_status_as_error(false)
                .user_agent(user_agent(contact.as_deref()))
                .build()
                .new_agent()
        })
    }

    /// One request to Wikidata's API.
    fn get(&mut self, params: &[(&str, &str)]) -> Result<Value, LookupError> {
        let mut params = params.to_vec();
        params.push(("format", "json"));
        params.push(("maxlag", "5"));
        self.get_from(API, &params)
    }

    /// Wait `wait` before the next attempt, saying so in the status.
    fn pause(&self, wait: Duration, reason: PauseReason, attempt: u64) {
        {
            let mut state = self.status.lock();
            state.pause = Some((Instant::now() + wait, reason));
            state.attempt = attempt;
        }
        std::thread::sleep(wait);
        self.status.lock().pause = None;
    }

    /// One request to `url`, spaced from the last; a `429`, `502`, `503` or `504`, or an API error that says the servers are busy, waits (as `Retry-After` says) and tries again, five times at most.
    fn get_from(&mut self, url: &str, params: &[(&str, &str)]) -> Result<Value, LookupError> {
        let mut attempt = 0;
        loop {
            if let Some(last) = self.last {
                let since = last.elapsed();
                if since < SPACING {
                    std::thread::sleep(SPACING - since);
                }
            }
            self.last = Some(Instant::now());
            self.requests += 1;
            self.status.lock().requests += 1;
            let mut request = self.agent().get(url).header(
                "Accept",
                "application/sparql-results+json, application/json",
            );
            for (key, value) in params {
                request = request.query(*key, *value);
            }
            let mut response = request
                .call()
                .map_err(|e| LookupError(format!("Wikidata: {e}")))?;
            let status = response.status().as_u16();
            if matches!(status, 429 | 502 | 503 | 504) {
                attempt += 1;
                if attempt > 5 {
                    return Err(LookupError(format!("Wikidata: HTTP {status}")));
                }
                let wait = response
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .unwrap_or(5 * attempt);
                let reason = if status == 429 {
                    PauseReason::SlowDown
                } else {
                    PauseReason::Unavailable(status)
                };
                self.pause(Duration::from_secs(wait.min(120)), reason, attempt + 1);
                continue;
            }
            if status != 200 {
                return Err(LookupError(format!("Wikidata: HTTP {status}")));
            }
            let body = response
                .body_mut()
                .with_config()
                .limit(100_000_000)
                .read_to_string()
                .map_err(|e| LookupError(format!("Wikidata: {e}")))?;
            let value: Value =
                serde_json::from_str(&body).map_err(|e| LookupError(format!("Wikidata: {e}")))?;
            if let Some(error) = value.get("error") {
                let code = error
                    .get("code")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if code == "maxlag" || code.contains("too-busy") {
                    attempt += 1;
                    if attempt > 5 {
                        return Err(LookupError("Wikidata: server too busy".to_owned()));
                    }
                    self.pause(
                        Duration::from_secs(5 * attempt),
                        PauseReason::Busy,
                        attempt + 1,
                    );
                    continue;
                }
                return Err(LookupError(format!("Wikidata: {error}")));
            }
            return Ok(value);
        }
    }

    fn ids_of(value: &Value) -> Vec<String> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    }
}

/// The properties a code may be the value of: INSEE, NIS, postal code.
pub const CODE_LOOKUPS: [&str; 3] = ["P374", "P1567", "P281"];

impl WikidataLookup {
    fn code_file(property: &str, code: &str) -> String {
        format!("code-{property}-{}.json", md5_hex(code.as_bytes()))
    }
}

impl PlaceLookup for WikidataLookup {
    fn watch(&mut self, status: LookupStatus) {
        self.status = status;
    }

    fn prefetch_codes(&mut self, codes: &[String]) -> Result<(), LookupError> {
        if self.offline {
            return Ok(());
        }
        let mut wanted: Vec<&String> = codes
            .iter()
            .filter(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_alphanumeric()))
            .filter(|c| {
                CODE_LOOKUPS
                    .iter()
                    .any(|p| self.read(&Self::code_file(p, c)).is_none())
            })
            .collect();
        wanted.sort();
        wanted.dedup();
        for chunk in wanted.chunks(200) {
            let values: Vec<String> = chunk.iter().map(|c| format!("\"{c}\"")).collect();
            let union: Vec<String> = CODE_LOOKUPS
                .iter()
                .map(|p| format!("{{ ?item wdt:{p} ?code . BIND(\"{p}\" AS ?p) }}"))
                .collect();
            let query = format!(
                "SELECT ?item ?p ?code WHERE {{ VALUES ?code {{ {} }} {} }}",
                values.join(" "),
                union.join(" UNION ")
            );
            let value = self.get_from(SPARQL, &[("query", &query), ("format", "json")])?;
            let mut found: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
            for binding in value
                .pointer("/results/bindings")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let get = |name: &str| {
                    binding
                        .pointer(&format!("/{name}/value"))
                        .and_then(Value::as_str)
                };
                if let (Some(item), Some(property), Some(code)) =
                    (get("item"), get("p"), get("code"))
                    && let Some(id) = item.rsplit('/').next()
                {
                    found
                        .entry((property.to_owned(), code.to_owned()))
                        .or_default()
                        .push(id.to_owned());
                }
            }
            for code in chunk {
                for property in CODE_LOOKUPS {
                    let ids = found
                        .get(&(property.to_owned(), (*code).clone()))
                        .cloned()
                        .unwrap_or_default();
                    self.write(&Self::code_file(property, code), &json!(ids));
                }
            }
        }
        Ok(())
    }

    fn by_code(&mut self, property: &str, code: &str) -> Result<Vec<String>, LookupError> {
        let name = Self::code_file(property, code);
        if let Some(value) = self.read(&name) {
            return Ok(Self::ids_of(&value));
        }
        if self.offline {
            return Ok(Vec::new());
        }
        // The code is digits and letters only (`is_code`), so it goes in the query as is.
        if !property.chars().all(|c| c.is_ascii_alphanumeric())
            || !code.chars().all(|c| c.is_ascii_alphanumeric())
        {
            return Ok(Vec::new());
        }
        let query = format!("SELECT ?item WHERE {{ ?item wdt:{property} \"{code}\" }} LIMIT 50");
        let value = self.get_from(SPARQL, &[("query", &query), ("format", "json")])?;
        let ids: Vec<String> = value
            .pointer("/results/bindings")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|b| b.pointer("/item/value").and_then(Value::as_str))
            .filter_map(|uri| uri.rsplit('/').next())
            .map(str::to_owned)
            .collect();
        self.write(&name, &json!(ids));
        Ok(ids)
    }

    fn by_name(&mut self, name: &str, language: &str) -> Result<Vec<String>, LookupError> {
        let file = format!(
            "name-{}.json",
            md5_hex(format!("{language}\n{name}").as_bytes())
        );
        if let Some(value) = self.read(&file) {
            return Ok(Self::ids_of(&value));
        }
        if self.offline {
            return Ok(Vec::new());
        }
        let value = self.get(&[
            ("action", "wbsearchentities"),
            ("search", name),
            ("language", language),
            ("uselang", language),
            ("type", "item"),
            ("limit", "20"),
        ])?;
        let ids: Vec<String> = value
            .get("search")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|hit| hit.get("id").and_then(Value::as_str))
            .map(str::to_owned)
            .collect();
        self.write(&file, &json!(ids));
        Ok(ids)
    }

    fn search_text(&mut self, text: &str) -> Result<Vec<String>, LookupError> {
        let file = format!("search-{}.json", md5_hex(text.as_bytes()));
        if let Some(value) = self.read(&file) {
            return Ok(Self::ids_of(&value));
        }
        if self.offline {
            return Ok(Vec::new());
        }
        let value = self.get(&[
            ("action", "query"),
            ("list", "search"),
            ("srsearch", text),
            ("srnamespace", "0"),
            ("srlimit", "20"),
            ("srinfo", "suggestion"),
            ("srprop", ""),
        ])?;
        let ids: Vec<String> = value
            .pointer("/query/search")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|hit| hit.get("title").and_then(Value::as_str))
            .filter(|id| id.starts_with('Q'))
            .map(str::to_owned)
            .collect();
        self.write(&file, &json!(ids));
        Ok(ids)
    }

    fn entities(&mut self, ids: &[String]) -> Result<Vec<Entity>, LookupError> {
        let mut found = Vec::new();
        let mut missing = Vec::new();
        for id in ids {
            match self.read(&format!("{id}.json")) {
                Some(value) => found.extend(Entity::from_json(&value)),
                None => missing.push(id.clone()),
            }
        }
        if self.offline {
            return Ok(found);
        }
        for chunk in missing.chunks(BATCH) {
            let joined = chunk.join("|");
            let value = self.get(&[
                ("action", "wbgetentities"),
                ("ids", &joined),
                ("props", "labels|aliases|claims"),
                ("languages", LANGUAGES),
            ])?;
            if let Some(entities) = value.get("entities").and_then(Value::as_object) {
                for (id, entity) in entities {
                    let trimmed = trim(entity);
                    if entity.get("missing").is_none() {
                        self.write(&format!("{id}.json"), &trimmed);
                    }
                    found.extend(Entity::from_json(&trimmed));
                }
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_agent_names_the_researcher_when_there_is_one() {
        assert_eq!(
            contact(" a.b@example.org "),
            Some("a.b@example.org".to_owned())
        );
        assert_eq!(contact(""), None);
        assert_eq!(contact("not an email"), None);
        assert_eq!(contact("a@b.org) evil"), None);
        let agent = user_agent(Some("a@example.org"));
        assert!(agent.starts_with("Saga/"));
        assert!(agent.ends_with("(genealogy software; place normalisation; a@example.org) ureq/3"));
        assert!(user_agent(None).ends_with("(genealogy software; place normalisation) ureq/3"));
    }

    #[test]
    fn answers_expire_after_six_months_except_offline() {
        let dir = std::env::temp_dir().join(format!("saga-wikidata-age-{}", std::process::id()));
        let online = WikidataLookup::new(Some(dir.clone()), false);
        online.write("Q1.json", &json!({"id": "Q1"}));
        assert!(online.read("Q1.json").is_some());
        let old = std::time::SystemTime::now() - MAX_AGE - Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(dir.join("Q1.json"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        assert!(online.read("Q1.json").is_none());
        let offline = WikidataLookup::new(Some(dir.clone()), true);
        assert!(offline.read("Q1.json").is_some());
        offline.clear_cache().unwrap();
    }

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
