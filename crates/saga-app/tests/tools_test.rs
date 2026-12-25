//! The Tools section (`saga_app::tools`, `saga_app::tools_view`): the tools grouped as Gramps' Tools dialog groups them, the report of "Check and Repair Database" as cards and the backup made first, the marks of "Verify the Data" kept between runs, "Remove Unused Objects" and its undo, "Find database loop", each checked against what `saga-calc` returns on Gramps' example; then the screens in the main window.

mod common;

use std::path::Path;

use common::{TempDir, example_db, example_saga};
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::{Section, Workspace};
use saga_app::tools::{
    self, Category, CheckOutcome, NormalizeRow, NormalizeTab, ToolId, UnusedModel, VerifyModel,
    backup_name, report_cards,
};
use saga_app::tools_view::{Screen, ToolRequest};
use saga_calc::tool::check::check;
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

/// `build_plugin_tree`: the categories by key (Family Tree Processing, Family Tree Repair, Utilities), the tools of each by name.
#[test]
fn tools_are_grouped_as_gramps_groups_them() {
    saga_app::i18n::init_language("en_US");
    let grouped: Vec<(Category, Vec<String>)> = tools::grouped()
        .into_iter()
        .map(|(c, tools)| (c, tools.into_iter().map(ToolId::name).collect()))
        .collect();
    assert_eq!(
        grouped,
        vec![
            (
                Category::Processing,
                vec![
                    "Add the images from Geneanet".to_owned(),
                    "Compare with another tree".to_owned(),
                    "Find Possible Duplicate People".to_owned(),
                    "Find duplicate records".to_owned(),
                    "Merge Citations".to_owned(),
                    "Normalise places".to_owned(),
                    "Normalise sources from web links".to_owned(),
                ]
            ),
            (
                Category::Repair,
                vec![
                    "Check and Repair Database".to_owned(),
                    "Rebuild Gender Statistics".to_owned(),
                    "Rebuild Reference Maps".to_owned(),
                    "Rebuild Secondary Indexes".to_owned(),
                    "Remove Unused Objects".to_owned(),
                ]
            ),
            (
                Category::Utilities,
                vec![
                    "Find database loop".to_owned(),
                    "Relationship Calculator".to_owned(),
                    "Verify the Data".to_owned(),
                ]
            ),
        ]
    );
    assert_eq!(Category::Repair.label(), "Family Tree Repair");
    assert!(ToolId::Check.is_batch() && ToolId::MergeCitations.is_batch());
    assert!(!ToolId::RemoveUnused.is_batch());
}

#[test]
fn report_cards_split_the_report() {
    let text = "2 broken child/family links were fixed\n\tA was removed from the family of B\n\tC was removed from the family of D\n1 family with no parents or children found, removed.\n\tF0001\n3 empty objects removed:\n   1 person objects\n   2 family objects\n";
    let cards = report_cards(text);
    assert_eq!(cards.len(), 3);
    assert_eq!(cards[0].title, "2 broken child/family links were fixed");
    assert_eq!(
        cards[0].details,
        vec![
            "A was removed from the family of B",
            "C was removed from the family of D"
        ]
    );
    assert_eq!(cards[1].details, vec!["F0001"]);
    assert_eq!(
        cards[2].details,
        vec!["1 person objects", "2 family objects"]
    );
}

/// Gramps' example with a child removed behind its family's back: a broken child/family link.
fn broken_example() -> DbGeneric {
    let mut db = example_db();
    let family: Family = db
        .iter_objects::<Family>()
        .flatten()
        .find(|f| !f.get_child_ref_list().is_empty())
        .unwrap();
    let child = family.get_child_ref_list()[0].r#ref.clone().unwrap();
    let mut trans = db.transaction_begin("break", false);
    db.remove(ObjKey::Person, &child, &mut trans);
    db.transaction_commit(&mut trans).unwrap();
    db
}

/// The window's check gives the report `saga_calc::tool::check::check` prints, as cards.
#[test]
fn check_gives_the_report_of_saga_calc() {
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let mut reference = broken_example();
    let text = check(&mut reference, file_env()).unwrap().unwrap();
    let mut db = broken_example();
    match tools::run_check(&mut db, file_env()).unwrap() {
        CheckOutcome::Report { text: got, cards } => {
            assert_eq!(got, text);
            assert_eq!(cards, report_cards(&text));
            assert!(cards[0].title.contains("broken child/family link"));
        }
        other => panic!("{other:?}"),
    }
    // A second run finds nothing left to fix.
    assert_eq!(
        tools::run_check(&mut db, file_env()).unwrap(),
        CheckOutcome::NoErrors
    );
    saga_db::clock::set_fixed(None);
}

