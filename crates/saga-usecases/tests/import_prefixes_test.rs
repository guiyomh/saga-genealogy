//! An import into the open tree (`exchange::import_into_tree`) makes IDs in the formats of the preferences: `DbState.change_database_noclose` (gramps/gen/dbstate.py) gives them to the database Gramps imports into. One test, as it changes the preferences of the process.

mod common;

use common::TempDir;
use saga_calc::config::config;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::user::NoUser;
use saga_usecases::exchange;

#[test]
fn an_import_into_the_open_tree_takes_the_id_formats_of_the_preferences() {
    let dir = TempDir::new("import-prefixes");
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    config().set("preferences.eprefix", "Ev%03d").unwrap();
    // A GEDCOM event has no ID: the import makes one.
    let ged = dir.file("one.ged");
    std::fs::write(
        &ged,
        "0 HEAD\n1 SOUR test\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @I1@ INDI\n1 NAME Ann /Riou/\n1 BIRT\n2 DATE 1 JAN 1900\n0 TRLR\n",
    )
    .unwrap();
    exchange::import_into_tree(&path, &ged, Box::new(NoUser)).unwrap();
    let db = DbGeneric::load(&path, true).unwrap();
    let ids: Vec<String> = db
        .iter_events()
        .map(|event| event.unwrap().gramps_id.unwrap_or_default())
        .collect();
    assert_eq!(ids, ["Ev000"]);
    assert_eq!(db.get_number_of(ObjKey::Event), 1);
}
