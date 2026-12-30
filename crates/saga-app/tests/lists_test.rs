//! The list screens D12 to D16 (`saga_app::records::event_list`, `place_list`, `source_list`, `media_list`, `note_list`, batch 10) on Gramps' example: the columns and their default visibility, the texts and sort keys of known rows as Gramps' tree models give them, the quick filters, the rules (Gramps' sidebar filters), the place hierarchy, the detail panels, deleting with the references and undo, adding media files; then the lists in the workspace, headless.

mod common;

use std::collections::HashMap;
use std::path::Path;

use common::{TempDir, example_db, example_saga};
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};
use saga_app::media::media_list::{self, MediaList};
use saga_app::media::thumbnails::Thumbnails;
use saga_app::places::alike_view::AlikeEvent;
use saga_app::places::place_list::PlaceList;
use saga_app::records::event_list::EventList;
use saga_app::records::list::model::{ListModel, Row};
use saga_app::records::list::state::ListState;
use saga_app::records::list::texts;
use saga_app::records::list::view::ListEvent;
use saga_app::records::note_list::NoteList;
use saga_app::records::source_list::{self, SourceList};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::open_editor::OpenEditor;
use saga_app::shell::section::Section;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::src::Source;

fn english() {
    saga_app::i18n::init_language("en_US");
}

fn titles(model: &dyn ListModel) -> Vec<String> {
    model.columns().iter().map(|c| c.title.clone()).collect()
}

fn shown(model: &dyn ListModel) -> Vec<String> {
    model
        .columns()
        .iter()
        .filter(|c| c.visible)
        .map(|c| c.title.clone())
        .collect()
}

/// The row of the object with this Gramps ID (the ID column).
fn by_id<'a>(rows: &'a [Row], col: usize, id: &str) -> &'a Row {
    rows.iter()
        .find(|r| r.cells[col] == id)
        .unwrap_or_else(|| panic!("no row {id}"))
}

fn state(rows: Vec<Row>, hierarchy: bool) -> ListState {
    let mut state = ListState::default();
    state.set_rows(rows, hierarchy);
    state
}

