//! The full-screen document view of the D5 mockup, as data: a media object with its file, the sources and citations, the people who refer to it with their region, its transcription (the first note) and what else uses it; and the saving of a region.
//!
//! It shows what Gramps' media editor (gramps/gui/editors/editmedia.py) and media reference editor (gramps/gui/editors/editmediaref.py) show of a media object and its references. A region is drawn as in `EditMediaRef`'s selection widget and saved as Gramps saves it: the media reference of the person gets the rectangle (`MediaRef.set_rectangle`), and the person is committed in one transaction, "Edit Person (…)", as `EditPerson.save` does after the reference editor closes (`port/notes.md`, M7).
//!
//! The full path of a media file is `media_path_full` of gramps/gen/utils/file.py (`saga_db::file`), with the tree's media base path, the directory of the `.saga` file as the database directory (`db.get_save_path()`) and the environment of the process.

use std::path::{Path, PathBuf};

use saga_calc::ReadDb;
use saga_db::DbGeneric;
use saga_db::file::{FileEnv, expand_media_path, isabs, join};
use saga_model::baseobj::Handle;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::get_date;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::{MediaRef, Rect};
use saga_model::notebase::NoteBase;

use crate::edit;
use crate::i18n::{gramps, tr};
use crate::imageutil;
use crate::selection::valid_rectangle;
use crate::sheet::{CitationLine, MediaLine, PersonCard, card, citations};
use crate::thumbnails::{SIZE_NORMAL, Thumbnails};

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

    /// The cached thumbnail of a media line, without making it.
    pub fn thumb(&self, thumbs: &Thumbnails, line: &MediaLine) -> Option<PathBuf> {
        let full = if crate::remote_media::wants_image(&line.path, &line.mime) {
            crate::remote_media::cached(&thumbs.thumb_dir, &line.path)?
                .to_string_lossy()
                .into_owned()
        } else {
            self.full_path(&line.path).ok()?
        };
        thumbs.cached(&full, line.rect.as_ref(), SIZE_NORMAL)
    }

    /// Make the missing thumbnails of the image media lines, and say how many there are; for a background thread.
    pub fn make_thumbs(&self, thumbs: &Thumbnails, lines: &[MediaLine]) -> usize {
        let mut made = 0;
        for line in lines.iter().filter(|line| is_image(line)) {
            // A Saga addition: the image of a URL comes from its downloaded copy (`crate::remote_media`).
            let full = if crate::remote_media::wants_image(&line.path, &line.mime) {
                match crate::remote_media::fetch(&thumbs.thumb_dir, &line.path) {
                    Ok(local) => local.to_string_lossy().into_owned(),
                    Err(_) => continue,
                }
            } else {
                match self.full_path(&line.path) {
                    Ok(full) => full,
                    Err(_) => continue,
                }
            };
            let thumb =
                thumbs.get_thumbnail_path(&full, Some("image/"), line.rect.as_ref(), SIZE_NORMAL);
            if thumb.file().is_some() {
                made += 1;
            }
        }
        made
    }
}

/// Whether a media line is an image: its MIME type says so, or it is a URL whose image Saga fetches (`crate::remote_media::wants_image`).
pub fn is_image(line: &MediaLine) -> bool {
    line.mime.starts_with("image") || crate::remote_media::wants_image(&line.path, &line.mime)
}

/// A media line of a person or family: the media and the region of the reference.
pub fn media_line(db: &dyn ReadDb, media_ref: &MediaRef) -> Option<MediaLine> {
    let handle = media_ref.r#ref.clone()?;
    let media = db.get_media_from_handle(&handle).ok()?;
    Some(MediaLine {
        handle,
        title: media.get_description().clone(),
        path: media.get_path().clone(),
        mime: media.get_mime_type().clone(),
        rect: valid_rectangle(media_ref.get_rectangle()),
    })
}

/// A person who refers to the document: one per media reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocPerson {
    pub person: PersonCard,
    /// The index of the reference in the person's media list.
    pub ref_index: usize,
    pub rect: Option<Rect>,
}

/// Where the file of a document is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileState {
    /// The file is there; its size in pixels, (0, 0) when it is not an image that can be read.
    Found { full_path: String, size: (u32, u32) },
    /// The file is not at its full path.
    Missing { full_path: String },
    /// The media base path names a variable that is not set.
    Unresolved { variable: String },
}

/// The document view's data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub handle: Handle,
    pub gramps_id: String,
    pub title: String,
    pub path: String,
    pub mime: String,
    pub date: String,
    pub file: FileState,
    /// The media's citations, then those of the references.
    pub citations: Vec<CitationLine>,
    pub people: Vec<DocPerson>,
    /// The first note of the media: its handle and text.
    pub transcription: Option<(Handle, String)>,
    /// The other objects that refer to it: kind and Gramps ID.
    pub used_by: Vec<String>,
}

