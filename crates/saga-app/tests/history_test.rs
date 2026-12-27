//! The history of a person's places on their sheet (`saga_app::history`, `saga_calc::history`), headless: the box "With history", the question before Wikidata is asked, the lines among the events, the panel of a line and "Hide this event". Wikidata is a test's (`FakeWikidata`): no network.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_calc::history::fetch::{HistorySource, SourceError};
use saga_calc::tool::wikidata::{Claim, Entity as Item, Rank};
use serde_json::{Value, json};

/// Wikidata: the United States are Q30, they have one war, and the world one pandemic.
struct FakeWikidata(Arc<AtomicUsize>, Arc<Mutex<()>>);

fn row(id: &str, name: &str, start: &str, end: &str, battles: &str) -> Value {
    json!({
        "i": {"value": format!("http://www.wikidata.org/entity/{id}")},
        "n": {"value": "120"},
        "m": {"value": battles},
        "s": {"value": format!("{start}T00:00:00Z")},
        "e": {"value": format!("{end}T00:00:00Z")},
        "en": {"value": name},
    })
}

impl HistorySource for FakeWikidata {
    fn sparql(&mut self, query: &str) -> Result<Value, SourceError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        // A test holds the gate to keep a question under way.
        drop(self.1.lock());
        let rows = if query.contains("Q12184") {
            vec![row(
                "Q486633",
                "pandemic of 1889–1890",
                "1889-05-01",
                "1890-12-01",
                "0",
            )]
        } else if query.contains("Q198.") {
            vec![row(
                "Q8676",
                "American Civil War",
                "1861-04-12",
                "1865-04-09",
                "380",
            )]
        } else {
            Vec::new()
        };
        Ok(json!({"results": {"bindings": rows}}))
    }

    fn by_name(&mut self, name: &str, _language: &str) -> Result<Vec<String>, SourceError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(if name == "USA" {
            vec!["Q30".to_owned()]
        } else {
            Vec::new()
        })
    }

    fn entities(&mut self, ids: &[String]) -> Result<Vec<Item>, SourceError> {
        Ok(ids
            .iter()
            .map(|id| Item {
                id: id.clone(),
                instance_of: vec![Claim {
                    item: "Q6256".to_owned(),
                    rank: Rank::Normal,
                    start: None,
                    end: None,
                }],
                ..Item::default()
            })
            .collect())
    }
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    let point = cx.debug_bounds(id).expect(id).center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
}

async fn open(
    cx: &mut TestAppContext,
    tag: &str,
) -> (
    Entity<Workspace>,
    VisualTestContext,
    TempDir,
    Arc<AtomicUsize>,
) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let dir = TempDir::new(tag);
    let path = example_saga(&dir.file("example.saga"));
    let window = cx
        .update(|cx| {
            let size = gpui::size(gpui::px(1440.), gpui::px(6000.));
            let options = gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    gpui::Point::default(),
                    size,
                ))),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut cx).unwrap();
    let tree = session::open_tree(&path, false).unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let counter = requests.clone();
    let tables = dir.file("history.sqlite");
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.history_path = tables;
        ws.history_source =
            Arc::new(move || Box::new(FakeWikidata(counter.clone(), Arc::default())));
        ws.set_tree(tree, window, cx);
        // The box is remembered for the whole process: another test of this file may have ticked it before this window was made.
        ws.set_sheet_with_history(false, cx);
    });
    cx.run_until_parked();
    (workspace, cx, dir, requests)
}