/// The events list: Gramps' columns in the order of `EventView`'s `columns.rank`, six shown; the texts of E0000 as `EventModel` gives them; the main participants of every event are `get_participant_from_event(all_=True)` and the place `display_event`; dates sort by their sort value.
#[test]
fn events_columns_texts_and_sort() {
    english();
    let db = example_db();
    let mut model = EventList;
    assert_eq!(
        titles(&model),
        [
            "Type",
            "Main Participants",
            "Date",
            "Place",
            "Description",
            "ID",
            "Private",
            "Tags",
            "Last Changed"
        ]
    );
    assert_eq!(
        shown(&model),
        [
            "Type",
            "Main Participants",
            "Date",
            "Place",
            "Description",
            "ID"
        ]
    );
    let rows = model.load(&db);
    assert_eq!(rows.len(), db.get_number_of_events());
    let e0 = by_id(&rows, 5, "E0000");
    assert_eq!(
        e0.cells[..6],
        [
            "Birth",
            "Warner, Sarah Suzanne",
            "1987-08-29",
            "Gainesville, Llano, TX, USA",
            "Birth of Warner, Sarah Suzanne",
            "E0000"
        ]
    );
    // `sort_date`: "%09d" of the sort value (the day number); `sort_change`: "%012x".
    assert_eq!(e0.keys[2], "002447037");
    let event = db.get_event_from_handle(&e0.handle).unwrap();
    assert_eq!(e0.keys[8], format!("{:012x}", event.change));
    // A family event names the family.
    let e3085 = by_id(&rows, 5, "E3085");
    assert_eq!(e3085.cells[1], "Богданов, Dr. Brent and Cruz, Ann Lynn");

    let display = saga_calc::display_place::displayer();
    let mut places = Vec::new();
    for row in &rows {
        let event = db.get_event_from_handle(&row.handle).unwrap();
        places.push((
            row.cells[3].clone(),
            display.display_event(&db, Some(&event), -1),
        ));
    }
    drop(display);
    for (text, expected) in places {
        assert_eq!(text, expected.unwrap());
    }
    for row in &rows {
        assert_eq!(
            row.cells[1],
            saga_calc::utils_db::get_participant_from_event(&db, &row.handle, true).unwrap(),
            "{}",
            row.cells[5]
        );
    }

    let mut st = state(rows, false);
    st.sort_by(2);
    let keys: Vec<String> = st
        .visible
        .iter()
        .map(|&i| st.rows[i].keys[2].clone())
        .collect();
    assert!(keys.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(keys[0], "000000000", "events without a date first");
    st.sort_by(2);
    assert_eq!(&st.rows[st.visible[0]].keys[2], keys.last().unwrap());
}

/// The quick filters of the events: the types, and the events without a citation; the rules are `EventSidebarFilter.get_filter` run by `saga_calc::filters`.
#[test]
fn events_quick_filters_and_rules() {
    english();
    let db = example_db();
    let mut model = EventList;
    assert_eq!(
        model.filters(),
        [
            "All types",
            "Births",
            "Marriages",
            "Deaths",
            "Without source"
        ]
    );
    let rows = model.load(&db);
    let mut st = state(rows, false);
    let all = st.visible.len();
    st.set_filter(1);
    assert!(st.visible.len() > 100);
    assert!(st.visible.iter().all(|&i| st.rows[i].cells[0] == "Birth"));
    let births = st.visible.len();
    st.set_filter(4);
    for &i in &st.visible {
        let event = db.get_event_from_handle(&st.rows[i].handle).unwrap();
        assert!(event.citation_list.is_empty());
    }
    assert!(st.visible.len() < all);
    st.set_filter(0);

    assert_eq!(model.rule_fields().len(), 9);
    let filter = model.rule_filter(&[(2, "Birth".into())]).unwrap();
    let kept = filter.apply(&db, None, false).unwrap();
    assert_eq!(kept.len(), births);
    let filter = model
        .rule_filter(&[(0, "E0000".into()), (5, "Gainesville".into())])
        .unwrap();
    let kept: std::collections::HashSet<_> = filter
        .apply(&db, None, false)
        .unwrap()
        .into_iter()
        .collect();
    assert_eq!(kept.len(), 1);
    st.set_keep(Some(kept));
    assert_eq!(st.visible.len(), 1);
    assert_eq!(st.rows[st.visible[0]].cells[5], "E0000");
}

/// The detail of an event: date, place, description; its participants with their roles.
#[test]
fn event_detail() {
    english();
    let db = example_db();
    let mut model = EventList;
    let rows = model.load(&db);
    let e0 = by_id(&rows, 5, "E0000");
    let detail = model.detail(&db, &e0.handle).unwrap();
    assert_eq!(
        (detail.kind.as_str(), detail.id.as_str()),
        ("Event", "E0000")
    );
    assert_eq!(detail.title, "Birth");
    assert!(
        detail
            .fields
            .contains(&("Place".into(), "Gainesville, Llano, TX, USA".into()))
    );
    let participants = &detail.sections[0];
    assert_eq!(participants.title, "Participants");
    assert_eq!(participants.lines[0].text, "Warner, Sarah Suzanne");
    assert_eq!(participants.lines[0].note, "Primary");
    assert_eq!(
        participants.lines[0].target.as_ref().unwrap().0,
        ObjKey::Person
    );
}

/// The places: `PlaceBaseView`'s columns, Name, ID, Type and Code shown; the hierarchy puts each place under the place of its first reference (`PlaceTreeModel.add_row`); the title is `place_displayer.display`, the coordinates in the DEG format with ISO-DMS sort keys (`PlaceBaseModel`).
#[test]
fn places_hierarchy_and_list() {
    english();
    let db = example_db();
    let mut model = PlaceList::default();
    assert_eq!(model.tabs(), ["Hierarchy", "List", "Map", "Migrations"]);
    assert_eq!(
        titles(&model),
        [
            "Name",
            "Title",
            "ID",
            "Type",
            "Code",
            "Latitude",
            "Longitude",
            "Private",
            "Tags",
            "Last Changed",
            "Used by"
        ]
    );
    assert_eq!(shown(&model), ["Name", "ID", "Type", "Code", "Used by"]);
    assert!(model.hierarchy());
    let rows = model.load(&db);
    assert_eq!(rows.len(), db.get_number_of_places());
    let gainesville = by_id(&rows, 2, "P0860").clone();
    assert_eq!(
        gainesville.cells[..7],
        [
            "Gainesville",
            "Gainesville, Llano, TX, USA",
            "P0860",
            "City",
            "",
            "33°37'33.39\"N",
            "97°08'00.04\"W"
        ]
    );
    assert_eq!(gainesville.keys[5], "+333733.389+0000000.000");
    assert_eq!(gainesville.keys[6], "+000000.000-0970800.043");
    assert_eq!(gainesville.depth, 3);
    let index: HashMap<&str, &Row> = rows.iter().map(|r| (r.handle.as_str(), r)).collect();
    let llano = index[gainesville.parent.as_deref().unwrap()];
    assert_eq!((llano.cells[0].as_str(), llano.depth), ("Llano", 2));
    assert!(llano.has_children);
    let texas = index[llano.parent.as_deref().unwrap()];
    let usa = index[texas.parent.as_deref().unwrap()];
    assert_eq!(
        (usa.cells[0].as_str(), usa.depth, &usa.parent),
        ("USA", 0, &None)
    );
    // Depth first: every row after its parent.
    let position: HashMap<&str, usize> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r.handle.as_str(), i))
        .collect();
    for (i, row) in rows.iter().enumerate() {
        if let Some(p) = &row.parent {
            assert!(position[p.as_str()] < i);
        }
    }

    let usa_handle = usa.handle.clone();
    let texas_handle = texas.handle.clone();
    let llano_handle = llano.handle.clone();
    let mut st = state(rows.clone(), true);
    st.sort_by(0);
    assert!(st.visible.iter().all(|&i| st.rows[i].depth == 0));
    st.toggle(&usa_handle);
    st.toggle(&texas_handle);
    st.toggle(&llano_handle);
    assert!(st.visible.iter().any(|&i| st.rows[i].cells[2] == "P0860"));
    // A filter shows the places kept with the places that enclose them.
    let mut st = state(rows, true);
    st.set_text("gainesville, llano");
    let kept: Vec<&str> = st
        .visible
        .iter()
        .map(|&i| st.rows[i].cells[0].as_str())
        .collect();
    assert_eq!(kept, ["USA", "TX", "Llano", "Gainesville"]);
    // As the Search section: the words in any order, accents and case aside.
    for text in ["llano GAINESVILLE", "gaïnesvillé llano"] {
        st.set_text(text);
        let again: Vec<&str> = st
            .visible
            .iter()
            .map(|&i| st.rows[i].cells[0].as_str())
            .collect();
        assert_eq!(again, ["USA", "TX", "Llano", "Gainesville"], "{text}");
    }
    st.set_text("gainesville nowhere");
    assert!(st.visible.is_empty());

    model.set_tab(1);
    assert!(!model.hierarchy());
    let flat = model.load(&db);
    assert!(flat.iter().all(|r| r.depth == 0 && r.parent.is_none()));
}

/// The quick filters of the places and their rules (`PlaceSidebarFilter.get_filter`).
#[test]
fn places_filters_and_rules() {
    english();
    let db = example_db();
    let mut model = PlaceList::default();
    model.set_tab(1);
    assert_eq!(
        model.filters(),
        [
            "All types",
            "To tidy (0)",
            "Unused (0)",
            "Without coordinates"
        ]
    );
    let rows = model.load(&db);
    let used = rows
        .iter()
        .find(|r| r.cells[2] == "P0860")
        .map(|r| r.cells[10].clone());
    assert_eq!(used.as_deref(), Some("4 events"));
    let mut st = state(rows, false);
    st.set_filter(3);
    assert!(st.visible.iter().any(|&i| st.rows[i].cells[2] == "P0896"));
    assert!(!st.visible.iter().any(|&i| st.rows[i].cells[2] == "P0860"));
    // The unused places: nothing refers to them. Those to tidy: neither in a place nor enclosing one.
    st.set_filter(2);
    for row in &st.rows {
        let shown = st.visible.iter().any(|&i| st.rows[i].handle == row.handle);
        let users = db.find_backlink_handles(&row.handle, None);
        assert_eq!(shown, users.is_empty(), "{:?}", row.cells);
        assert_eq!(row.cells[10] == "nothing", shown);
    }
    st.set_filter(1);
    for &i in &st.visible {
        let place = db.get_place_from_handle(&st.rows[i].handle).unwrap();
        assert!(place.placeref_list.is_empty());
    }

    let filter = model
        .rule_filter(&[(1, "Gainesville".into()), (2, "City".into())])
        .unwrap();
    let kept = filter.apply(&db, None, false).unwrap();
    assert!(!kept.is_empty());
    for h in &kept {
        let place = db.get_place_from_handle(h).unwrap();
        assert!(place.name.get_value().contains("Gainesville"));
    }
}

