//! Gramps' example trees for the tests (feature `test-example`): each is imported once in a test program, and every test starts from its own copy. The import takes over a second on the machines of continuous integration, and hundreds of tests need a tree.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use saga_db::DbGeneric;
use saga_db::storage::MemoryStorage;

use crate::importxml::{ImportOptions, import_data};

/// A file of `upstream/`, imported into `db`.
fn import(db: &mut DbGeneric, file: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream")
        .join(file);
    import_data(db, &path.to_string_lossy(), &ImportOptions::default())
        .expect("import example.gramps");
}

/// `import_as_dict(EXAMPLE, User())`: Gramps' `data/tests/example.gramps` (2,128 people) in a database in memory, as Gramps' tests and the fixtures of `port/tools/oracle/` load it.
pub fn example_db() -> DbGeneric {
    static IMPORTED: OnceLock<MemoryStorage> = OnceLock::new();
    let storage = IMPORTED.get_or_init(|| {
        let mut db = DbGeneric::new();
        import(&mut db, "data/tests/example.gramps");
        db.into_memory_storage().expect("a tree in memory")
    });
    DbGeneric::with_storage(Box::new(storage.clone()))
}

/// Gramps' `example/gramps/example.gramps` (2,157 people), as a closed `.saga` file at `path`.
pub fn example_saga(path: &Path) -> PathBuf {
    static IMPORTED: OnceLock<Vec<u8>> = OnceLock::new();
    let bytes = IMPORTED.get_or_init(|| {
        let mut db = DbGeneric::create(path, "Example").expect("a new tree");
        import(&mut db, "example/gramps/example.gramps");
        db.close().expect("close the tree");
        let bytes = std::fs::read(path).expect("read the tree");
        std::fs::remove_file(path).expect("remove the tree");
        bytes
    });
    std::fs::write(path, bytes).expect("write the tree");
    path.to_owned()
}
