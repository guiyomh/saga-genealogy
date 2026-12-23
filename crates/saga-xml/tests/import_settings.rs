//! "Add tag on import" (`preferences.tag-on-import`), on Gramps' example tree: `GrampsParser`'s `default_tag` goes on every object that can hold a tag.
//!
//! The preferences are those of the process, so this file holds one test.

use std::path::PathBuf;

use saga_calc::config::config;
use saga_db::file::FileEnv;
use saga_db::{DbGeneric, clock};
use saga_model::tagbase::TagBase;
use saga_xml::importxml::{ImportOptions, import_data};

#[test]
fn default_tag() {
    let file =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
    let file = file.to_string_lossy();
    clock::set_fixed(Some(1_775_692_800.0));
    config().set("preferences.tag-on-import", true).unwrap();
    config()
        .set("preferences.tag-on-import-format", "Imported %Y/%m/%d")
        .unwrap();
    let mut db = DbGeneric::new();
    import_data(&mut db, &file, &ImportOptions::default()).unwrap();
    let tag = db
        .get_tag_from_name("Imported 2026/04/09")
        .unwrap()
        .expect("the tag");
    let handle = tag.handle.unwrap();
    macro_rules! all_tagged {
        ($($iter:ident),*) => {$(
            let mut seen = 0;
            for object in db.$iter() {
                assert!(object.unwrap().get_tag_list().contains(&handle), stringify!($iter));
                seen += 1;
            }
            assert!(seen > 0, stringify!($iter));
        )*};
    }
    all_tagged!(
        iter_people,
        iter_families,
        iter_events,
        iter_places,
        iter_sources,
        iter_citations,
        iter_media,
        iter_repositories,
        iter_notes
    );

    // A second import on the same day finds the tag again.
    let tags = db.get_number_of_tags();
    // The example's media path names a variable.
    let options = ImportOptions {
        env: FileEnv::from_vars([("GRAMPS_RESOURCES".to_owned(), "/tmp".to_owned())].into()),
        ..ImportOptions::default()
    };
    import_data(&mut db, &file, &options).unwrap();
    assert!(
        db.get_tag_from_name("Imported 2026/04/09")
            .unwrap()
            .is_some()
    );
    let names = db.get_number_of_tags();
    config().set("preferences.tag-on-import", false).unwrap();
    let mut plain = DbGeneric::new();
    import_data(&mut plain, &file, &ImportOptions::default()).unwrap();
    assert_eq!(plain.get_number_of_tags() + 1, tags);
    assert_eq!(names - tags, plain.get_number_of_tags());
}
