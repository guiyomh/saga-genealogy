//! The tables of history: what Wikidata said of each area, kept on the computer and shared by every tree, so that an area is asked once whoever lived there (the user's design of 2026-12-26; `port/notes.md`, M9).
//!
//! One SQLite file beside the trees, `history.sqlite` in Saga's data directory; a tree's own `.saga` file holds none of it. `event` has the events, `area` the areas, `link` which event belongs to which area, `request` what was asked and when, so that an area with no event is not asked again. `name` remembers which item a place name is, `class` which of Wikidata's classes a region's history keeps, and `hidden` the events the user does not want to see.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use super::{AreaKind, Category, HistoryEvent, Ymd};

/// How long an answer is good for: after six months the preloading tool asks again, as for the places (`saga_net::wikidata::MAX_AGE`). A sheet shows an older answer all the same.
pub const MAX_AGE: i64 = 183 * 24 * 3600;

/// Why the tables could not be read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        StoreError(error.to_string())
    }
}

/// What was asked about an area, the last time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// When, in seconds since 1970.
    pub asked_at: i64,
    /// The number of events found, or why the request failed.
    pub result: Result<usize, String>,
}

impl Request {
    /// Whether the area has to be asked: the request failed, or is older than [`MAX_AGE`].
    pub fn stale(&self, now: i64) -> bool {
        self.result.is_err() || now - self.asked_at > MAX_AGE
    }
}

/// The tables, open.
pub struct Store {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS event (
    id TEXT PRIMARY KEY, label_fr TEXT NOT NULL, label_en TEXT NOT NULL,
    start_year INTEGER NOT NULL, start_month INTEGER NOT NULL, start_day INTEGER NOT NULL,
    end_year INTEGER, end_month INTEGER, end_day INTEGER,
    sitelinks INTEGER NOT NULL, parents TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS area (id TEXT PRIMARY KEY, kind TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS link (
    area TEXT NOT NULL, event TEXT NOT NULL, category TEXT NOT NULL,
    battles INTEGER NOT NULL, places TEXT NOT NULL, PRIMARY KEY (area, event));
CREATE TABLE IF NOT EXISTS request (
    area TEXT PRIMARY KEY, asked_at INTEGER NOT NULL, found INTEGER, error TEXT);
CREATE TABLE IF NOT EXISTS name (
    kind TEXT NOT NULL, name TEXT NOT NULL, area TEXT, asked_at INTEGER NOT NULL,
    PRIMARY KEY (kind, name));
CREATE TABLE IF NOT EXISTS class (id TEXT PRIMARY KEY, kept INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS hidden (event TEXT PRIMARY KEY);
";

fn join(ids: &[String]) -> String {
    ids.join(" ")
}

fn split(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

impl Store {
    /// The file of the process: `history.sqlite` in Saga's data directory (`USER_DATA`).
    pub fn default_path() -> PathBuf {
        PathBuf::from(&crate::config::user_dirs().user_data).join("history.sqlite")
    }

    /// Open the tables at `path`, creating the file and its directory when they are not there.
    pub fn open(path: &Path) -> Result<Store, StoreError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| StoreError(e.to_string()))?;
        }
        Self::prepare(Connection::open(path)?)
    }

    /// Tables in memory, for the tests.
    pub fn in_memory() -> Result<Store, StoreError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(conn: Connection) -> Result<Store, StoreError> {
        // A sheet reads while the preloading tool writes.
        conn.busy_timeout(Duration::from_secs(10))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Store { conn })
    }

    /// What was last asked about an area; `None` when it was never asked.
    pub fn request(&self, area: &str) -> Result<Option<Request>, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT asked_at, found, error FROM request WHERE area = ?1",
                params![area],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, Option<i64>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .optional()?;
        Ok(row.map(|(asked_at, found, error)| Request {
            asked_at,
            result: match (found, error) {
                (Some(found), None) => Ok(usize::try_from(found).unwrap_or_default()),
                (_, error) => Err(error.unwrap_or_default()),
            },
        }))
    }