/// The sources screen: the hierarchy, then three tabs, each Gramps' view's columns; the texts of S0000, of its citation C0000 (`CitationListModel`) and of R0003 (`RepositoryModel`).
#[test]
fn sources_citations_repositories() {
    english();
    let db = example_db();
    let mut model = SourceList::default();
    assert_eq!(
        model.tabs(),
        ["Hierarchy", "Sources", "Citations", "Repositories"]
    );
    model.set_tab(source_list::SOURCES);
    assert_eq!(
        shown(&model),
        ["Title", "ID", "Author", "Publication Information"]
    );
    let rows = model.load(&db);
    assert_eq!(rows.len(), 4);
    let s0 = by_id(&rows, 1, "S0000");
    assert_eq!(
        s0.cells[..5],
        [
            "Baptize registry 1850 - 1867 Great Falls Church",
            "S0000",
            "Priests of Great Falls Church 1850 - 1867",
            "BR-GFC 1850",
            "Microfilm Public Library Great Falls"
        ]
    );
    let source = s0.handle.clone();
    let detail = model.detail(&db, &source).unwrap();
    assert_eq!(
        detail.sections[0].lines[0].text,
        "Public Library Great Falls"
    );
    assert_eq!(detail.sections[0].lines[0].note, "32Z-345");
    assert_eq!(detail.sections[1].count, Some(2));
    let mut st = state(rows, false);
    st.set_filter(1);
    assert!(st.visible.is_empty(), "every source has a citation");
    let kept = model
        .rule_filter(&[(2, "Priests".into())])
        .unwrap()
        .apply(&db, None, false)
        .unwrap();
    assert_eq!(kept, std::slice::from_ref(&source));

    model.set_tab(source_list::CITATIONS);
    assert_eq!(model.key(), ObjKey::Citation);
    assert_eq!(shown(&model), ["Volume/Page", "ID", "Date", "Confidence"]);
    assert_eq!(titles(&model).len(), 14);
    let rows = model.load(&db);
    assert_eq!(rows.len(), db.get_number_of_citations());
    let c0 = by_id(&rows, 1, "C0000");
    assert_eq!(c0.cells[..4], ["", "C0000", "1855-06-25", "High"]);
    assert_eq!(c0.keys[3], "3");
    assert_eq!(
        c0.cells[7],
        "Baptize registry 1850 - 1867 Great Falls Church"
    );
    let kept = model
        .rule_filter(&[(0, "S0000".into())])
        .unwrap()
        .apply(&db, None, false)
        .unwrap();
    assert_eq!(kept.len(), 2);

    model.set_tab(source_list::REPOSITORIES);
    assert_eq!(model.key(), ObjKey::Repository);
    assert_eq!(shown(&model), ["Name", "ID", "Type", "Home URL", "Street"]);
    let rows = model.load(&db);
    let r3 = by_id(&rows, 1, "R0003");
    assert_eq!(
        r3.cells[..9],
        [
            "Aunt Martha's Attic",
            "R0003",
            "Collection",
            "http://library.gramps-project.org",
            "123 Main St",
            "",
            "Someville",
            "ST",
            "USA"
        ]
    );
}

/// A database of Gramps' example with its media directory set to the example's pictures.
fn example_with_media() -> DbGeneric {
    let mut db = example_db();
    let pictures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/example/gramps");
    let pictures = std::fs::canonicalize(pictures).unwrap();
    db.set_mediapath(Some(&pictures.to_string_lossy()));
    db
}

/// The media: thumbnails first, then the list with `MediaView`'s columns; the quick filters "Not attached" and "File not found" with their counts; the missing thumbnails made on a background job.
#[test]
fn media_grid_list_and_thumbnails() {
    english();
    let dir = TempDir::new("lists-media");
    let mut model = MediaList::new(Thumbnails::new(dir.file("thumbs")));
    assert_eq!(model.tabs(), ["Thumbnails", "List"]);
    assert!(model.grid());
    assert_eq!(shown(&model), ["Title", "ID", "Type", "Path", "Date"]);
    let db = example_db();
    let rows = model.load(&db);
    assert_eq!(rows.len(), db.get_number_of_media());
    let o10 = by_id(&rows, 1, "O0010");
    assert_eq!(
        o10.cells[..5],
        [
            "1897_expeditionsmannschaft_rio_a",
            "O0010",
            "image/jpeg",
            "1897_expeditionsmannschaft_rio_a.jpg",
            "1897"
        ]
    );
    let filters = model.filters();
    assert_eq!(
        filters[media_list::NOT_FOUND],
        format!("File not found · {}", rows.len())
    );
    assert!(model.missing_thumbs().is_none());

    let db = example_with_media();
    let rows = model.load(&db);
    let filters = model.filters();
    // Nothing is missing: the filter is not there.
    assert_eq!(filters[media_list::NOT_FOUND], "");
    let st = {
        let mut st = state(rows.clone(), false);
        st.set_filter(media_list::NOT_ATTACHED);
        st
    };
    for &i in &st.visible {
        assert!(
            db.find_backlink_handles(&st.rows[i].handle, None)
                .is_empty()
        );
    }
    assert_eq!(
        filters[media_list::NOT_ATTACHED],
        match st.visible.len() {
            0 => String::new(),
            n => format!("Not attached · {n}"),
        }
    );
    let job = model.missing_thumbs().expect("thumbnails to make");
    let made = job();
    assert_eq!(made.len(), rows.len());
    assert!(made.iter().all(|(_, p)| p.is_file()));
    let rows = model.load(&db);
    assert!(rows.iter().all(|r| r.thumb.is_some()));
    assert!(model.missing_thumbs().is_none());

    let detail = model.detail(&db, &by_id(&rows, 1, "O0010").handle).unwrap();
    let panel = detail.media.unwrap();
    assert!(panel.uses.iter().any(|u| u.what == "region"));
    assert!(panel.picture.is_some_and(|p| p.is_file()));
    assert!(panel.file.is_some() && panel.missing.is_none() && panel.web.is_none());
}

