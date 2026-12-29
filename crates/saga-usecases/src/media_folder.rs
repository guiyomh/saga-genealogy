//! Changing the media folder of a tree, and taking its files there: a Saga addition (`port/notes.md`, M9); Gramps changes the path and leaves the files behind.
//!
//! [`plan`] says what there is to move, [`copy`] copies it without the tree, so on a thread of its own, and [`finish`] changes the tree, then removes the files that were moved. Until then nothing is changed: a failure removes the copies made and leaves everything as it was. No file takes the place of another.
//!
//! In the folder chosen for a tree, or the one Saga gives it, the files are moved. The pictures directory, where Saga kept them before, is the user's own: only what Saga wrote there is moved, the rest is copied and stays.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use saga_calc::remotemedia::is_remote;
use saga_db::file::{UnknownVariable, isabs};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::path;
use serde_json::Value;

use crate::edit::{SaveError, gid};
use crate::i18n::tr;
use crate::media::MediaPaths;
use crate::media_files::{Copies, failed, same_content};
use crate::tidy_media_files::{by_saga, list, listed};

/// The metadata of a tree whose user leaves its files where they are: it is not asked again at each opening.
const LEFT_KEY: &str = "saga_media_left";

/// A file to take to the new folder.
#[derive(Debug, Clone, PartialEq, Eq)]
struct File {
    from: PathBuf,
    to: PathBuf,
    /// It is only copied: the user's own, or one that a media names by its whole path.
    stays: bool,
}

/// What a change of the media folder has to do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Move {
    /// The media path the tree gets; `None` for the folder beside it.
    pub setting: Option<String>,
    /// The folder the files are in; the first one, when there are several.
    pub from: PathBuf,
    /// The new media folder.
    pub to: PathBuf,
    files: Vec<File>,
    /// The media whose path leads out of the folder: their files stay, and are named by their whole path.
    outside: Vec<(Handle, String)>,
    /// The bytes of the files.
    pub size: u64,
}

impl Move {
    /// How many files are moved or copied.
    pub fn count(&self) -> usize {
        self.files.len()
    }

    /// How many of them are the user's own, which are copied and stay.
    pub fn staying(&self) -> usize {
        self.files.iter().filter(|file| file.stays).count()
    }