impl Document {
    /// The document of a media object, or `None` when the tree has no such media.
    pub fn build(db: &dyn ReadDb, paths: &MediaPaths, handle: &str) -> Option<Self> {
        let media = db.get_media_from_handle(handle).ok()?;
        let path = media.get_path().clone();
        let file = match paths.full_path(&path) {
            Err(variable) => FileState::Unresolved { variable },
            Ok(full_path) if Path::new(&full_path).is_file() => FileState::Found {
                size: imageutil::image_size(Path::new(&full_path)),
                full_path,
            },
            Ok(full_path) => FileState::Missing { full_path },
        };
        let mut people = Vec::new();
        let mut citation_handles: Vec<Handle> = media.get_citation_list().clone();
        let mut used_by = Vec::new();
        for (class, owner) in db.find_backlink_handles(handle, None) {
            if class == "Person" {
                let Ok(person) = db.get_person_from_handle(&owner) else {
                    continue;
                };
                let person_card = card(db, &person);
                for (ref_index, media_ref) in person.get_media_list().iter().enumerate() {
                    if media_ref.r#ref.as_deref() != Some(handle) {
                        continue;
                    }
                    for c in media_ref.get_citation_list() {
                        if !citation_handles.contains(c) {
                            citation_handles.push(c.clone());
                        }
                    }
                    people.push(DocPerson {
                        person: person_card.clone(),
                        ref_index,
                        rect: valid_rectangle(media_ref.get_rectangle()),
                    });
                }
            } else {
                let gramps_id = gramps_id_of(db, &class, &owner).unwrap_or_default();
                used_by.push(format!("{} {gramps_id}", gramps(&class)).trim().to_owned());
            }
        }
        let transcription = media.get_note_list().first().and_then(|h| {
            db.get_note_from_handle(h)
                .ok()
                .map(|note| (h.clone(), note.get()))
        });
        Some(Document {
            handle: handle.to_owned(),
            gramps_id: media.gramps_id.clone().unwrap_or_default(),
            title: media.get_description().clone(),
            path,
            mime: media.get_mime_type().clone(),
            date: get_date(&media),
            file,
            citations: citations(db, &citation_handles),
            people,
            transcription,
            used_by,
        })
    }

    /// The image file to show, when there is one.
    pub fn image_path(&self) -> Option<&str> {
        match &self.file {
            FileState::Found { full_path, .. } if self.mime.starts_with("image") => Some(full_path),
            _ => None,
        }
    }

    /// The image's size in pixels, (0, 0) when unknown.
    pub fn size(&self) -> (u32, u32) {
        match &self.file {
            FileState::Found { size, .. } => *size,
            _ => (0, 0),
        }
    }

    /// Why there is no picture: the file missing, its path unresolved, or a type that is not an image.
    pub fn no_image_reason(&self) -> Option<String> {
        match &self.file {
            FileState::Missing { full_path } => {
                Some(tr("The file is missing: %s").replace("%s", full_path))
            }
            FileState::Unresolved { variable } => {
                Some(tr("The media base path uses {%s}, which is not set.").replace("%s", variable))
            }
            FileState::Found { size, .. } if !self.mime.starts_with("image") || *size == (0, 0) => {
                Some(tr("No preview for this type of document."))
            }
            FileState::Found { .. } => None,
        }
    }

    /// The short description under the title: type, size in pixels, date, Gramps ID.
    pub fn details(&self) -> String {
        let mut parts = Vec::new();
        if !self.mime.is_empty() {
            parts.push(self.mime.clone());
        }
        let (w, h) = self.size();
        if w > 0 {
            parts.push(format!("{w} × {h}"));
        }
        if !self.date.is_empty() {
            parts.push(self.date.clone());
        }
        if !self.gramps_id.is_empty() {
            parts.push(self.gramps_id.clone());
        }
        parts.join(" · ")
    }
}

fn gramps_id_of(db: &dyn ReadDb, class: &str, handle: &str) -> Option<String> {
    match class {
        "Family" => db.get_family_from_handle(handle).ok()?.gramps_id,
        "Event" => db.get_event_from_handle(handle).ok()?.gramps_id,
        "Place" => db.get_place_from_handle(handle).ok()?.gramps_id,
        "Source" => db.get_source_from_handle(handle).ok()?.gramps_id,
        "Citation" => db.get_citation_from_handle(handle).ok()?.gramps_id,
        _ => None,
    }
}

/// Save the region of a person's reference to a media (`ref_index` in their media list), or add a reference with that region when `ref_index` is `None`: one transaction "Edit Person (…)". A rectangle that is no region (`valid_rectangle`) clears it, as `EditMediaRef.save` does.
pub fn save_region(
    db: &mut DbGeneric,
    person: &str,
    media: &str,
    ref_index: Option<usize>,
    rect: Option<Rect>,
) -> edit::Saved {
    let mut person = db
        .get_person_from_handle(person)
        .map_err(edit::SaveError::Db)?;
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
