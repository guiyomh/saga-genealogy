//! Find duplicates (D10) and the merges of two people (D11) and two families (D11 bis): the models of `saga_app::merge` on Gramps' example, then the screens, headless.

mod common;

use std::collections::HashSet;

use common::{TempDir, example_db, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::edit::SaveError;
use saga_app::merge::{self, FamilyMerge, ItemKind, PersonMerge, Side};
use saga_app::session;
use saga_app::shell::{Section, Workspace};
use saga_calc::tool::finddupes::{DuplicatePeople, THRESHOLDS};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_model::family::Family;
use saga_model::person::Person;

fn person(db: &DbGeneric, gramps_id: &str) -> Person {
    db.get_from_gramps_id::<Person>(gramps_id).unwrap().unwrap()
}

fn family(db: &DbGeneric, gramps_id: &str) -> Family {
    db.get_from_gramps_id::<Family>(gramps_id).unwrap().unwrap()
}

fn h<T: saga_model::tableobj::TableObject>(obj: &T) -> String {
    obj.handle().cloned().unwrap()
}

fn event_handles(p: &Person) -> Vec<String> {
    p.event_ref_list
        .iter()
        .map(|r| r.r#ref.clone().unwrap())
        .collect()
}

/// Each threshold gives the pairs of `DuplicatePeople`, highest score first, fewer as the threshold rises; without soundex, fewer than with it.
#[test]
fn duplicates_found_at_each_threshold() {
    let db = example_db();
    let mut counts = Vec::new();
    for (thresh, _) in THRESHOLDS {
        let pairs = merge::find_duplicates(&db, thresh, true, &HashSet::new()).unwrap();
        let mut tool = DuplicatePeople::new(&db);
        tool.find_potentials(thresh).unwrap();
        assert_eq!(pairs.len(), tool.matches().len(), "threshold {thresh}");
        assert!(pairs.windows(2).all(|w| w[0].score >= w[1].score));
        assert!(pairs.iter().all(|p| p.score >= thresh));
        assert!(
            pairs
                .iter()
                .all(|p| p.why[0].what == "Name" && p.why.len() == 6)
        );
        counts.push(pairs.len());
    }
    assert_eq!(counts, vec![255, 222, 146]);
    let plain = merge::find_duplicates(&db, 0.25, false, &HashSet::new()).unwrap();
    assert_eq!(plain.len(), 97);
    assert!(plain.iter().all(|p| p.why.len() == 5), "no soundex line");
    // The people merged away leave the list (Gramps' `dellist`).
    let gone: HashSet<String> = [counts_first(&db)].into_iter().collect();
    let left = merge::find_duplicates(&db, 0.25, true, &gone).unwrap();
    assert!(left.len() < 255);
    assert!(
        left.iter()
            .all(|p| !gone.contains(&p.first.handle) && !gone.contains(&p.second.handle))
    );
}

fn counts_first(db: &DbGeneric) -> String {
    merge::find_duplicates(db, 0.25, true, &HashSet::new()).unwrap()[0]
        .first
        .handle
        .clone()
}

/// Gramps' `on_handle1_toggled`: the name, gender and ID follow the base; a field whose two values read the same cannot be chosen.
#[test]
fn the_choices_follow_the_base() {
    let db = example_db();
    let (a, b) = (person(&db, "I1370"), person(&db, "I1371"));
    let mut m = PersonMerge::new(&db, &h(&a), &h(&b)).unwrap();
    let lines = m.lines();
    assert_eq!(lines[0].choice, Some(Side::First), "the names differ");
    assert_eq!(lines[1].choice, None, "the same gender");
    assert!(lines[0].differ && !lines[1].differ);
    m.set_base(Side::Second);
    assert_eq!(
        (m.name, m.gender, m.gramps_id),
        (Side::Second, Side::Second, Side::Second)
    );
    m.choose(merge::PersonField::Name, Side::First);
    let (phoenix, titanic) = m.prepared();
    assert_eq!(phoenix.handle, b.handle);
    assert_eq!(
        phoenix.primary_name, a.primary_name,
        "the name of the first person kept"
    );
    assert_eq!(titanic.primary_name, b.primary_name);
    // The items of the person that goes: the first one now.
    assert!(m.items().iter().any(|i| i.kind == ItemKind::Citation));
}

/// A person merge with an ignored event: the event ignored stays in the tree, unlinked; the event added moves to the person kept; one undo brings both people back.
#[test]
fn merge_with_an_ignored_event_then_undo() {
    let mut db = example_db();
    let (kept, gone) = (person(&db, "I1469"), person(&db, "I1481"));
    let gone_events = event_handles(&gone);
    let mut m = PersonMerge::new(&db, &h(&kept), &h(&gone)).unwrap();
    let events: Vec<(usize, String)> = m
        .items()
        .iter()
        .enumerate()
        .filter(|(_, i)| i.kind == ItemKind::Event)
        .map(|(n, i)| (n, i.label.clone()))
        .collect();
    assert_eq!(events.len(), 2);
    assert!(events[0].1.starts_with("Birth") && events[1].1.starts_with("Death"));
    m.set_add(events[1].0, false);
    let merged = m.execute(&mut db).unwrap();
    assert_eq!(merged.kept, h(&kept));
    assert_eq!(merged.message, "Merge Person");
    assert!(merged.warning.is_none());

    assert!(!db.has_handle(ObjKey::Person, &h(&gone)));
    let after = db.get_person_from_handle(&h(&kept)).unwrap();
    let after_events = event_handles(&after);
    assert!(after_events.contains(&gone_events[0]), "the birth added");
    assert!(!after_events.contains(&gone_events[1]), "the death ignored");
    assert!(
        db.has_handle(ObjKey::Event, &gone_events[1]),
        "kept in the tree"
    );
    assert!(
        db.find_backlink_handles(&gone_events[1], None).is_empty(),
        "and unlinked"
    );
    assert!(
        after.attribute_list.iter().any(|a| a.value == "I1481"),
        "Merged Gramps ID"
    );

    assert!(db.undo().unwrap());
    let back = db.get_person_from_handle(&h(&gone)).unwrap();
    assert_eq!(event_handles(&back), gone_events);
    assert_eq!(db.get_person_from_handle(&h(&kept)).unwrap(), kept);
}

/// Gramps' `MergePersonQuery` refuses to merge two spouses: the "Cannot merge people" dialog, and nothing changes.
#[test]
fn spouses_cannot_be_merged() {
    let mut db = example_db();
    let f = family(&db, "F0461");
    let (father, mother) = (
        f.father_handle.clone().unwrap(),
        f.mother_handle.clone().unwrap(),
    );
    let m = PersonMerge::new(&db, &father, &mother).unwrap();
    let undo = db.get_undodb().undo_count();
    match m.execute(&mut db) {
        Err(SaveError::Dialog { title, text }) => {
            assert_eq!(title, "Cannot merge people");
            assert!(text.starts_with("Spouses cannot be merged."), "{text}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(db.get_undodb().undo_count(), undo);
    assert!(db.has_handle(ObjKey::Person, &mother));
}

/// Two families of the same man: the two wives are different people and are merged too (the warning says so), the children are combined, the family that goes is removed, in one undoable transaction.
#[test]
fn merge_two_families() {
    let mut db = example_db();
    let (kept, gone) = (family(&db, "F0461"), family(&db, "F0462"));
    let m = FamilyMerge::new(&db, &h(&kept), &h(&gone)).unwrap();
    let lines = m.lines();
    assert_eq!(lines[0].choice, None, "the same father");
    assert_eq!(lines[1].choice, Some(Side::First), "two mothers");
    assert!(
        m.parents_warning()
            .is_some_and(|w| w.contains("two mothers"))
    );
    let merged = m.execute(&mut db).unwrap();
    assert_eq!(merged.message, "Merge Family");
    assert!(!db.has_handle(ObjKey::Family, &h(&gone)));
    assert!(!db.has_handle(ObjKey::Person, gone.mother_handle.as_ref().unwrap()));
    let after = db.get_family_from_handle(&h(&kept)).unwrap();
    assert_eq!(after.child_ref_list.len(), 11);
    for child in &gone.child_ref_list {
        let c = db
            .get_person_from_handle(child.r#ref.as_ref().unwrap())
            .unwrap();
        assert_eq!(c.parent_family_list, vec![h(&kept)]);
    }
    assert!(db.undo().unwrap());
    assert!(db.has_handle(ObjKey::Family, &h(&gone)));
    assert_eq!(db.get_family_from_handle(&h(&gone)).unwrap(), gone);
}

/// A family merge with its event ignored: the event stays in the tree, unlinked, and one undo restores both families.
#[test]
fn merge_two_families_with_an_ignored_event() {
    let mut db = example_db();
    let (kept, gone) = (family(&db, "F0079"), family(&db, "F0073"));
    let gone_event = gone.event_ref_list[0].r#ref.clone().unwrap();
    let mut m = FamilyMerge::new(&db, &h(&kept), &h(&gone)).unwrap();
    let i = m
        .items()
        .iter()
        .position(|i| i.kind == ItemKind::Event)
        .unwrap();
    m.set_add(i, false);
    assert!(
        !m.preview()
            .event_ref_list
            .iter()
            .any(|r| r.r#ref.as_ref() == Some(&gone_event))
    );
    let undo = db.get_undodb().undo_count();
    let merged = m.execute(&mut db).unwrap();
    assert_eq!(merged.message, "Merge Family");
    assert_eq!(db.get_undodb().undo_count(), undo + 1, "one transaction");
    assert!(!db.has_handle(ObjKey::Family, &h(&gone)));
    let after = db.get_family_from_handle(&h(&kept)).unwrap();
    assert!(
        !after
            .event_ref_list
            .iter()
            .any(|r| r.r#ref.as_ref() == Some(&gone_event))
    );
    assert_eq!(
        after.child_ref_list.len(),
        kept.child_ref_list.len() + gone.child_ref_list.len()
    );
    assert!(db.has_handle(ObjKey::Event, &gone_event));
    assert!(db.find_backlink_handles(&gone_event, None).is_empty());
    assert!(db.undo().unwrap());
    assert_eq!(db.get_family_from_handle(&h(&gone)).unwrap(), gone);
    assert_eq!(db.get_family_from_handle(&h(&kept)).unwrap(), kept);
}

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
    assert!(count > 0);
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

/// "Merge with…" on the person sheet: the search, a person chosen, the merge dialog with "Ignore", then Cancel; and from the family view, the search for a family.
#[gpui::test]
async fn merge_with_from_the_sheet_and_the_family_view(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "merge-with").await;
    let (first, other, other_id) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let first = ws.selected().unwrap().to_owned();
        let other = db.get_from_gramps_id::<Person>("I0001").unwrap().unwrap();
        (first, other.handle.clone().unwrap(), "I0001")
    });
    assert_ne!(first, other);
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
        saga_app::merge_view::MergeModel::Person(m) => {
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
        saga_app::merge_view::MergeModel::Person(m) => assert_eq!(m.base, Side::Second),
        _ => unreachable!(),
    });
    click(&mut cx, "merge-ignore-0");
    dialog.read_with(&cx, |d, _| match &d.model {
        saga_app::merge_view::MergeModel::Person(m) => assert!(!m.items()[0].add),
        _ => unreachable!(),
    });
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
        saga_app::merge_view::PickerKind::Family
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
            saga_app::merge_view::MergeModel::Family(_)
        ));
    });
}
