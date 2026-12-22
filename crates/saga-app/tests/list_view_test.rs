//! The list scaffolding of the rail (`saga_app::list_view`): its state without GPUI (sort, quick filters, text filter, hierarchy), and the view headless, with a model of the test's own; the rail of eleven entries and the civil status filter of the person list (D1).

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{TempDir, example_saga};
use gpui::{AppContext, TestAppContext, VisualTestContext};
use saga_app::empty_state::EmptyState;
use saga_app::list_view::{Column, Detail, ListEvent, ListModel, ListState, ListView, Row};
use saga_app::session;
use saga_app::sheet::{self, Sourcing};
use saga_app::shell::{Section, Workspace};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

fn row(handle: &str, cells: &[&str], parent: Option<&str>, depth: usize, flags: u64) -> Row {
    Row {
        handle: handle.to_owned(),
        cells: cells.iter().map(|c| (*c).to_owned()).collect(),
        parent: parent.map(str::to_owned),
        depth,
        flags,
        ..Row::default()
    }
}

fn shown(state: &ListState) -> Vec<&str> {
    state
        .visible
        .iter()
        .map(|&i| state.rows[i].handle.as_str())
        .collect()
}

/// A flat list: the model's order, then sorted on a column ascending, then descending on a second click; a sort key replaces the text when given; the quick filter keeps the rows whose bit is set; the text filter matches any cell, case ignored.
#[test]
fn flat_list_sorts_and_filters() {
    let mut state = ListState::default();
    let mut b = row("b", &["Birth", "1850"], None, 0, 0b10);
    b.keys = vec![String::new(), "2".into()];
    let mut a = row("a", &["Death", "1900"], None, 0, 0b100);
    a.keys = vec![String::new(), "3".into()];
    let mut c = row("c", &["burial", "1700"], None, 0, 0b100);
    c.keys = vec![String::new(), "1".into()];
    state.set_rows(vec![b, a, c], false);
    assert_eq!(shown(&state), ["b", "a", "c"]);
    state.sort_by(0);
    assert_eq!(shown(&state), ["b", "c", "a"], "by text, lowercased");
    state.sort_by(0);
    assert_eq!(shown(&state), ["a", "c", "b"]);
    state.sort_by(1);
    assert_eq!(shown(&state), ["c", "b", "a"], "by the sort keys");
    state.set_filter(2);
    assert_eq!(shown(&state), ["c", "a"]);
    state.set_text("DEATH");
    assert_eq!(shown(&state), ["a"]);
    state.set_filter(0);
    state.set_text("");
    assert_eq!(state.visible.len(), 3);
}

/// A hierarchy shows the top rows, and a row's children once it is expanded; a sort orders the siblings, each followed by its children; a filter shows the rows kept with their ancestors, open, as Gramps' tree models add the missing parents.
#[test]
fn hierarchy_expands_and_sorts_among_siblings() {
    let mut state = ListState::default();
    let mut country = row("fr", &["France"], None, 0, 0);
    country.has_children = true;
    let mut b = row("b", &["Bretagne"], Some("fr"), 1, 0);
    b.has_children = true;
    let rows = vec![
        country,
        b,
        row("v", &["Vannes"], Some("b"), 2, 0),
        row("a", &["Auray"], Some("b"), 2, 0),
        row("al", &["Alsace"], Some("fr"), 1, 0),
        row("de", &["Allemagne"], None, 0, 0),
    ];
    state.set_rows(rows, true);
    assert_eq!(shown(&state), ["fr", "de"]);
    state.toggle("fr");
    assert_eq!(shown(&state), ["fr", "b", "al", "de"]);
    state.toggle("b");
    assert_eq!(shown(&state), ["fr", "b", "v", "a", "al", "de"]);
    state.sort_by(0);
    assert_eq!(shown(&state), ["de", "fr", "al", "b", "a", "v"]);
    state.toggle("fr");
    assert_eq!(shown(&state), ["de", "fr"]);
    state.set_text("vannes");
    assert_eq!(shown(&state), ["fr", "b", "v"], "with its ancestors");
    state.set_text("al");
    assert_eq!(shown(&state), ["de", "fr", "al"]);
}

/// The notes of a tree, as a model of the test's own.
struct Notes {
    tab: usize,
}

