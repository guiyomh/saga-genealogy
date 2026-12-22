//! Saga's tests of `import_as_dict`, `import_from_filename` and `find_surname_name` (gramps/gen/db/utils.py), which Gramps does not test.

use std::path::Path;

use saga_db::DbGeneric;
use saga_db::user::{NoUser, User};
use saga_db::utils::{Importer, find_surname_name, import_as_dict, import_from_filename};
use saga_model::grampstype::GrampsType;
use saga_model::nameorigintype::NameOriginType;
use saga_model::surname::Surname;
use serde_json::json;

fn surname(text: &str, origin: i32) -> Surname {
    Surname {
        surname: text.to_owned(),
        origintype: NameOriginType::from_value(origin),
        ..Surname::default()
    }
}

#[test]
fn find_surname_name_skips_patronymics() {
    assert_eq!(find_surname_name(&[]), "");
    let list = [
        surname("Garcia", NameOriginType::INHERITED),
        surname("Juanson", NameOriginType::PATRONYMIC),
        surname("Lopez", NameOriginType::TAKEN),
        surname("Mariasdottir", NameOriginType::MATRONYMIC),
    ];
    assert_eq!(find_surname_name(&list), "Garcia Lopez");
}

fn xml(db: &mut DbGeneric, filename: &str, _user: &mut dyn User) -> bool {
    saga_xml::importxml::import_data(db, filename, &saga_xml::importxml::ImportOptions::default())
        .is_ok()
}

#[test]
fn import_from_filename_by_extension() {
    let mut db = DbGeneric::new();
    let never = |_: &mut DbGeneric, _: &str, _: &mut dyn User| -> bool { panic!("not this one") };
    let fails = |_: &mut DbGeneric, _: &str, _: &mut dyn User| false;
    let importers = [
        Importer {
            extension: "ged",
            import: &never,
        },
        Importer {
            extension: "gramps",
            import: &fails,
        },
    ];
    assert!(!import_from_filename(
        &mut db,
        "tree.GRAMPS",
        &mut NoUser,
        &importers
    ));
    assert!(!import_from_filename(
        &mut db,
        "tree.csv",
        &mut NoUser,
        &importers
    ));
    assert!(!import_from_filename(
        &mut db,
        "dir.ged/.ged",
        &mut NoUser,
        &importers
    ));
}

#[test]
fn import_as_dict_reads_example() {
    let example =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
    let importers = [Importer {
        extension: "gramps",
        import: &xml,
    }];
    let db = import_as_dict(
        &example.to_string_lossy(),
        &mut NoUser,
        true,
        [
            Some("P%04d"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
        &importers,
    )
    .unwrap()
    .expect("imported");
    assert_eq!(db.get_feature("skip-import-additions"), Some(&json!(true)));
    assert_eq!(db.get_number_of(saga_db::dbconst::ObjKey::Person), 2128);
    let missing = import_as_dict("missing.csv", &mut NoUser, true, [None; 9], &importers).unwrap();
    assert!(missing.is_none());
}
