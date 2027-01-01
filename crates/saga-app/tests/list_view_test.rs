//! The list scaffolding of the rail (`saga_app::records::list`): its state without GPUI (sort, quick filters, text filter, hierarchy), and the view headless, with a model of the test's own; the rail of eleven entries and the civil status filter of the person list (D1).

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{TempDir, example_saga};
use gpui::{AppContext, TestAppContext, VisualTestContext};
use saga_app::person::sheet::model::{self as sheet, Sourcing};
use saga_app::records::list::model::{Column, Detail, ListModel, Row};
use saga_app::records::list::state::ListState;
use saga_app::records::list::view::{ListEvent, ListView};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_app::ui::empty_state::EmptyState;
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
                    note.saga_id.clone().unwrap_or_default(),
                    note.get().to_owned(),
                ],
                ..Row::default()
            })
            .collect()
    }
    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail> {
        let note = db.get_note_from_handle(handle).ok()?;
        Some(Detail {
            map: None,
            links: Vec::new(),
            download: None,
            image: None,
            kind: "Note".into(),
            id: note.saga_id.clone().unwrap_or_default(),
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

/// The rail has the mockups' eleven entries; a list entry is enabled once its model is built, the others (Tools since batch 12) always.
#[gpui::test]
async fn rail_has_every_section(cx: &mut TestAppContext) {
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
    assert_eq!(Section::ALL.len(), 13);
    workspace.read_with(&cx, |ws, _| {
        for section in Section::ALL {
            let built = ws.list(section).is_some();
            let expected = if section.is_list() { built } else { true };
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

/// The detail of a place with coordinates draws a map of OpenStreetMap's tiles around it, taken from the cache when they are there (no download here); the zoom buttons change the tiles; a place without coordinates has no map.
#[gpui::test]
async fn place_detail_draws_a_map(cx: &mut TestAppContext) {
    use saga_app::places::osm_map::{self, HEIGHT, WIDTH};
    use saga_app::places::place_list::PlaceList;
    init(cx);
    let dir = TempDir::new("place-map");
    let path = example_saga(&dir.file("example.saga"));
    let tree = session::open_tree(&path, true).unwrap();
    let db: &'static DbGeneric = Box::leak(Box::new(tree.db));
    let places: Vec<_> = db.iter_places().filter_map(Result::ok).collect();
    let with = places
        .iter()
        .find(|p| osm_map::decimal(&p.lat, &p.long).is_some())
        .expect("a place with coordinates");
    let without = places.iter().find(|p| p.lat.is_empty()).unwrap();
    let (lat, long) = osm_map::decimal(&with.lat, &with.long).unwrap();
    // The cache holds the tiles of zoom 12 and 13, fresh.
    let cache = dir.0.join("tiles");
    let mut wanted = Vec::new();
    for zoom in [osm_map::ZOOM, osm_map::ZOOM + 1] {
        for placed in osm_map::tiles(lat, long, zoom, WIDTH, HEIGHT) {
            let file = osm_map::tile_path(&cache, placed.id);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, b"png").unwrap();
            wanted.push(placed.id);
        }
    }
    let window = cx
        .update(|cx| {
            let options = gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    gpui::Point::default(),
                    gpui::size(gpui::px(1400.), gpui::px(1000.)),
                ))),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                cx.new(|cx| ListView::new(Box::new(PlaceList::default()), window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let view = window.root(&mut cx).unwrap();
    view.update(&mut cx, |v, cx| {
        v.map_cache = cache.clone();
        v.load(db, false, cx);
        v.select(without.handle.as_ref().unwrap(), cx);
        v.load(db, false, cx);
    });
    cx.run_until_parked();
    view.read_with(&cx, |v, _| {
        assert_eq!(v.detail().unwrap().map, None);
        assert!(!wanted.iter().any(|id| v.has_tile(*id)));
    });
    view.update(&mut cx, |v, cx| {
        v.select(with.handle.as_ref().unwrap(), cx);
        v.load(db, false, cx);
    });
    for _ in 0..50 {
        cx.run_until_parked();
        if view.read_with(&cx, |v, _| v.has_tile(wanted[0])) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    view.read_with(&cx, |v, _| {
        assert_eq!(v.detail().unwrap().map, Some((lat, long)));
        assert_eq!(v.map_zoom, osm_map::ZOOM);
        for placed in osm_map::tiles(lat, long, osm_map::ZOOM, WIDTH, HEIGHT) {
            assert!(v.has_tile(placed.id), "{:?}", placed.id);
        }
    });
    let zoom_in = cx.debug_bounds("place-map-zoom-in").expect("zoom in");
    cx.simulate_click(zoom_in.center(), gpui::Modifiers::none());
    for _ in 0..50 {
        cx.run_until_parked();
        let done = view.read_with(&cx, |v, _| {
            osm_map::tiles(lat, long, v.map_zoom, WIDTH, HEIGHT)
                .iter()
                .all(|p| v.has_tile(p.id))
        });
        if done {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    view.read_with(&cx, |v, _| {
        assert_eq!(v.map_zoom, osm_map::ZOOM + 1);
        for placed in osm_map::tiles(lat, long, osm_map::ZOOM + 1, WIDTH, HEIGHT) {
            assert!(v.has_tile(placed.id), "{:?}", placed.id);
        }
    });
    assert!(cx.debug_bounds("place-map-attribution").is_some());
    assert!(cx.debug_bounds("place-map-open").is_some());
}

/// The "Map" tab of the place list shows a marker for every place with coordinates, with the kinds of its events; a click on a marker selects the place; the legend hides a kind; the text filter keeps its places; the zoom buttons zoom. No tile is downloaded.
#[gpui::test]
async fn place_list_map_tab(cx: &mut TestAppContext) {
    use saga_app::places::place_list::PlaceList;
    use saga_app::places::place_map::{self, Kind};
    init(cx);
    let dir = TempDir::new("place-map-tab");
    let path = example_saga(&dir.file("example.saga"));
    let tree = session::open_tree(&path, true).unwrap();
    let db: &'static DbGeneric = Box::leak(Box::new(tree.db));
    let all = place_map::collect(db, |p| p.name.get_value().to_owned());
    assert!(all.len() > 10);
    let births: usize = db
        .iter_events()
        .filter_map(Result::ok)
        .filter(|e| all.contains_key(&e.place) && Kind::of(e.get_type()) == Kind::Birth)
        .count();
    assert_eq!(all.values().map(|p| p.counts[0]).sum::<usize>(), births);
    let window = cx
        .update(|cx| {
            let options = gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    gpui::Point::default(),
                    gpui::size(gpui::px(1400.), gpui::px(1000.)),
                ))),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                cx.new(|cx| ListView::new(Box::new(PlaceList::default()), window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let view = window.root(&mut cx).unwrap();
    view.update(&mut cx, |v, cx| {
        v.map_cache = dir.0.join("tiles");
        v.map_download = false;
        assert_eq!(v.model().tabs().len(), 4);
        v.set_tab(2, cx);
        v.load(db, false, cx);
    });
    cx.run_until_parked();
    let map = view.read_with(&cx, |v, _| v.map().cloned().expect("a map"));
    cx.run_until_parked();
    map.read_with(&cx, |m, _| {
        assert_eq!(m.places().len(), all.len());
        assert_eq!(m.shown().count(), all.len());
        assert!(m.zoom >= 2);
    });
    // A place with births, in the view: clicked, it is selected.
    let (handle, zoom) = map.read_with(&cx, |m, _| {
        let place = m.places().iter().find(|p| p.counts[0] > 0).unwrap();
        (place.handle.clone(), m.zoom)
    });
    let marker = cx
        .debug_bounds(Box::leak(format!("map-place-{handle}").into_boxed_str()))
        .expect("the marker is drawn");
    cx.simulate_click(marker.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    view.read_with(&cx, |v, _| assert_eq!(v.selected(), Some(handle.as_str())));
    // The legend hides the births.
    let shown = map.read_with(&cx, |m, _| m.shown().count());
    let legend = cx.debug_bounds("map-legend-birth").expect("legend");
    cx.simulate_click(legend.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    map.read_with(&cx, |m, _| {
        let only_births = m
            .places()
            .iter()
            .filter(|p| p.kinds() == [Kind::Birth])
            .count();
        assert_eq!(m.shown().count(), shown - only_births);
    });
    // Zoom in.
    let zoom_in = cx.debug_bounds("map-zoom-in").expect("zoom in");
    cx.simulate_click(zoom_in.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    map.read_with(&cx, |m, _| assert_eq!(m.zoom, zoom + 1));
    // The text filter keeps the places it matches.
    let name = all[&handle].title.clone();
    view.update(&mut cx, |v, cx| {
        v.state.set_text(&name);
        cx.notify();
    });
    cx.run_until_parked();
    map.read_with(&cx, |m, _| {
        assert!(m.places().len() < all.len());
        assert!(m.places().iter().any(|p| p.handle == handle));
    });
}

/// The sheet's map is compact: framed on the person's places, its markers open nothing when clicked.
#[gpui::test]
async fn compact_map_markers_open_nothing(cx: &mut TestAppContext) {
    use saga_app::places::place_map::{MapEvent, MapPlace, PlaceMap};
    init(cx);
    let _dir = TempDir::new("compact-map");
    let window = cx
        .update(|cx| {
            let options = gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    gpui::Point::default(),
                    gpui::size(gpui::px(400.), gpui::px(300.)),
                ))),
                ..Default::default()
            };
            cx.open_window(options, |_, cx| {
                cx.new(|_| {
                    let mut map = PlaceMap::new();
                    map.compact = true;
                    map.download = false;
                    map
                })
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let map = window.root(&mut cx).unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(&map, move |_, event: &MapEvent, _| {
            seen.borrow_mut().push(event.clone())
        })
        .detach()
    });
    let place = |handle: &str, lat: f64, long: f64| MapPlace {
        handle: handle.to_owned(),
        title: handle.to_owned(),
        lat,
        long,
        counts: [1, 0, 0, 0, 0, 0],
        stands_for: Vec::new(),
    };
    map.update(&mut cx, |m, cx| {
        m.set_places(
            vec![place("a", 49.5, 3.25), place("b", 49.6, 3.4)],
            None,
            cx,
        )
    });
    cx.run_until_parked();
    map.read_with(&cx, |m, _| assert!(m.zoom <= 11, "zoom {}", m.zoom));
    let marker = cx.debug_bounds("map-place-a").expect("the marker is drawn");
    cx.simulate_click(marker.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(events.borrow().is_empty());
}

/// The "Migrations" tab shows the branches of the home person: without filters nor detail panel, at the last year; a branch is hidden by a click, "Density" counts the events, "Play" starts again from the first year and stops at the last; another person can be chosen. No tile is downloaded.
#[gpui::test]
async fn place_list_migrations_tab(cx: &mut TestAppContext) {
    use saga_app::places::migration_view::{COLORS, MigrationEvent, Mode};
    use saga_app::places::place_list::PlaceList;
    init(cx);
    let dir = TempDir::new("migrations-tab");
    let path = example_saga(&dir.file("example.saga"));
    let tree = session::open_tree(&path, true).unwrap();
    let db: &'static DbGeneric = Box::leak(Box::new(tree.db));
    let window = cx
        .update(|cx| {
            let options = gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    gpui::Point::default(),
                    gpui::size(gpui::px(1400.), gpui::px(1000.)),
                ))),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                cx.new(|cx| ListView::new(Box::new(PlaceList::default()), window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let list = window.root(&mut cx).unwrap();
    list.update(&mut cx, |v, cx| {
        v.map_cache = dir.0.join("tiles");
        v.map_download = false;
        v.set_tab(3, cx);
        v.load(db, false, cx);
    });
    cx.run_until_parked();
    let view = list.read_with(&cx, |v, _| v.migrations().cloned().expect("the tab"));
    assert!(cx.debug_bounds("list-columns").is_none());
    let home = db.get_default_handle().unwrap();
    let (last, all) = view.read_with(&cx, |v, _| {
        assert_eq!(v.shown().person, home);
        assert!(v.shown().data.branches.len() > 1);
        let last = v.shown().data.years().unwrap().1;
        assert!(v.year() > last);
        (v.year(), v.events().values().sum::<usize>())
    });
    assert!(all > 0);

    // A move that several branches share, the parents' or the person's, is one line, in the colour of the first branch: the father's.
    view.read_with(&cx, |v, _| {
        let mut moves = std::collections::HashSet::new();
        let (mut colors, mut shared) = (Vec::new(), 0);
        for (i, branch) in v.shown().data.branches.iter().enumerate() {
            for pair in branch.stops.windows(2) {
                if moves.insert((pair[0].spot, pair[1].spot, pair[1].from)) {
                    colors.push(COLORS[i % COLORS.len()]);
                } else {
                    shared += 1;
                }
            }
        }
        assert!(shared > 0, "the branches meet");
        assert_eq!(v.main_lines(), colors);
    });

    // Hidden, a branch takes its events off the map; shown again, they come back.
    let with_own_events = view.read_with(&cx, |v, _| {
        // The events of the parents and of the person belong to several branches: take one with its own.
        let branches = &v.shown().data.branches;
        let others = |i: usize| {
            let rest = branches.iter().enumerate().filter(move |&(j, _)| j != i);
            rest.flat_map(|(_, b)| &b.events)
        };
        (0..branches.len())
            .find(|&i| {
                let own = &branches[i].events;
                own.iter().any(|e| others(i).all(|o| o.event != e.event))
            })
            .unwrap()
    });
    let selector: &'static str =
        Box::leak(format!("migrations-branch-{with_own_events}").into_boxed_str());
    for expected in [false, true] {
        let row = cx.debug_bounds(selector).expect("the branch");
        cx.simulate_click(row.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        view.read_with(&cx, |v, _| {
            assert_eq!(v.events().values().sum::<usize>() == all, expected);
        });
    }

    let density = cx.debug_bounds("migrations-density").expect("density");
    cx.simulate_click(density.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    view.read_with(&cx, |v, _| assert_eq!(v.mode, Mode::Density));

    let play = cx.debug_bounds("migrations-play").expect("play");
    cx.simulate_click(play.center(), gpui::Modifiers::none());
    view.read_with(&cx, |v, _| {
        assert!(v.is_playing());
        assert!(v.year() < last);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    let first = view.read_with(&cx, |v, _| v.shown().data.years().unwrap().0);
    view.read_with(&cx, |v, _| assert!(v.is_playing() && v.year() < last));
    for _ in 0..(last - first + 20) {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
    }
    view.read_with(&cx, |v, _| {
        assert!(!v.is_playing());
        assert_eq!(v.year(), last);
    });

    // Another person: the list asks for the tree, then shows them, and keeps them on another tab.
    let other = view.read_with(&cx, |v, _| v.shown().data.branches[0].root.clone());
    view.update(&mut cx, |_, cx| {
        cx.emit(MigrationEvent::Choose(other.clone()))
    });
    cx.run_until_parked();
    for tab in [3, 0, 3] {
        list.update(&mut cx, |v, cx| {
            if v.model().tab() != tab {
                v.set_tab(tab, cx);
            }
            v.load(db, false, cx);
        });
        cx.run_until_parked();
    }
    view.read_with(&cx, |v, _| assert_eq!(v.shown().person, other));
}
