//! The history of a person's places on their sheet (`saga_app::history`, `saga_calc::history`), headless: the box "With history", the question before Wikidata is asked, the lines among the events, the panel of a line and "Hide this event". Wikidata is a test's (`FakeWikidata`): no network.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_calc::history::fetch::{HistorySource, SourceError};
use saga_calc::tool::wikidata::{Claim, Entity as Item, Rank};
use serde_json::{Value, json};

/// Wikidata: the United States are Q30, they have one war, and the world one pandemic.
struct FakeWikidata(Arc<AtomicUsize>);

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
        let rows = if query.contains("Q12184") {
            vec![row(
                "Q486633",
                "1889–1890 pandemic",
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
        ws.history_source = Arc::new(move || Box::new(FakeWikidata(counter.clone())));
        ws.set_tree(tree, window, cx);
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
                "1889–1890 pandemic",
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
    assert_eq!(titles, ["1889–1890 pandemic"]);
}
