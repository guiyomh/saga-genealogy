//! Saga's test of `_post_load_newdb_nongui` (gramps/cli/grampscli.py), which Gramps does not test: what follows the opening of a tree from the command line. One test, as it changes the preferences and the name displayer of the process.

use saga_calc::config::config;
use saga_calc::display_name::displayer;
use saga_db::recentfiles;
use saga_db::utils::create_database;
use serde_json::json;

#[test]
fn post_load_newdb_nongui() {
    let dir = std::env::temp_dir().join(format!("saga-grampscli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    recentfiles::set_path_override(Some(dir.join("recent-files.json")));
    {
        let mut cfg = config();
        cfg.set("researcher.researcher-name", "Ann").unwrap();
        cfg.set("preferences.name-format", 2).unwrap();
    }

    // An empty tree without owner, with a custom name format.
    let path = dir.join("empty.saga");
    let mut db = create_database(&path, "Empty").unwrap();
    db.name_formats = vec![json!([-1, "Short", "Given", true])];
    db.close().unwrap();
    let path_text = path.to_string_lossy().into_owned();
    let mut err = Vec::new();
    let mut db = saga_cli::grampscli::open_activate(&path_text, &mut err).unwrap();
    assert_eq!(db.get_researcher().get_name(), "Ann");
    {
        let nd = displayer();
        assert_eq!(nd.get_default_format(), 2);
        assert!(
            nd.get_name_format(false, true, false)
                .iter()
                .any(|(num, name, fmt, _)| *num == -1 && name == "Short" && fmt == "Given")
        );
    }
    assert_eq!(
        config().get("paths.recent-file").unwrap().as_str(),
        Some(path_text.as_str())
    );
    let recent = recentfiles::RecentFiles::new();
    assert_eq!(recent.gramps_recent_files[0].get_name(), "Empty");
    db.close().unwrap();

    // A tree that is not empty keeps its empty owner.
    let path = dir.join("full.saga");
    let mut db = create_database(&path, "Full").unwrap();
    let mut trans = db.transaction_begin("", false);
    let mut note = saga_model::note::Note::default();
    db.add(&mut note, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    db.close().unwrap();
    let mut db = saga_cli::grampscli::open_activate(&path.to_string_lossy(), &mut err).unwrap();
    assert!(db.get_researcher().is_empty());
    db.close().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
