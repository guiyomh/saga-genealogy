//! Stand-in for gramps/gen/utils/file.py: `media_path` and `media_path_full`, as the GEDCOM import and export call them.
//!
//! The port of `file.py` belongs to the Gramps XML session (`saga_db::file`, M3); this stand-in is replaced by it once both are merged. Differences: the in-memory database has no save path, so a relative media path is taken relative to the user's home directory (`USER_HOME`, Gramps' fallback); with no media path, the base is the user's pictures directory, here `$HOME/Pictures`; environment variables are not expanded.

use std::path::{Component, Path, PathBuf};

use saga_db::DbGeneric;

/// `USER_HOME`.
fn user_home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

/// `os.path.normpath(os.path.abspath(path))`.
pub fn abs_norm(path: &Path) -> PathBuf {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `expand_media_path`.
pub fn expand_media_path(mpath: Option<&str>, _db: &DbGeneric) -> String {
    let mpath = match mpath {
        Some(mpath) => PathBuf::from(mpath),
        None => user_home().join("Pictures"),
    };
    let mpath = if mpath.is_absolute() {
        mpath
    } else {
        user_home().join(mpath)
    };
    abs_norm(&mpath).to_string_lossy().into_owned()
}

/// `media_path`: the base directory of relative media paths.
pub fn media_path(db: &DbGeneric) -> String {
    expand_media_path(db.get_mediapath().as_deref(), db)
}

/// `media_path_full`: a media path made absolute.
pub fn media_path_full(db: &DbGeneric, filename: &str) -> String {
    if filename.starts_with("http://") || filename.starts_with("https://") {
        return filename.to_owned();
    }
    if Path::new(filename).is_absolute() {
        return filename.to_owned();
    }
    Path::new(&media_path(db))
        .join(filename)
        .to_string_lossy()
        .into_owned()
}
