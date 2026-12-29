//! Where a tree keeps its media files: `get_mediapath` and `set_mediapath` of gramps/gen/db/generic.py, and the folder Saga gives to a tree that has none (`port/notes.md`, M9).

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::file::{MEDIA_FOLDER, SHARED_MEDIA, abspath};
use crate::generic::{AUTOBACKUP_KEY, DbGeneric};
use crate::storage::{Storage, StorageError};

/// The metadata of a copy of a tree: the file it was made from.
const COPY_OF_KEY: &str = "saga_copy_of";

/// [`MEDIA_FOLDER`] beside the file of a tree.
fn beside(tree: &Path) -> Option<PathBuf> {
    Some(tree.parent()?.join(MEDIA_FOLDER))
}

impl DbGeneric {
    /// `get_mediapath`; for a tree that is on another computer, where its files are copied ([`SHARED_MEDIA`]). A tree on disk that keeps none has the folder beside it ([`Self::media_beside`]), where Gramps has the user's pictures.
    pub fn get_mediapath(&self) -> Option<String> {
        self.media_copies
            .clone()
            .or_else(|| self.own_mediapath().filter(|path| !path.is_empty()))
            .or_else(|| self.media_beside())
    }

    /// The tree is on another computer: its media files are copied in `dir`.
    pub fn copy_media_to(&mut self, dir: &Path) {
        let dir = saga_model::path::text(dir);
        self.media_copies = Some(format!("{SHARED_MEDIA}{dir}"));
    }

    /// The media path the tree keeps.
    pub fn own_mediapath(&self) -> Option<String> {
        let kept = self.get_metadata("media-path", Value::Null);
        kept.as_str().map(str::to_owned)
    }

    /// `set_mediapath`.
    pub fn set_mediapath(&mut self, mediapath: Option<&str>) {
        self.set_metadata("media-path", mediapath.map_or(Value::Null, Value::from));
    }

    /// The media folder of a tree that keeps no media path: [`MEDIA_FOLDER`] beside its file. A copy of a tree, such as a backup in a folder of its own, reads the one of the tree it was made from, unless it has its own. `None` for a tree in memory.
    pub fn media_beside(&self) -> Option<String> {
        let own = beside(self.get_save_path()?)?;
        let original = (!own.is_dir())
            .then(|| self.copied_from())
            .flatten()
            .and_then(|tree| beside(Path::new(&tree)))
            .filter(|folder| folder.is_dir());
        let folder = original.unwrap_or(own);
        Some(abspath(&saga_model::path::text(&folder)))
    }

    /// Whether the tree has a media folder that an import must leave as it is: a path of its own, or files beside it, which it would not find in another folder.
    pub fn has_media_folder(&self) -> bool {
        self.own_mediapath().is_some_and(|path| !path.is_empty())
            || self
                .media_beside()
                .is_some_and(|dir| Path::new(&dir).is_dir())
    }

    /// The file this tree is a copy of; the automatic backups made before said it in their own mark.
    fn copied_from(&self) -> Option<String> {
        let kept = self.get_metadata(COPY_OF_KEY, Value::Null);
        let mark = || self.get_metadata(AUTOBACKUP_KEY, Value::Null)["of"].clone();
        let kept = if kept.is_string() { kept } else { mark() };
        kept.as_str().map(str::to_owned)
    }

    /// Say in a copy of this tree where it comes from; the copy of a copy without a media folder comes from the first tree.
    pub(crate) fn mark_copy(&self, copy: &mut impl Storage) -> Result<(), StorageError> {
        let Some(tree) = self.get_save_path() else {
            return Ok(());
        };
        let here = beside(tree).is_some_and(|folder| folder.is_dir());
        let first = self.copied_from().filter(|_| !here);
        let of = first.unwrap_or_else(|| saga_model::path::text(tree));
        copy.set_metadata(COPY_OF_KEY, &Value::from(of))
    }
}
