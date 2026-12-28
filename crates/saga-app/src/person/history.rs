//! The history a person lived through, for "Their life" on the sheet: the lines `saga_calc::history` chooses, in words. A Saga addition, Gramps has nothing like it (`port/notes.md`, M9; the user's design of 2026-12-26).
//!
//! Building the lines only reads the tables of the computer (`saga_calc::history::store`); Wikidata is asked when the user presses the button of the sheet or runs the preloading tool, on a thread of its own ([`search`]).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use saga_calc::ReadDb;
use saga_calc::history::fetch::{HistorySource, Outcome, fetch};
use saga_calc::history::places::{AreaLine, AreaRef, Known, item, known, tree_areas, visits};
use saga_calc::history::store::Store;
use saga_calc::history::{AreaEvents, AreaKind, HistoryEvent, Shown, WORLD, Ymd, select};
use saga_calc::tool::wikidata::{LookupError, LookupState, LookupStatus};
use saga_date::Date;
use saga_model::person::Person;
use saga_net::wikidata::WikidataLookup;

use crate::failure::Failure;
use crate::i18n::tr;
use crate::person::life::{age_span, birth_of, bounds, death_of};
use crate::tools::model::places::LookupProgress;

/// A line of history on the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryLine {
    /// The Wikidata item of the event.
    pub id: String,
    /// Where it stands among the events of the person (`Date::get_sort_value` of its start).
    pub sort: i64,
    /// "1914–1918", or the year alone.
    pub years: String,
    /// The ages of the person during it: "22–26 years".
    pub age: Option<String>,
    pub title: String,
    /// Where it comes from: "France", "World".
    pub scope: String,
    /// What took place near the person as a part of it: "Aisne: Battle of Guise, …".
    pub summary: Option<String>,
    /// Its dates in full, for the panel.
    pub dates: String,
    /// The local events in the order of time, with their year, for the panel.
    pub local: Vec<(String, String)>,
    /// Its article on Wikipedia, in the language of the interface when there is one.
    pub link: String,
}

/// The history of a sheet, and what is still to ask.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SheetHistory {
    pub lines: Vec<HistoryLine>,
    /// The areas Wikidata was never asked about, the world among them.
    pub missing: Vec<AreaRef>,
    /// Every area of the person, the world first: what "Search again" asks.
    pub areas: Vec<AreaRef>,
    /// The names of the countries and regions among `missing`: "Aisne, France".
    pub missing_names: String,
    /// The names of the countries and regions of the person that have an answer.
    pub known_names: String,
    /// The day of the oldest answer, in words.
    pub asked: Option<String>,
}

fn date_of(day: Ymd) -> Date {
    Date::from_ymd(day.year, day.month, day.day)
}

fn written(day: Ymd) -> String {
    crate::ui::date_input::written(&date_of(day))
}

fn names(areas: &[&AreaRef]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for area in areas {
        if !area.name().is_empty() && !names.contains(&area.name()) {
            names.push(area.name());
        }
    }
    names.join(", ")
}

