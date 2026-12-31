//! The screens of find duplicates (D10) and of the merges of two people (D11) and two families (D11 bis), headless, on Gramps' example. The models are tested in `crates/saga-usecases/tests/merge_test.rs`.

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_db::dbconst::ObjKey;
use saga_model::person::Person;
use saga_usecases::merge::{Keep, Side};

// ---- The screens, headless ---------------------------------------------

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

async fn open(
    cx: &mut TestAppContext,
    tag: &str,
) -> (Entity<Workspace>, VisualTestContext, TempDir) {
    init(cx);
    let dir = TempDir::new(tag);
    let path = example_saga(&dir.file("example.saga"));
    let window = cx
        .update(|cx| {
            let size = gpui::size(gpui::px(1600.), gpui::px(1000.));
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
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    (workspace, cx, dir)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    cx.run_until_parked();
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

/// D10 → D11 → merge: Run lists the pairs, "Compare and merge…" opens the merge, a click on the scrim does nothing, Merge merges in one undoable transaction and shows the person kept; the pair leaves D10's list.
#[gpui::test]
async fn find_compare_and_merge(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "merge-flow").await;
    workspace.update_in(&mut cx, |ws, window, cx| ws.open_duplicates(window, cx));
    assert!(workspace.read_with(&cx, |ws, _| ws.duplicates_shown()));
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.section()),
        Section::Tools
    );
    click(&mut cx, "dupes-run");
    let dupes = workspace.read_with(&cx, |ws, _| ws.duplicates().unwrap().clone());
    let (count, first) = dupes.read_with(&cx, |d, _| {
        let pairs = d.pairs.as_ref().unwrap();
        (pairs.len(), pairs[0].clone())
    });
    // The rows out of sight are not drawn: a large tree gives thousands of pairs.
    assert!(count > 100, "{count}");
    assert!(cx.debug_bounds("dupes-compare-0").is_some());
    assert!(cx.debug_bounds("dupes-compare-100").is_none());
    click(&mut cx, "dupes-compare-0");
    let dialog = workspace.read_with(&cx, |ws, _| ws.merge_dialog().cloned().expect("D11"));
    assert!(dialog.read_with(&cx, |d, _| d.pair.as_ref().map(|p| p.total)) == Some(count));
    // The scrim takes the click: the dialog stays, nothing under it changes.
    cx.simulate_click(gpui::point(gpui::px(4.), gpui::px(4.)), Modifiers::none());
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.merge_dialog().is_some()));
    click(&mut cx, "merge-ok");
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.merge_dialog().is_none());
        assert!(!ws.duplicates_shown());
        assert_eq!(ws.section(), Section::Person);
        assert_eq!(ws.selected(), Some(first.first.handle.as_str()));
        let db = &ws.tree().unwrap().db;
        assert!(!db.has_handle(ObjKey::Person, &first.second.handle));
        assert_eq!(ws.undo_labels().0.as_deref(), Some("Undo Merge Person"));
    });
    assert!(dupes.read_with(&cx, |d, _| d.pairs.as_ref().unwrap().len()) < count);
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    workspace.read_with(&cx, |ws, _| {
        assert!(
            ws.tree()
                .unwrap()
                .db
                .has_handle(ObjKey::Person, &first.second.handle)
        );
    });
}

/// A long name or birth place does not run over the next pair nor push the columns: every row has the same size.
#[gpui::test]
async fn long_names_keep_the_rows_apart(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "merge-long-names").await;
    workspace.update_in(&mut cx, |ws, window, cx| ws.open_duplicates(window, cx));
    click(&mut cx, "dupes-run");
    let dupes = workspace.read_with(&cx, |ws, _| ws.duplicates().unwrap().clone());
    dupes.update(&mut cx, |d, cx| {
        let mut pairs = d.pairs.clone().unwrap();
        pairs[1].first.name = "Marie Joséphine ".repeat(20);
        pairs[1].first.summary = "Saint-Germain-des-Champs ".repeat(20);
        d.set_pairs(pairs, String::new(), cx);
    });
    cx.run_until_parked();
    let mut size = |selector| cx.debug_bounds(selector).expect(selector).size;
    assert_eq!(size("dupes-first-1"), size("dupes-first-0"));
}

