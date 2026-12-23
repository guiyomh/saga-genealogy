//! Import and export (`saga_app::exchange`, `saga_app::exchange_view`): into a new tree and into the open tree, export to Gramps XML and GEDCOM and back, the export's proxies, the cancel of an import, the rename of a tree; then the D3 screen in the main window.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{TempDir, example_saga};
use gpui::{AppContext, TestAppContext, VisualTestContext};
use saga_app::exchange::{
    self, Content, ExportChoice, ExportFormat, ImportFailure, Progress, ProgressUser,
};
use saga_app::session;
use saga_app::shell::{Section, Workspace};
use saga_calc::filters::{FilterList, GenericFilter, Namespace};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::user::NoUser;

fn upstream(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream")
        .join(path)
}

fn sample_ged() -> PathBuf {
    upstream("example/gedcom/sample.ged")
}

fn data_gramps() -> PathBuf {
    upstream("example/gramps/data.gramps")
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

#[test]
fn formats_by_extension() {
    assert_eq!(
        exchange::Format::of(Path::new("a.GED")),
        Some(exchange::Format::Gedcom)
    );
    assert_eq!(
        exchange::Format::of(Path::new("a.gramps")),
        Some(exchange::Format::GrampsXml)
    );
    assert_eq!(
        exchange::Format::of(Path::new("a.gw")),
        Some(exchange::Format::GeneWeb)
    );
    assert_eq!(exchange::Format::of(Path::new("a.csv")), None);
    let mut db = DbGeneric::new();
    assert_eq!(
        exchange::import_file(&mut db, Path::new("a.csv"), None, Box::new(NoUser)),
        Err(ImportFailure::UnknownFormat(PathBuf::from("a.csv")))
    );
}

// `CLIDbManager.import_new_db`: a new tree named after the file, with what it holds.
#[test]
fn import_new_db_creates_a_tree() {
    let dir = TempDir::new("exchange-new-db");
    let (path, name, report) =
        exchange::import_new_db(&sample_ged(), &dir.file("sample"), Box::new(NoUser)).unwrap();
    assert_eq!(path, dir.file("sample.saga"));
    assert_eq!(name, "sample");
    assert!(!saga_db::utils::lock_path(&path).exists());
    let db = DbGeneric::load(&path, true).unwrap();
    assert_eq!(db.get_dbname().as_deref(), Some("sample"));
    assert_eq!(
        report.count(ObjKey::Person),
        db.get_number_of(ObjKey::Person)
    );
    assert_eq!(
        report.count(ObjKey::Family),
        db.get_number_of(ObjKey::Family)
    );
    assert!(report.count(ObjKey::Person) > 0);
    assert_eq!(report.format, exchange::Format::Gedcom);
    // An existing file is refused, and left as it is.
    assert!(matches!(
        exchange::import_new_db(&sample_ged(), &path, Box::new(NoUser)),
        Err(ImportFailure::Failed(_))
    ));
    assert!(path.exists());
    // A dot in the name typed does not start an extension.
    let (path, name, _) =
        exchange::import_new_db(&sample_ged(), &dir.file("sample.v2"), Box::new(NoUser)).unwrap();
    assert_eq!(path, dir.file("sample.v2.saga"));
    assert_eq!(name, "sample");
}

// The counts of a Gramps XML import come from `ImportInfo`.
#[test]
fn xml_counts_come_from_import_info() {
    let mut db = DbGeneric::new();
    let report = exchange::import_file(&mut db, &data_gramps(), None, Box::new(NoUser)).unwrap();
    for key in exchange::COUNTED {
        assert_eq!(report.count(key), db.get_number_of(key), "{key:?}");
    }
}

// A cancelled import leaves the tree as it was, as a failed one, and a new tree is deleted.
#[test]
fn a_cancelled_import_rolls_back() {
    let dir = TempDir::new("exchange-cancel");
    let path = example_saga(&dir.file("example.saga"));
    let before = DbGeneric::load(&path, true)
        .unwrap()
        .get_number_of(ObjKey::Person);
    let progress = Arc::new(Progress::default());
    progress.cancel();
    let result = exchange::import_into_tree(
        &path,
        &data_gramps(),
        Box::new(ProgressUser::new(progress.clone())),
    );
    assert_eq!(result, Err(ImportFailure::Cancelled));
    let db = DbGeneric::load(&path, true).unwrap();
    assert_eq!(db.get_number_of(ObjKey::Person), before);
    assert!(!saga_db::utils::lock_path(&path).exists());
    let result = exchange::import_into_tree(
        &path,
        &sample_ged(),
        Box::new(ProgressUser::new(progress.clone())),
    );
    assert_eq!(result, Err(ImportFailure::Cancelled));
    assert_eq!(
        DbGeneric::load(&path, true)
            .unwrap()
            .get_number_of(ObjKey::Person),
        before
    );
    let new = dir.file("new.saga");
    let result =
        exchange::import_new_db(&sample_ged(), &new, Box::new(ProgressUser::new(progress)));
    assert!(matches!(result, Err(ImportFailure::Cancelled)));
    assert!(!new.exists());
}

// The GUI's user: the percentage and text the window shows.
#[test]
fn progress_user_shows_the_percentage() {
    use saga_db::user::User;
    let progress = Arc::new(Progress::default());
    let mut user = ProgressUser::new(progress.clone());
    user.callback(42, Some("Writing individuals"));
    assert_eq!(progress.percent(), 42);
    assert_eq!(progress.text(), "Writing individuals");
    user.begin_progress("Title", "Message", 4);
    user.step_progress();
    assert_eq!(progress.percent(), 25);
    user.end_progress();
    assert_eq!(progress.percent(), 100);
    assert!(!user.cancelled());
    progress.cancel();
    assert!(user.cancelled());
}

#[test]
fn export_and_import_back() {
    let dir = TempDir::new("exchange-export");
    let db = reimport(&data_gramps());
    for (format, compress, name) in [
        (ExportFormat::GrampsXml, true, "out.gramps"),
        (ExportFormat::GrampsXml, false, "plain.gramps"),
        (ExportFormat::Gedcom, false, "out.ged"),
    ] {
        let choice = ExportChoice {
            format,
            compress,
            ..ExportChoice::default()
        };
        let report = exchange::export_tree(&db, &dir.file(name), &choice, &mut NoUser).expect(name);
        assert_eq!(report.people, db.get_number_of(ObjKey::Person));
        let raw = std::fs::read(&report.path).unwrap();
        assert_eq!(raw.starts_with(&[0x1f, 0x8b]), compress, "{name}");
        let back = reimport(&report.path);
        assert_eq!(
            back.get_number_of(ObjKey::Person),
            db.get_number_of(ObjKey::Person),
            "{name}"
        );
        assert_eq!(
            back.get_number_of(ObjKey::Family),
            db.get_number_of(ObjKey::Family),
            "{name}"
        );
    }
    // The extension is added when missing.
    let choice = ExportChoice {
        format: ExportFormat::Gedcom,
        ..ExportChoice::default()
    };
    let report = exchange::export_tree(&db, &dir.file("noext"), &choice, &mut NoUser).unwrap();
    assert_eq!(report.path, dir.file("noext.ged"));
}

// The content and filters of D3 go through Gramps' proxies, in `export.proxy-order`'s order.
#[test]
fn export_through_proxies() {
    let dir = TempDir::new("exchange-proxies");
    let db = reimport(&data_gramps());
    let person = db
        .iter_people()
        .map(Result::unwrap)
        .find(|p| !p.parent_family_list.is_empty())
        .expect("a person with parents");
    let handle = person.handle.clone().unwrap();
    // `IsAncestorOf([id, 1])` alone, applied directly.
    let filter = exchange::person_filter(&db, &Content::Ancestors(handle.clone()))
        .unwrap()
        .unwrap();
    let ancestors = filter.apply(&db, None, false).unwrap();
    assert!(ancestors.len() > 1 && ancestors.contains(&handle));
    let choice = ExportChoice {
        format: ExportFormat::GrampsXml,
        content: Content::Ancestors(handle.clone()),
        ..ExportChoice::default()
    };
    let report = exchange::export_tree(&db, &dir.file("anc.gramps"), &choice, &mut NoUser).unwrap();
    assert_eq!(report.people, ancestors.len());
    let back = reimport(&report.path);
    assert_eq!(back.get_number_of(ObjKey::Person), ancestors.len());
    // Living people and private records left out: never more than the whole tree, and the whole tree itself when nothing is living or private.
    let choice = ExportChoice {
        format: ExportFormat::Gedcom,
        hide_living: true,
        private: true,
        ..ExportChoice::default()
    };
    let report = exchange::export_tree(&db, &dir.file("public.ged"), &choice, &mut NoUser).unwrap();
    let living = saga_calc::proxy::LivingProxyDb::new(
        &db,
        saga_calc::proxy::LivingProxyDb::MODE_EXCLUDE_ALL,
        None,
        0,
        None,
    );
    let private = saga_calc::proxy::PrivateProxyDb::new(&living);
    use saga_calc::dbread::ReadDb;
    let expected = private.get_number_of_people();
    // The preference's order is privacy then living; the count is the same either way for this file.
    assert_eq!(report.people, expected);
    assert!(expected < db.get_number_of(ObjKey::Person));
    // A saved custom filter.
    set_filters(&dir);
    let garners = exchange::person_filter(&db, &Content::Filter("Garners".to_owned()))
        .unwrap()
        .unwrap()
        .apply(&db, None, false)
        .unwrap();
    let choice = ExportChoice {
        content: Content::Filter("Garners".to_owned()),
        ..ExportChoice::default()
    };
    let report =
        exchange::export_tree(&db, &dir.file("garners.gramps"), &choice, &mut NoUser).unwrap();
    assert_eq!(report.people, garners.len());
    assert!(exchange::person_filter(&db, &Content::Filter("None such".to_owned())).is_err());
}

// `copy_visible` keeps what the exporters read besides the objects.
#[test]
fn a_copy_keeps_the_header() {
    let db = reimport(&data_gramps());
    let copy = exchange::copy_visible(&db, &db).unwrap();
    for key in exchange::COUNTED {
        assert_eq!(copy.get_number_of(key), db.get_number_of(key), "{key:?}");
    }
    assert_eq!(copy.get_researcher(), db.get_researcher());
    assert_eq!(copy.get_default_handle(), db.get_default_handle());
    assert_eq!(copy.get_mediapath(), db.get_mediapath());
    assert_eq!(copy.name_formats, db.name_formats);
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

// `rename_database` with the tree manager's rules.
#[test]
fn rename_as_the_tree_manager() {
    let dir = TempDir::new("exchange-rename");
    let path = dir.file("t.saga");
    let mut db = saga_db::utils::create_database(&path, "Old").unwrap();
    saga_db::recentfiles::recent_files(&path.to_string_lossy(), "Old");
    assert_eq!(exchange::rename_database(&mut db, &path, "   "), None);
    assert_eq!(exchange::rename_database(&mut db, &path, " Old "), None);
    assert_eq!(
        exchange::rename_database(&mut db, &path, " a/b:c? "),
        Some(("Old".to_owned(), "a_b_c_".to_owned()))
    );
    assert_eq!(db.get_dbname().as_deref(), Some("a_b_c_"));
    assert_eq!(session::recent_trees()[0].name, "a_b_c_");
    db.close().unwrap();
}