    /// The tree can change its folder without a file to take there.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

fn normal(file: &str) -> PathBuf {
    PathBuf::from(path::normpath(file))
}

fn same_file(one: &Path, other: &Path) -> bool {
    one == other || matches!((one.canonicalize(), other.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// What there is to do for the tree to have the media path `setting`, or its own folder with `None`. Its present path gives the files that are not in the folder yet, those Saga kept in the pictures directory before.
pub fn plan(db: &DbGeneric, setting: Option<&str>) -> Result<Move, UnknownVariable> {
    let setting = setting.map(str::trim).filter(|path| !path.is_empty());
    let now = MediaPaths::of(db);
    let then = MediaPaths {
        mediapath: setting.map(str::to_owned).or_else(|| db.media_beside()),
        ..now.clone()
    };
    let expand = |paths: &MediaPaths| {
        saga_db::file::expand_media_path(
            paths.mediapath.as_deref(),
            paths.save_path.as_deref(),
            &paths.env,
        )
    };
    let to = normal(&expand(&then)?);
    let mut plan = Move {
        setting: setting.map(str::to_owned),
        from: to.clone(),
        to: to.clone(),
        ..Move::default()
    };
    // On the computer of a guest, the files are the host's. A path that cannot be read finds no file.
    let Some(old) = now.base().filter(|_| !now.shared()) else {
        return Ok(plan);
    };
    let changes = !same_file(&old, &to);
    let former: Vec<PathBuf> = now.env.former_media().map(PathBuf::from).collect();
    let media: Vec<_> = db.iter_media().filter_map(Result::ok).collect();
    let ids: Vec<String> = media.iter().map(gid).collect();
    let whole: HashSet<PathBuf> = media
        .iter()
        .filter(|m| !is_remote(&m.path) && isabs(&m.path))
        .map(|m| normal(&m.path))
        .collect();
    let mut seen = HashSet::new();
    let mut add = |plan: &mut Move, relative: &Path, source: PathBuf| {
        let target = to.join(relative);
        if !seen.insert(source.clone()) || same_file(&source, &target) {
            return;
        }
        let Some(root) = source.ancestors().nth(relative.components().count()) else {
            return;
        };
        if plan.files.is_empty() {
            plan.from = root.to_owned();
        }
        plan.size += std::fs::metadata(&source).map_or(0, |m| m.len());
        plan.files.push(File {
            stays: whole.contains(&source)
                || former.iter().any(|dir| dir == root) && !by_saga(relative, &ids),
            from: source,
            to: target,
        });
    };
    for media in &media {
        if media.path.is_empty() || is_remote(&media.path) || isabs(&media.path) {
            continue;
        }
        let Ok(full) = now.full_path(&media.path) else {
            continue;
        };
        let source = normal(&full);
        if !source.is_file() {
            continue;
        }
        let relative = normal(&media.path);
        if relative.starts_with("..") {
            // Found from the folder it was in, it would not be from the new one.
            if !same_file(&source, &to.join(&relative))
                && let Some(handle) = &media.handle
            {
                let whole = path::text(&source);
                plan.outside.push((handle.clone(), whole));
            }
            continue;
        }
        add(&mut plan, &relative, source);
    }
    // The former files of "Tidy the files" stay with the others, to be put aside.
    if changes {
        for file in listed(db) {
            if let Ok(relative) = file.strip_prefix(&old)
                && file.is_file()
            {
                add(&mut plan, relative, file.clone());
            }
        }
    }
    Ok(plan)
}

/// The copies of a move, removed unless [`finish`] keeps them.
#[derive(Default)]
pub struct Copied {
    copies: Copies,
    done: HashSet<PathBuf>,
}

/// Copy the files of a move that are not copied yet, each read again to be sure it is whole.
pub fn copy(plan: &Move, copied: &mut Copied) -> Result<(), SaveError> {
    for file in &plan.files {
        if copied.done.contains(&file.from) {
            continue;
        }
        let there = std::fs::symlink_metadata(&file.to).is_ok();
        if !there {
            copied
                .copies
                .copy(&file.from, &file.to)
                .map_err(|error| failed(&file.to, &error))?;
        }
        if !same_content(&file.from, &file.to) {
            let text = if there {
                tr("Another file has this name in the new folder: %s")
            } else {
                tr("The copy of this file is not whole: %s")
            };
            return Err(SaveError::Dialog {
                title: tr("Could not copy the file"),
                text: text.replace("%s", &file.to.display().to_string()),
            });
        }
        copied.done.insert(file.from.clone());
    }
    Ok(())
}

/// Give the tree its new folder, then remove the files that were moved: how many are in the new folder. What was added while the files were being copied is taken too. When it fails, nothing is changed.
pub fn finish(db: &mut DbGeneric, asked: Move, mut copied: Copied) -> Result<usize, SaveError> {
    let mut plan = plan(db, asked.setting.as_deref()).map_err(|error| SaveError::Dialog {
        title: tr("Could not move the files"),
        text: error.to_string(),
    })?;
    // Those copied beside the tree are found there already: they are only known by what was asked.
    plan.files
        .retain(|file| asked.files.iter().all(|f| f.from != file.from));
    plan.files.extend(asked.files);
    copy(&plan, &mut copied)?;
    if !plan.outside.is_empty() {
        db.with_txn(
            &tr("Change the media folder"),
            |db, trans| -> Result<(), SaveError> {
                for (handle, whole) in &plan.outside {
                    let mut media = db.get_media_from_handle(handle)?;
                    media.path.clone_from(whole);
                    db.commit_media(&mut media, trans, None);
                }
                Ok(())
            },
        )?;
    }
    let former: Vec<PathBuf> = listed(db)
        .into_iter()
        .map(|file| {
            let moved = plan.files.iter().find(|f| f.from == file);
            moved.map_or(file, |f| f.to.clone())
        })
        .collect();
    db.set_mediapath(plan.setting.as_deref());
    // The files are only removed once the tree has its folder for good.
    if let Some(error) = db.take_storage_error() {
        return Err(error.into());
    }
    if !former.is_empty() {
        list(db, &former);
    }
    copied.copies.keep();
    let targets: HashSet<&PathBuf> = plan.files.iter().map(|file| &file.to).collect();
    for file in &plan.files {
        if file.stays || targets.contains(&file.from) {
            continue;
        }
        // One that cannot be removed is there twice: nothing is lost.
        if let Err(error) = std::fs::remove_file(&file.from) {
            log::warn!("{}: {error}", file.from.display());
            continue;
        }
        let depth = file.to.strip_prefix(&plan.to);
        let depth = depth.map_or(1, |relative| relative.components().count());
        remove_empty(&file.from, depth - 1);
    }
    Ok(plan.files.len())
}

/// Remove the folders a file leaves empty, so many levels up at most; one that is not empty stays.
fn remove_empty(file: &Path, levels: usize) {
    for folder in file.ancestors().skip(1).take(levels) {
        if std::fs::remove_dir(folder).is_err() {
            break;
        }
    }
}

/// What to offer when a tree opens: the files of a tree without a media path that are still where Saga kept them before. `None` when there are none, or when the user left them there.
pub fn offer(db: &DbGeneric) -> Option<Move> {
    let left = db.get_metadata(LEFT_KEY, Value::Null) == Value::Bool(true);
    let own = db.own_mediapath().filter(|path| !path.is_empty());
    if left || own.is_some() || db.get_save_path().is_none() {
        return None;
    }
    plan(db, None).ok().filter(|plan| !plan.is_empty())
}

/// The user leaves the files where they are; the Preferences still offer to move them.
pub fn leave(db: &mut DbGeneric) {
    db.set_metadata(LEFT_KEY, Value::Bool(true));
}
