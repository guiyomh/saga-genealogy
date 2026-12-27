//! The Wikidata lookup of "Normalise places": a Saga addition, Gramps has no such tool (`port/plans/normalize-places.md`, `port/notes.md`).
//!
//! [`WikidataLookup`] answers what [`saga_calc::tool::normalizeplaces::resolve`] asks ([`PlaceLookup`]) from Wikidata's API (the query service `query.wikidata.org/sparql` for the items that hold a code; the API `www.wikidata.org/w/api.php`, `wbsearchentities` and `wbgetentities`, for the rest), one request at a time, and keeps every answer in a cache directory, so that a second run works offline. Only place names and codes are sent, never people.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use flate2::read::ZlibDecoder;
use saga_calc::tool::wikidata::{
    Entity, LookupError, LookupStatus, PauseReason, PlaceLookup, trim,
};
use saga_db::file::md5_hex;
use serde_json::{Value, json};
use ureq::Body;
use ureq::http::Response;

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
    pace: Pace,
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

/// The least time between two questions to the query service, from one start to the next: since its outage of 2026 Wikimedia allows some clients one a minute, and refuses the next one for 17 minutes. A little more than that minute, for the time a question travels.
const QUERY_SPACING: Duration = Duration::from_secs(65);
/// The longest rest after a question to the query service.
const LONGEST_REST: Duration = Duration::from_secs(60);
/// The rests worth a word in the progress line.
const TOLD_REST: Duration = Duration::from_secs(2);

/// The longest wait Saga makes by itself after a refusal, in seconds: past it, Wikidata has set the client aside, and asking again sooner makes that last.
const LONGEST_WAIT: u64 = 120;

/// When Wikidata may be asked again.
#[derive(Debug, Default)]
struct Turn {
    /// The earliest next request, and the earliest next question to the query service.
    next: Option<Instant>,
    next_query: Option<Instant>,
    /// Until when a service, by its address, refuses everything: the query service and the API of the names each have their own limits. A time of the clock, which goes on while the computer sleeps.
    refused_until: BTreeMap<String, SystemTime>,
}

impl Turn {
    /// How long to wait at `now` before a request to `url`.
    fn wait(&self, url: &str, now: Instant) -> Duration {
        let query = self.next_query.filter(|_| url == SPARQL);
        self.next
            .max(query)
            .map(|next| next.saturating_duration_since(now))
            .unwrap_or_default()
    }

    /// Note that a request to `url` sent at `sent` ended at `now`. The query service allows a client one question a minute ([`QUERY_SPACING`]), and 60 seconds of work in every 60: resting as long as the question took uses half of that at most.
    fn done(&mut self, url: &str, sent: Instant, now: Instant) {
        self.next = self.next.max(Some(now + SPACING));
        if url == SPARQL {
            let rest = now.duration_since(sent).min(LONGEST_REST);
            self.next_query = Some((now + rest).max(sent + QUERY_SPACING));
        }
    }

    /// The end of the refusal of `url` under way at `now`.
    fn refusal(&self, url: &str, now: SystemTime) -> Option<SystemTime> {
        let until = self.refused_until.get(url).copied();
        until.filter(|until| *until > now)
    }
}

/// The turn, shared by the searches: the one that holds it is the only one to ask.
#[derive(Clone, Default)]
struct Pace(Arc<Mutex<Turn>>);

impl Pace {
    fn lock(&self) -> MutexGuard<'_, Turn> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Wikidata sees one client, whatever the number of searches: they all take their turn here.
static PACE: LazyLock<Pace> = LazyLock::new(Pace::default);

/// The seconds a `Retry-After` asks for. Wikimedia writes them with decimals at times ("11.000"); a header that cannot be read asks for the longest wait Saga makes, never for none.
fn retry_after(header: &str) -> u64 {
    match header.trim().parse::<f64>() {
        Ok(seconds) if seconds.is_finite() && seconds >= 0. => seconds.ceil() as u64,
        _ => LONGEST_WAIT,
    }
}

/// The reason Wikimedia's error page gives for a refusal: "Error: 429, <reason> at <date>".
fn refusal_reason(page: &str) -> Option<&str> {
    let (_, reason) = page.split_once("Error: 429, ")?;
    let end = reason.find(['<', '\n']).unwrap_or(reason.len());
    Some(reason[..end].trim())
}

/// What to do after a `429`, `502`, `503` or `504`.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    /// Ask again after this wait.
    Again(Duration),
    /// Ask nothing more before this wait is over.
    Refused(Duration),
    /// Give the request up.
    GiveUp,
}

