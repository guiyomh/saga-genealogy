//! The Tools section (`saga_app::tools::model`, `saga_app::tools::view`): Saga's tools in their groups, what "Repair the tree" proposes, then corrects, and the backup made first, the marks of "Verify the Data" kept between runs, "Remove Unused Objects" and its undo, the loops found with the inconsistencies, the relationship asked from the person sheet, each checked against what `saga-calc` returns on Gramps' example; then the screens in the main window.

mod common;

use std::path::Path;

use common::{TempDir, example_db, example_saga};
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_app::tools::model::backup::backup_name;
use saga_app::tools::model::sources::{NormalizeRow, NormalizeTab};
use saga_app::tools::model::unused::UnusedModel;
use saga_app::tools::model::verify::VerifyModel;
use saga_app::tools::model::{self as tools, ToolId, backup, places, unused, verify};
use saga_app::tools::steps::ToolRequest;
use saga_app::tools::view::Screen;
use saga_calc::tool::findloop::FindLoop;
use saga_calc::tool::removeunused::collect_unused;
use saga_calc::tool::verify::{Verify, VerifyOptions};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::file::FileEnv;
use saga_db::user::NoUser;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::note::Note;
use saga_usecases::exchange;

/// The file environment of Gramps' launcher: `SAGA_RESOURCES` is the Gramps checkout, where the examples' media are.
fn file_env() -> FileEnv {
    let mut vars: std::collections::BTreeMap<String, String> = std::env::vars().collect();
    let upstream = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream");
    vars.insert(
        "SAGA_RESOURCES".to_owned(),
        upstream.to_string_lossy().into_owned(),
    );
    FileEnv::from_vars(vars)
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

/// Saga's own list, by decision of the user: fifteen tools in three groups, in a chosen order.
#[test]
fn the_tools_are_grouped_by_what_one_comes_to_do() {
    saga_app::i18n::init_language("en_US");
    let grouped: Vec<(String, Vec<String>)> = tools::grouped()
        .into_iter()
        .map(|(c, tools)| (c.label(), tools.into_iter().map(ToolId::name).collect()))
        .collect();
    let group = |label: &str, tools: &[&str]| {
        (
            label.to_owned(),
            tools.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        grouped,
        vec![
            group(
                "Duplicates",
                &["Duplicate people", "Duplicate records", "Duplicate media"]
            ),
            group(
                "Tidy after an import",
                &[
                    "Correct the names",
                    "Tidy the sources",
                    "Tidy the transcriptions",
                    "Tidy the files",
                    "Tidy the places",
                    "Preload the history of the places",
                    "Add the images from Geneanet",
                    "Link the browser",
                    "Compare with another tree"
                ]
            ),
            group(
                "Check the tree",
                &[
                    "Find inconsistencies",
                    "Remove unused items",
                    "Repair the tree"
                ]
            ),
        ]
    );
}

/// Remove a child behind its family's back: a broken child/family link.
fn break_a_link(db: &mut DbGeneric) {
    let family: Family = db
        .iter_objects::<Family>()
        .flatten()
        .find(|f| !f.get_child_ref_list().is_empty())
        .unwrap();
    let child = family.get_child_ref_list()[0].r#ref.clone().unwrap();
    let mut trans = db.transaction_begin("break", false);
    db.remove(ObjKey::Person, &child, &mut trans);
    db.transaction_commit(&mut trans).unwrap();
}

/// `ViewManager.__backup`: `<name>-<time>` next to the tree. The backup is a tree of its own, that opens, holds the same objects and the bookmarks not written yet, and says by its name that it is a backup.
#[test]
fn a_backup_is_a_tree() {
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    assert_eq!(
        backup_name("Example/Tree"),
        "Example-Tree-2026-04-09-00-00-00"
    );
    saga_db::clock::set_fixed(None);
    let dir = TempDir::new("tools-backup-copy");
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    let person = db.get_person_handles().remove(0);
    db.bookmarks.insert(0, person);
    let backup = backup::backup(&mut db, &path, "Example").unwrap();
    assert_eq!(backup.parent(), path.parent());
    assert_eq!(backup.extension().unwrap(), "saga");
    // The time of the name is to the second: a second backup never replaces the first.
    let name = backup.file_stem().unwrap().to_string_lossy().into_owned();
    assert!(db.save_copy(&backup, &name, None).is_err());
    let copy = DbGeneric::load(&backup, true).unwrap();
    assert_eq!(copy.get_dbname(), Some(name));
    assert_ne!(copy.get_dbname(), db.get_dbname());
    assert_eq!(copy.bookmarks.get(), db.bookmarks.get());
    for key in saga_db::dbconst::ALL_KEYS {
        assert_eq!(
            copy.iter_raw_data(key)
                .map(Result::unwrap)
                .collect::<Vec<_>>(),
            db.iter_raw_data(key)
                .map(Result::unwrap)
                .collect::<Vec<_>>()
        );
    }
    db.close().unwrap();
}

/// Ten automatic backups of a tree are kept, the last ones. Nothing else goes: neither the tree, nor the backup of a repair, another tree's backups, a backup used since, one that is open, or a file of the user's with such a name.
#[test]
fn the_oldest_automatic_backups_go() {
    let now = std::time::SystemTime::now();
    let secs = now.duration_since(std::time::UNIX_EPOCH).unwrap();
    // An hour ahead: a backup written ten seconds after its time counts as used, and a slow computer takes longer.
    let at = |i: u64| saga_db::clock::set_fixed(Some((secs.as_secs() + 3600 + i) as f64));
    let dir = TempDir::new("tools-autobackup");
    let path = example_saga(&dir.file("example.saga"));
    let other = dir.file("other.saga");
    std::fs::copy(&path, &other).unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();

    at(0);
    let repair = backup::backup(&mut db, &path, "Example").unwrap();
    at(1);
    let used = backup::autobackup(&mut db, &path, "Example").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&used)
        .unwrap()
        .set_modified(now + std::time::Duration::from_secs(7200))
        .unwrap();
    at(2);
    let open = backup::autobackup(&mut db, &path, "Example").unwrap();
    saga_db::utils::write_lock_file(&open).unwrap();
    // The other tree has the same name and the same folder.
    let mut twin = DbGeneric::load(&other, false).unwrap();
    at(3);
    let twins = backup::autobackup(&mut twin, &other, "Example").unwrap();
    twin.close().unwrap();
    let mine = dir.file("Example-2020-01-01-00-00-00.saga");
    std::fs::copy(&other, &mine).unwrap();

    let backups: Vec<_> = (10..22)
        .map(|i| {
            at(i);
            backup::autobackup(&mut db, &path, "Example").unwrap()
        })
        .collect();
    saga_db::clock::set_fixed(None);
    let kept: Vec<bool> = backups.iter().map(|b| b.exists()).collect();
    assert_eq!(kept, [vec![false; 2], vec![true; 10]].concat());
    for file in [&path, &other, &repair, &used, &open, &twins, &mine] {
        assert!(file.exists(), "{}", file.display());
    }
    db.close().unwrap();
}

/// `VerifyResults`: the results of `Verify.run_the_tool` grouped by message, the marks, and the marks file.
#[test]
fn verify_model_marks_and_keeps_them() {
    let db = example_db();
    let results = Verify::run_the_tool(&db, VerifyOptions::default()).unwrap();
    assert!(!results.is_empty());
    let mut model = VerifyModel::new(results.clone(), &verify::Ignores::new());
    assert_eq!(
        model
            .rows
            .iter()
            .map(|(r, _)| r)
            .cloned()
            .collect::<Vec<_>>(),
        results
    );
    assert_eq!(model.marked(), 0);
    let messages: std::collections::HashSet<&str> =
        results.iter().map(|r| r.msg.as_str()).collect();
    assert_eq!(model.groups.len(), messages.len());
    assert_eq!(
        model.groups.iter().map(|g| g.rows.len()).sum::<usize>(),
        results.len()
    );

    model.toggle(0);
    assert_eq!(model.marked(), 1);
    model.toggle_group(0);
    assert!(model.group_marked(0));
    model.invert();
    assert!(!model.group_marked(0));
    assert_eq!(model.marked(), results.len() - model.groups[0].rows.len());
    model.mark_all(false);
    model.toggle(0);
    model.hide_marked = true;
    let shown: usize = model.visible().iter().map(|(_, rows)| rows.len()).sum();
    assert_eq!(shown, results.len() - 1);
    assert_eq!(
        model.group_text(0, 2),
        format!("{} (2)", model.groups[0].msg)
    );

    let dir = TempDir::new("tools-verify-marks");
    verify::set_marks_dir(Some(dir.0.clone()));
    let file = verify::ignores_path(Path::new("/trees/example.saga"));
    assert_eq!(file.parent(), Some(dir.0.as_path()));
    assert!(file.to_string_lossy().ends_with(".vfm"));
    assert!(verify::save_ignored(&file, &model.ignores()));
    let again = VerifyModel::new(results.clone(), &verify::load_ignored(&file));
    assert_eq!(again.marked(), 1);
    assert!(again.rows[0].1);
    assert!(verify::load_ignored(&dir.file("missing.vfm")).is_empty());
    verify::set_marks_dir(None);
}

/// `RemoveUnused`: the rows of `collect_unused`, none marked, then the marks.
#[test]
fn unused_model_starts_unmarked() {
    let mut db = example_db();
    let mut trans = db.transaction_begin("add", false);
    db.add(&mut Note::new("A note of nothing"), &mut trans, true)
        .unwrap();
    db.add(&mut Event::new(), &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    let rows = collect_unused(&db, [true; 7]).unwrap();
    assert!(rows.len() >= 2);
    let mut model = UnusedModel::new(rows.clone());
    assert!(model.marked().is_empty());
    model.toggle(0);
    assert_eq!(model.marked(), vec![rows[0].clone()]);
    model.invert();
    assert_eq!(model.marked().len(), rows.len() - 1);
    model.mark_all(true);
    assert_eq!(model.marked(), rows);
    model.mark_all(false);
    model.toggle(1);
    model.drop_marked();
    assert_eq!(model.rows.len(), rows.len() - 1);
    assert_eq!(unused::unused_key(&rows[0]), ObjKey::Event);
}

/// The example `.saga` with an unused note and event added.
fn example_with_unused(dir: &TempDir) -> std::path::PathBuf {
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    let mut trans = db.transaction_begin("add", false);
    db.add(&mut Note::new("A note of nothing"), &mut trans, true)
        .unwrap();
    db.add(&mut Event::new(), &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    db.close().unwrap();
    path
}

async fn open(
    cx: &mut TestAppContext,
    dir: &TempDir,
    path: &Path,
) -> (gpui::Entity<Workspace>, VisualTestContext) {
    init(cx);
    let _ = dir;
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
    let tree = session::open_tree(path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    (workspace, cx)
}

/// The rail's Tools entry is enabled and shows the tools; a click on a tool opens its screen, each screen draws.
#[gpui::test]
async fn tools_entry_opens_each_screen(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-screens");
    let path = example_saga(&dir.file("example.saga"));
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    assert!(workspace.read_with(&cx, |ws, _| ws.section_enabled(Section::Tools)));
    cx.run_until_parked();
    let rail = cx
        .debug_bounds("rail-Tools")
        .expect("the rail's Tools entry");
    cx.simulate_click(rail.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.section()),
        Section::Tools
    );
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    for tool in [
        ToolId::Check,
        ToolId::Verify,
        ToolId::RemoveUnused,
        ToolId::NormalizeSources,
        ToolId::NormalizeNames,
        ToolId::NormalizePlaces,
        ToolId::DuplicateRecords,
    ] {
        let button = cx
            .debug_bounds(Box::leak(format!("tool-{tool:?}").into_boxed_str()))
            .unwrap_or_else(|| panic!("the entry of {tool:?}"));
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(tools.read_with(&cx, |v, _| v.screen), Screen::Tool(tool));
    }
    // "Duplicate people" opens the duplicates screen.
    let button = cx.debug_bounds("tool-FindDuplicates").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.duplicates_shown()));
}

/// "Find inconsistencies" looks for the loops too, and shows them above the warnings.
#[gpui::test]
async fn inconsistencies_show_the_loops(cx: &mut TestAppContext) {
    use saga_model::childref::ChildRef;
    let dir = TempDir::new("tools-loops");
    verify::set_marks_dir(Some(dir.file("marks")));
    let path = example_saga(&dir.file("example.saga"));
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let run = |cx: &mut VisualTestContext| {
        for step in tools.read_with(cx, |v, _| v.verify_steps()) {
            assert!(workspace.update(cx, |ws, cx| ws.run_tool_step(step, cx)));
        }
    };
    run(&mut cx);
    assert_eq!(tools.read_with(&cx, |v, _| v.loops.clone()), Some(vec![]));
    assert!(tools.read_with(&cx, |v, _| v.verify.is_some()));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    tools.update(&mut cx, |v, cx| v.open(ToolId::Verify, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("loop-none").is_some());
    // The button that runs the tool is in the heading, above the limits, where it is always in sight.
    let button = cx.debug_bounds("verify-run").expect("the Run button");
    let limits = cx.debug_bounds("verify-options").expect("the limits");
    assert!(button.bottom() <= limits.top());

    // Another tree, with a father who is his own child.
    let path = example_saga(&dir.file("loop.saga"));
    {
        let mut db = DbGeneric::load(&path, false).unwrap();
        let mut family: Family = db
            .iter_objects::<Family>()
            .flatten()
            .find(|f| f.get_father_handle().is_some())
            .unwrap();
        let mut child = ChildRef::new();
        child.r#ref = family.get_father_handle().cloned();
        family.add_child_ref(child);
        let mut trans = db.transaction_begin("loop", false);
        db.commit(&mut family, &mut trans, None);
        db.transaction_commit(&mut trans).unwrap();
        db.close().unwrap();
    }
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    cx.run_until_parked();
    assert!(tools.read_with(&cx, |v, _| v.loops.is_none()));
    tools.update(&mut cx, |v, cx| v.open(ToolId::Verify, cx));
    run(&mut cx);
    let expected = workspace.read_with(&cx, |ws, _| FindLoop::run(&ws.tree().unwrap().db).unwrap());
    assert!(!expected.is_empty());
    assert_eq!(tools.read_with(&cx, |v, _| v.loops.clone()), Some(expected));
    cx.run_until_parked();
    assert!(cx.debug_bounds("loop-row-0").is_some());
    assert!(cx.debug_bounds("loop-none").is_none());
    assert!(cx.debug_bounds("verify-mark-all").is_some());
    verify::set_marks_dir(None);
}

/// "Relationship with…" on the person sheet: the relationships of the person chosen, then back to the sheet.
#[gpui::test]
async fn the_sheet_tells_the_relationship_with_someone(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-relationship");
    let path = example_saga(&dir.file("example.saga"));
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let (home, father) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let home = db.get_default_handle().unwrap();
        let person = db.get_person_from_handle(&home).unwrap();
        let family = person.get_parent_family_handle_list().first().unwrap();
        let family = db.get_family_from_handle(family).unwrap();
        (home, family.get_father_handle().unwrap().clone())
    });
    workspace.update(&mut cx, |ws, cx| {
        ws.set_section(Section::Person, cx);
        ws.select(&home, cx);
    });
    cx.run_until_parked();
    let more = cx.debug_bounds("sheet-more").expect("the menu");
    cx.simulate_click(more.center(), Modifiers::none());
    cx.run_until_parked();
    let link = cx.debug_bounds("sheet-relationship").expect("the link");
    cx.simulate_click(link.center(), Modifiers::none());
    cx.run_until_parked();
    let view = workspace
        .read_with(&cx, |ws, _| ws.relationship_view().cloned())
        .expect("the screen");
    assert!(cx.debug_bounds("relcalc-person-0").is_some());
    view.update(&mut cx, |v, cx| v.choose(father.clone(), cx));
    cx.run_until_parked();
    view.read_with(&cx, |v, _| {
        let result = v.result.as_ref().unwrap();
        assert_eq!(v.person, home);
        assert_eq!(result.other.handle, father);
        assert!(!result.lines.is_empty());
    });
    let back = cx.debug_bounds("relationship-back").unwrap();
    cx.simulate_click(back.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.relationship_view().is_none()));
    // Back on the sheet, its menu closed.
    assert!(cx.debug_bounds("sheet-more").is_some());
    assert!(cx.debug_bounds("sheet-relationship").is_none());
    // Another section, or another person, leaves the screen too.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_relationship(&home, window, cx)
    });
    workspace.update(&mut cx, |ws, cx| ws.select(&father, cx));
    assert!(workspace.read_with(&cx, |ws, _| ws.relationship_view().is_none()));
}

