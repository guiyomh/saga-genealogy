//! The backups of a tree: before a repair, and the automatic ones.

use std::path::{Path, PathBuf};

use saga_db::DbGeneric;
use saga_db::generic::DbError;
use serde_json::Value;

/// The name of a backup without its extension, as `ViewManager.__backup` writes it: `<tree name>-<%Y-%m-%d-%H-%M-%S>`, in the user's time zone; a path separator in the name becomes a hyphen.
pub fn backup_name(title: &str) -> String {
    format!(
        "{}-{}",
        title.replace(['/', '\\'], "-"),
        saga_db::clock::strftime("%Y-%m-%d-%H-%M-%S")
    )
}

/// The folder of the backups: the one of the preferences (`database.backup-path`) or, while that setting is Gramps' default, the home folder, the folder of the tree's file.
fn backup_dir(tree_path: &Path) -> PathBuf {
    crate::settings::backup_path()
        .or_else(|| tree_path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// How many automatic backups of a tree are kept.
pub const AUTOBACKUPS_KEPT: usize = 10;

/// The backup before a repair, never removed: a copy of the tree in a `.saga` file, which opens as any tree, under the name of its file so that nobody takes it for the original (user's request; Gramps writes its XML, `port/notes.md`, M9).
pub fn backup(db: &mut DbGeneric, tree_path: &Path, title: &str) -> Result<PathBuf, DbError> {
    let name = backup_name(title);
    let path = backup_dir(tree_path).join(format!("{name}.saga"));
    db.save_copy(&path, &name, None).map(|()| path)
}

/// `ViewManager.__backup`, for the automatic backups: as [`backup`], then the oldest automatic backups of this tree are removed, all but [`AUTOBACKUPS_KEPT`] (user's request).
pub fn autobackup(db: &mut DbGeneric, tree_path: &Path, title: &str) -> Result<PathBuf, DbError> {
    let name = backup_name(title);
    let dir = backup_dir(tree_path);
    let path = dir.join(format!("{name}.saga"));
    db.save_copy(&path, &name, Some(tree_path))?;
    for old in old_autobackups(&dir, tree_path) {
        if let Err(error) = std::fs::remove_file(&old) {
            log::warn!("{}: {error}", old.display());
        }
    }
    Ok(path)
}

/// The automatic backups of the tree at `tree_path` in `dir` that are one too many, the oldest ones. Only a file that Saga marked as an automatic backup of this very tree counts, and only while nobody has used it: one that is open, or that was written since, may hold the work of a user who went back to it.
fn old_autobackups(dir: &Path, tree_path: &Path) -> Vec<PathBuf> {
    let mut backups: Vec<(f64, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let at = untouched_autobackup(&path, tree_path)?;
            Some((at, path))
        })
        .collect();
    backups.sort_by(|a, b| b.0.total_cmp(&a.0));
    backups
        .into_iter()
        .skip(AUTOBACKUPS_KEPT)
        .map(|(_, path)| path)
        .collect()
}

/// When the automatic backup at `path` was made; `None` when it is anything else, or was used since.
fn untouched_autobackup(path: &Path, tree_path: &Path) -> Option<f64> {
    /// The seconds between the mark of a backup and the end of its writing.
    const WRITING: f64 = 10.;
    if !has_backup_name(path) || path == tree_path || saga_db::utils::lock_path(path).exists() {
        return None;
    }
    let written = std::fs::metadata(path).ok()?.modified().ok()?;
    let written = written
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs_f64();
    let mut db = DbGeneric::load(path, true).ok()?;
    let mark = db.get_metadata(saga_db::generic::AUTOBACKUP_KEY, Value::Null);
    db.close().ok()?;
    let at = mark["at"].as_f64()?;
    (mark["of"].as_str()? == tree_path.to_string_lossy() && written <= at + WRITING).then_some(at)
}

/// Whether a file is named as [`backup_name`] does, so that no other tree is even opened.
fn has_backup_name(path: &Path) -> bool {
    const TIME: &str = "-0000-00-00-00-00-00";
    path.extension().is_some_and(|e| e == "saga")
        && path.file_stem().is_some_and(|stem| {
            let stem = stem.to_string_lossy();
            let shape: String = stem
                .chars()
                .map(|c| if c.is_ascii_digit() { '0' } else { c })
                .collect();
            shape.ends_with(TIME)
        })
}