/// A URL of type "unknown", as GEDCOM imports from Geneanet make it, is a photo for the quick filters, as it is for the thumbnails.
#[test]
fn media_remote_unknown_is_an_image() {
    english();
    let dir = TempDir::new("lists-media-remote");
    let mut model = MediaList::new(Thumbnails::new(dir.file("thumbs")));
    let mut db = example_db();
    let mut media = saga_model::media::Media::new();
    media.path = "http://example.org/img/medium.jpg?t=1451225315".to_owned();
    media.mime = "unknown".to_owned();
    media.desc = media.path.clone();
    let mut trans = db.transaction_begin("add", false);
    db.add_media(&mut media, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    let rows = model.load(&db);
    let mut st = state(rows, false);
    for filter in [media_list::PHOTOS, media_list::TO_FETCH] {
        st.set_filter(filter);
        assert!(
            st.visible
                .iter()
                .any(|&i| st.rows[i].handle == media.handle.clone().unwrap())
        );
    }
}

/// The notes: `NoteView`'s columns; the preview is `NoteModel.column_preview` (blanks collapsed, 80 characters and "..."); the detail says what the note is attached to.
#[test]
fn notes_list() {
    english();
    let db = example_db();
    let mut model = NoteList;
    assert_eq!(shown(&model), ["Preview", "ID", "Type"]);
    assert_eq!(texts::preview("  a\n\nb  c "), "a b c", "blanks collapsed");
    let long = "x".repeat(81);
    assert_eq!(texts::preview(&long), format!("{}...", "x".repeat(80)));
    let rows = model.load(&db);
    assert_eq!(rows.len(), db.get_number_of_notes());
    let n12 = by_id(&rows, 1, "N0012");
    assert_eq!(
        n12.cells[..3],
        [
            "How did he die? We need to find out! Perhaps we find info in the new york librar...",
            "N0012",
            "Event Note"
        ]
    );
    let mut st = state(rows.clone(), false);
    st.set_filter(3);
    assert!(
        st.visible
            .iter()
            .all(|&i| st.rows[i].cells[2] == "Person Note")
    );
    assert!(!st.visible.is_empty());
    let detail = model.detail(&db, &n12.handle).unwrap();
    assert_eq!(detail.sections[0].title, "Attached to");
    assert!(
        detail.sections[0].lines[0]
            .text
            .starts_with("[E1657] Death")
    );
    let kept = model
        .rule_filter(&[(1, "york library".into())])
        .unwrap()
        .apply(&db, None, false)
        .unwrap();
    assert_eq!(kept, std::slice::from_ref(&n12.handle));
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

/// In the workspace: each list section is enabled, loads its rows when shown and sorts them on the first column shown; a click selects a row and shows its detail; Open opens the record's editor; the column chooser hides and moves columns for the session; a rule narrows the rows; deleting a note from its list asks Gramps' two questions and is undone as one.
#[gpui::test]
async fn lists_in_the_workspace(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("lists-workspace");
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
    workspace.update(&mut cx, |ws, _| ws.set_thumbnail_dir(dir.file("thumbs")));
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));

    for section in [
        Section::Events,
        Section::Places,
        Section::Sources,
        Section::Media,
        Section::Notes,
    ] {
        workspace.update(&mut cx, |ws, cx| {
            assert!(ws.section_enabled(section), "{section:?}");
            ws.set_section(section, cx);
        });
        cx.run_until_parked();
        let view = workspace.read_with(&cx, |ws, _| ws.list(section).unwrap().clone());
        let first = view.read_with(&cx, |v, _| {
            assert!(!v.state.visible.is_empty(), "{section:?} loaded");
            let first_col = v.shown_columns()[0];
            assert_eq!(v.state.sort, Some((first_col, false)));
            v.state.rows[v.state.visible[0]].handle.clone()
        });
        view.update(&mut cx, |v, cx| v.select(&first, cx));
        cx.run_until_parked();
        view.read_with(&cx, |v, _| {
            assert!(v.detail().is_some(), "{section:?} detail")
        });
    }

    // Open a note from its list: the note editor (D22).
    let notes = workspace.read_with(&cx, |ws, _| ws.list(Section::Notes).unwrap().clone());
    let note = notes.read_with(&cx, |v, _| v.selected().unwrap().to_owned());
    notes.update(&mut cx, |_, cx| {
        cx.emit(ListEvent::Open(ObjKey::Note, note.clone()))
    });
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert!(matches!(ws.editor(), Some(OpenEditor::Note(_))))
    });
    workspace.update(&mut cx, |ws, cx| ws.close_editor(false, cx));

    // Columns: hide the ID, move the type first.
    notes.update(&mut cx, |v, cx| {
        v.toggle_column(1, cx);
        v.move_column(2, true, cx);
        v.move_column(2, true, cx);
    });
    notes.read_with(&cx, |v, _| assert_eq!(v.shown_columns(), [2, 0]));

    // A rule: the notes whose text has "york library".
    let all = notes.read_with(&cx, |v, _| v.state.visible.len());
    notes.update(&mut cx, |v, cx| v.add_rule(1, "york library", cx));
    cx.run_until_parked();
    notes.read_with(&cx, |v, _| assert_eq!(v.state.visible.len(), 1));
    notes.update(&mut cx, |v, cx| v.remove_rule(0, cx));
    cx.run_until_parked();
    notes.read_with(&cx, |v, _| assert_eq!(v.state.visible.len(), all));

    // A filter that keeps nothing says so.
    assert!(cx.debug_bounds("list-no-result").is_none());
    notes.update(&mut cx, |v, cx| {
        v.state.set_text("no note says this");
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("list-no-result").is_some());
    notes.update(&mut cx, |v, cx| {
        v.state.set_text("");
        cx.notify();
    });
    cx.run_until_parked();

    // Delete the selected note: one question, which names it.
    notes.update(&mut cx, |_, cx| {
        cx.emit(ListEvent::Delete(ObjKey::Note, note.clone()))
    });
    cx.run_until_parked();
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    workspace.read_with(&cx, |ws, _| {
        assert!(!ws.tree().unwrap().db.has_handle(ObjKey::Note, &note))
    });
    notes.read_with(&cx, |v, _| assert_eq!(v.state.visible.len(), all - 1));
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.tree().unwrap().db.has_handle(ObjKey::Note, &note))
    });
    notes.read_with(&cx, |v, _| assert_eq!(v.state.visible.len(), all));

    // The places' tabs: the list, then back to the hierarchy.
    let places = workspace.read_with(&cx, |ws, _| ws.list(Section::Places).unwrap().clone());
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Places, cx));
    places.update(&mut cx, |v, cx| v.set_tab(1, cx));
    cx.run_until_parked();
    places.read_with(&cx, |v, _| {
        assert_eq!(v.model().tab(), 1);
        assert!(!v.state.hierarchy);
        assert_eq!(v.state.visible.len(), v.state.rows.len());
    });
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
}