/// "Merge with…" on the person sheet: the search, a person chosen, the merge dialog with a birth chosen and an item left, then Cancel; and from the family view, the search for a family.
#[gpui::test]
async fn merge_with_from_the_sheet_and_the_family_view(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "merge-with").await;
    let (first, other, other_id) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let first = ws.selected().unwrap().to_owned();
        let other = db.get_from_saga_id::<Person>("I0001").unwrap().unwrap();
        (first, other.handle.clone().unwrap(), "I0001")
    });
    assert_ne!(first, other);
    click(&mut cx, "sheet-more");
    click(&mut cx, "sheet-merge-person");
    let picker = workspace.read_with(&cx, |ws, _| ws.merge_picker().cloned().expect("the search"));
    let query = picker.read_with(&cx, |p, _| p.query.clone());
    query.update_in(&mut cx, |state, window, cx| {
        state.set_value(format!("[{other_id}]"), window, cx)
    });
    click(&mut cx, "merge-match-0");
    let dialog = workspace.read_with(&cx, |ws, _| {
        assert!(ws.merge_picker().is_none());
        ws.merge_dialog().cloned().expect("D11")
    });
    dialog.read_with(&cx, |d, _| match &d.model {
        saga_app::tools::merge_view::MergeModel::Person(m) => {
            assert_eq!(
                m.person(Side::First).handle.as_deref(),
                Some(first.as_str())
            );
            assert_eq!(
                m.person(Side::Second).handle.as_deref(),
                Some(other.as_str())
            );
        }
        _ => panic!("a person merge"),
    });
    click(&mut cx, "merge-base-2");
    dialog.read_with(&cx, |d, _| match &d.model {
        saga_app::tools::merge_view::MergeModel::Person(m) => assert_eq!(m.base, Side::Second),
        _ => unreachable!(),
    });
    // The births are chosen on their line, and the box of an item takes it or leaves it.
    let state = |cx: &VisualTestContext| {
        dialog.read_with(cx, |d, _| match &d.model {
            saga_app::tools::merge_view::MergeModel::Person(m) => {
                let item = m
                    .items()
                    .iter()
                    .position(|i| !i.on_its_line && !i.counted_once);
                let item = item.expect("something to take");
                (m.lines()[3].choice, item, m.items()[item].add)
            }
            _ => unreachable!(),
        })
    };
    click(&mut cx, "merge-line-3-1");
    assert_eq!(state(&cx).0, Some(Keep::One(Side::First)));
    click(&mut cx, "merge-both-3");
    assert_eq!(state(&cx).0, Some(Keep::Both));
    let (_, item, add) = state(&cx);
    let selector: &'static str = format!("merge-add-{item}").leak();
    // The box is under the fold: a click there would fall on the foot of the window.
    let position = cx.debug_bounds("merge-line-3-1").unwrap().center();
    cx.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-200.))),
        ..Default::default()
    });
    click(&mut cx, selector);
    assert_eq!(state(&cx).2, !add);
    click(&mut cx, "merge-cancel");
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.merge_dialog().is_none());
        assert!(ws.tree().unwrap().db.has_handle(ObjKey::Person, &other));
    });

    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Family, cx));
    click(&mut cx, "family-merge");
    let picker = workspace.read_with(&cx, |ws, _| ws.merge_picker().cloned().expect("the search"));
    assert_eq!(
        picker.read_with(&cx, |p, _| p.kind),
        saga_app::tools::merge_view::PickerKind::Family
    );
    let query = picker.read_with(&cx, |p, _| p.query.clone());
    query.update_in(&mut cx, |state, window, cx| {
        state.set_value("[F0001]", window, cx)
    });
    click(&mut cx, "merge-match-0");
    workspace.read_with(&cx, |ws, cx| {
        let dialog = ws.merge_dialog().expect("D11 bis");
        assert!(matches!(
            dialog.read(cx).model,
            saga_app::tools::merge_view::MergeModel::Family(_)
        ));
    });
}
