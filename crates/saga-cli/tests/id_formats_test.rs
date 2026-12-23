//! What Gramps gives every tree it opens from the command line, the temporary one of `-i` without `-O` included: the ID formats of the preferences (`DbState.change_database_noclose`, gramps/gen/dbstate.py) and, when it is empty, the preferred researcher (`CLIManager._post_load_newdb_nongui`, gramps/cli/grampscli.py). One test, as it changes the preferences of the process.

use saga_calc::config::config;
use saga_cli::arghandler::ArgHandler;
use saga_cli::argparser::ArgParser;
use saga_cli::user::User;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::recentfiles;
use saga_gedcom::options::GedcomOptions;

/// The database of the session `args`, once it has ended.
fn session(args: &[&str]) -> DbGeneric {
    let mut argv = vec!["saga".to_owned()];
    argv.extend(args.iter().map(|a| (*a).to_owned()));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut parser = ArgParser::new(argv, &mut out, &mut err);
    assert!(!parser.need_gui(), "{args:?}");
    let user = User::with_io(true, true, Box::new(std::io::sink()), Box::new(|| None));
    let mut handler = ArgHandler::new(&parser, user, GedcomOptions::gramps(), &mut err).unwrap();
    let result = handler.handle_args_cli(&mut out, &mut err);
    assert_eq!(result, Ok(()), "{}", String::from_utf8_lossy(&err));
    handler.db
}

#[test]
fn every_tree_takes_the_id_formats_of_the_preferences() {
    let dir = std::env::temp_dir().join(format!("saga-idformats-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    recentfiles::set_path_override(Some(dir.join("recent-files.json")));
    {
        let mut cfg = config();
        cfg.set("preferences.iprefix", "P%05d").unwrap();
        cfg.set("preferences.eprefix", "Ev%03d").unwrap();
        cfg.set("researcher.researcher-name", "Ann").unwrap();
    }
    let ged = dir.join("one.ged");
    std::fs::write(
        &ged,
        "0 HEAD\n1 SOUR test\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @I1@ INDI\n1 NAME Ann /Riou/\n1 BIRT\n2 DATE 1 JAN 1900\n0 TRLR\n",
    )
    .unwrap();
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
    let ged = path("one.ged");

    let mut found = Vec::new();
    for (what, args) in [
        ("a new tree", ["-i", &ged, "-C", &path("tree.saga")]),
        (
            "an open tree",
            ["-O", &path("tree.saga"), "-e", &path("a.ged")],
        ),
        ("a temporary tree", ["-i", &ged, "-e", &path("b.ged")]),
    ] {
        let db = session(&args);
        found.push((
            what,
            db.id_prefix(ObjKey::Person).to_owned(),
            db.id_prefix(ObjKey::Event).to_owned(),
            db.get_researcher().get_name().to_owned(),
        ));
    }
    let expected: Vec<_> = ["a new tree", "an open tree", "a temporary tree"]
        .map(|what| {
            (
                what,
                "P%05d".to_owned(),
                "Ev%03d".to_owned(),
                "Ann".to_owned(),
            )
        })
        .into();
    assert_eq!(found, expected);

    // The imported event has an ID in the format of the preferences.
    let db = DbGeneric::load(&dir.join("tree.saga"), true).unwrap();
    assert!(db.has_gramps_id(ObjKey::Event, "Ev000"));
    let _ = std::fs::remove_dir_all(&dir);
}