/// The home person of the example tree was born in 1855 and died in 1911, in the United States.
#[gpui::test]
async fn the_sheet_shows_the_history_once_it_is_searched(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, requests) = open(cx, "history-sheet").await;
    // Nothing of history before the box is ticked, and nothing asked.
    assert!(cx.debug_bounds("sheet-with-history").is_some());
    assert!(cx.debug_bounds("sheet-history-ask").is_none());
    click(&mut cx, "sheet-with-history");
    // Ticking the box asks nothing either: it says what was not searched, with the button.
    assert_eq!(requests.load(Ordering::Relaxed), 0);
    assert!(cx.debug_bounds("sheet-history-ask").is_some());
    let history = workspace.read_with(&cx, |ws, _| ws.sheet_history().cloned().unwrap());
    assert!(history.lines.is_empty());
    assert!(history.missing_names.starts_with("USA"));
    assert_eq!(history.asked, None);

    click(&mut cx, "sheet-history-search");
    // The search runs on a thread of its own.
    for _ in 0..200 {
        if workspace.read_with(&cx, |ws, _| !ws.sheet_history().unwrap().lines.is_empty()) {
            break;
        }
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let history = workspace.read_with(&cx, |ws, _| ws.sheet_history().cloned().unwrap());
    let lines: Vec<(&str, &str, Option<&str>, &str)> = history
        .lines
        .iter()
        .map(|l| {
            (
                l.title.as_str(),
                l.years.as_str(),
                l.age.as_deref(),
                l.scope.as_str(),
            )
        })
        .collect();
    assert_eq!(
        lines,
        [
            ("American Civil War", "1861–1865", Some("5–9 years"), "USA"),
            (
                // A name of Wikidata gets its capital.
                "Pandemic of 1889–1890",
                "1889–1890",
                Some("33–35 years"),
                "World"
            ),
        ]
    );
    assert!(history.missing.is_empty());
    assert_eq!(history.known_names, "USA");
    assert!(history.asked.is_some());
    assert!(cx.debug_bounds("sheet-history-ask").is_none());
    assert!(cx.debug_bounds("sheet-history-source").is_some());
    // The lines stand among the events of the life, in the order of time.
    let war = cx.debug_bounds("life-history-Q8676").unwrap();
    let flu = cx.debug_bounds("life-history-Q486633").unwrap();
    let birth = cx.debug_bounds("life0").unwrap();
    assert!(birth.origin.y < war.origin.y && war.origin.y < flu.origin.y);

    // Another look at the sheet asks nothing more: the tables answer.
    let asked = requests.load(Ordering::Relaxed);
    click(&mut cx, "sheet-with-history");
    assert!(cx.debug_bounds("life-history-Q8676").is_none());
    click(&mut cx, "sheet-with-history");
    assert!(cx.debug_bounds("life-history-Q8676").is_some());
    assert_eq!(requests.load(Ordering::Relaxed), asked);

    // A click opens the panel of a line; "Hide this event" takes the line away, for good.
    assert!(cx.debug_bounds("history-Q8676-hide").is_none());
    click(&mut cx, "history-Q8676");
    assert!(cx.debug_bounds("history-Q8676-read").is_some());
    click(&mut cx, "history-Q8676-hide");
    assert!(cx.debug_bounds("life-history-Q8676").is_none());
    assert!(cx.debug_bounds("life-history-Q486633").is_some());
    let titles: Vec<String> = workspace.read_with(&cx, |ws, _| {
        ws.sheet_history()
            .unwrap()
            .lines
            .iter()
            .map(|l| l.title.clone())
            .collect()
    });
    assert_eq!(titles, ["Pandemic of 1889–1890"]);
}