/// A name of Wikidata as a title: French labels start in lowercase ("guerre de Sécession").
fn capital(label: &str) -> String {
    let mut letters = label.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The most local events named on the line itself; the panel has them all.
const IN_SUMMARY: usize = 3;

fn line(
    shown: &Shown,
    language: &str,
    names: &BTreeMap<String, String>,
    birth: Option<&Date>,
    death: Option<&Date>,
) -> HistoryLine {
    let event = &shown.event;
    let name = |area: &String| {
        if area == WORLD {
            tr("World")
        } else {
            names.get(area).cloned().unwrap_or_default()
        }
    };
    let mut scope: Vec<String> = Vec::new();
    for area in &shown.areas {
        let name = name(area);
        if !name.is_empty() && !scope.contains(&name) {
            scope.push(name);
        }
    }
    let start = date_of(event.start);
    let end = event.end.map(date_of);
    // The ages stop at the death of the person.
    let until = match (end.as_ref().unwrap_or(&start), death) {
        (end, Some(death)) if death.get_sort_value() < end.get_sort_value() => death,
        (end, _) => end,
    };
    let from = match birth {
        Some(birth) if birth.get_sort_value() > start.get_sort_value() => birth,
        _ => &start,
    };
    let mut by_time: Vec<&HistoryEvent> = shown.local.iter().map(|(_, e)| e).collect();
    by_time.sort_by_key(|e| (e.start.year, e.start.month, e.start.day));
    let summary = shown.local.first().map(|(area, _)| {
        let here: Vec<&str> = shown
            .local
            .iter()
            .filter(|(a, _)| a == area)
            .map(|(_, e)| e.label(language))
            .collect();
        let mut text = here[..here.len().min(IN_SUMMARY)].join(", ");
        if shown.local.len() > IN_SUMMARY.min(here.len()) {
            text.push_str(", …");
        }
        tr("%(place)s: %(events)s")
            .replace("%(place)s", &name(area))
            .replace("%(events)s", &text)
    });
    HistoryLine {
        id: event.id.clone(),
        sort: start.get_sort_value(),
        years: match event.end {
            Some(end) if end.year != event.start.year => {
                format!("{}–{}", event.start.year, end.year)
            }
            _ => event.start.year.to_string(),
        },
        age: birth.and_then(|birth| age_span(birth, from, until)),
        title: capital(event.label(language)),
        scope: scope.join(", "),
        summary,
        dates: match event.end {
            Some(end) => format!("{} – {}", written(event.start), written(end)),
            None => written(event.start),
        },
        local: by_time
            .into_iter()
            .map(|e| (e.start.year.to_string(), e.label(language).to_owned()))
            .collect(),
        link: format!(
            "https://www.wikidata.org/wiki/Special:GoToLinkedPage/{}wiki/{}",
            if language.starts_with("fr") {
                "fr"
            } else {
                "en"
            },
            event.id
        ),
    }
}

/// The year of today, from the clock the tests fix.
fn this_year() -> i64 {
    saga_calc::alive::today().get_year()
}

/// The history of a person, from the tables: no request is made.
pub fn build(db: &dyn ReadDb, person: &Person, store: &Store) -> SheetHistory {
    let Ok(visits) = visits(db, person) else {
        return SheetHistory::default();
    };
    let birth = birth_of(db, person).map(|e| e.date);
    let death = death_of(db, person).map(|e| e.date);
    let birth_bounds = birth.as_ref().and_then(bounds);
    let death_bounds = death.as_ref().and_then(bounds);
    // Without a birth, the life starts at the first event that has a place.
    let first = match (birth_bounds, visits.first()) {
        (Some((first, ..)), _) => first,
        (None, Some(visit)) => (visit.year, 1, 1),
        (None, None) => return SheetHistory::default(),
    };
    // Without a death, it lasts as long as a life can, and not beyond today.
    let last = match death_bounds {
        Some((_, last, _)) => last,
        None => {
            let most = match crate::settings::get_int("behavior.max-age-prob-alive") {
                0 => 110,
                years => years,
            };
            ((first.0 + most).min(this_year()), 12, 31)
        }
    };
    let Ok(Known {
        stops,
        names: area_names,
        missing,
        asked_at,
    }) = known(store, &visits)
    else {
        return SheetHistory::default();
    };
    let mut events = AreaEvents::new();
    let mut ids: Vec<(String, AreaKind)> = vec![(WORLD.to_owned(), AreaKind::World)];
    for stop in &stops {
        for area in &stop.areas {
            let kind = store
                .area_kind(area)
                .ok()
                .flatten()
                .unwrap_or(AreaKind::Country);
            if !ids.iter().any(|(id, _)| id == area) {
                ids.push((area.clone(), kind));
            }
        }
    }
    for (id, kind) in ids {
        if let Ok(list) = store.events(&id)
            && !list.is_empty()
        {
            events.insert(id, (kind, list));
        }
    }
    let hidden = store.hidden().unwrap_or_default();
    let language = crate::i18n::current_language();
    let lines = select((first, last), &stops, &events, &hidden)
        .iter()
        .map(|shown| {
            line(
                shown,
                &language,
                &area_names,
                birth.as_ref(),
                death.as_ref(),
            )
        })
        .collect();
    let mut areas = vec![AreaRef::world()];
    for area in visits.iter().flat_map(|v| &v.areas) {
        if !areas.contains(area) {
            areas.push(area.clone());
        }
    }
    let waiting: Vec<&AreaRef> = missing.iter().collect();
    // A name that is no item of Wikidata has no history to show.
    let answered: Vec<&AreaRef> = areas
        .iter()
        .filter(|a| !missing.contains(a) && area_names.values().any(|name| name == a.name()))
        .collect();
    SheetHistory {
        lines,
        missing_names: names(&waiting),
        known_names: names(&answered),
        asked: asked_at.map(|secs| {
            let (year, month, day) =
                saga_date::gcalendar::gregorian_ymd(2_440_588 + secs.div_euclid(86_400));
            crate::ui::date_input::written(&Date::from_ymd(year, month, day))
        }),
        missing,
        areas,
    }
}

/// Makes what answers the questions: Wikidata, or a test's.
pub type SourceMaker = Arc<dyn Fn() -> Box<dyn HistorySource + Send> + Send + Sync>;

/// Wikidata, with the cache of the places for the names.
pub fn wikidata_source() -> SourceMaker {
    Arc::new(|| {
        Box::new(WikidataLookup::new(
            Some(WikidataLookup::default_cache()),
            false,
        ))
    })
}

/// A search that runs, for the sheet and for the preloading tool: where it stands, and what stops it.
#[derive(Debug, Clone, Default)]
pub struct Job {
    pub status: LookupStatus,
    stop: Arc<AtomicBool>,
}

impl Job {
    /// End the search after the area it is at.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// What its progress line says now.
    pub fn progress(&self) -> LookupProgress {
        search_progress(&self.status.lock(), Instant::now())
    }
}

/// How long a request runs before the progress line says that Wikidata is at work.
const SLOW: Duration = Duration::from_secs(3);

/// What the progress line of a search says of `state` at `now`: the areas done and the one it is at, the requests, and why nothing moves (a pause Wikidata asks for, or a question it works on, which can take a minute).
pub fn search_progress(state: &LookupState, now: Instant) -> LookupProgress {
    let name = if state.current.is_empty() {
        tr("World")
    } else {
        state.current.clone()
    };
    let working = state
        .asked
        .map(|asked| now.saturating_duration_since(asked))
        .filter(|since| *since >= SLOW)
        .map(|since| {
            tr("Wikidata has been working on the answer for %d s: a country can take several minutes.")
                .replace("%d", &since.as_secs().to_string())
        });
    LookupProgress {
        title: tr("%(done)d of %(total)d places searched · %(name)s…")
            .replace("%(done)d", &state.done.to_string())
            .replace("%(total)d", &state.total.to_string())
            .replace("%(name)s", &name),
        counts: crate::tools::model::places::counts_text(state),
        pause: crate::tools::model::places::pause_text(state, now),
        working,
        share: (state.done as f32 / state.total.max(1) as f32).clamp(0.05, 1.),
    }
}

/// What the preloading tool says at `now` of a search that `error` ended.
pub fn stopped_text(error: &LookupError, now: SystemTime) -> String {
    match error {
        LookupError::Refused { until } if *until <= now => tr(
            "The wait Wikidata asked for is over. What was found is kept: run the search again for the rest.",
        ),
        _ => tr("%s. What was found is kept: run the search again later for the rest.")
            .replace("%s", &crate::tools::model::places::lookup_error_text(error)),
    }
}

/// Ask for `areas` and keep the answers in the tables at `path`: to call on a thread of its own. `job` says where it stands and stops it.
pub fn search(
    path: &std::path::Path,
    maker: &SourceMaker,
    areas: &[AreaRef],
    again: bool,
    job: &Job,
) -> Result<Outcome, Failure> {
    let mut store = Store::open(path)?;
    let mut source = maker();
    source.watch(job.status.clone());
    job.status.lock().total = areas.len();
    let now = saga_db::clock::time() as i64;
    fetch(
        &mut store,
        source.as_mut(),
        areas,
        again,
        now,
        &mut |index, area| {
            let mut state = job.status.lock();
            state.done = index;
            state.current = area.name().to_owned();
            drop(state);
            !job.stopping()
        },
    )
    .map_err(Failure::from)
}

/// What the tables have of an area, for the preloading tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AreaState {
    /// Asked, with the number of its events.
    Found(usize),
    /// Never asked, or more than six months ago.
    ToSearch,
    /// The last question failed.
    Failed(String),
    /// A name of a title that is no country and no region on Wikidata.
    Unknown,
}