/// "Correct the names" from the window: the preview writes nothing, a choice changed makes it again, an unticked writing is left out, Apply writes the rest in one change that Undo takes back.
#[gpui::test]
async fn correct_names_previews_then_applies(cx: &mut TestAppContext) {
    use saga_calc::tool::normalizenames::{Case, Options, Part, find};
    let dir = TempDir::new("tools-names");
    let path = example_saga(&dir.file("example.saga"));
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let settle = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        for _ in 0..3 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(100));
            cx.run_until_parked();
        }
    };
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
        cx.simulate_click(bounds.center(), Modifiers::none());
        settle(cx);
    };
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    tools.update(&mut cx, |v, cx| v.open(ToolId::NormalizeNames, cx));
    settle(&mut cx);
    click(&mut cx, "names-preview");
    assert_eq!(
        tools.read_with(&cx, |v, _| v.names.as_ref().unwrap().options),
        Options::default()
    );
    for (part, case) in [(Part::Surname, Case::Upper), (Part::Given, Case::Keep)] {
        tools.update(&mut cx, |v, cx| v.choose_case(part, case, cx));
        settle(&mut cx);
    }
    let options = Options {
        surname: Case::Upper,
        given: Case::Keep,
    };
    let expected = workspace.read_with(&cx, |ws, _| find(&ws.tree().unwrap().db, options).unwrap());
    let model = tools.read_with(&cx, |v, _| v.names.clone().unwrap());
    assert_eq!(model.options, options);
    assert_eq!(model.changes, expected);
    assert!(model.rows(Part::Given).is_empty());
    assert!(expected.len() > 1);
    // The tick box and its row are one target.
    click(&mut cx, "names-tick-0");
    assert!(!tools.read_with(&cx, |v, _| v.names.as_ref().unwrap().ticked(0)));
    click(&mut cx, "names-apply");
    let left = |ws: &Workspace| find(&ws.tree().unwrap().db, options).unwrap();
    assert_eq!(
        workspace.read_with(&cx, |ws, _| left(ws)),
        expected[..1].to_vec()
    );
    assert!(tools.read_with(&cx, |v, _| v.names.is_none()
        && v.messages.contains_key(&ToolId::NormalizeNames)));
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    assert_eq!(workspace.read_with(&cx, |ws, _| left(ws)), expected);
}

