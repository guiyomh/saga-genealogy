//! The D3 screen in the main window (`saga_app::start::exchange_view`): import into a new tree and into the open tree, export, rename. What it runs is tested in `crates/saga-usecases/tests/exchange_test.rs`.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{TempDir, example_saga};
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_calc::filters::{FilterList, GenericFilter, Namespace};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::user::NoUser;
use saga_usecases::exchange::{self, ExportChoice, ExportFormat, GedcomVersion};

fn upstream(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream")
        .join(path)
}

fn sample_ged() -> PathBuf {
    upstream("example/gedcom/sample.ged")
}

/// No custom filter but one, in a file of the test's directory, so that no test reads the user's.
fn set_filters(dir: &TempDir) {
    let list = FilterList::new(&dir.file("custom_filters.xml").to_string_lossy());
    let mut filter = GenericFilter::new(Namespace::Person);
    filter.set_name("Garners");
    filter.add_rule(
        saga_calc::filters::rules::person::searchname::CLASS.new_rule(
            vec!["Garner".to_owned()],
            false,
            false,
        ),
    );
    list.add(Namespace::Person.name(), Arc::new(filter));
    saga_calc::filters::set_custom_filters(Some(Arc::new(list)));
}

/// A file imported into a database in memory.
fn reimport(file: &Path) -> DbGeneric {
    let mut db = DbGeneric::new();
    exchange::import_file(&mut db, file, None, Box::new(NoUser)).expect("re-import");
    db
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

async fn window(cx: &mut TestAppContext) -> (gpui::Entity<Workspace>, VisualTestContext) {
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
    (workspace, cx)
}

#[gpui::test]
async fn import_screen(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("exchange-screen");
    set_filters(&dir);
    let (workspace, mut cx) = window(cx).await;
    // Without a tree, the screen is there, for an import into a new tree.
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Exchange, cx));
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.section()),
        Section::Exchange
    );
    let new = dir.file("imported.saga");
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.import_now(sample_ged(), Some(new.clone()), window, cx)
    });
    let panel = workspace.read_with(&cx, |ws, _| ws.exchange_panel().clone());
    let (report, tree) = panel.read_with(&cx, |p, _| p.report.clone().unwrap());
    assert_eq!(tree.as_deref(), Some(new.as_path()));
    assert!(report.count(ObjKey::Person) > 0);
    assert!(!workspace.read_with(&cx, |ws, _| ws.busy()));

    // Into the open tree: the tree is closed, written, opened again, with the new people.
    let path = example_saga(&dir.file("example.saga"));
    let tree = session::open_tree(&path, false).unwrap();
    let before = tree.people.len();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    // With a tree open, the import still goes into a new tree unless the user says otherwise.
    assert!(panel.read_with(&cx, |p, _| p.into_new_tree));
    // Into the open tree, Saga asks first: on "Cancel", nothing is imported and no copy is made.
    panel.update(&mut cx, |p, _| p.into_new_tree = false);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.import_path(sample_ged(), window, cx)
    });
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(panel.read_with(&cx, |p, _| p.backup.is_none()));
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.tree().map(|t| t.people.len())),
        Some(before)
    );
    // On "Import", the copy of the tree as it was is made before anything is written.
    assert!(workspace.update_in(&mut cx, |ws, window, cx| {
        ws.backup_before_import(window, cx)
    }));
    let copy = panel
        .read_with(&cx, |p, _| p.backup.clone())
        .expect("a copy");
    let copied = session::open_tree(&copy, false).unwrap();
    assert_eq!(copied.people.len(), before);
    drop(copied);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.import_now(sample_ged(), None, window, cx)
    });
    let (report, tree) = panel.read_with(&cx, |p, _| p.report.clone().unwrap());
    assert!(tree.is_none());
    let added = report.count(ObjKey::Person);
    assert!(added > 0);
    let after = workspace.read_with(&cx, |ws, _| ws.tree().map(|t| t.people.len()));
    assert_eq!(after, Some(before + added));
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.section()),
        Section::Exchange
    );
    assert_eq!(panel.read_with(&cx, |p, _| p.people), before + added);
    assert_eq!(
        panel.read_with(&cx, |p, _| p.filters.clone()),
        vec!["Garners".to_owned()]
    );

    // Export the open tree, then rename it.
    let out = dir.file("export.ged");
    workspace.update(&mut cx, |ws, cx| {
        ws.export_now(
            out.clone(),
            ExportChoice {
                format: ExportFormat::Gedcom,
                ..ExportChoice::default()
            },
            cx,
        )
    });
    let exported = panel.read_with(&cx, |p, _| p.exported.clone().unwrap());
    assert_eq!(exported.people, before + added);
    assert_eq!(reimport(&out).get_number_of(ObjKey::Person), before + added);

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.rename_tree("  ", window, cx);
        ws.rename_tree("Renamed tree", window, cx);
    });
    let (title, dbname) = workspace.read_with(&cx, |ws, _| {
        let tree = ws.tree().unwrap();
        (tree.title.clone(), tree.db.get_dbname())
    });
    assert_eq!(title, "Renamed tree");
    assert_eq!(dbname.as_deref(), Some("Renamed tree"));
    assert!(
        session::recent_trees()
            .iter()
            .any(|item| item.name == "Renamed tree" && Path::new(&item.path) == path)
    );
    assert_eq!(
        panel.read_with(&cx, |p, cx| p.title_text(cx)),
        "Renamed tree"
    );
    workspace.update(&mut cx, |ws, cx| ws.close_tree(cx));
    let db = DbGeneric::load(&path, true).unwrap();
    assert_eq!(db.get_dbname().as_deref(), Some("Renamed tree"));
}

/// The version is chosen for GEDCOM only, and the witnesses for 5.5.1 only.
#[gpui::test]
async fn the_version_of_gedcom_is_chosen(cx: &mut TestAppContext) {
    init(cx);
    let (workspace, mut cx) = window(cx).await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Exchange, cx));
    let panel = workspace.read_with(&cx, |ws, _| ws.exchange_panel().clone());
    for (click, witnesses, version) in [
        ("", false, None),
        ("export-gedcom", true, Some(GedcomVersion::V551)),
        ("export-version-70", false, Some(GedcomVersion::V70)),
        ("export-version-551", true, Some(GedcomVersion::V551)),
        ("export-xml", false, None),
    ] {
        cx.run_until_parked();
        if !click.is_empty() {
            let bounds = cx.debug_bounds(click).expect(click);
            cx.simulate_click(bounds.center(), Modifiers::none());
            cx.run_until_parked();
        }
        assert_eq!(cx.debug_bounds("export-witnesses").is_some(), witnesses);
        assert_eq!(
            cx.debug_bounds("export-version-70").is_some(),
            version.is_some()
        );
        if let Some(version) = version {
            let choice = panel.read_with(&cx, |panel, _| panel.choice.clone());
            assert_eq!(
                (choice.format, choice.version),
                (ExportFormat::Gedcom, version)
            );
        }
    }
}