/// `ViewManager.__backup`: `<name>-<time>.gramps` next to the tree, the whole tree in Gramps XML.
#[test]
fn backup_writes_the_whole_tree_next_to_it() {
    assert_eq!(
        backup_name("Example/Tree", 1_775_692_800),
        "Example-Tree-2026-04-09-00-00-00.gramps"
    );
    let dir = TempDir::new("tools-backup");
    let path = example_saga(&dir.file("example.saga"));
    let db = DbGeneric::load(&path, true).unwrap();
    let backup = tools::backup(&db, &path, "Example").unwrap();
    assert_eq!(backup.parent(), path.parent());
    assert!(
        backup
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("Example-")
    );
    let mut copy = DbGeneric::new();
    exchange::import_file(&mut copy, &backup, None, Box::new(NoUser)).unwrap();
    assert_eq!(
        copy.get_number_of(ObjKey::Person),
        db.get_number_of(ObjKey::Person)
    );
    assert_eq!(
        copy.get_number_of(ObjKey::Family),
        db.get_number_of(ObjKey::Family)
    );
}

/// `VerifyResults`: the results of `Verify.run_the_tool` grouped by message, the marks, and the marks file.
#[test]
fn verify_model_marks_and_keeps_them() {
    let db = example_db();
    let results = Verify::run_the_tool(&db, VerifyOptions::default()).unwrap();
    assert!(!results.is_empty());
    let mut model = VerifyModel::new(results.clone(), &tools::Ignores::new());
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
    tools::set_marks_dir(Some(dir.0.clone()));
    let file = tools::ignores_path(Path::new("/trees/example.saga"));
    assert_eq!(file.parent(), Some(dir.0.as_path()));
    assert!(file.to_string_lossy().ends_with(".vfm"));
    assert!(tools::save_ignored(&file, &model.ignores()));
    let again = VerifyModel::new(results.clone(), &tools::load_ignored(&file));
    assert_eq!(again.marked(), 1);
    assert!(again.rows[0].1);
    assert!(tools::load_ignored(&dir.file("missing.vfm")).is_empty());
    tools::set_marks_dir(None);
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
    assert_eq!(tools::unused_key(&rows[0]), ObjKey::Event);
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
        ToolId::Rebuild,
        ToolId::RebuildRefMap,
        ToolId::RebuildGenderStat,
        ToolId::MergeCitations,
        ToolId::RelCalc,
        ToolId::NormalizeSources,
        ToolId::DuplicateRecords,
    ] {
        let button = cx
            .debug_bounds(Box::leak(format!("tool-{tool:?}").into_boxed_str()))
            .unwrap_or_else(|| panic!("the entry of {tool:?}"));
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(tools.read_with(&cx, |v, _| v.screen), Screen::Tool(tool));
    }
    // "Find database loop" runs as it opens, as Gramps' window does.
    let button = cx.debug_bounds("tool-FindLoop").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    let expected = workspace.read_with(&cx, |ws, _| FindLoop::run(&ws.tree().unwrap().db).unwrap());
    tools.read_with(&cx, |v, _| {
        assert_eq!(v.screen, Screen::Tool(ToolId::FindLoop));
        assert!(v.running.is_none());
        assert_eq!(v.loops.as_ref(), Some(&expected));
    });
}

/// Check and repair from the window: the backup first, then the report; the backup is a Gramps XML file next to the tree.
#[gpui::test]
async fn check_and_repair_backs_up_then_reports(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-check");
    let path = example_saga(&dir.file("example.saga"));
    let (workspace, mut cx) = open(cx, &dir, &path).await;
    tools::set_file_env(Some(file_env()));
    let tools = workspace.read_with(&cx, |ws, _| ws.tools_view().clone());
    let steps = tools.read_with(&cx, |v, _| v.check_steps());
    assert_eq!(steps, vec![ToolRequest::Backup, ToolRequest::Check]);
    for step in steps {
        assert!(workspace.update(&mut cx, |ws, cx| ws.run_tool_step(step, cx)));
    }
    let backup = tools
        .read_with(&cx, |v, _| v.backup_result.clone())
        .unwrap()
        .unwrap();
    assert!(backup.exists());
    assert_eq!(backup.parent(), path.parent());
    let done = tools.read_with(&cx, |v, _| v.check.clone()).unwrap();
    assert!(matches!(
        done.outcome,
        Ok(CheckOutcome::NoErrors | CheckOutcome::Report { .. })
    ));
    // The check is one transaction of the tree, as Gramps' batch transaction.
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.undo_labels().0),
        Some("Undo Check Integrity".to_owned())
    );
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tools, cx));
    tools.update(&mut cx, |v, cx| v.open(ToolId::Check, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("check-close").is_some());
    tools::set_file_env(None);
}