    /// Keep the answer about an area: its events replace those it had.
    pub fn save_area(
        &mut self,
        area: &str,
        kind: AreaKind,
        events: &[HistoryEvent],
        now: i64,
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO area (id, kind) VALUES (?1, ?2)",
            params![area, kind.code()],
        )?;
        tx.execute("DELETE FROM link WHERE area = ?1", params![area])?;
        for event in events {
            tx.execute(
                "INSERT OR REPLACE INTO event (id, label_fr, label_en, start_year, start_month, start_day, end_year, end_month, end_day, sitelinks, parents) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    event.id,
                    event.label_fr,
                    event.label_en,
                    event.start.year,
                    event.start.month,
                    event.start.day,
                    event.end.map(|e| e.year),
                    event.end.map(|e| e.month),
                    event.end.map(|e| e.day),
                    event.sitelinks,
                    join(&event.parents),
                ],
            )?;
            tx.execute(
                "INSERT OR REPLACE INTO link (area, event, category, battles, places) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![area, event.id, event.category.code(), event.battles, join(&event.places)],
            )?;
        }
        tx.execute(
            "DELETE FROM event WHERE id NOT IN (SELECT event FROM link)",
            [],
        )?;
        tx.execute(
            "INSERT OR REPLACE INTO request (area, asked_at, found, error) VALUES (?1, ?2, ?3, NULL)",
            params![area, now, i64::try_from(events.len()).unwrap_or(i64::MAX)],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Keep that asking about an area failed. What it had stays.
    pub fn save_failure(
        &mut self,
        area: &str,
        kind: AreaKind,
        error: &str,
        now: i64,
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO area (id, kind) VALUES (?1, ?2)",
            params![area, kind.code()],
        )?;
        tx.execute(
            "INSERT OR REPLACE INTO request (area, asked_at, found, error) VALUES (?1, ?2, NULL, ?3)",
            params![area, now, error],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The events of an area, in the order of their dates.
    pub fn events(&self, area: &str) -> Result<Vec<HistoryEvent>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT e.id, e.label_fr, e.label_en, e.start_year, e.start_month, e.start_day, e.end_year, e.end_month, e.end_day, e.sitelinks, e.parents, l.category, l.battles, l.places FROM link l JOIN event e ON e.id = l.event WHERE l.area = ?1 ORDER BY e.start_year, e.start_month, e.start_day, e.id",
        )?;
        let rows = statement.query_map(params![area], |row| {
            let end_year: Option<i64> = row.get(6)?;
            Ok(HistoryEvent {
                id: row.get(0)?,
                label_fr: row.get(1)?,
                label_en: row.get(2)?,
                start: Ymd {
                    year: row.get(3)?,
                    month: row.get(4)?,
                    day: row.get(5)?,
                },
                end: match end_year {
                    Some(year) => Some(Ymd {
                        year,
                        month: row.get::<_, Option<i64>>(7)?.unwrap_or_default(),
                        day: row.get::<_, Option<i64>>(8)?.unwrap_or_default(),
                    }),
                    None => None,
                },
                sitelinks: row.get(9)?,
                parents: split(&row.get::<_, String>(10)?),
                category: Category::from_code(&row.get::<_, String>(11)?)
                    .unwrap_or(Category::Local),
                battles: row.get(12)?,
                places: split(&row.get::<_, String>(13)?),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// What an area is, when the tables know it.
    pub fn area_kind(&self, area: &str) -> Result<Option<AreaKind>, StoreError> {
        let kind: Option<String> = self
            .conn
            .query_row(
                "SELECT kind FROM area WHERE id = ?1",
                params![area],
                |row| row.get(0),
            )
            .optional()?;
        Ok(kind.and_then(|k| AreaKind::from_code(&k)))
    }

    /// The item a place name was found to be: `None` when the name was never looked up, `Some(None)` when no item was found for it.
    pub fn name(&self, kind: AreaKind, name: &str) -> Result<Option<Option<String>>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT area FROM name WHERE kind = ?1 AND name = ?2",
                params![kind.code(), name],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?)
    }

    /// Keep which item a place name is, or that it is none.
    pub fn save_name(
        &mut self,
        kind: AreaKind,
        name: &str,
        area: Option<&str>,
        now: i64,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO name (kind, name, area, asked_at) VALUES (?1, ?2, ?3, ?4)",
            params![kind.code(), name, area, now],
        )?;
        Ok(())
    }

    /// Whether a region's history keeps a class of Wikidata; `None` when it was never asked.
    pub fn class(&self, id: &str) -> Result<Option<bool>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT kept FROM class WHERE id = ?1", params![id], |row| {
                row.get::<_, bool>(0)
            })
            .optional()?)
    }

    pub fn save_classes(&mut self, classes: &[(String, bool)]) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        for (id, kept) in classes {
            tx.execute(
                "INSERT OR REPLACE INTO class (id, kept) VALUES (?1, ?2)",
                params![id, kept],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The events the user does not want to see.
    pub fn hidden(&self) -> Result<BTreeSet<String>, StoreError> {
        let mut statement = self.conn.prepare("SELECT event FROM hidden")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Hide an event on every sheet, or show it again.
    pub fn set_hidden(&mut self, event: &str, hidden: bool) -> Result<(), StoreError> {
        if hidden {
            self.conn.execute(
                "INSERT OR IGNORE INTO hidden (event) VALUES (?1)",
                params![event],
            )?;
        } else {
            self.conn
                .execute("DELETE FROM hidden WHERE event = ?1", params![event])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(id: &str, year: i64) -> HistoryEvent {
        HistoryEvent {
            id: id.to_owned(),
            label_fr: format!("{id} fr"),
            label_en: format!("{id} en"),
            start: Ymd {
                year,
                month: 7,
                day: 28,
            },
            end: Some(Ymd {
                year: year + 4,
                month: 0,
                day: 0,
            }),
            sitelinks: 269,
            category: Category::War,
            parents: vec!["Q1".to_owned(), "Q2".to_owned()],
            battles: 122,
            places: Vec::new(),
        }
    }

    #[test]
    fn an_area_keeps_its_events_and_its_request() {
        let mut store = Store::in_memory().unwrap();
        assert_eq!(store.request("Q142").unwrap(), None);
        let mut day = event("Q5", 1900);
        day.end = None;
        day.category = Category::Local;
        day.places = vec!["Q10".to_owned()];
        store
            .save_area(
                "Q142",
                AreaKind::Country,
                &[event("Q361", 1914), day.clone()],
                1000,
            )
            .unwrap();
        assert_eq!(store.events("Q142").unwrap(), [day, event("Q361", 1914)]);
        assert_eq!(store.area_kind("Q142").unwrap(), Some(AreaKind::Country));
        let request = store.request("Q142").unwrap().unwrap();
        assert_eq!(
            request,
            Request {
                asked_at: 1000,
                result: Ok(2)
            }
        );
        assert!(!request.stale(1000 + MAX_AGE));
        assert!(request.stale(1001 + MAX_AGE));
        assert!(store.events("Q31").unwrap().is_empty());
    }

    #[test]
    fn two_areas_share_an_event_and_a_new_answer_replaces_the_old() {
        let mut store = Store::in_memory().unwrap();
        let mut in_belgium = event("Q361", 1914);
        in_belgium.battles = 47;
        store
            .save_area(
                "Q142",
                AreaKind::Country,
                &[event("Q361", 1914), event("Q46083", 1870)],
                1,
            )
            .unwrap();
        store
            .save_area("Q31", AreaKind::Country, &[in_belgium.clone()], 2)
            .unwrap();
        assert_eq!(store.events("Q31").unwrap(), [in_belgium]);
        assert_eq!(store.events("Q142").unwrap()[1].battles, 122);
        // France asked again, with one war less: the war Belgium has stays for Belgium.
        store
            .save_area("Q142", AreaKind::Country, &[event("Q46083", 1870)], 3)
            .unwrap();
        assert_eq!(store.events("Q142").unwrap().len(), 1);
        assert_eq!(store.events("Q31").unwrap().len(), 1);
        // An area with nothing is remembered as asked.
        store.save_area("Q3093", AreaKind::Region, &[], 4).unwrap();
        assert_eq!(store.request("Q3093").unwrap().unwrap().result, Ok(0));
    }

    #[test]
    fn a_failure_keeps_what_the_area_had() {
        let mut store = Store::in_memory().unwrap();
        store
            .save_area("Q142", AreaKind::Country, &[event("Q361", 1914)], 1)
            .unwrap();
        store
            .save_failure("Q142", AreaKind::Country, "too long", 2)
            .unwrap();
        let request = store.request("Q142").unwrap().unwrap();
        assert_eq!(request.result, Err("too long".to_owned()));
        assert!(request.stale(2));
        assert_eq!(store.events("Q142").unwrap().len(), 1);
    }

    #[test]
    fn names_classes_and_hidden_events_are_remembered() {
        let dir = std::env::temp_dir().join(format!("saga-history-store-{}", std::process::id()));
        let path = dir.join("sub").join("history.sqlite");
        {
            let mut store = Store::open(&path).unwrap();
            assert_eq!(store.name(AreaKind::Country, "france").unwrap(), None);
            store
                .save_name(AreaKind::Country, "france", Some("Q142"), 1)
                .unwrap();
            store
                .save_name(AreaKind::Region, "nullepart", None, 1)
                .unwrap();
            store
                .save_classes(&[("Q178561".to_owned(), true), ("Q34442".to_owned(), false)])
                .unwrap();
            store.set_hidden("Q361", true).unwrap();
            store.set_hidden("Q362", true).unwrap();
            store.set_hidden("Q362", false).unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(
            store.name(AreaKind::Country, "france").unwrap(),
            Some(Some("Q142".to_owned()))
        );
        assert_eq!(
            store.name(AreaKind::Region, "nullepart").unwrap(),
            Some(None)
        );
        assert_eq!(store.name(AreaKind::Region, "france").unwrap(), None);
        assert_eq!(store.class("Q178561").unwrap(), Some(true));
        assert_eq!(store.class("Q34442").unwrap(), Some(false));
        assert_eq!(store.class("Q1").unwrap(), None);
        assert_eq!(
            store.hidden().unwrap().into_iter().collect::<Vec<_>>(),
            ["Q361"]
        );
        drop(store);
        let _ = std::fs::remove_dir_all(dir);
    }
}