/// The seconds to wait before attempt `attempt + 1`, after a `429`, `502`, `503` or `504` that asks for `asked` seconds (`Retry-After`); or that the request is given up: after five attempts, and at once when the wait asked is longer than [`LONGEST_WAIT`], which is never cut short.
fn wait_after(asked: Option<u64>, attempt: u64) -> Next {
    match asked {
        // A day at most, should the header be absurd.
        Some(seconds) if seconds > LONGEST_WAIT => {
            Next::Refused(Duration::from_secs(seconds.min(24 * 3600)))
        }
        _ if attempt > 5 => Next::GiveUp,
        Some(seconds) => Next::Again(Duration::from_secs(seconds)),
        None => Next::Again(Duration::from_secs(5 * attempt)),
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

/// The compressions Wikimedia's robot policy asks its clients to accept, as https://www.wikidata.org/wiki/Wikidata:Data_access writes them. Left to itself `ureq` says `gzip` alone, and the query service then refuses the request.
const ENCODINGS: &str = "gzip,deflate";

/// The text of an answer, `limit` bytes at most. `ureq` opens `gzip`; `deflate`, which it does not know, is opened here.
fn text(response: &mut Response<Body>, limit: u64) -> Result<String, ureq::Error> {
    let deflate = response
        .headers()
        .get("content-encoding")
        .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"deflate"));
    let body = response.body_mut().with_config().limit(limit);
    if !deflate {
        return body.read_to_string();
    }
    let mut text = String::new();
    let read = ZlibDecoder::new(body.reader())
        .take(limit + 1)
        .read_to_string(&mut text)?;
    if read as u64 > limit {
        return Err(ureq::Error::BodyExceedsLimit(limit));
    }
    Ok(text)
}

/// Where Wikimedia can reach the authors of Saga: its policy asks every client for a contact.
const HOME: &str = "https://github.com/guiyomh/saga-genealogy";

/// The User-Agent Wikimedia's policy asks for: the client, its version, how to reach its authors, what it does, how to reach its user when they gave an email, the library.
pub fn user_agent(contact: Option<&str>) -> String {
    let contact = contact.map(|c| format!("; {c}")).unwrap_or_default();
    format!(
        "Saga/{} ({HOME}; genealogy software{contact}) ureq/3",
        env!("CARGO_PKG_VERSION")
    )
}

/// What a request gave.
enum Answer {
    Value(Value),
    /// To ask again after this wait, for this reason.
    Later(Duration, PauseReason),
}

impl WikidataLookup {
    /// A lookup that caches in `cache` (none: no cache).
    pub fn new(cache: Option<PathBuf>, offline: bool) -> Self {
        WikidataLookup {
            cache,
            offline,
            agent: None,
            contact: contact(saga_calc::utils_config::get_researcher().get_email()),
            pace: PACE.clone(),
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
                .accept_encoding(ENCODINGS)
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

    /// One request to `url`, in its turn; a `429`, `502`, `503` or `504`, or an API error that says the servers are busy, waits (as `Retry-After` says) and tries again, five times at most; a wait asked of more than two minutes ends the request ([`wait_after`]), and no other is sent before it is over.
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
            let (wait, reason) = match self.ask_once(url, params, attempt + 1)? {
                Answer::Value(value) => return Ok(value),
                Answer::Later(wait, reason) => (wait, reason),
            };
            attempt += 1;
            self.pause(wait, reason, attempt + 1);
        }
    }

    /// Wait for the turn, then send the request once: attempt number `attempt`.
    fn ask_once(
        &mut self,
        url: &str,
        params: &[(&str, &str)],
        attempt: u64,
    ) -> Result<Answer, LookupError> {
        let pace = self.pace.clone();
        let mut turn = pace.lock();
        if let Some(until) = turn.refusal(url, SystemTime::now()) {
            return Err(LookupError::Refused { until });
        }
        let wait = turn.wait(url, Instant::now());
        if wait >= TOLD_REST {
            self.pause(wait, PauseReason::Rest, attempt);
        } else {
            std::thread::sleep(wait);
        }
        let sent = Instant::now();
        let answer = self.send(url, params, attempt);
        turn.done(url, sent, Instant::now());
        match &answer {
            // The other searches wait too.
            Ok(Answer::Later(wait, _)) => turn.next = turn.next.max(Some(Instant::now() + *wait)),
            Err(LookupError::Refused { until }) => {
                turn.refused_until.insert(url.to_owned(), *until);
            }
            _ => {}
        }
        answer
    }

