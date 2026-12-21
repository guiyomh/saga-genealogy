//! Saga's tests of the recent trees list (gramps/gen/recentfiles.py has no tests of its own): order, update in place, the trees whose file is gone, the number saved, and the title patterns of the command line.

use std::path::PathBuf;

use saga_db::recentfiles::{self, RecentFiles, RecentItem, name_matches};

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("saga-recent-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directory");
        recentfiles::set_path_override(Some(dir.join("data/recent-files.json")));
        Dir(dir)
    }

    fn tree(&self, name: &str) -> String {
        let path = self.0.join(format!("{name}.saga"));
        std::fs::write(&path, "").expect("file");
        path.to_string_lossy().into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        recentfiles::set_path_override(None);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A new tree goes first; a known one keeps its place with the new time; a tree whose file is gone is not read back.
#[test]
fn add_and_read_back() {
    let dir = Dir::new("add");
    let (a, b) = (dir.tree("a"), dir.tree("b"));
    assert!(
        RecentFiles::new().gramps_recent_files.is_empty(),
        "no file yet"
    );
    let mut rf = RecentFiles::new();
    rf.add(RecentItem::new(&a, "A", 1));
    rf.add(RecentItem::new(&b, "B", 2));
    rf.add(RecentItem::new(&a, "A", 3));
    rf.add(RecentItem::new(
        &dir.0.join("gone.saga").to_string_lossy(),
        "Gone",
        4,
    ));
    rf.save();
    let read = RecentFiles::new().gramps_recent_files;
    assert_eq!(
        read,
        vec![RecentItem::new(&b, "B", 2), RecentItem::new(&a, "A", 3)]
    );
    assert!(recentfiles::check_if_recent("A"));
    recentfiles::rename_filename("A", "Alpha");
    recentfiles::remove_filename("B");
    assert_eq!(
        RecentFiles::new().gramps_recent_files,
        vec![RecentItem::new(&a, "Alpha", 3)]
    );
}

/// `do_save` writes `MAX_GRAMPS_ITEMS + 1` trees, as Gramps' `index > MAX_GRAMPS_ITEMS` does.
#[test]
fn saves_eleven_trees() {
    let dir = Dir::new("max");
    let mut rf = RecentFiles::new();
    for i in 0..15 {
        rf.add(RecentItem::new(
            &dir.tree(&format!("t{i}")),
            &format!("T{i}"),
            i,
        ));
    }
    rf.save();
    assert_eq!(
        RecentFiles::new().gramps_recent_files.len(),
        recentfiles::MAX_ITEMS + 1
    );
}

/// Titles match a pattern as a whole, or as plain text when the pattern is not one.
#[test]
fn title_patterns() {
    assert!(name_matches("Sm.*", "Smith"));
    assert!(!name_matches("Sm", "Smith"));
    assert!(name_matches("a|b", "b"));
    assert!(name_matches("(", "("));
    assert!(!name_matches("(", "x"));
}