/// Several places at once, in the window: ticking takes the place alone, the bar says what can be done, each dialog does it in one transaction that Undo takes back, and "Tidy the places" opens the tool with a way back.
#[gpui::test]
async fn several_places_at_once(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let dir = TempDir::new("several-places");
    let path = common::example_saga(&dir.file("example.saga"));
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
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Places, cx));
    cx.run_until_parked();
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        let point = cx.debug_bounds(id).expect(id).center();
        cx.simulate_click(point, Modifiers::none());
        cx.run_until_parked();
    };
    let places = workspace.read_with(&cx, |ws, _| ws.list(Section::Places).unwrap().clone());
    let count = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.tree().unwrap().db.get_number_of_places())
    };
    let before = count(&cx);

    // A country has places in it: its box takes it alone, and it can be put in another place, not deleted.
    assert!(cx.debug_bounds("places-bar").is_none());
    click(&mut cx, "list-check-0");
    places.read_with(&cx, |v, _| {
        assert_eq!(v.checked_handles().len(), 1);
        assert!(v.places_choice.unused.is_empty() && !v.places_choice.can_merge());
    });
    assert!(cx.debug_bounds("places-bar").is_some());
    click(&mut cx, "places-delete");
    workspace.read_with(&cx, |ws, _| assert!(ws.places_dialog().is_none()));
    click(&mut cx, "places-untick");
    assert!(cx.debug_bounds("places-bar").is_none());

    // Merge two cities, which enclose nothing.
    let two: Vec<String> = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        ["P0860", "P0896"]
            .map(|id| {
                db.get_place_from_saga_id(id)
                    .unwrap()
                    .unwrap()
                    .handle
                    .unwrap()
            })
            .to_vec()
    });
    let tick = |cx: &mut VisualTestContext, handles: &[String]| {
        places.update(cx, |v, cx| {
            for handle in handles {
                v.state.toggle_check(handle);
            }
            cx.emit(ListEvent::Checked);
            cx.notify();
        });
        cx.run_until_parked();
    };
    tick(&mut cx, &two);
    click(&mut cx, "places-merge");
    click(&mut cx, "places-keep-0");
    click(&mut cx, "places-done");
    let kept = places.read_with(&cx, |v, _| {
        assert!(v.checked_handles().is_empty());
        v.selected().unwrap().to_owned()
    });
    assert!(two.contains(&kept));
    assert_eq!(count(&cx), before - 1);
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
    assert_eq!(count(&cx), before);

    // Put them in the first place offered.
    tick(&mut cx, &two);
    click(&mut cx, "places-put-in");
    click(&mut cx, "places-done");
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.places_dialog().is_some(), "no place is chosen yet")
    });
    click(&mut cx, "places-parent-0");
    click(&mut cx, "places-done");
    let parents: Vec<_> = workspace.read_with(&cx, |ws, _| {
        assert!(ws.places_dialog().is_none());
        let db = &ws.tree().unwrap().db;
        two.iter()
            .map(|h| {
                db.get_place_from_handle(h).unwrap().placeref_list[0]
                    .r#ref
                    .clone()
            })
            .collect()
    });
    assert_eq!(parents[0], parents[1]);

    // The tool, and back.
    click(&mut cx, "list-tidy-places");
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.section(), Section::Tools));
    click(&mut cx, "tools-back-to-places");
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.section(), Section::Places));
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
}

/// In a place's detail, an event that uses the place opens the event, and names, each with its own link, the person or family it belongs to.
#[test]
fn place_detail_links_the_events_people() {
    english();
    let db = example_db();
    let mut model = PlaceList::default();
    model.set_tab(1);
    let e0 = db
        .iter_events()
        .filter_map(Result::ok)
        .find(|e| e.saga_id.as_deref() == Some("E0000"))
        .unwrap();
    let detail = model.detail(&db, &e0.place).unwrap();
    let used = detail
        .sections
        .iter()
        .find(|s| s.title == "Used by")
        .unwrap();
    let line = used
        .lines
        .iter()
        .find(|l| l.target.as_ref().map(|t| &t.1) == e0.handle.as_ref())
        .expect("the event's line");
    assert_eq!(line.target.as_ref().unwrap().0, ObjKey::Event);
    let person = db
        .find_backlink_handles(e0.handle.as_ref().unwrap(), Some(&["Person"]))
        .into_iter()
        .next()
        .unwrap()
        .1;
    assert_eq!(line.links.len(), 1);
    let (label, (key, handle)) = &line.links[0];
    assert_eq!((*key, handle), (ObjKey::Person, &person));
    assert!(label.contains("Warner, Sarah Suzanne"), "{label}");
    // A line that is not an event names nothing else.
    assert!(
        detail
            .sections
            .iter()
            .flat_map(|s| &s.lines)
            .filter(|l| l.target.as_ref().is_some_and(|t| t.0 != ObjKey::Event))
            .all(|l| l.links.is_empty())
    );
}

/// A "+ New" button: its label, kind and parent.
type Action = (String, ObjKey, Option<(ObjKey, String)>);

