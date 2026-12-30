//! "Tidy the files": the files of the media the tree has, copied where the new ones go and under the same names (`crate::media_files`). A Saga addition (`port/notes.md`, M9): the list first, one transaction, no file deleted. The former files Saga had written itself can then be put in a folder of their own, which the user deletes; those of the user are never touched.

use std::path::{Component, Path, PathBuf};

use saga_calc::remotemedia::is_remote;
use saga_calc::tool::normalizesources::SITES;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::path;
use serde_json::Value;

use crate::edit::{SaveError, gid};
use crate::i18n::tr;
use crate::media::MediaPaths;
use crate::media_files::{Copies, Target};
use crate::record_image::safe_name;

/// The metadata of the tree that lists the former files, whole paths, until they are put aside.
const FORMER_KEY: &str = "saga_former_media_files";

/// A file, and the name it would get.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewName {
    pub media: Handle,
    /// Its path, as the media has it.
    pub from: String,
    /// Its folder and name in the media folder.
    pub to: String,
}

/// What there is to tidy.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// By their new names.
    pub names: Vec<NewName>,
    /// How many have their name already.
    pub right: usize,
    /// How many files are not found.
    pub missing: usize,
    /// The former files that can be put aside.
    pub former: usize,
    /// The media folder.
    pub folder: String,
}

/// The files that would get another name.
pub fn plan(db: &DbGeneric) -> Plan {
    let paths = MediaPaths::of(db);
    let mut plan = Plan {
        former: former(db).len(),
        folder: paths.base().map(|b| path::text(&b)).unwrap_or_default(),
        ..Plan::default()
    };
    for media in db.iter_media().filter_map(Result::ok) {
        if is_remote(&media.path) {
            continue;
        }
        let Some(target) = Target::of(db, &paths, &media) else {
            plan.missing += 1;
            continue;
        };
        if target.reached() {
            plan.right += 1;
            continue;
        }
        plan.names.push(NewName {
            to: target.name(),
            from: media.path,
            media: media.handle.unwrap_or_default(),
        });
    }
    plan.names.sort_by(|a, b| a.to.cmp(&b.to));
    plan
}

/// Copy the files of these media where they go, in one transaction: its name, and how many. `None` when nothing was to do.
pub fn apply(db: &mut DbGeneric, media: &[Handle]) -> Result<Option<(String, usize)>, SaveError> {
    let paths = MediaPaths::of(db);
    let msg = tr("Tidy the files");
    let mut copies = Copies::default();
    // The names Saga gave are known by the IDs of the media, so before anything changes.
    let ids: Vec<String> = media
        .iter()
        .filter_map(|h| db.get_media_from_handle(h).ok())
        .map(|m| gid(&m))
        .collect();
    let count = db.with_txn(&msg, |db, trans| -> Result<usize, SaveError> {
        let mut count = 0;
        for handle in media {
            if db.has_media_handle(handle) && copies.place(db, trans, &paths, handle)? {
                count += 1;
            }
        }
        Ok(count)
    })?;
    let sources = copies.keep();
    if count == 0 {
        return Ok(None);
    }
    remember(db, &paths, sources, &ids);
    Ok(Some((msg, count)))
}

/// Remember the files that Saga wrote among these, which their media, of these IDs, no longer use: they can be put aside.
pub(crate) fn remember(
    db: &mut DbGeneric,
    paths: &MediaPaths,
    files: impl IntoIterator<Item = PathBuf>,
    ids: &[String],
) {
    let roots = roots(paths);
    let mut listed = listed(db);
    for file in files {
        let mut relative = roots.iter().filter_map(|root| file.strip_prefix(root).ok());
        if relative.any(|relative| by_saga(relative, ids)) && !listed.contains(&file) {
            listed.push(file);
        }
    }
    list(db, &listed);
}

/// The media folder and those Saga kept the files in before, whose files a tree may still use.
fn roots(paths: &MediaPaths) -> Vec<PathBuf> {
    let former = paths.env.former_media().map(PathBuf::from);
    paths.base().into_iter().chain(former).collect()
}

