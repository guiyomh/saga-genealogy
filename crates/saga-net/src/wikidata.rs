//! The Wikidata lookup of "Normalise places": a Saga addition, Gramps has no such tool (`port/plans/normalize-places.md`, `port/notes.md`).
//!
//! [`WikidataLookup`] answers what [`saga_calc::tool::normalizeplaces::resolve`] asks ([`PlaceLookup`]) from Wikidata's API (the query service `query.wikidata.org/sparql` for the items that hold a code; the API `www.wikidata.org/w/api.php`, `wbsearchentities` and `wbgetentities`, for the rest), one request at a time, and keeps every answer in a cache directory, so that a second run works offline. Only place names and codes are sent, never people.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use saga_calc::tool::wikidata::{
    Entity, LookupError, LookupStatus, PauseReason, PlaceLookup, trim,
};
use saga_db::file::md5_hex;
use serde_json::{Value, json};

use crate::http;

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
pub(crate) const SPARQL: &str = "https://query.wikidata.org/sparql";
/// The least time between two requests.
const SPACING: Duration = Duration::from_millis(400);
/// How long an answer is kept: after six months it is asked again, so that a correction on Wikidata reaches the tree. Offline, an older answer still serves.
pub const MAX_AGE: Duration = Duration::from_secs(183 * 24 * 3600);
/// The most items in one `wbgetentities`.
const BATCH: usize = 50;

/// The longest wait Saga makes by itself after a refusal, in seconds: past it, Wikidata has set the client aside, and asking again sooner makes that last.
const LONGEST_WAIT: u64 = 120;

/// The seconds to wait before attempt `attempt + 1`, after a `429`, `502`, `503` or `504` that asks for `asked` seconds (`Retry-After`); or why the request is given up: after five attempts, and at once when the wait asked is longer than [`LONGEST_WAIT`], which is never cut short.
pub(crate) fn wait_after(
    status: u16,
    asked: Option<u64>,
    attempt: u64,
) -> Result<u64, LookupError> {
    match asked {
        Some(seconds) if seconds > LONGEST_WAIT => Err(LookupError(format!(
            "Wikidata: HTTP {status}, retry after {} min",
            seconds.div_ceil(60)
        ))),
        _ if attempt > 5 => Err(LookupError(format!("Wikidata: HTTP {status}"))),
        Some(seconds) => Ok(seconds),
        None => Ok(5 * attempt),
    }
}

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
            contact: contact(saga_calc::utils_config::get_researcher().get_email()),
            last: None,
            requests: 0,
            status: LookupStatus::default(),
        }
    }

    /// The cache under Saga's user cache directory: `<USER_CACHE>/wikidata`.
    pub fn default_cache() -> PathBuf {
        PathBuf::from(&saga_calc::config::user_dirs().user_cache).join("wikidata")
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
            http::config(15, 120, &user_agent(contact.as_deref()))
                .http_status_as_error(false)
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
            state.asked = None;
        }
        std::thread::sleep(wait);
        self.status.lock().pause = None;
    }

    /// One request to `url`, spaced from the last; a `429`, `502`, `503` or `504`, or an API error that says the servers are busy, waits (as `Retry-After` says) and tries again, five times at most; a wait asked of more than two minutes ends the request ([`wait_after`]).
    pub(crate) fn get_from(
        &mut self,
        url: &str,
        params: &[(&str, &str)],
    ) -> Result<Value, LookupError> {
        let answer = self.ask(url, params);
        self.status.lock().asked = None;
        answer
    }

    fn ask(&mut self, url: &str, params: &[(&str, &str)]) -> Result<Value, LookupError> {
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
            {
                let mut state = self.status.lock();
                state.requests += 1;
                state.asked = Some(Instant::now());
            }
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
                let asked = response
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok());
                let wait = wait_after(status, asked, attempt)?;
                let reason = if status == 429 {
                    PauseReason::SlowDown
                } else {
                    PauseReason::Unavailable(status)
                };
                self.pause(Duration::from_secs(wait), reason, attempt + 1);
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
        // An identifier names a file of the cache: only what Wikidata calls one goes there.
        for id in ids.iter().filter(|id| is_entity_id(id)) {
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
                    if entity.get("missing").is_none() && is_entity_id(id) {
                        self.write(&format!("{id}.json"), &trimmed);
                    }
                    found.extend(Entity::from_json(&trimmed));
                }
            }
        }
        Ok(found)
    }
}

/// A Wikidata identifier: `Q`, `P` or `L`, then digits, as `Q90`. Anything else, from an answer or from a tree, is not used as the name of a file.
fn is_entity_id(id: &str) -> bool {
    let mut chars = id.chars();
    matches!(chars.next(), Some('Q' | 'P' | 'L'))
        && (1..=20).contains(&(id.len() - 1))
        && chars.all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_wait_asked_by_wikidata_is_never_cut_short() {
        // A short wait is made, as asked.
        assert_eq!(wait_after(429, Some(30), 1), Ok(30));
        assert_eq!(wait_after(503, None, 2), Ok(10));
        // A long one ends the request at once: asking again sooner would make the refusal last.
        assert_eq!(
            wait_after(429, Some(1000), 1),
            Err(LookupError(
                "Wikidata: HTTP 429, retry after 17 min".to_owned()
            ))
        );
        // Five attempts at most.
        assert_eq!(
            wait_after(429, Some(30), 6),
            Err(LookupError("Wikidata: HTTP 429".to_owned()))
        );
    }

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

    /// What is not an identifier of Wikidata is never the name of a file of the cache.
    #[test]
    fn only_identifiers_name_cache_files() {
        assert!(is_entity_id("Q90"));
        assert!(is_entity_id("P131"));
        for bad in [
            "", "Q", "q90", "Q9a", "../Q90", "Q90/..", "Q90.json", "Q 90",
        ] {
            assert!(!is_entity_id(bad), "{bad}");
        }
    }
}