/// The sources' hierarchy (`CitationTreeModel`, with Saga's level of repositories): each repository, its sources under the repository of their first reference (S0002, held by R0002 and R0003, only under R0002), the sources without one under the last group "No repository", each citation under its source; the header's summary; a search keeps a source with its repository, and the source found can still be opened; the rules filter the citations, as Gramps' tree; the "+ New" buttons follow the selection; the detail panel follows the row's kind.
#[test]
fn sources_hierarchy() {
    english();
    let db = example_db();
    let mut model = SourceList::default();
    assert_eq!(model.tab(), source_list::HIERARCHY);
    assert!(model.hierarchy());
    assert_eq!(
        shown(&model),
        [
            "Name / Title / Volume/Page",
            "ID",
            "Source: Author",
            "Source: Publication Information",
            "Citations"
        ]
    );
    let rows = model.load(&db);
    let citations = db.get_number_of_citations();
    assert_eq!(rows.len(), 3 + 1 + 4 + citations);
    let row = |id: &str| by_id(&rows, 1, id);
    let (r0, r2, r3) = (row("R0000"), row("R0002"), row("R0003"));
    let (s0, s1, s2, s3) = (row("S0000"), row("S0001"), row("S0002"), row("S0003"));
    for r in [r0, r2, r3] {
        assert_eq!(
            (r.depth, r.parent.as_deref(), r.kind),
            (0, None, Some(ObjKey::Repository))
        );
    }
    assert!(!r3.has_children);
    assert_eq!(r3.cells[10], "0");
    assert_eq!(s0.parent.as_deref(), Some(r0.handle.as_str()));
    assert_eq!(s2.parent.as_deref(), Some(r2.handle.as_str()));
    assert_eq!(s3.parent.as_deref(), Some(r2.handle.as_str()));
    assert_eq!(s1.parent.as_deref(), Some(source_list::NO_REPOSITORY));
    assert_eq!(rows.iter().filter(|r| r.handle == s2.handle).count(), 1);
    let group = rows.iter().find(|r| r.group).unwrap();
    assert_eq!(group.handle, source_list::NO_REPOSITORY);
    assert_eq!(group.cells[0], "No repository");
    assert_eq!((s0.depth, s0.kind), (1, Some(ObjKey::Source)));
    assert_eq!(s0.cells[10], "2");
    let s0_citations: Vec<&Row> = rows
        .iter()
        .filter(|r| r.parent.as_deref() == Some(s0.handle.as_str()))
        .collect();
    assert_eq!(s0_citations.len(), 2);
    assert!(
        s0_citations
            .iter()
            .all(|c| c.depth == 2 && c.kind == Some(ObjKey::Citation))
    );
    assert_eq!(r0.cells[10], "2");
    // Depth-first: each row after its parent.
    for (i, r) in rows.iter().enumerate() {
        if let Some(p) = &r.parent {
            assert!(
                rows[..i].iter().any(|q| &q.handle == p),
                "{} before its parent",
                r.cells[1]
            );
        }
    }
    assert_eq!(
        model.summary(&rows).unwrap(),
        format!("3 repositories · 4 sources · {citations} citations")
    );

    // Closed, sorted on the name either way: the group stays last.
    let mut st = state(rows.clone(), true);
    st.sort_by(0);
    let top: Vec<&str> = st
        .visible
        .iter()
        .map(|&i| st.rows[i].cells[0].as_str())
        .collect();
    assert_eq!(top.len(), 4);
    assert_eq!(top[3], "No repository");
    st.sort_by(0);
    assert_eq!(
        st.rows[*st.visible.last().unwrap()].cells[0],
        "No repository"
    );

    // A search: the source found with its repository, open; the source opens by hand.
    let mut st = state(rows.clone(), true);
    st.set_text("baptize");
    let shown_ids = |st: &ListState| -> Vec<String> {
        st.visible
            .iter()
            .map(|&i| st.rows[i].cells[1].clone())
            .collect()
    };
    assert_eq!(shown_ids(&st), ["R0000", "S0000"]);
    assert!(st.is_open(&r0.handle) && !st.is_open(&s0.handle));
    st.toggle(&s0.handle);
    assert_eq!(st.visible.len(), 4);

    // The rules: the citations of S0000, under their source and repository.
    let keep: std::collections::HashSet<String> = model
        .rule_filter(&[(0, "S0000".into())])
        .unwrap()
        .apply(&db, None, false)
        .unwrap()
        .into_iter()
        .collect();
    let mut st = state(rows.clone(), true);
    st.set_keep(Some(keep));
    assert_eq!(st.visible.len(), 4);
    assert_eq!(shown_ids(&st)[..2], ["R0000", "S0000"]);

    // "+ New".
    let labels = |selected: Option<&Row>| -> Vec<Action> {
        model
            .new_actions(selected)
            .into_iter()
            .map(|a| (a.label, a.key, a.parent))
            .collect()
    };
    assert_eq!(
        labels(None),
        [
            ("+ Source".to_owned(), ObjKey::Source, None),
            ("+ Repository".to_owned(), ObjKey::Repository, None)
        ]
    );
    assert_eq!(
        labels(Some(r0))[0],
        (
            "+ Source".to_owned(),
            ObjKey::Source,
            Some((ObjKey::Repository, r0.handle.clone()))
        )
    );
    let in_s0 = (
        "+ Citation".to_owned(),
        ObjKey::Citation,
        Some((ObjKey::Source, s0.handle.clone())),
    );
    assert_eq!(labels(Some(s0))[0], in_s0);
    assert_eq!(labels(Some(s0_citations[0]))[0], in_s0);
    assert_eq!(labels(Some(s0)).len(), 3);
    assert_eq!(labels(Some(group)).len(), 2);

    // The detail panel by kind.
    assert_eq!(model.detail(&db, &r0.handle).unwrap().kind, "Repository");
    assert_eq!(model.detail(&db, &s0.handle).unwrap().kind, "Source");
    assert_eq!(
        model.detail(&db, &s0_citations[0].handle).unwrap().kind,
        "Citation"
    );
    let detail = model.detail(&db, source_list::NO_REPOSITORY).unwrap();
    assert_eq!(detail.kind, "No repository");
    assert_eq!(detail.sections[0].count, Some(1));
    assert_eq!(detail.sections[0].lines[0].text, "All possible citations");
}