/// "Repair the tree" rebuilds the indexes after the check: the gender statistics, wrong before, are those of the people again, and stay so once the tree is closed.
#[gpui::test]
async fn repair_rebuilds_the_indexes(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-rebuild");
    let path = example_saga(&dir.file("example.saga"));
    let expected = {
        let mut db = DbGeneric::load(&path, false).unwrap();
        saga_calc::tool::rebuildgenderstat::rebuild_gender_stat(&mut db).unwrap();
        let right = db.gender_stats.stats.clone();
        db.gender_stats.clear_stats();
        let mut trans = db.transaction_begin("empty", false);
        db.transaction_commit(&mut trans).unwrap();
        db.close().unwrap();
        right
    };
    assert!(!expected.is_empty());
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    tools::set_file_env(Some(file_env()));
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let stats = |ws: &Workspace| ws.tree().unwrap().db.gender_stats.stats.clone();
    assert!(workspace.read_with(&cx, |ws, _| stats(ws)).is_empty());
    for step in tools.read_with(&cx, |v, _| v.repair_steps()) {
        assert!(workspace.update(&mut cx, |ws, cx| ws.run_tool_step(step, cx)));
    }
    assert!(tools.read_with(&cx, |v, _| v.check.as_ref().unwrap().rebuilt));
    assert_eq!(workspace.read_with(&cx, |ws, _| stats(ws)), expected);
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    let db = DbGeneric::load(&path, true).unwrap();
    assert_eq!(db.gender_stats.stats, expected);
    tools::set_file_env(None);
}

/// "Repair the tree" from the window: Verify proposes the corrections and changes nothing; once the user agrees, the backup, the corrections, and what was done.
#[gpui::test]
async fn repair_proposes_then_corrects(cx: &mut TestAppContext) {
    use saga_app::tools::repair;
    let dir = TempDir::new("tools-check");
    let path = example_saga(&dir.file("example.saga"));
    {
        let mut db = DbGeneric::load(&path, false).unwrap();
        break_a_link(&mut db);
        db.close().unwrap();
    }
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    tools::set_file_env(Some(file_env()));
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let settle = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        for _ in 0..5 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(100));
            cx.run_until_parked();
        }
    };
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
        cx.simulate_click(bounds.center(), Modifiers::none());
        settle(cx);
    };
    let dump = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| saga_db::dump::dump(&ws.tree().unwrap().db))
    };
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    tools.update(&mut cx, |v, cx| v.open(ToolId::Check, cx));
    settle(&mut cx);
    let before = dump(&cx);

    click(&mut cx, "check-run");
    let proposed = tools.read_with(&cx, |v, _| v.check.clone()).unwrap();
    assert!(!proposed.repaired && !proposed.stale);
    assert!(repair::corrections(&proposed.checked) > 0);
    assert!(dump(&cx) == before, "Verify changed the tree");
    assert!(tools.read_with(&cx, |v, _| v.backup_result.is_none()));
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "saga"))
            .count(),
        1
    );

    // A change to the tree: the corrections proposed are to be looked for again.
    workspace.update(&mut cx, |ws, cx| ws.changed(None, cx));
    settle(&mut cx);
    assert!(tools.read_with(&cx, |v, _| v.check.as_ref().unwrap().stale));
    assert!(cx.debug_bounds("check-repair").is_none());
    click(&mut cx, "check-leave");
    assert!(tools.read_with(&cx, |v, _| v.check.is_none()));
    click(&mut cx, "check-run");

    click(&mut cx, "check-repair");
    let done = tools.read_with(&cx, |v, _| v.check.clone()).unwrap();
    assert!(done.repaired && done.rebuilt);
    assert_eq!(done.checked.findings, proposed.checked.findings);
    let (backup, _) = tools
        .read_with(&cx, |v, _| v.backup_result.clone())
        .unwrap()
        .unwrap();
    assert_eq!(backup.parent(), path.parent());
    let copy = DbGeneric::load(&backup, true).unwrap();
    assert!(saga_db::dump::dump(&copy)["tables"] == before["tables"]);
    assert!(cx.debug_bounds("check-open-backup").is_some());

    click(&mut cx, "check-run");
    let left = tools.read_with(&cx, |v, _| v.check.clone()).unwrap();
    assert_eq!(repair::corrections(&left.checked), 0);
    tools::set_file_env(None);
}