/// "Preload the history of the places" lists the areas of the tree, asks Wikidata for those the tables do not have, and a second run has nothing left to ask.
#[gpui::test]
async fn the_tool_preloads_the_history_of_the_tree(cx: &mut TestAppContext) {
    use saga_app::history::AreaState;
    use saga_app::tools::ToolId;
    let (workspace, mut cx, _dir, requests) = open(cx, "history-tool").await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    workspace.update(&mut cx, |ws, cx| {
        ws.set_section(saga_app::shell::Section::Tools, cx)
    });
    tools.update(&mut cx, |v, cx| v.open(ToolId::History, cx));
    cx.run_until_parked();
    let rows = tools.read_with(&cx, |v, _| v.history.clone().unwrap());
    // The world first, then the countries, then the regions; nothing was asked to list them.
    assert_eq!(rows[0].people, None);
    // The example tree has flat places: the tool says which one puts them in order.
    assert!(cx.debug_bounds("history-flat").is_some());
    let usa = rows
        .iter()
        .position(|row| row.area.name() == "USA")
        .unwrap();
    assert_eq!(rows[usa].area.kind(), saga_calc::history::AreaKind::Country);
    assert!(rows[usa].people.unwrap() > 100);
    assert!(rows.iter().all(|row| row.state == AreaState::ToSearch));
    assert_eq!(requests.load(Ordering::Relaxed), 0);

    tools.update(&mut cx, |v, cx| v.search_history(cx));
    cx.run_until_parked();
    assert!(tools.read_with(&cx, |v, _| v.history_running()));
    assert!(cx.debug_bounds("history-progress").is_some());
    assert!(cx.debug_bounds("history-stop").is_some());
    for _ in 0..2000 {
        if tools.read_with(&cx, |v, _| !v.history_running()) {
            break;
        }
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let (rows, outcome) = tools.read_with(&cx, |v, _| {
        (
            v.history.clone().unwrap(),
            v.history_outcome.clone().unwrap().unwrap(),
        )
    });
    assert_eq!(rows[0].state, AreaState::Found(1));
    assert_eq!(rows[usa].state, AreaState::Found(1));
    // The other names of the example tree are no country and no region of the test's Wikidata.
    let others = rows
        .iter()
        .enumerate()
        .filter(|(index, _)| ![0, usa].contains(index));
    assert!(others.clone().count() > 10);
    assert!(
        others
            .into_iter()
            .all(|(_, row)| row.state == AreaState::Unknown)
    );
    assert_eq!(
        (outcome.asked, outcome.events, outcome.stopped),
        (2, 2, None)
    );
    assert!(rows.iter().all(|row| !row.to_search()));

    // The sheet then shows the history without a question.
    workspace.update_in(&mut cx, |ws, _, cx| ws.set_sheet_with_history(true, cx));
    cx.run_until_parked();
    let history = workspace.read_with(&cx, |ws, _| ws.sheet_history().cloned().unwrap());
    assert_eq!(history.lines.len(), 2);
    assert!(history.missing.is_empty());

    // A second run asks nothing.
    let asked = requests.load(Ordering::Relaxed);
    tools.update(&mut cx, |v, cx| v.search_history(cx));
    cx.run_until_parked();
    assert!(tools.read_with(&cx, |v, _| !v.history_running()));
    assert_eq!(requests.load(Ordering::Relaxed), asked);
}

/// While Wikidata answers, the sheet shows the search as a running tool: the bar, and "Stop", which ends it after the place it is at and keeps what was found.
#[gpui::test]
async fn the_sheet_shows_the_search_and_stops_it(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, requests) = open(cx, "history-stop").await;
    let gate = Arc::new(Mutex::new(()));
    let (counter, held) = (requests.clone(), gate.clone());
    workspace.update(&mut cx, |ws, _| {
        ws.history_source = Arc::new(move || Box::new(FakeWikidata(counter.clone(), held.clone())));
    });
    click(&mut cx, "sheet-with-history");
    let closed = gate.lock().unwrap();
    click(&mut cx, "sheet-history-search");
    assert!(cx.debug_bounds("sheet-history-searching").is_some());
    assert!(cx.debug_bounds("sheet-history-progress").is_some());
    assert!(cx.debug_bounds("sheet-history-ask").is_none());
    // The first question, that of the world, is under way.
    for _ in 0..1000 {
        if requests.load(Ordering::Relaxed) > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    click(&mut cx, "sheet-history-stop");
    assert!(workspace.read_with(&cx, |ws, _| ws.history_running()));
    drop(closed);
    for _ in 0..1000 {
        if workspace.read_with(&cx, |ws, _| !ws.history_running()) {
            break;
        }
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(cx.debug_bounds("sheet-history-searching").is_none());
    // The world was answered and is kept; the country was not asked, and still can be.
    let history = workspace.read_with(&cx, |ws, _| ws.sheet_history().cloned().unwrap());
    assert_eq!(requests.load(Ordering::Relaxed), 1);
    assert_eq!(history.lines.len(), 1);
    assert!(history.missing_names.starts_with("USA"));
    assert!(cx.debug_bounds("sheet-history-ask").is_some());
}

/// The progress line of a search says the places done, the one it is at, and why nothing moves: a pause, or a question Wikidata works on.
#[test]
fn the_search_says_where_it_stands_and_why_it_waits() {
    use saga_app::history::search_progress;
    use saga_calc::tool::wikidata::{LookupState, PauseReason};
    use std::time::{Duration, Instant};
    saga_app::i18n::init_language("en_US");
    let start = Instant::now();
    let mut state = LookupState {
        done: 1,
        total: 4,
        current: "France".to_owned(),
        requests: 2,
        asked: Some(start),
        ..LookupState::default()
    };
    let line = search_progress(&state, start + Duration::from_secs(1));
    assert_eq!(line.title, "1 of 4 places searched · France…");
    assert_eq!(line.counts, "2 requests sent, 0 answers from the cache");
    assert_eq!((line.share, line.pause, line.working), (0.25, None, None));
    let line = search_progress(&state, start + Duration::from_secs(42));
    assert!(line.working.unwrap().contains("for 42 s"));
    state.asked = None;
    state.attempt = 2;
    state.pause = Some((start + Duration::from_secs(12), PauseReason::SlowDown));
    let line = search_progress(&state, start);
    assert_eq!(
        line.pause.as_deref(),
        Some("Wikidata asks to slow down: pause, attempt 2 of 6 in 12 s")
    );
    assert_eq!(line.working, None);
    // The rest Saga takes by itself is no failed attempt.
    state.pause = Some((start + Duration::from_secs(9), PauseReason::Rest));
    assert_eq!(
        search_progress(&state, start).pause.as_deref(),
        Some("Pause of 9 s between two questions, so as not to press Wikidata")
    );
    // The world has no name, and the bar shows from the start.
    let line = search_progress(
        &LookupState {
            total: 3,
            ..LookupState::default()
        },
        start,
    );
    assert_eq!(line.title, "0 of 3 places searched · World…");
    assert!(line.share > 0.);
}

/// A refusal of Wikidata says when it ends, with its day, and once that is past, that the search can go on: the message of the day before does not read as a refusal of today.
#[test]
fn a_refusal_says_when_it_ends_then_that_it_is_over() {
    use saga_app::history::stopped_text;
    use saga_calc::tool::wikidata::LookupError;
    use std::time::{Duration, UNIX_EPOCH};
    saga_app::i18n::init_language("en_US");
    // 2026-12-26 at noon, UTC: the hour shown is the computer's.
    // The end falls within the minute before: the hour shown is not before it.
    let until = UNIX_EPOCH + Duration::from_secs(1_798_286_380);
    let error = LookupError::Refused { until };
    let hour = saga_db::clock::strftime_at(1_798_286_400, "%H:%M");
    let text = stopped_text(&error, until - Duration::from_secs(600));
    assert!(
        text.starts_with(&format!("Wikidata asks to wait until {hour} on ")),
        "{text}"
    );
    assert!(text.contains("2026"), "{text}");
    assert!(text.ends_with(". What was found is kept: run the search again later for the rest."));
    assert_eq!(
        stopped_text(&error, until),
        "The wait Wikidata asked for is over. What was found is kept: run the search again for the rest."
    );
    assert!(stopped_text(&LookupError::Status(503), until).contains("(HTTP 503)"));
}