/// Under its repository, a source is shown and sorted without the repository's name its title starts with; the stored title, the search, the flat list and the detail panel keep it. A title stays whole when no separator follows the name, when nothing would be left, and under another repository or none.
#[test]
fn sources_hierarchy_short_titles() {
    english();
    let mut db = example_db();
    let add_repository = |db: &mut DbGeneric, name: &str| -> String {
        let mut repository = Repository {
            name: name.to_owned(),
            ..Repository::default()
        };
        saga_usecases::edit::save_repository(db, &mut repository).unwrap();
        repository.handle.unwrap()
    };
    let nord = add_repository(&mut db, "Archives du Nord");
    let oise = add_repository(&mut db, "Archives de l'Oise");
    let titles = [
        (
            "Archives du Nord — Rosult - Lille / Douai, 1845",
            &nord,
            "Rosult - Lille / Douai, 1845",
        ),
        (
            "Archives du Nord, register ark:/1/2",
            &nord,
            "register ark:/1/2",
        ),
        ("Archives du Nord - Arras", &nord, "Arras"),
        ("Archives du Nord: Zuydcoote", &nord, "Zuydcoote"),
        ("Archives du Nord", &nord, "Archives du Nord"),
        ("Archives du Nord — ", &nord, "Archives du Nord — "),
        (
            "Archives du Nord-Est, 1845",
            &nord,
            "Archives du Nord-Est, 1845",
        ),
        (
            "Archives du Nordland, 1845",
            &nord,
            "Archives du Nordland, 1845",
        ),
        (
            "Parish of Archives du Nord, 1845",
            &nord,
            "Parish of Archives du Nord, 1845",
        ),
        ("Archives du Nord, 1901", &oise, "Archives du Nord, 1901"),
    ];
    let mut handles = Vec::new();
    for (title, repository, _) in &titles {
        let mut source = Source {
            title: (*title).to_owned(),
            reporef_list: vec![RepoRef {
                r#ref: Some((*repository).clone()),
                ..RepoRef::default()
            }],
            ..Source::default()
        };
        saga_usecases::edit::save_source(&mut db, &mut source).unwrap();
        handles.push(source.handle.unwrap());
    }
    let mut model = SourceList::default();
    let rows = model.load(&db);
    for ((title, repository, shown), handle) in titles.iter().zip(&handles) {
        let row = rows.iter().find(|r| &r.handle == handle).unwrap();
        assert_eq!(row.parent.as_ref(), Some(*repository));
        assert_eq!(row.text(0), *shown);
        assert_eq!(row.cells[0], *title);
        assert_eq!(db.get_source_from_handle(handle).unwrap().title, *title);
        assert_eq!(model.detail(&db, handle).unwrap().title, *title);
    }

    // Sorted by what is shown.
    let shown = |st: &ListState| -> Vec<String> {
        st.visible
            .iter()
            .filter(|&&i| st.rows[i].parent.as_ref() == Some(&nord) && st.rows[i].label.is_some())
            .map(|&i| st.rows[i].text(0).to_owned())
            .collect()
    };
    let mut st = state(rows, true);
    st.toggle(&nord);
    st.sort_by(0);
    assert_eq!(
        shown(&st),
        [
            "Arras",
            "register ark:/1/2",
            "Rosult - Lille / Douai, 1845",
            "Zuydcoote"
        ]
    );
    // A search finds the whole title.
    st.set_text("Archives du Nord — Rosult");
    assert_eq!(shown(&st), ["Rosult - Lille / Douai, 1845"]);

    // The flat list has no repository above: the whole title.
    model.set_tab(source_list::SOURCES);
    let rows = model.load(&db);
    let row = rows.iter().find(|r| r.handle == handles[0]).unwrap();
    assert_eq!(row.text(0), titles[0].0);
}

/// A citation without a page is named in the hierarchy and in the flat list, and its page stays empty; one with a page shows it.
#[test]
fn citation_without_a_page_has_a_label() {
    english();
    let mut db = example_db();
    let source = db
        .iter_sources()
        .filter_map(Result::ok)
        .next()
        .unwrap()
        .handle;
    let mut handles = Vec::new();
    for page in ["", "view 9"] {
        let mut citation = Citation {
            source_handle: source.clone(),
            page: page.to_owned(),
            ..Citation::default()
        };
        saga_usecases::edit::save_citation(&mut db, &mut citation).unwrap();
        handles.push(citation.handle.unwrap());
    }
    let mut model = SourceList::default();
    for tab in [source_list::HIERARCHY, source_list::CITATIONS] {
        model.set_tab(tab);
        let rows = model.load(&db);
        let row = |handle: &String| rows.iter().find(|r| &r.handle == handle).unwrap();
        assert_eq!(row(&handles[0]).text(0), "Without volume/page");
        assert_eq!(row(&handles[0]).cells[0], "");
        assert_eq!(row(&handles[1]).text(0), "view 9");
    }
    let stored = db.get_citation_from_handle(&handles[0]).unwrap();
    assert_eq!(stored.page, "");
}

/// A title longer than its column in the hierarchy keeps to the column, where its end is replaced by an ellipsis, rather than running up to the next one.
#[gpui::test]
async fn long_title_keeps_to_its_column(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("lists-long-title");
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
    let mut tree = session::open_tree(&path, false).unwrap();
    let mut handles = Vec::new();
    for title in ["Short".to_owned(), "Long title ".repeat(60)] {
        let mut source = Source {
            title,
            ..Source::default()
        };
        saga_usecases::edit::save_source(&mut tree.db, &mut source).unwrap();
        handles.push(source.handle.unwrap());
    }
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Sources, cx));
    cx.run_until_parked();
    let view = workspace.read_with(&cx, |ws, _| ws.list(Section::Sources).unwrap().clone());
    view.update(&mut cx, |v, cx| {
        v.state.toggle(source_list::NO_REPOSITORY);
        cx.notify();
    });
    cx.run_until_parked();
    let right = |cx: &mut VisualTestContext, handle: &String| {
        let at = view.read_with(cx, |v, _| {
            v.state
                .visible
                .iter()
                .position(|&i| &v.state.rows[i].handle == handle)
                .expect("the source is shown")
        });
        cx.debug_bounds(Box::leak(format!("list-tree-text-{at}").into_boxed_str()))
            .expect("the row's text")
            .right()
    };
    let short = right(&mut cx, &handles[0]);
    assert_eq!(right(&mut cx, &handles[1]), short);
}