/// A line of the preloading tool: an area the people of the tree lived in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AreaRow {
    pub area: AreaRef,
    /// The number of people who have an event there; `None` for the world.
    pub people: Option<usize>,
    pub state: AreaState,
}

impl AreaRow {
    /// Whether a run of the tool asks for it.
    pub fn to_search(&self) -> bool {
        matches!(self.state, AreaState::ToSearch | AreaState::Failed(_))
    }
}

/// Keep the item of the names that the tree itself says, so that nobody asks Wikidata for them and the sheets of flat places find the history of their area.
fn learn_names(lines: &[AreaLine], store: &mut Store) {
    let now = saga_db::clock::time() as i64;
    for line in lines {
        let AreaRef::Item { id, .. } = &line.area else {
            continue;
        };
        for name in &line.names {
            if let Ok(None) = item(store, name) {
                let _ = store.save_name(name.kind(), &name.name_key(), Some(id), now);
            }
        }
    }
}

/// The areas of a tree with what the tables have of each, the world first: no request is made.
pub fn tree_rows(db: &dyn ReadDb, store: &mut Store) -> Vec<AreaRow> {
    let lines =
        tree_areas(db, &|area| item(store, area).ok().flatten().flatten()).unwrap_or_default();
    learn_names(&lines, store);
    let store = &*store;
    let now = saga_db::clock::time() as i64;
    let state = |area: &AreaRef| match item(store, area) {
        Ok(Some(Some(id))) => match store.request(&id) {
            Ok(Some(request)) => match request.result {
                Ok(found) if !request.stale(now) => AreaState::Found(found),
                Ok(_) => AreaState::ToSearch,
                Err(error) => AreaState::Failed(error),
            },
            _ => AreaState::ToSearch,
        },
        Ok(Some(None)) => AreaState::Unknown,
        _ => AreaState::ToSearch,
    };
    let world = AreaRef::world();
    let mut rows = vec![AreaRow {
        state: state(&world),
        area: world,
        people: None,
    }];
    for line in lines {
        rows.push(AreaRow {
            state: state(&line.area),
            area: line.area,
            people: Some(line.people),
        });
    }
    rows
}
