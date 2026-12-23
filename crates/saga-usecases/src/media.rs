//! The media files of a tree: their full paths (`media_path_full` of gramps/gen/utils/file.py, over `saga_db::file`), and adding files.
//!
//! Adding files makes one media object per file as `MediaView.drag_data_received` of gramps/plugins/view/mediaview.py does for dropped files (and `AddMedia.save` of gramps/gui/editors/addmedia.py for one): the MIME type from the name, the checksum, the path relative to the media base path when that directory exists, the title from the file name without its extension; all the files in one transaction.
//!
//! The region of a person on a picture is the rectangle of their media reference, as in gramps/gui/editors/editmediaref.py.

use std::path::{Path, PathBuf};

use saga_db::file::{FileEnv, expand_media_path, isabs, join};
use saga_db::generic::DbGeneric;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::{MediaRef, Rect};

use crate::edit::{self, SaveError, Saved};
use crate::i18n::tr;

/// What the full path of a media file depends on: the tree's media base path, its directory, and the environment.
#[derive(Debug, Clone)]
pub struct MediaPaths {
    pub mediapath: Option<String>,
    pub save_path: Option<String>,
    pub env: FileEnv,
}

impl MediaPaths {
    /// The paths of an open tree: its media base path, and the directory of its `.saga` file.
    pub fn of(db: &DbGeneric) -> Self {
        MediaPaths {
            mediapath: db.get_mediapath(),
            save_path: db
                .get_save_path()
                .and_then(Path::parent)
                .map(|p| p.to_string_lossy().into_owned()),
            env: FileEnv::from_process(),
        }
    }

    /// `media_path_full`: a URL or an absolute path as it is, else the path under the expanded media base path; `Err` with the variable when the base path names one that is not set.
    pub fn full_path(&self, filename: &str) -> Result<String, String> {
        if filename.starts_with("http://") || filename.starts_with("https://") || isabs(filename) {
            return Ok(filename.to_owned());
        }
        let base = expand_media_path(
            self.mediapath.as_deref(),
            self.save_path.as_deref(),
            &self.env,
        )?;
        Ok(join(&[&base, filename]))
    }
}

/// `is_valid_type` of gramps/gen/mime: not a directory or a special file.
pub fn is_valid_type(mime: &str) -> bool {
    let base = mime.split('/').next().unwrap_or_default();
    !matches!(base, "x-directory" | "x-special")
}

/// A media object for a file, as `MediaView.drag_data_received` makes it: checksum, path relative to the media base path when that directory exists, MIME type, and the file name without its extension as title. `None` for a type Gramps does not take.
pub fn media_for_file(paths: &MediaPaths, file: &Path) -> Option<Media> {
    let name = file.to_string_lossy().into_owned();
    let mime = saga_xml::mime::get_type(&name);
    if !is_valid_type(&mime) {
        return None;
    }
    let mut media = Media::new();
    media.checksum = saga_db::file::create_checksum(&name);
    let mut path = name.clone();
    if let Ok(base) = saga_db::file::expand_media_path(
        paths.mediapath.as_deref(),
        paths.save_path.as_deref(),
        &paths.env,
    ) && Path::new(&base).exists()
    {
        path = saga_db::file::relative_path(&name, &base);
    }
    let basename = path.rsplit('/').next().unwrap_or(&path).to_owned();
    // `os.path.splitext`: the extension starts at the last dot that is not the first character.
    let root = match basename.rfind('.') {
        Some(i) if i > 0 => basename[..i].to_owned(),
        _ => basename.clone(),
    };
    media.path = path;
    media.mime = mime;
    media.desc = root;
    Some(media)
}

/// "+ Add files": one media object per file, all in one transaction; "Add Media Object (title)" for one file. Files of a type Gramps does not take are skipped.
pub fn add_files(db: &mut DbGeneric, files: &[PathBuf]) -> Saved {
    let paths = MediaPaths::of(db);
    let mut media: Vec<Media> = files
        .iter()
        .filter_map(|f| media_for_file(&paths, f))
        .collect();
    if media.is_empty() {
        return Ok(None);
    }
    let msg = if media.len() == 1 {
        tr("Add Media Object (%s)").replace("%s", &media[0].desc)
    } else {
        tr("Add %d media objects").replace("%d", &media.len().to_string())
    };
    db.with_txn(&msg, |db, trans| {
        for m in &mut media {
            db.add_media(m, trans, true)?;
        }
        Ok(Some(msg.clone()))
    })
}

/// Add files to a person's gallery: one media object per file, as `AddMedia` makes it, and a reference to each on the person (the person editor's gallery tab, `GalleryTab.add_button_clicked` of gramps/gui/editors/displaytabs/gallerytab.py), all in one transaction, "Add Media Object (title)" for one file.
pub fn add_person_files(db: &mut DbGeneric, person: &str, files: &[PathBuf]) -> Saved {
    let paths = MediaPaths::of(db);
    let mut media: Vec<Media> = files
        .iter()
        .filter_map(|f| media_for_file(&paths, f))
        .collect();
    if media.is_empty() {
        return Ok(None);
    }
    let Ok(mut owner) = db.get_person_from_handle(person) else {
        return Ok(None);
    };
    let msg = if media.len() == 1 {
        tr("Add Media Object (%s)").replace("%s", &media[0].desc)
    } else {
        tr("Add %d media objects").replace("%d", &media.len().to_string())
    };
    db.with_txn(&msg, |db, trans| {
        for m in &mut media {
            db.add_media(m, trans, true)?;
            let mut media_ref = MediaRef::new();
            media_ref.r#ref = m.handle.clone();
            owner.add_media_reference(media_ref);
        }
        db.commit_person(&mut owner, trans, None);
        Ok(Some(msg.clone()))
    })
}

/// The rule of `EditMediaRef` (its constructor and `save`): no rectangle, an empty one or the whole image is no region.
pub fn valid_rectangle(coord: Option<[i32; 4]>) -> Option<[i32; 4]> {
    let coord = coord?;
    if coord == [0, 0, 100, 100] || (coord[0] == coord[2] && coord[1] == coord[3]) {
        None
    } else {
        Some(coord)
    }
}

/// Save the region of a person's reference to a media (`ref_index` in their media list), or add a reference with that region when `ref_index` is `None`: one transaction "Edit Person (…)". A rectangle that is no region (`valid_rectangle`) clears it, as `EditMediaRef.save` does.
pub fn save_region(
    db: &mut DbGeneric,
    person: &str,
    media: &str,
    ref_index: Option<usize>,
    rect: Option<Rect>,
) -> Saved {
    let mut person = db.get_person_from_handle(person).map_err(SaveError::Db)?;
    let rect = valid_rectangle(rect);
    match ref_index {
        Some(index) => {
            let Some(media_ref) = person
                .media_list_mut()
                .get_mut(index)
                .filter(|r| r.r#ref.as_deref() == Some(media))
            else {
                return Ok(None);
            };
            media_ref.set_rectangle(rect);
        }
        None => {
            let mut media_ref = MediaRef::new();
            media_ref.r#ref = Some(media.to_owned());
            media_ref.set_rectangle(rect);
            person.add_media_reference(media_ref);
        }
    }
    edit::save_person(db, &mut person)
}