/// Whether Saga wrote this file, named from its media folder: it is in the folder of a site, of images received or of someone's tree, or it has the name Saga gave to one of these media. Any other is the user's.
pub(crate) fn by_saga(relative: &Path, ids: &[String]) -> bool {
    let mut parts = relative.components();
    let (Some(Component::Normal(folder)), Some(_)) = (parts.next(), parts.next()) else {
        return false;
    };
    let folder = folder.to_string_lossy();
    let tree = safe_name(&tr("Family tree of %s").replace("%s", ""));
    if SITES.iter().any(|site| safe_name(site.name) == folder)
        || folder == safe_name(&tr("Received images"))
        || folder.starts_with(&tree)
    {
        return true;
    }
    let ours = ["Records", "Photos", "Other files"];
    let stem = relative.file_stem().unwrap_or_default().to_string_lossy();
    // "… - O0456", or "… - O0456 (2)".
    let stem = match stem.rsplit_once(" (") {
        Some((before, number)) if number.trim_end_matches(')').parse::<u32>().is_ok() => before,
        _ => &stem,
    };
    ours.iter().any(|name| safe_name(&tr(name)) == folder)
        && stem
            .rsplit_once(" - ")
            .is_some_and(|(_, id)| ids.iter().any(|own| safe_name(own) == id))
}

pub(crate) fn listed(db: &DbGeneric) -> Vec<PathBuf> {
    let listed = db.get_metadata(FORMER_KEY, Value::Null);
    let listed = listed.as_array().into_iter().flatten();
    listed
        .filter_map(Value::as_str)
        .map(PathBuf::from)
        .collect()
}

pub(crate) fn list(db: &mut DbGeneric, files: &[PathBuf]) {
    let files: Vec<String> = files.iter().map(|file| path::text(file)).collect();
    db.set_metadata(FORMER_KEY, Value::from(files));
}

/// The former files that are still there and that no media uses, as one does again after an undo.
fn former(db: &DbGeneric) -> Vec<PathBuf> {
    let listed = listed(db);
    if listed.is_empty() {
        return listed;
    }
    let paths = MediaPaths::of(db);
    let used: std::collections::HashSet<PathBuf> = db
        .iter_media()
        .filter_map(Result::ok)
        .filter_map(|media| paths.full_path(&media.path).ok())
        .map(|full| PathBuf::from(path::normpath(&full)))
        .collect();
    listed
        .into_iter()
        .filter(|file| file.is_file() && !used.contains(file))
        .collect()
}

/// The folder of the former files, in the media folder.
pub fn former_folder(db: &DbGeneric) -> Option<PathBuf> {
    Some(
        MediaPaths::of(db)
            .base()?
            .join(safe_name(&tr("Former files"))),
    )
}

/// Put the former files in [`former_folder`], each in the folder it had: how many. None is deleted, and none takes the place of another.
pub fn put_aside(db: &mut DbGeneric) -> Result<usize, SaveError> {
    let Some(folder) = former_folder(db) else {
        return Ok(0);
    };
    let roots = roots(&MediaPaths::of(db));
    let mut moved = 0;
    for file in former(db) {
        let place = |root: &PathBuf| Some((root.clone(), file.strip_prefix(root).ok()?));
        let Some((base, relative)) = roots.iter().find_map(place) else {
            continue;
        };
        move_aside(&file, &folder.join(relative)).map_err(|error| SaveError::Dialog {
            title: tr("Could not move the file"),
            text: format!("{}: {error}", file.display()),
        })?;
        moved += 1;
        // The folders it leaves empty; one that is not stays.
        let mut parent = file.parent();
        while let Some(folder) = parent.filter(|folder| *folder != base) {
            if std::fs::remove_dir(folder).is_err() {
                break;
            }
            parent = folder.parent();
        }
    }
    // Those a media uses again stay listed.
    let left: Vec<PathBuf> = listed(db).into_iter().filter(|f| f.is_file()).collect();
    list(db, &left);
    Ok(moved)
}

fn move_aside(file: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let stem = to.file_stem().unwrap_or_default().to_string_lossy();
    let extension = to.extension().map(|e| format!(".{}", e.to_string_lossy()));
    let extension = extension.unwrap_or_default();
    let mut free = to.to_owned();
    let mut number = 2;
    while free.exists() {
        free = to.with_file_name(format!("{stem} ({number}){extension}"));
        number += 1;
    }
    std::fs::rename(file, free)
}
