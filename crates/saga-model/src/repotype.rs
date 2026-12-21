//! Port of gramps/gen/lib/repotype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `RepositoryType`: class encapsulating the type of repository.
    pub enum RepositoryType: "RepositoryType" {
        Unknown = UNKNOWN = -1,
        Library = LIBRARY = 1,
        Cemetery = CEMETERY = 2,
        Church = CHURCH = 3,
        Archive = ARCHIVE = 4,
        Album = ALBUM = 5,
        Website = WEBSITE = 6,
        Bookstore = BOOKSTORE = 7,
        Collection = COLLECTION = 8,
        Safe = SAFE = 9,
    }
    custom: CUSTOM = 0;
    default: LIBRARY;
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
        (LIBRARY, "Library", "Library"),
        (CEMETERY, "Cemetery", "Cemetery"),
        (CHURCH, "Church", "Church"),
        (ARCHIVE, "Archive", "Archive"),
        (ALBUM, "Album", "Album"),
        (WEBSITE, "Web site", "Web site"),
        (BOOKSTORE, "Bookstore", "Bookstore"),
        (COLLECTION, "Collection", "Collection"),
        (SAFE, "Safe", "Safe"),
    ];
}
