//! Import and export (`saga_usecases::exchange`): into a new tree and into the open tree, export to Gramps XML and GEDCOM and back, the export's proxies, the cancel of an import, the rename of a tree. The D3 screen has its own tests in `crates/saga-app/tests/exchange_test.rs`.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{TempDir, example_saga};
use saga_calc::filters::{FilterList, GenericFilter, Namespace};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::recentfiles::RecentFiles;
use saga_db::user::NoUser;
use saga_usecases::exchange::{
    self, Content, ExportChoice, ExportFormat, ImportFailure, Progress, ProgressUser,
};
use saga_usecases::visible::VisibleDb;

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

// The view of a filtered export gives the exporters what they read besides the objects.
#[test]
fn a_view_keeps_the_header() {
    use saga_calc::dbread::ReadDb;
    let db = reimport(&data_gramps());
    let view = VisibleDb::new(&db).unwrap();
    assert_eq!(view.get_number_of_people(), db.get_number_of_people());
    assert_eq!(view.get_number_of_families(), db.get_number_of_families());
    assert_eq!(view.get_number_of_events(), db.get_number_of_events());
    assert_eq!(view.get_number_of_places(), db.get_number_of_places());
    assert_eq!(view.get_number_of_sources(), db.get_number_of_sources());
    assert_eq!(view.get_number_of_citations(), db.get_number_of_citations());
    assert_eq!(view.get_number_of_media(), db.get_number_of_media());
    assert_eq!(
        view.get_number_of_repositories(),
        db.get_number_of_repositories()
    );
    assert_eq!(view.get_number_of_notes(), db.get_number_of_notes());
    assert_eq!(view.get_number_of_tags(), db.get_number_of_tags());
    assert_eq!(&view.get_researcher(), db.get_researcher());
    assert_eq!(view.get_default_handle(), db.get_default_handle());
    assert_eq!(view.get_mediapath(), db.get_mediapath());
    assert_eq!(view.name_formats(), db.name_formats);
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
    assert_eq!(RecentFiles::new().gramps_recent_files[0].name, "a_b_c_");
    db.close().unwrap();
}