/// The number of a record and who it is about in the hierarchy and the panel of a citation (Saga additions): the rows, the shortcut where two citations share a view and one has no number, the search by the person's name, and the use case that writes the number.
#[test]
fn a_citation_shows_its_record() {
    english();
    let mut db = example_db();
    let source = db
        .get_from_saga_id::<saga_model::src::Source>("S0000")
        .unwrap()
        .unwrap()
        .handle
        .unwrap();
    let mut handles = Vec::new();
    for page in ["view 122, record no. 3", "view 122", "view 130"] {
        let mut citation = Citation {
            page: page.into(),
            source_handle: Some(source.clone()),
            ..Citation::default()
        };
        saga_usecases::edit::save_citation(&mut db, &mut citation).unwrap();
        handles.push(citation.handle.unwrap());
    }
    // The first one proves the birth of a person.
    let person = db
        .get_from_saga_id::<saga_model::person::Person>("I0044")
        .unwrap()
        .unwrap();
    let birth = person.get_birth_ref().unwrap().r#ref.clone().unwrap();
    let mut event = db.get_event_from_handle(&birth).unwrap();
    saga_model::citationbase::CitationBase::add_citation(&mut event, handles[0].clone());
    saga_usecases::edit::save_event(&mut db, &mut event).unwrap();

    let mut model = SourceList::default();
    let rows = model.load(&db);
    let row = |h: &str| rows.iter().find(|r| r.handle == h).unwrap();
    assert_eq!(row(&handles[0]).text(0), "Record no. 3 · view 122");
    assert_eq!(
        row(&handles[0]).note,
        "Birth of Lewis Anderson Garner von Zieliński Sr"
    );
    assert_eq!(row(&handles[0]).hint, None);
    assert_eq!(row(&handles[1]).hint.as_deref(), Some("+ record no."));
    assert_eq!(row(&handles[2]).hint, None);
    let mut st = state(rows.clone(), true);
    st.set_text("birth of lewis");
    assert!(st.visible.iter().any(|&i| st.rows[i].handle == handles[0]));

    let detail = model.detail(&db, &handles[0]).unwrap();
    assert_eq!(
        detail.title,
        "Birth of Lewis Anderson Garner von Zieliński Sr"
    );
    let record = detail.record.unwrap();
    assert_eq!(record.number.as_deref(), Some("3"));
    assert_eq!(record.tags[0], "view 122");
    assert_eq!(
        record.cards[0].target,
        (ObjKey::Person, person.handle.unwrap())
    );
    assert_eq!(record.cards[1].target, (ObjKey::Source, source));

    saga_usecases::edit::save_record_number(&mut db, &handles[1], "4 bis").unwrap();
    let page = |db: &DbGeneric, h: &str| db.get_citation_from_handle(h).unwrap().page;
    assert_eq!(page(&db, &handles[1]), "view 122, record no. 4 bis");
    saga_usecases::edit::save_record_number(&mut db, &handles[1], "").unwrap();
    assert_eq!(page(&db, &handles[1]), "view 122");
}

/// Opening another tree while a list is shown shows that tree's rows, in the list shown and in the others; the selection of the first tree is gone.
#[gpui::test]
async fn another_tree_replaces_the_lists(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("lists-other-tree");
    let path = example_saga(&dir.file("example.saga"));
    let other = dir.file("other.saga");
    std::fs::copy(&path, &other).unwrap();
    let mut db = DbGeneric::load(&other, false).unwrap();
    let mut source = Source::new();
    source.title = "Only in the other tree".into();
    saga_usecases::edit::save_source(&mut db, &mut source).unwrap();
    db.close().unwrap();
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
    workspace.update(&mut cx, |ws, _| ws.set_thumbnail_dir(dir.file("thumbs")));
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    for section in [Section::Events, Section::Sources] {
        workspace.update(&mut cx, |ws, cx| ws.set_section(section, cx));
        cx.run_until_parked();
    }
    let list = |cx: &VisualTestContext, section| {
        workspace.read_with(cx, |ws, _| ws.list(section).unwrap().clone())
    };
    let sources = list(&cx, Section::Sources);
    let has_new = |cx: &VisualTestContext| {
        sources.read_with(cx, |v, _| {
            v.state
                .rows
                .iter()
                .any(|r| r.text(0) == "Only in the other tree")
        })
    };
    assert!(!has_new(&cx));
    let row = sources.read_with(&cx, |v, _| v.state.rows[0].handle.clone());
    sources.update(&mut cx, |v, cx| v.select(&row, cx));

    let tree = session::open_tree(&other, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    assert!(has_new(&cx));
    assert!(sources.read_with(&cx, |v, _| v.selected().is_none() && v.detail().is_none()));
    // A list not shown is emptied, and loaded when it is opened.
    let events = list(&cx, Section::Events);
    assert!(events.read_with(&cx, |v, _| v.state.rows.is_empty()));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Events, cx));
    assert!(events.read_with(&cx, |v, _| !v.state.rows.is_empty()));
}

/// The places that look alike: the line over the list opens them, "Different places" sets a group aside until it is asked for again, a place unticked stays out of the merge, and the page follows the tree.
#[gpui::test]
async fn places_that_look_alike(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let dir = TempDir::new("alike-places");
    let path = common::example_saga(&dir.file("example.saga"));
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
    let mut tree = session::open_tree(&path, false).unwrap();
    // Three spellings of an invented town, the first by name.
    for name in ["Aaabrune, 88, France", "AAABRUNE (88)", "Aaabrune"] {
        let mut place = saga_model::place::Place::new();
        place.name.value = name.to_owned();
        tree.db
            .with_txn("add", |db, trans| db.add(&mut place, trans, true))
            .unwrap();
    }
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Places, cx));
    cx.run_until_parked();
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        let point = cx.debug_bounds(id).expect(id).center();
        cx.simulate_click(point, Modifiers::none());
        cx.run_until_parked();
    };
    click(&mut cx, "list-alike-open");
    let page = workspace.read_with(&cx, |ws, _| ws.alike_places().unwrap().clone());
    let sizes = |cx: &VisualTestContext| -> Vec<usize> {
        page.read_with(cx, |p, _| p.groups.iter().map(|g| g.items.len()).collect())
    };
    let first = sizes(&cx);
    assert_eq!(first[0], 3);

    click(&mut cx, "alike-0-different");
    assert_eq!(sizes(&cx).len(), first.len() - 1);
    page.read_with(&cx, |p, _| assert_eq!(p.set_aside, 1));
    page.update(&mut cx, |_, cx| cx.emit(AlikeEvent::Forget));
    cx.run_until_parked();
    assert_eq!(sizes(&cx), first);

    click(&mut cx, "alike-0-tick-2");
    click(&mut cx, "alike-0-merge");
    click(&mut cx, "places-done");
    assert_eq!(sizes(&cx)[0], 2);
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
    assert_eq!(sizes(&cx), first);

    // Every group set aside: the line over the list still leads to them.
    for _ in &first {
        click(&mut cx, "alike-0-different");
    }
    assert!(sizes(&cx).is_empty());
    click(&mut cx, "alike-back");
    click(&mut cx, "list-alike-open");
    let page = workspace.read_with(&cx, |ws, _| ws.alike_places().unwrap().clone());
    click(&mut cx, "alike-forget");
    page.read_with(&cx, |p, _| assert_eq!(p.groups.len(), first.len()));

    // One place ticked: nothing to merge.
    click(&mut cx, "alike-0-tick-0");
    click(&mut cx, "alike-0-tick-1");
    click(&mut cx, "alike-0-merge");
    workspace.read_with(&cx, |ws, _| assert!(ws.places_dialog().is_none()));

    click(&mut cx, "alike-back");
    workspace.read_with(&cx, |ws, _| assert!(ws.alike_places().is_none()));
    assert!(cx.debug_bounds("list-alike-open").is_some());
}