/// Without `SAGA_RESOURCES`, the check of the example stops on its media path, and says why.
#[test]
fn check_without_the_media_variable_says_why() {
    let mut vars: std::collections::BTreeMap<String, String> = std::env::vars().collect();
    vars.remove("SAGA_RESOURCES");
    let mut db = example_db();
    let error = tools::repair(&mut db, FileEnv::from_vars(vars)).unwrap_err();
    assert!(tools::error_text(&error).contains("SAGA_RESOURCES"));
    // The transaction was rolled back: the tree can be checked again.
    assert!(tools::repair(&mut db, file_env()).is_ok());
}

/// Remove unused objects from the window: the marked rows go in one transaction, which Undo takes back.
#[gpui::test]
async fn remove_unused_then_undo(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-unused");
    let path = example_with_unused(&dir);
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    assert!(workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::FindUnused([true; 7]), cx)
    }));
    let expected = workspace.read_with(&cx, |ws, _| {
        collect_unused(&ws.tree().unwrap().db, [true; 7]).unwrap()
    });
    let rows = tools.read_with(&cx, |v, _| v.unused.clone().unwrap());
    assert_eq!(
        rows.rows.iter().map(|(r, _)| r.clone()).collect::<Vec<_>>(),
        expected
    );
    assert!(rows.marked().is_empty());
    tools.update(&mut cx, |v, cx| {
        v.unused_marks(Some(0), None, cx);
        v.unused_marks(Some(1), None, cx);
    });
    let marked = tools.read_with(&cx, |v, _| v.unused.as_ref().unwrap().marked());
    assert_eq!(marked.len(), 2);
    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::RemoveUnused(marked.clone()), cx)
    });
    let gone = |ws: &Workspace| {
        marked.iter().all(|row| {
            !ws.tree()
                .unwrap()
                .db
                .has_handle(unused::unused_key(row), &row.handle)
        })
    };
    assert!(workspace.read_with(&cx, |ws, _| gone(ws)));
    assert_eq!(
        tools.read_with(&cx, |v, _| v.unused.as_ref().unwrap().rows.len()),
        expected.len() - 2
    );
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    workspace.read_with(&cx, |ws, _| {
        for row in &marked {
            assert!(
                ws.tree()
                    .unwrap()
                    .db
                    .has_handle(unused::unused_key(row), &row.handle)
            );
        }
    });
}

/// "Verify the Data" from the window: the marks are kept in the tree's marks file and come back at the next run.
#[gpui::test]
async fn verify_marks_are_kept_between_runs(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-verify");
    verify::set_marks_dir(Some(dir.file("marks")));
    let path = example_saga(&dir.file("example.saga"));
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let run = |cx: &mut VisualTestContext| {
        workspace.update(cx, |ws, cx| {
            ws.run_tool_step(ToolRequest::Verify(VerifyOptions::default()), cx)
        })
    };
    assert!(run(&mut cx));
    let expected = workspace.read_with(&cx, |ws, _| {
        Verify::run_the_tool(&ws.tree().unwrap().db, VerifyOptions::default()).unwrap()
    });
    let model = tools.read_with(&cx, |v, _| v.verify.clone().unwrap());
    assert_eq!(
        model
            .rows
            .iter()
            .map(|(r, _)| r.clone())
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(model.marked(), 0);
    tools.update(&mut cx, |v, cx| {
        v.toggle_verify(0, cx);
        v.toggle_verify(2, cx);
    });
    let marks = tools.read_with(&cx, |v, _| v.verify_marks.clone().unwrap());
    assert!(marks.exists());
    assert!(marks.starts_with(dir.file("marks")));
    assert!(run(&mut cx));
    tools.read_with(&cx, |v, _| {
        let model = v.verify.as_ref().unwrap();
        assert_eq!(model.marked(), 2);
        assert!(model.rows[0].1 && model.rows[2].1);
    });
    // Drawn with the groups open.
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    tools.update(&mut cx, |v, cx| v.open(ToolId::Verify, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("verify-mark-all").is_some());
    verify::set_marks_dir(None);
}

const ARK_A: &str = "https://archives.aisne.fr/ark:/63271/vta0000000001/daogrp/0/4";
const ARK_B: &str = "https://archives.aisne.fr/ark:/63271/vta0000000002/daogrp/0/9";
const REGISTER: &str = "https://www.geneanet.org/registres/view/1000001/12";

/// The example `.saga` with three sources whose titles are web links, each cited by a new event: two registers of one archive, one in the other's title with a Geneanet register.
fn example_with_links(dir: &TempDir) -> (std::path::PathBuf, String) {
    use saga_model::citation::Citation;
    use saga_model::citationbase::CitationBase;
    use saga_model::src::Source;
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    let mut trans = db.transaction_begin("add", false);
    let mut event_of_a = String::new();
    for title in [ARK_A.to_owned(), format!("{ARK_B} ; {REGISTER}")] {
        let mut source = Source::new();
        source.title = title;
        let source = db.add_source(&mut source, &mut trans, true).unwrap();
        let mut citation = Citation::new();
        citation.source_handle = Some(source);
        let citation = db.add_citation(&mut citation, &mut trans, true).unwrap();
        let mut event = Event::new();
        event.add_citation(citation);
        let event = db.add(&mut event, &mut trans, true).unwrap();
        if event_of_a.is_empty() {
            event_of_a = event;
        }
    }
    db.transaction_commit(&mut trans).unwrap();
    db.close().unwrap();
    (path, event_of_a)
}

/// "Normalise sources from web links" from the window: the preview writes nothing, unticking a register leaves its sources out, Apply writes the rest in one change that Undo takes back.
#[gpui::test]
async fn normalize_sources_previews_then_applies(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-normalize");
    let (path, _) = example_with_links(&dir);
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let count = |ws: &Workspace| {
        let db = &ws.tree().unwrap().db;
        (db.get_number_of_repositories(), db.get_number_of_sources())
    };
    let before = workspace.read_with(&cx, |ws, _| count(ws));
    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::NormalizePreview, cx)
    });
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before);
    let model = tools.read_with(&cx, |v, _| v.normalize.clone().unwrap());
    let summary = model.summary();
    assert_eq!((summary.repositories_new, summary.sources_new), (2, 3));
    assert_eq!((summary.citations_moved, summary.citations_new), (2, 1));
    // The sources removed, kept, and with links not recognised, are lists of their own.
    assert_eq!(model.lines(NormalizeTab::Removed).len(), 2);
    assert!(model.lines(NormalizeTab::Kept).is_empty());
    assert!(model.lines(NormalizeTab::Preview).is_empty());
    // The rows: the Aisne archives with its two registers, then Geneanet.
    let rows = model.rows();
    assert_eq!(rows[0], NormalizeRow::Repository(0));
    assert_eq!(model.tree[0].site.key, "ad02");
    assert_eq!(model.tree[0].registers[0].citations[0].page, "view 4");
    // Unticking the Geneanet register leaves out the source that has a link to it, with its archive link.
    let geneanet = rows
        .iter()
        .position(|r| *r == NormalizeRow::Repository(1))
        .unwrap();
    tools.update(&mut cx, |v, cx| v.toggle_normalize(rows[geneanet + 1], cx));
    let model = tools.read_with(&cx, |v, _| v.normalize.clone().unwrap());
    assert!(!model.ticked(rows[geneanet + 1]));
    assert!(model.ticked(NormalizeRow::Repository(0)));
    assert!(!model.applied(NormalizeRow::Citation(0, 1, 0)));
    let summary = model.summary();
    assert_eq!(
        (
            summary.repositories_new,
            summary.sources_new,
            summary.sources_removed
        ),
        (1, 1, 1)
    );
    let plan = model.current().clone();
    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::NormalizeApply(plan), cx)
    });
    assert_eq!(
        workspace.read_with(&cx, |ws, _| count(ws)),
        (before.0 + 1, before.1)
    );
    assert!(tools.read_with(&cx, |v, _| v.normalize.is_none()
        && v.messages.contains_key(&ToolId::NormalizeSources)));
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before);
}