    fn send(
        &mut self,
        url: &str,
        params: &[(&str, &str)],
        attempt: u64,
    ) -> Result<Answer, LookupError> {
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
        let unreachable = |e: &dyn std::fmt::Display| LookupError::Unreachable(e.to_string());
        let mut response = request.call().map_err(|e| unreachable(&e))?;
        let status = response.status().as_u16();
        if matches!(status, 429 | 502 | 503 | 504) {
            let asked = response
                .headers()
                .get("retry-after")
                .map(|v| retry_after(v.to_str().unwrap_or_default()));
            let page = text(&mut response, 100_000).unwrap_or_default();
            log::warn!(
                "Wikidata: HTTP {status}, Retry-After {asked:?} s, attempt {attempt}: {}",
                refusal_reason(&page).unwrap_or("no reason given")
            );
            let reason = if status == 429 {
                PauseReason::SlowDown
            } else {
                PauseReason::Unavailable(status)
            };
            return match wait_after(asked, attempt) {
                Next::Again(wait) => Ok(Answer::Later(wait, reason)),
                Next::Refused(wait) => Err(LookupError::Refused {
                    until: SystemTime::now() + wait,
                }),
                Next::GiveUp => Err(LookupError::Status(status)),
            };
        }
        if status != 200 {
            return Err(LookupError::Status(status));
        }
        let body = text(&mut response, 100_000_000).map_err(|e| unreachable(&e))?;
        let value: Value = serde_json::from_str(&body).map_err(|e| unreachable(&e))?;
        let Some(error) = value.get("error") else {
            return Ok(Answer::Value(value));
        };
        let code = error
            .get("code")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if code != "maxlag" && !code.contains("too-busy") {
            return Err(LookupError::Other(format!("Wikidata: {error}")));
        }
        match wait_after(None, attempt) {
            Next::Again(wait) => Ok(Answer::Later(wait, PauseReason::Busy)),
            _ => Err(LookupError::Busy),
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
        let seconds = Duration::from_secs;
        // A short wait is made, as asked.
        assert_eq!(wait_after(Some(30), 1), Next::Again(seconds(30)));
        assert_eq!(wait_after(None, 2), Next::Again(seconds(10)));
        // A long one ends the request at once: asking again sooner would make the refusal last.
        assert_eq!(wait_after(Some(1000), 1), Next::Refused(seconds(1000)));
        // Five attempts at most.
        assert_eq!(wait_after(Some(30), 6), Next::GiveUp);
    }

    #[test]
    fn a_retry_after_that_cannot_be_read_still_makes_saga_wait() {
        assert_eq!(retry_after("1000"), 1000);
        assert_eq!(retry_after(" 11.000 "), 11);
        assert_eq!(retry_after("0.2"), 1);
        for odd in ["Sun, 27 Dec 2026 19:14:00 GMT", "", "-5", "NaN"] {
            assert_eq!(retry_after(odd), LONGEST_WAIT, "{odd}");
        }
    }

    #[test]
    fn the_reason_of_a_refusal_is_read() {
        let page = "<p>Upstream caches: cp1 int<br>Error: 429, Aggressively rate-limiting to 1 req / min at Sun, 27 Dec 2026 19:16:35 GMT<br><details>";
        assert_eq!(
            refusal_reason(page),
            Some("Aggressively rate-limiting to 1 req / min at Sun, 27 Dec 2026 19:16:35 GMT")
        );
        assert_eq!(refusal_reason("<h1>Too many requests</h1>"), None);
    }

    #[test]
    fn the_query_service_gets_one_question_a_minute_and_rests_after_a_long_one() {
        let sent = Instant::now();
        let seconds = Duration::from_secs;
        let mut turn = Turn::default();
        assert_eq!(turn.wait(SPARQL, sent), Duration::ZERO);
        // A quick answer: the next question waits for the minute, counted from the question.
        let now = sent + seconds(5);
        turn.done(SPARQL, sent, now);
        assert_eq!(turn.wait(SPARQL, now), QUERY_SPACING - seconds(5));
        assert_eq!(turn.wait(SPARQL, sent + QUERY_SPACING), Duration::ZERO);
        // The API of the names is another service: only the least time between two requests.
        assert_eq!(turn.wait(API, now), SPACING);
        // A long one: Saga rests as long as it took, a minute at most.
        let now = sent + seconds(40);
        turn.done(SPARQL, sent, now);
        assert_eq!(turn.wait(SPARQL, now), seconds(40));
        let now = sent + seconds(110);
        turn.done(SPARQL, sent, now);
        assert_eq!(turn.wait(SPARQL, now), LONGEST_REST);
    }

    /// A server that answers one request with this status and these headers, then `body`; it gives the head of the request.
    fn answering(head: &'static str, body: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
        use std::io::Write;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let root = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buf = [0u8; 4096];
            while !request.ends_with(b"\r\n\r\n") {
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0, "the request stops before its end");
                request.extend_from_slice(&buf[..n]);
            }
            let answer = format!(
                "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(answer.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
            String::from_utf8(request).unwrap().to_lowercase()
        });
        (root, server)
    }

    #[test]
    fn both_compressions_wikimedia_asks_for_are_accepted_and_read() {
        use std::io::Write;
        let json = br#"{"boolean": true}"#;
        let level = flate2::Compression::default();
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), level);
        gzip.write_all(json).unwrap();
        let mut deflate = flate2::write::ZlibEncoder::new(Vec::new(), level);
        deflate.write_all(json).unwrap();
        for (head, body) in [
            ("200 OK", json.to_vec()),
            ("200 OK\r\nContent-Encoding: gzip", gzip.finish().unwrap()),
            (
                "200 OK\r\nContent-Encoding: deflate",
                deflate.finish().unwrap(),
            ),
        ] {
            let (root, server) = answering(head, body);
            let mut lookup = WikidataLookup {
                pace: Pace::default(),
                ..WikidataLookup::new(None, false)
            };
            assert_eq!(
                lookup.get_from(&root, &[]),
                Ok(json!({"boolean": true})),
                "{head}"
            );
            let request = server.join().unwrap();
            assert!(
                request.contains("\r\naccept-encoding: gzip,deflate\r\n"),
                "{request}"
            );
        }
    }

    #[test]
    fn no_search_asks_again_before_the_end_of_a_refusal() {
        let (root, server) = answering("429 Too Many Requests\r\nRetry-After: 1000", Vec::new());
        let pace = Pace::default();
        let lookup = || WikidataLookup {
            pace: pace.clone(),
            ..WikidataLookup::new(None, false)
        };
        let mut first = lookup();
        let refused = first.get_from(&root, &[]).unwrap_err();
        let LookupError::Refused { until } = refused else {
            panic!("{refused:?}");
        };
        let left = until.duration_since(SystemTime::now()).unwrap();
        assert!((990..=1000).contains(&left.as_secs()), "{left:?}");
        server.join().unwrap();
        // The server is gone: a request would fail otherwise. Another search is told the same, and sends nothing.
        let mut second = lookup();
        assert_eq!(second.get_from(&root, &[]), Err(refused));
        assert_eq!((first.requests, second.requests), (1, 0));
        // Another service of Wikidata is still asked: the names of places are not held back by a refusal of the query service.
        assert_eq!(pace.lock().refusal(API, SystemTime::now()), None);
        // Once the wait is over, Wikidata is asked again.
        pace.lock()
            .refused_until
            .insert(root.clone(), SystemTime::now() - Duration::from_secs(1));
        assert!(matches!(
            second.get_from(&root, &[]),
            Err(LookupError::Unreachable(_))
        ));
        assert_eq!(second.requests, 1);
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
        assert!(agent.ends_with(
            "(https://github.com/guiyomh/saga-genealogy; genealogy software; a@example.org) ureq/3"
        ));
        // Without an email, Wikimedia can still reach the authors of Saga.
        assert!(
            user_agent(None).ends_with(
                "(https://github.com/guiyomh/saga-genealogy; genealogy software) ureq/3"
            )
        );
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
