//! The Import settings of the preferences (`preferences.default-source`, `preferences.tag-on-import`), on the two files Gramps imports with them (`gramps/plugins/test/imports_test.py`, `*_dfs`): the tags, sources and citations counted in its expected result.
//!
//! The preferences are those of the process, so this file holds one test.

use std::path::PathBuf;

use saga_calc::config::config;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_gedcom::importgedcom::{GedcomOptions, import_data_with};
use saga_model::tagbase::TagBase;

fn import(file: &str) -> DbGeneric {
    let mut db = DbGeneric::new();
    let outcome = import_data_with(&mut db, file, GedcomOptions::gramps());
    assert!(outcome.info.is_some(), "{:?}", outcome.notify_error);
    db
}

/// The tags put on the objects of the tree.
fn tagged(db: &DbGeneric) -> usize {
    let mut count = 0;
    count += db
        .iter_people()
        .map(|o| o.unwrap().get_tag_list().len())
        .sum::<usize>();
    count += db
        .iter_families()
        .map(|o| o.unwrap().get_tag_list().len())
        .sum::<usize>();
    count += db
        .iter_events()
        .map(|o| o.unwrap().get_tag_list().len())
        .sum::<usize>();
    count += db
        .iter_places()
        .map(|o| o.unwrap().get_tag_list().len())
        .sum::<usize>();
    count += db
        .iter_sources()
        .map(|o| o.unwrap().get_tag_list().len())
        .sum::<usize>();
    count += db
        .iter_citations()
        .map(|o| o.unwrap().get_tag_list().len())
        .sum::<usize>();
    count += db
        .iter_media()
        .map(|o| o.unwrap().get_tag_list().len())
        .sum::<usize>();
    count += db
        .iter_repositories()
        .map(|o| o.unwrap().get_tag_list().len())
        .sum::<usize>();
    count += db
        .iter_notes()
        .map(|o| o.unwrap().get_tag_list().len())
        .sum::<usize>();
    count
}

#[test]
fn default_source_and_tag() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests");
    for name in ["imp_PhonFax_dfs", "imp_notetest_dfs"] {
        let file = dir.join(format!("{name}.ged"));
        let file = file.to_string_lossy();
        let expected = std::fs::read_to_string(dir.join(format!("{name}.gramps"))).unwrap();
        let count = |element: &str| expected.matches(element).count();

        for key in ["preferences.default-source", "preferences.tag-on-import"] {
            config().set(key, false).unwrap();
        }
        let plain = import(&file);
        assert_eq!(plain.get_number_of_tags(), 0, "{name}");

        for key in ["preferences.default-source", "preferences.tag-on-import"] {
            config().set(key, true).unwrap();
        }
        config()
            .set("preferences.tag-on-import-format", "Imported")
            .unwrap();
        let db = import(&file);
        assert!(db.get_tag_from_name("Imported").unwrap().is_some());
        assert_eq!(db.get_number_of_tags(), count("<tag "), "{name}");
        assert_eq!(tagged(&db), count("<tagref "), "{name}");
        for (key, element) in [
            (ObjKey::Source, "<source "),
            (ObjKey::Citation, "<citation "),
        ] {
            assert_eq!(db.get_number_of(key), count(element), "{name} {element}");
        }
        assert!(db.get_number_of(ObjKey::Source) > plain.get_number_of(ObjKey::Source));
    }
}