/// The person sheet opens the record of a citation from the link its note holds.
#[test]
fn the_sheet_reads_the_link_notes() {
    use saga_calc::tool::normalizesources::link_note;
    let note = link_note(&format!("A record\n{ARK_A}"), ARK_A);
    assert_eq!(
        saga_usecases::citation_links::note_links(&note),
        vec![ARK_A.to_owned()]
    );
    assert!(saga_usecases::citation_links::note_links(&Note::new(ARK_A)).is_empty());
}

/// "Verify the Data": the long labels wrap and every stepper stays inside the options card.
#[gpui::test]
async fn verify_options_fit_their_card(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-verify-layout");
    let path = example_saga(&dir.file("example.saga"));
    let (_workspace, mut cx) = open(cx, &dir, &path).await;
    cx.run_until_parked();
    let rail = cx.debug_bounds("rail-Tools").unwrap();
    cx.simulate_click(rail.center(), Modifiers::none());
    cx.run_until_parked();
    let button = cx.debug_bounds("tool-Verify").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    let card = cx.debug_bounds("verify-options").expect("the options card");
    for key in ["wedder", "lngwdw", "oldunm", "cbspan"] {
        let plus = cx
            .debug_bounds(Box::leak(format!("verify-{key}-plus").into_boxed_str()))
            .unwrap_or_else(|| panic!("the + of {key}"));
        assert!(
            plus.right() <= card.right(),
            "{key}: {plus:?} outside {card:?}"
        );
    }
}

/// Every tool has its icon built in.
#[test]
fn every_tool_has_an_icon() {
    use gpui::AssetSource;
    for info in &tools::TOOLS {
        let path = saga_app::ui::assets::icon(info.id.icon());
        assert!(
            saga_app::ui::assets::Assets.load(&path).unwrap().is_some(),
            "{path}"
        );
    }
}

/// A synthetic Wikidata for "Normalise places": a country, a département in it from 1790, a commune in the département.
struct FakePlaces;

impl saga_calc::tool::wikidata::PlaceLookup for FakePlaces {
    fn by_code(
        &mut self,
        property: &str,
        code: &str,
    ) -> Result<Vec<String>, saga_calc::tool::wikidata::LookupError> {
        Ok(if property == "P374" && code == "99001" {
            vec!["Q10".to_owned()]
        } else {
            Vec::new()
        })
    }
    fn by_name(
        &mut self,
        _name: &str,
        _language: &str,
    ) -> Result<Vec<String>, saga_calc::tool::wikidata::LookupError> {
        Ok(Vec::new())
    }
    fn entities(
        &mut self,
        ids: &[String],
    ) -> Result<Vec<saga_calc::tool::wikidata::Entity>, saga_calc::tool::wikidata::LookupError>
    {
        use saga_calc::tool::wikidata::{Claim, Entity, Rank, Ymd};
        let claim = |item: &str, start: Option<i64>| Claim {
            item: item.to_owned(),
            rank: Rank::Normal,
            start: start.map(|year| Ymd {
                year,
                month: 0,
                day: 0,
            }),
            end: None,
        };
        let entity = |id: &str, label: &str, class: &str, located_in: Vec<Claim>| {
            let mut e = Entity {
                id: id.to_owned(),
                ..Entity::default()
            };
            e.labels.insert("fr".to_owned(), label.to_owned());
            e.instance_of = vec![claim(class, None)];
            e.located_in = located_in;
            e
        };
        let mut commune = entity("Q10", "Villeneuve", "Q484170", vec![claim("Q4", None)]);
        commune
            .codes
            .insert("P374".to_owned(), vec!["99001".to_owned()]);
        let all = [
            entity("Q1", "Pays Z", "Q6256", Vec::new()),
            entity("Q4", "Dept X", "Q6465", vec![claim("Q1", Some(1790))]),
            commune,
        ];
        Ok(all.into_iter().filter(|e| ids.contains(&e.id)).collect())
    }
}

/// "Normalise places" from the window: the lookup runs on its own thread and writes nothing, the preview shows the hierarchy with the flat places under the commune they become, Apply writes it in one change that Undo takes back.
#[gpui::test]
async fn normalize_places_previews_then_applies(cx: &mut TestAppContext) {
    use saga_app::tools::model::places::PlacesRow;
    use saga_model::place::Place;
    let dir = TempDir::new("tools-places");
    let path = example_saga(&dir.file("example.saga"));
    {
        let mut db = DbGeneric::load(&path, false).unwrap();
        let mut trans = db.transaction_begin("add", false);
        for title in [
            "Villeneuve, 99001, Dept X, Pays Z",
            "VILLENEUVE,99001,Dept X",
        ] {
            let mut place = Place::new();
            place.name.value = title.to_owned();
            place.title = title.to_owned();
            db.add(&mut place, &mut trans, true).unwrap();
        }
        db.transaction_commit(&mut trans).unwrap();
        db.close().unwrap();
    }
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    tools.update(&mut cx, |v, _| {
        v.places_maker = std::sync::Arc::new(|_| Box::new(FakePlaces));
    });
    let count = |ws: &Workspace| ws.tree().unwrap().db.get_number_of_places();
    let before = workspace.read_with(&cx, |ws, _| count(ws));
    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::PlacesPreview, cx)
    });
    for _ in 0..500 {
        if tools.read_with(&cx, |v, _| v.places.is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(250));
        cx.run_until_parked();
    }
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before);
    let model = tools.read_with(&cx, |v, _| v.places.clone().unwrap());
    // Pays Z, then Dept X, then Villeneuve with the two flat places under it.
    let names: Vec<&str> = model
        .rows()
        .iter()
        .filter_map(|row| match row {
            PlacesRow::Node(n, _) => Some(model.plan.nodes[*n].name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["Pays Z", "Dept X", "Villeneuve"]);
    let originals = model
        .rows()
        .iter()
        .filter(|row| matches!(row, PlacesRow::Original(..)))
        .count();
    assert_eq!(originals, 2);
    assert!(model.rows().iter().all(|row| model.ticked(*row)));
    let summary = model.current().summary();
    assert_eq!((summary.created, summary.merged), (2, 1));
    let plan = model.current().clone();
    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::PlacesApply(plan), cx)
    });
    // Two places created (Pays Z, Dept X), one merged into the other.
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before + 1);
    assert!(tools.read_with(&cx, |v, _| v.places.is_none()
        && v.messages.contains_key(&ToolId::NormalizePlaces)));
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before);
}