/// Without `SAGA_RESOURCES`, the check of the example stops on its media path, and says why.
#[test]
fn check_without_the_media_variable_says_why() {
    let mut vars: std::collections::BTreeMap<String, String> = std::env::vars().collect();
    vars.remove("SAGA_RESOURCES");
    let mut db = example_db();
    let error = tools::run_check(&mut db, FileEnv::from_vars(vars)).unwrap_err();
    assert!(tools::error_text(&error).contains("SAGA_RESOURCES"));
    // The transaction was rolled back: the tree can be checked again.
    assert!(tools::run_check(&mut db, file_env()).is_ok());
}

/// Remove unused objects from the window: the marked rows go in one transaction, which Edit > Undo takes back.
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
                .has_handle(tools::unused_key(row), &row.handle)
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
                    .has_handle(tools::unused_key(row), &row.handle)
            );
        }
    });
}

/// "Verify the Data" from the window: the marks are kept in the tree's marks file and come back at the next run.
#[gpui::test]
async fn verify_marks_are_kept_between_runs(cx: &mut TestAppContext) {
    let dir = TempDir::new("tools-verify");
    tools::set_marks_dir(Some(dir.file("marks")));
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
    tools::set_marks_dir(None);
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

/// "Normalise sources from web links" from the window: the preview writes nothing, unticking a register leaves its sources out, Apply writes the rest in one change that Edit > Undo takes back.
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
    assert_eq!(saga_app::sheet::note_links(&note), vec![ARK_A.to_owned()]);
    assert!(saga_app::sheet::note_links(&Note::new(ARK_A)).is_empty());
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
        let path = saga_app::assets::icon(info.id.icon());
        assert!(
            saga_app::assets::Assets.load(&path).unwrap().is_some(),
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

/// "Normalise places" from the window: the lookup runs on its own thread and writes nothing, the preview shows the hierarchy with the flat places under the commune they become, Apply writes it in one change that Edit > Undo takes back.
#[gpui::test]
async fn normalize_places_previews_then_applies(cx: &mut TestAppContext) {
    use saga_app::tools::PlacesRow;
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
    let line = tools::lookup_progress(&state, now);
    assert_eq!(
        line.title,
        "Looking up the communes on Wikidata: 190 of 238 · Benay"
    );
    assert_eq!(line.counts, "42 requests sent, 300 answers from the cache");
    assert!(line.pause.is_none() && line.share > 0.8 && line.share < 0.9);
    state.pause = Some((now + Duration::from_millis(11_400), PauseReason::SlowDown));
    state.attempt = 2;
    assert_eq!(
        tools::lookup_progress(&state, now).pause.as_deref(),
        Some("Wikidata asks to slow down: pause, attempt 2 of 6 in 12 s")
    );
    state.pause = Some((now + Duration::from_secs(5), PauseReason::Unavailable(503)));
    assert!(
        tools::lookup_progress(&state, now)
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
    assert_eq!(tools::link_span(&link(Some(1790), None)), "since 1790");
    assert_eq!(tools::link_span(&link(None, Some(2015))), "until 2015");
    assert_eq!(
        tools::link_span(&link(Some(1960), Some(2015))),
        "1960 to 2015"
    );
    state.stage = Stage::Codes;
    assert_eq!(
        tools::lookup_progress(&state, now).title,
        "Looking up the INSEE, NIS and postal codes on Wikidata"
    );
}

/// "Find duplicate records" from the window: the search writes nothing and ticks only the citations that are surely one record; a number given in the hierarchy's panel makes the search again; Merge merges the ticked ones in one change that Edit > Undo takes back.
#[gpui::test]
async fn duplicate_records_are_merged_after_a_choice(cx: &mut TestAppContext) {
    use saga_app::tools::RecordsRow;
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
                saga_app::tools::RecordsRow::Citation(g, c) => {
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

/// "Add the images from Geneanet" from the window: reading the file writes nothing and ticks what is sure; the user says who the others are; Add writes the images ticked in one change that Edit > Undo takes back. The file and the tree are of an invented family.
#[gpui::test]
async fn images_from_geneanet_are_added_after_a_choice(cx: &mut TestAppContext) {
    use saga_app::tools::GeneanetRow;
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
        assert!(v.errors[&ToolId::Geneanet].contains("not a file of Saga's Firefox extension"));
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
    use saga_app::compare::{CompareSource, CompareTab, Reply};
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
    run(&mut cx, source("geneanet.tar"));
    tools.read_with(&cx, |v, _| {
        assert!(v.compare.model.is_none());
        assert!(v.errors[&ToolId::CompareTrees].contains("geneanet.tar"));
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
