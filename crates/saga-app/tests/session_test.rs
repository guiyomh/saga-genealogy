//! Opening and creating trees (`saga_app::session`), as the GUI side of gramps/cli/grampscli.py and gramps/cli/arghandler.py does, on Gramps' example.gramps.

mod common;

use common::{TempDir, example_saga};
use saga_app::session;
use saga_usecases::tree::OpenError;

/// A tree opens with its title and its people, sorted by surname then given name; it joins the recent list; closing it removes its lock.
#[test]
fn open_example_tree() {
    let dir = TempDir::new("open");
    let path = example_saga(&dir.file("example.saga"));
    let tree = session::open_tree(&path, false).unwrap();
    assert_eq!(tree.title, "Example");
    assert_eq!(tree.people.len(), 2157);
    assert!(!tree.readonly);
    let surnames: Vec<&str> = tree.people.iter().map(|r| r.row.surname.as_str()).collect();
    let locale = saga_calc::grampslocale::gramps_locale();
    assert!(
        surnames
            .windows(2)
            .all(|w| locale.sort_key(w[0]) <= locale.sort_key(w[1])),
        "the list is sorted by surname"
    );
    let first = &tree.people[0];
    assert_eq!(first.search, first.search.to_lowercase());
    assert!(first.search.contains(&first.row.gramps_id.to_lowercase()));
    assert_eq!(session::recent_trees()[0].path, path.to_string_lossy());
    assert!(saga_db::utils::lock_path(&path).is_file());
    tree.close();
    assert!(!saga_db::utils::lock_path(&path).is_file());
}

/// A locked tree is refused until the lock is broken, as gramps/gui/dbman.py asks; a missing file is refused with Gramps' message.
#[test]
fn locked_and_missing_trees() {
    let dir = TempDir::new("locked");
    let path = example_saga(&dir.file("example.saga"));
    let first = session::open_tree(&path, false).unwrap();
    let error = session::open_tree(&path, false).unwrap_err();
    assert_eq!(error, OpenError::Locked(path.clone()));
    assert!(error.title().contains("Example"));
    drop(first.db);
    let second = session::open_tree(&path, true).unwrap();
    assert_eq!(second.people.len(), 2157);
    second.close();

    let missing = dir.file("missing.saga");
    let error = session::open_tree(&missing, false).unwrap_err();
    assert_eq!(error, OpenError::Missing(missing));
    assert_eq!(
        error.message(),
        "Family Tree does not exist, as it has been deleted."
    );
}

/// A file that is not a Saga tree is refused.
#[test]
fn not_a_tree() {
    let dir = TempDir::new("notatree");
    let path = dir.file("notes.saga");
    std::fs::write(&path, "not a database").unwrap();
    assert!(matches!(
        session::open_tree(&path, false),
        Err(OpenError::Database(_))
    ));
}

/// New… creates an empty tree, adds the `.saga` extension, titles it by its file name, and refuses an existing file.
#[test]
fn create_tree() {
    let dir = TempDir::new("create");
    let tree = session::create_tree(&dir.file("Famille Delorme")).unwrap();
    assert_eq!(tree.path, dir.file("Famille Delorme.saga"));
    assert_eq!(tree.title, "Famille Delorme");
    assert!(tree.people.is_empty());
    tree.close();
    assert_eq!(
        session::create_tree(&dir.file("Famille Delorme.saga")).unwrap_err(),
        OpenError::Exists(dir.file("Famille Delorme.saga"))
    );
}

/// The tree given on the command line is the one opened at start.
#[test]
fn tree_given_at_start() {
    let path = std::path::PathBuf::from("/tmp/given.saga");
    assert_eq!(
        session::tree_to_open_at_start(Some(path.clone())),
        Some(path)
    );
}

/// An empty tree without owner takes the preferred researcher, whether it is new or opened, as `CLIManager._post_load_newdb_nongui` (gramps/cli/grampscli.py) does for `ViewManager._post_load_newdb` (gramps/gui/viewmanager.py); a tree that is not empty does not. An open tree has the ID formats of the preferences.
#[test]
fn an_empty_tree_takes_the_preferred_researcher() {
    let dir = TempDir::new("researcher");
    let set = |name: &str| {
        saga_calc::config::config()
            .set("researcher.researcher-name", name)
            .unwrap();
    };
    let owner = |tree: &session::Tree| tree.db.get_researcher().get_name().to_owned();
    set("Ann");
    let new = session::create_tree(&dir.file("new")).unwrap();
    let of_new = owner(&new);
    new.close();
    let empty = dir.file("empty.saga");
    saga_db::utils::create_database(&empty, "Empty")
        .unwrap()
        .close()
        .unwrap();
    let opened = session::open_tree(&empty, false).unwrap();
    let of_opened = owner(&opened);
    opened.close();
    let full = session::open_tree(&example_saga(&dir.file("example.saga")), false).unwrap();
    let of_full = owner(&full);
    full.close();
    // It is kept in the file.
    set("");
    let again = session::open_tree(&empty, false).unwrap();
    let of_again = owner(&again);
    again.close();
    assert_eq!(
        [of_new, of_opened, of_again],
        ["Ann", "Ann", "Ann"].map(str::to_owned)
    );
    assert_ne!(of_full, "Ann");
}

/// The file of a new tree keeps the whole name typed: a dot in it does not start an extension. The command line names it so too (`-C`).
#[test]
fn a_new_tree_keeps_the_dots_of_its_name() {
    let dir = TempDir::new("dots");
    let tree = session::create_tree(&dir.file("family.v2")).unwrap();
    let (path, title) = (tree.path.clone(), tree.title.clone());
    tree.close();
    assert_eq!(path, dir.file("family.v2.saga"));
    assert_eq!(title, "family.v2");
}