/// The progress line of the lookup says the stage, the commune under way, the requests and the answers from the cache, and a pause with its reason and its seconds.
#[test]
fn the_lookup_says_where_it_stands_and_why_it_waits() {
    use saga_calc::tool::wikidata::{LookupState, PauseReason, Stage};
    use std::time::{Duration, Instant};
    saga_app::i18n::init_language("en_US");
    let now = Instant::now();
    let mut state = LookupState {
        stage: Stage::Communes,
        done: 190,
        total: 238,
        current: "Benay".to_owned(),
        requests: 42,
        cached: 300,
        ..LookupState::default()
    };
    let line = places::lookup_progress(&state, now);
    assert_eq!(
        line.title,
        "Looking up the communes on Wikidata: 190 of 238 · Benay"
    );
    assert_eq!(line.counts, "42 requests sent, 300 answers from the cache");
    assert!(line.pause.is_none() && line.share > 0.8 && line.share < 0.9);
    state.pause = Some((now + Duration::from_millis(11_400), PauseReason::SlowDown));
    state.attempt = 2;
    assert_eq!(
        places::lookup_progress(&state, now).pause.as_deref(),
        Some("Wikidata asks to slow down: pause, attempt 2 of 6 in 12 s")
    );
    state.pause = Some((now + Duration::from_secs(5), PauseReason::Unavailable(503)));
    assert!(
        places::lookup_progress(&state, now)
            .pause
            .unwrap()
            .starts_with("Wikidata is unavailable for a moment (HTTP 503)")
    );
    let link = |start: Option<i64>, end: Option<i64>| {
        let ymd = |year| saga_calc::tool::wikidata::Ymd {
            year,
            month: 0,
            day: 0,
        };
        saga_calc::tool::normalizeplaces::ParentLink {
            key: String::new(),
            start: start.map(ymd),
            end: end.map(ymd),
        }
    };
    assert_eq!(places::link_span(&link(Some(1790), None)), "since 1790");
    assert_eq!(places::link_span(&link(None, Some(2015))), "until 2015");
    assert_eq!(
        places::link_span(&link(Some(1960), Some(2015))),
        "1960 to 2015"
    );
    state.stage = Stage::Codes;
    assert_eq!(
        places::lookup_progress(&state, now).title,
        "Looking up the INSEE, NIS and postal codes on Wikidata"
    );
}

/// "Find duplicate records" from the window: the search writes nothing and ticks only the citations that are surely one record; a number given in the hierarchy's panel makes the search again; Merge merges the ticked ones in one change that Undo takes back.
#[gpui::test]
async fn duplicate_records_are_merged_after_a_choice(cx: &mut TestAppContext) {
    use saga_app::tools::model::records::RecordsRow;
    use saga_calc::tool::duplicaterecords::GroupKind;
    use saga_model::citation::Citation;
    let dir = TempDir::new("tools-records");
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    let source = db.iter_sources().next().unwrap().unwrap().handle;
    let birth = db
        .get_from_saga_id::<saga_model::person::Person>("I0044")
        .unwrap()
        .unwrap()
        .get_birth_ref()
        .unwrap()
        .r#ref
        .clone()
        .unwrap();
    let mut event = db.get_event_from_handle(&birth).unwrap();
    let mut handles = Vec::new();
    for page in ["view 1, record no. 3", "view 1, record no. 3", "view 1"] {
        let mut citation = Citation {
            page: page.into(),
            source_handle: source.clone(),
            ..Citation::default()
        };
        saga_usecases::edit::save_citation(&mut db, &mut citation).unwrap();
        let handle = citation.handle.unwrap();
        saga_model::citationbase::CitationBase::add_citation(&mut event, handle.clone());
        handles.push(handle);
    }
    saga_usecases::edit::save_event(&mut db, &mut event).unwrap();
    db.close().unwrap();

    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let count = |ws: &Workspace| ws.tree().unwrap().db.get_number_of_citations();
    let before = workspace.read_with(&cx, |ws, _| count(ws));
    tools.update(&mut cx, |v, cx| v.open(ToolId::DuplicateRecords, cx));
    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::RecordsSearch, cx)
    });
    cx.run_until_parked();
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before);
    let model = tools.read_with(&cx, |v, _| v.records.clone().unwrap());
    assert_eq!(model.count(GroupKind::Same), 1);
    assert_eq!(model.count(GroupKind::NoNumber), 1);
    // The example's record over two pages is proposed, and not ticked.
    assert_eq!(model.count(GroupKind::Pages), 1);
    assert_eq!(model.lists().len(), 1);
    assert_eq!(model.lists()[0].len(), 2);

    // The user ticks the three citations of the view: they are the same record.
    let group = model.rows(GroupKind::NoNumber)[0];
    assert!(matches!(group, RecordsRow::Group(_)));
    tools.update(&mut cx, |v, _| v.records.as_mut().unwrap().toggle(group));
    let lists = tools.read_with(&cx, |v, _| v.records.as_ref().unwrap().lists());
    assert_eq!(lists.len(), 2);
    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::RecordsMerge(lists), cx)
    });
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before - 2);
    // The search was made again: only what was not chosen is left.
    tools.read_with(&cx, |v, _| {
        let groups = &v.records.as_ref().unwrap().groups;
        assert!(groups.iter().all(|g| g.kind == GroupKind::Pages));
        assert!(v.messages.contains_key(&ToolId::DuplicateRecords));
    });
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before);
}

/// A click on a citation of "Find duplicate records" shows what it cites: the images of its record, else its web page.
#[gpui::test]
async fn a_duplicate_record_opens_what_it_cites(cx: &mut TestAppContext) {
    use saga_calc::tool::duplicaterecords::GroupKind;
    use saga_model::citation::Citation;
    use saga_model::mediaref::MediaRef;
    let dir = TempDir::new("tools-records-view");
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    let source = db.iter_sources().next().unwrap().unwrap().handle;
    let mut event = db.iter_events().next().unwrap().unwrap();
    event.citation_list.clear();
    let mut media = Vec::new();
    db.with_txn("test", |db, trans| {
        for (page, link) in [
            ("view 62", None),
            ("view 63", None),
            ("jean martin", Some("https://example.org/jean")),
            ("jean martin", Some("https://example.org/jean")),
        ] {
            let mut citation = Citation {
                page: page.into(),
                source_handle: source.clone(),
                ..Citation::default()
            };
            if let Some(link) = link {
                let mut note = Note::new(link);
                citation
                    .note_list
                    .push(db.add_note(&mut note, trans, true)?);
            } else {
                let file = dir.file(&format!("{page}.png"));
                image::DynamicImage::new_rgb8(4, 2).save(&file).unwrap();
                let mut object = saga_model::media::Media::new();
                object.path = file.to_string_lossy().into_owned();
                object.mime = "image/png".into();
                let handle = db.add_media(&mut object, trans, true)?;
                media.push(handle.clone());
                let mut reference = MediaRef::new();
                reference.r#ref = Some(handle);
                citation.media_list.push(reference);
            }
            let handle = db.add_citation(&mut citation, trans, true)?;
            if link.is_none() {
                event.citation_list.push(handle);
            }
        }
        db.commit_event(&mut event, trans, None);
        Ok::<_, saga_db::DbError>(())
    })
    .unwrap();
    db.close().unwrap();

    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    tools.update(&mut cx, |v, cx| v.open(ToolId::DuplicateRecords, cx));
    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::RecordsSearch, cx)
    });
    let mut click = |kind: GroupKind, page: &str| {
        let row = tools.update(&mut cx, |v, cx| {
            v.records_kind = kind;
            cx.notify();
            let model = v.records.as_ref().unwrap();
            model.rows(kind).iter().position(|row| match row {
                saga_app::tools::model::records::RecordsRow::Citation(g, c) => {
                    model.groups[*g].citations[*c].page.place == page
                }
                _ => false,
            })
        });
        cx.run_until_parked();
        let id: &'static str = Box::leak(format!("records-view-{}", row.unwrap()).into_boxed_str());
        let at = cx.debug_bounds(id).unwrap().center();
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    };
    click(GroupKind::SameLink, "jean martin");
    click(GroupKind::Pages, "view 63");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.org/jean"));
    workspace.read_with(&cx, |ws, cx| {
        let view = ws.document().expect("the viewer is open").read(cx);
        assert_eq!(view.document.handle, media[1]);
        assert_eq!((view.index, view.strip.len()), (1, 2));
    });
}