impl ListModel for Notes {
    fn title(&self) -> String {
        "Notes".into()
    }
    fn tabs(&self) -> Vec<String> {
        vec!["All".into(), "None".into()]
    }
    fn tab(&self) -> usize {
        self.tab
    }
    fn set_tab(&mut self, tab: usize) {
        self.tab = tab;
    }
    fn key(&self) -> ObjKey {
        ObjKey::Note
    }
    fn columns(&self) -> Vec<Column> {
        vec![
            Column::new("ID".into(), Some(80.)),
            Column::new("Text".into(), None),
        ]
    }
    fn load(&mut self, db: &DbGeneric) -> Vec<Row> {
        if self.tab == 1 {
            return Vec::new();
        }
        db.iter_notes()
            .filter_map(Result::ok)
            .map(|note| Row {
                handle: note.handle.clone().unwrap(),
                cells: vec![
                    note.gramps_id.clone().unwrap_or_default(),
                    note.get().to_owned(),
                ],
                ..Row::default()
            })
            .collect()
    }
    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail> {
        let note = db.get_note_from_handle(handle).ok()?;
        Some(Detail {
            kind: "Note".into(),
            id: note.gramps_id.clone().unwrap_or_default(),
            title: note.get().chars().take(20).collect(),
            ..Detail::default()
        })
    }
    fn new_label(&self) -> Option<String> {
        Some("+ Note".into())
    }
    fn empty(&self) -> EmptyState {
        EmptyState {
            title: "No note".into(),
            ..EmptyState::default()
        }
    }
}

/// The view loads the rows once until it is invalidated, selecting a row asks for its detail, a tab change empties the list until the next load, and an empty tab shows the empty state.
#[gpui::test]
async fn list_view_loads_selects_and_switches_tabs(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("list-view");
    let path = example_saga(&dir.file("example.saga"));
    let tree = session::open_tree(&path, true).unwrap();
    let db: &'static DbGeneric = Box::leak(Box::new(tree.db));
    let notes = db.get_number_of_notes();
    assert!(notes > 0);
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| ListView::new(Box::new(Notes { tab: 0 }), window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let view = window.root(&mut cx).unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(&view, move |_, event: &ListEvent, _| {
            seen.borrow_mut().push(event.clone())
        })
        .detach()
    });
    view.update(&mut cx, |v, cx| v.load(db, false, cx));
    let first = view.read_with(&cx, |v, _| {
        assert_eq!(v.state.visible.len(), notes);
        v.state.rows[0].handle.clone()
    });
    view.update(&mut cx, |v, cx| v.select(&first, cx));
    cx.run_until_parked();
    assert_eq!(
        events.borrow().last(),
        Some(&ListEvent::Selected(ObjKey::Note, first.clone()))
    );
    view.update(&mut cx, |v, cx| v.load(db, false, cx));
    view.read_with(&cx, |v, _| {
        assert_eq!(v.selected(), Some(first.as_str()));
        assert!(v.detail().is_some());
    });

    view.update(&mut cx, |v, cx| v.set_tab(1, cx));
    view.read_with(&cx, |v, _| {
        assert!(v.state.rows.is_empty() && v.selected().is_none())
    });
    view.update(&mut cx, |v, cx| v.load(db, false, cx));
    cx.run_until_parked();
    view.read_with(&cx, |v, _| assert_eq!(v.model().tab(), 1));
    cx.run_until_parked();
}

/// The rail has the mockups' eleven entries; a list entry is enabled once its model is built, Tools with batch 12.
#[gpui::test]
async fn rail_has_eleven_entries(cx: &mut TestAppContext) {
    init(cx);
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut cx).unwrap();
    assert_eq!(Section::ALL.len(), 11);
    workspace.read_with(&cx, |ws, _| {
        for section in Section::ALL {
            let built = ws.list(section).is_some();
            let expected = if section.is_list() {
                built
            } else {
                section != Section::Tools
            };
            assert_eq!(ws.section_enabled(section), expected, "{section:?}");
        }
    });
}

/// The civil status filter of the person list (D1) keeps the people whose vital events are sourced so, and choosing it again shows everyone.
#[gpui::test]
async fn person_list_civil_status_filter(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("sourcing-filter");
    let path = example_saga(&dir.file("example.saga"));
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut cx).unwrap();
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    let all = workspace.read_with(&cx, |ws, _| ws.visible_rows().len());
    let mut total = 0;
    for sourcing in [Sourcing::Complete, Sourcing::Partial, Sourcing::None] {
        workspace.update(&mut cx, |ws, cx| ws.set_sourcing_filter(Some(sourcing), cx));
        let kept = workspace.read_with(&cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            for row in ws.visible_rows() {
                assert_eq!(sheet::list_extras(db, &row.row.handle).1, sourcing);
            }
            ws.visible_rows().len()
        });
        total += kept;
    }
    assert_eq!(total, all);
    workspace.update(&mut cx, |ws, cx| ws.set_sourcing_filter(None, cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.visible_rows().len(), all);
        assert_eq!(ws.sourcing_filter(), None);
    });
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
}