/// "Add the images from Geneanet" from the window: reading the file writes nothing and ticks what is sure; the user says who the others are; Add writes the images ticked in one change that Undo takes back. The file and the tree are of an invented family.
#[gpui::test]
async fn images_from_geneanet_are_added_after_a_choice(cx: &mut TestAppContext) {
    use saga_app::tools::model::geneanet::GeneanetRow;
    let dir = TempDir::new("tools-geneanet");
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../saga-calc/tests/data");
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    exchange::import_into_tree(&path, &data.join("geneanet.ged"), Box::new(NoUser)).unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    // The window shows Léa: Jean's portrait is on the web, which a test does not ask.
    let lea = db.get_from_saga_id::<saga_model::person::Person>("I0003");
    let lea = lea.unwrap().unwrap().handle.unwrap();
    db.set_default_person_handle(Some(&lea));
    db.close().unwrap();

    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let count = |ws: &Workspace| ws.tree().unwrap().db.get_number_of_media();
    let before = workspace.read_with(&cx, |ws, _| count(ws));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    tools.update(&mut cx, |v, cx| v.open(ToolId::Geneanet, cx));

    // Another file is refused, with words.
    let run = |cx: &mut VisualTestContext, step| {
        workspace.update(cx, |ws, cx| ws.run_tool_step(step, cx));
        cx.run_until_parked();
    };
    run(
        &mut cx,
        ToolRequest::GeneanetRead(data.join("geneanet.ged")),
    );
    tools.read_with(&cx, |v, _| {
        assert!(v.geneanet.is_none());
        assert!(v.errors[&ToolId::Geneanet].contains("not a file of Saga's Geneanet extension"));
    });

    run(
        &mut cx,
        ToolRequest::GeneanetRead(data.join("geneanet.tar")),
    );
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before);
    let model = tools.read_with(&cx, |v, _| v.geneanet.clone().unwrap());
    // Jean and Léa are found, Zoé is one of two, Ulysse is not in the tree.
    assert_eq!(model.counts(), (2, 1, 1));
    assert_eq!(model.choices().len(), 6);
    let rows = model.rows();
    assert_eq!(
        rows[..3],
        [
            GeneanetRow::Person(2),
            GeneanetRow::Candidate(2, 0),
            GeneanetRow::Candidate(2, 1),
        ]
    );

    // A click says who Zoé is, which shows and ticks her image; another leaves Jean's group photo out.
    let click = |cx: &mut VisualTestContext, wanted: GeneanetRow| {
        let row = tools.read_with(cx, |v, _| {
            let rows = v.geneanet.as_ref().unwrap().rows();
            rows.iter().position(|row| *row == wanted).unwrap()
        });
        let id: &'static str = Box::leak(format!("geneanet-tick-{row}").into_boxed_str());
        let at = cx.debug_bounds(id).unwrap().center();
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    };
    click(&mut cx, GeneanetRow::Candidate(2, 1));
    click(&mut cx, GeneanetRow::Image(0, 3));
    let model = tools.read_with(&cx, |v, _| v.geneanet.clone().unwrap());
    assert_eq!(model.counts(), (3, 0, 1));
    assert!(model.ticked(2, 0) && !model.ticked(0, 3) && !model.person_ticked(0));
    assert_eq!(model.choices().len(), 6);

    run(&mut cx, ToolRequest::GeneanetAdd(model.choices()));
    // Two records, the group photo by Léa, and Zoé's; Jean's portrait took the place of the one on the web.
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before + 4);
    tools.read_with(&cx, |v, _| {
        assert!(v.errors.is_empty());
        assert!(v.messages.contains_key(&ToolId::Geneanet));
        // Zoé is still the one chosen, and what was left out stays so.
        let model = v.geneanet.as_ref().unwrap();
        assert_eq!(model.counts(), (3, 0, 1));
        assert!(model.choices().is_empty());
    });
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    assert_eq!(workspace.read_with(&cx, |ws, _| count(ws)), before);
}

/// "Compare with another tree", a Saga addition: another file is refused with words, the people of both trees come ticked and the absent ones not, a relative ticked beside a person is ticked among the absent, and Add is one change.
#[gpui::test]
async fn another_tree_is_compared_and_what_is_ticked_is_added(cx: &mut TestAppContext) {
    use saga_app::tools::compare::{CompareSource, CompareTab, Reply};
    let dir = TempDir::new("tools-compare");
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../saga-calc/tests/data");
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    exchange::import_into_tree(&path, &data.join("compare-mine.ged"), Box::new(NoUser)).unwrap();

    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let people = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.tree().unwrap().db.get_number_of_people())
    };
    let before = people(&cx);
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    tools.update(&mut cx, |v, cx| v.open(ToolId::CompareTrees, cx));
    let run = |cx: &mut VisualTestContext, step| {
        workspace.update(cx, |ws, cx| ws.run_tool_step(step, cx));
        tools.update(cx, |v, cx| v.finished(cx));
        cx.run_until_parked();
    };
    let source = |name: &str| {
        ToolRequest::CompareRead(CompareSource {
            file: data.join(name),
            folder: None,
            owner: String::new(),
        })
    };
    run(&mut cx, source("../geneanet_test.rs"));
    tools.read_with(&cx, |v, _| {
        assert!(v.compare.model.is_none());
        assert!(v.errors[&ToolId::CompareTrees].contains("geneanet_test.rs"));
    });
    // A recording of the Geneanet extension is a tree, named after the one it comes from.
    run(&mut cx, source("geneanet.tar"));
    tools.read_with(&cx, |v, _| {
        assert!(v.errors.is_empty());
        let model = v.compare.model.as_ref().unwrap();
        assert_eq!(
            (model.owner.as_str(), model.theirs.people()),
            ("exemple", 7)
        );
    });
    run(&mut cx, source("compare-theirs.ged"));

    let totals = |cx: &VisualTestContext| {
        tools.read_with(cx, |v, _| v.compare.model.as_ref().unwrap().choice().1)
    };
    let click = |cx: &mut VisualTestContext, id: String| {
        let id: &'static str = Box::leak(id.into_boxed_str());
        let at = cx.debug_bounds(id).unwrap_or_else(|| panic!("no {id}"));
        cx.simulate_click(at.center(), Modifiers::none());
        cx.run_until_parked();
    };
    let first = totals(&cx);
    tools.read_with(&cx, |v, _| {
        let model = v.compare.model.as_ref().unwrap();
        // The name typed is empty: the file's author.
        assert_eq!(model.owner, "Paul Girard");
        assert_eq!(model.picked(CompareTab::Common), (3, 3));
        // A place that nothing in the tree holds loses its capitals all the same.
        let places = model.found.common.iter().flat_map(|s| &s.rows);
        let places: Vec<_> = places.filter(|r| r.new_place.is_some()).collect();
        assert!(
            places
                .iter()
                .any(|r| r.theirs == "Rezé (44)" && r.written == "REZÉ (44)")
        );
        assert_eq!(model.picked(CompareTab::Absent).0, 0);
    });
    // Of one of the three, only another date is offered, which is not ticked.
    assert_eq!((first.common.0, first.absent), (2, (0, 0, 0)));

    // Everyone, off and on.
    click(&mut cx, "compare-everyone".to_owned());
    assert_eq!(totals(&cx), Default::default());
    click(&mut cx, "compare-everyone".to_owned());
    assert_eq!(totals(&cx), first);

    // The parents of everyone: the same people are ticked among the absent.
    click(&mut cx, "compare-category-Parents".to_owned());
    let with_parents = totals(&cx);
    assert!(with_parents.absent.0 > 0);
    assert_eq!(with_parents.common, first.common);
    click(&mut cx, "compare-category-Parents".to_owned());
    assert_eq!(totals(&cx), first);

    // One person of the absent, by a click on their tick.
    click(&mut cx, "compare-tab-absent".to_owned());
    click(&mut cx, "compare-tick-0".to_owned());
    let chosen = totals(&cx);
    assert_eq!((chosen.common, chosen.absent.0), (first.common, 1));
    // Without their dates.
    click(&mut cx, "compare-category-Dates".to_owned());
    assert!(totals(&cx).absent.1 < chosen.absent.1);

    // Saga is not sure of someone: "I do not know" for each leaves them aside.
    click(&mut cx, "compare-tab-confirm".to_owned());
    let doubts = tools.read_with(&cx, |v, _| {
        v.compare.model.as_ref().unwrap().count(CompareTab::Confirm)
    });
    assert!(doubts > 0);
    for _ in 1..doubts {
        click(&mut cx, "compare-unknown".to_owned());
    }
    tools.update(&mut cx, |v, cx| v.answer_compare(Reply::Unknown, cx));
    run(&mut cx, ToolRequest::CompareAgain);
    tools.read_with(&cx, |v, _| {
        let model = v.compare.model.as_ref().unwrap();
        assert_eq!(model.given, [0, 0, doubts]);
        assert!(model.question().is_none());
    });

    run(&mut cx, ToolRequest::CompareAdd);
    assert_eq!(people(&cx), before + 1);
    tools.read_with(&cx, |v, _| {
        assert!(v.errors.is_empty(), "{:?}", v.errors);
        assert_eq!(v.compare.done.unwrap().people, 1);
    });
    // The tree changed: the comparison is made again, and offers nothing twice.
    run(&mut cx, ToolRequest::CompareAgain);
    let after = totals(&cx);
    assert_eq!(after, Default::default(), "{after:?}");
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    assert_eq!(people(&cx), before);
}

/// The citations that "Normalise sources" leaves where they are have a list of their own, with the reason, and one moved by its own link follows its register's tick.
#[test]
fn normalize_sources_lists_the_citations_left() {
    use saga_app::tools::model::sources::{NormalizeModel, NormalizeRow, NormalizeTab};
    use saga_calc::tool::normalizesources::{Wording, build_plan, link_note};
    use saga_model::citation::Citation;
    use saga_model::src::Source;
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("add", false);
    let mut source = Source::new();
    source.title = "archives.aisne.fr".to_owned();
    let source = db.add_source(&mut source, &mut trans, true).unwrap();
    for link in [Some(ARK_A), None] {
        let mut citation = Citation::new();
        citation.source_handle = Some(source.clone());
        if let Some(link) = link {
            let note = db
                .add_note(&mut link_note(link, link), &mut trans, true)
                .unwrap();
            citation.note_list.push(note);
        }
        db.add_citation(&mut citation, &mut trans, true).unwrap();
    }
    db.transaction_commit(&mut trans).unwrap();
    let mut model = NormalizeModel::new(build_plan(&db, Wording::default()).unwrap());
    let left = model.lines(NormalizeTab::Left);
    assert_eq!(left.len(), 1);
    assert!(left[0].1.ends_with("no link in its notes"), "{}", left[0].1);
    assert_eq!(model.lines(NormalizeTab::Kept).len(), 1);
    let moved = NormalizeRow::Citation(0, 0, 0);
    assert!(model.applied(moved));
    model.toggle(NormalizeRow::Register(0, 0));
    assert!(!model.applied(moved));
    assert!(model.current().is_empty());
}

/// "Tidy the files" from the window: the list changes nothing; the button copies the tree, then the files; the former ones Saga had made are put aside when the user asks for it.
#[gpui::test]
async fn the_files_are_tidied(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-files");
    let path = example_saga(&dir.file("example.saga"));
    let former = "Archives départementales de l'Aisne/view.jpg";
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.file("media").to_string_lossy()));
    std::fs::create_dir_all(dir.file("media").join(former).parent().unwrap()).unwrap();
    std::fs::write(dir.file("media").join(former), "a view").unwrap();
    let mut media = db.iter_media().filter_map(Result::ok).next().unwrap();
    media.path = former.to_owned();
    let handle = media.handle.clone().unwrap();
    db.with_txn::<_, saga_db::DbError>("former", |db, trans| {
        db.commit_media(&mut media, trans, None);
        Ok(())
    })
    .unwrap();
    db.close().unwrap();

    let (workspace, mut cx) = open(cx, &dir, &path).await;
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    tools.update(&mut cx, |v, cx| {
        v.open(ToolId::Files, cx);
        v.request(vec![ToolRequest::FilesPreview], cx);
    });
    let settle = |cx: &mut VisualTestContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(50));
        cx.run_until_parked();
    };
    let of = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            db.get_media_from_handle(&handle).unwrap().path
        })
    };
    settle(&mut cx);
    let plan = tools.read_with(&cx, |v, _| v.files.clone().expect("the list"));
    assert_eq!((plan.names.len(), plan.former), (1, 0));
    assert_eq!(plan.names[0].from, former);
    assert_eq!(of(&cx), former);

    tools.update(&mut cx, |v, cx| v.tidy_files(cx));
    settle(&mut cx);
    let new = of(&cx);
    assert_eq!(new, plan.names[0].to);
    assert_eq!(
        std::fs::read_to_string(dir.file("media").join(&new)).unwrap(),
        "a view"
    );
    let plan = tools.read_with(&cx, |v, _| {
        assert!(v.errors.is_empty(), "{:?}", v.errors);
        v.files.clone().unwrap()
    });
    assert_eq!((plan.names.len(), plan.right, plan.former), (0, 1, 1));
    // The copy of the tree, beside it, has the former path.
    let copy = std::fs::read_dir(&dir.0)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|p| *p != path && p.extension().is_some_and(|e| e == "saga"));
    let copy = DbGeneric::load(&copy.expect("a copy of the tree"), true).unwrap();
    assert_eq!(copy.get_media_from_handle(&handle).unwrap().path, former);

    let button = cx.debug_bounds("files-put-aside").unwrap().center();
    cx.simulate_click(button, Modifiers::none());
    settle(&mut cx);
    assert!(!dir.file("media").join(former).exists());
    let aside = dir.file("media").join("Former files").join(former);
    assert!(aside.is_file());
}
