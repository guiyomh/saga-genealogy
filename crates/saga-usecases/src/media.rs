//! The media files of a tree: their full paths (`media_path_full` of gramps/gen/utils/file.py, over `saga_db::file`), and adding files.
//!
//! Adding files makes one media object per file as `MediaView.drag_data_received` of gramps/plugins/view/mediaview.py does for dropped files (and `AddMedia.save` of gramps/gui/editors/addmedia.py for one): the MIME type from the name, the checksum, the path relative to the media base path when that directory exists, the title from the file name without its extension; all the files in one transaction.
//!
//! The region of a person on a picture is the rectangle of their media reference, as in gramps/gui/editors/editmediaref.py.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use saga_calc::remotemedia::is_remote;
use saga_db::file::{FileEnv, UnknownVariable, expand_media_path_full};
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::citation::Citation;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::{MediaRef, Rect};
use saga_model::path;
use saga_model::sagatype::SagaType;
use saga_model::tagbase::TagBase;

use crate::edit::{self, SaveError, Saved};
use crate::i18n::tr;
use crate::record_image;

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
            save_path: db.get_save_path().and_then(Path::parent).map(path::text),
            env: FileEnv::from_process(),
        }
    }

    /// `media_path_full`: a URL or an absolute path as it is, else the path under the expanded media base path; `Err` with the variable when the base path names one that is not set.
    pub fn full_path(&self, filename: &str) -> Result<String, UnknownVariable> {
        expand_media_path_full(
            self.mediapath.as_deref(),
            filename,
            self.save_path.as_deref(),
            &self.env,
        )
    }

    /// Whether the file is there. On the computer of a guest, one that has not come yet is.
    pub fn found(&self, filename: &str) -> bool {
        let is_file = |full: &str| Path::new(full).is_file();
        self.full_path(filename)
            .is_ok_and(|full| is_file(&full) || self.coming(filename))
    }

    /// The tree is on another computer.
    pub fn shared(&self) -> bool {
        self.mediapath
            .as_deref()
            .is_some_and(|m| m.starts_with(saga_db::file::SHARED_MEDIA))
    }

    /// The tree is on another computer, and this file has not been copied yet.
    pub fn coming(&self, filename: &str) -> bool {
        self.shared()
            && !is_remote(filename)
            && self.full_path(filename).is_ok_and(|full| {
                let file = Path::new(&full);
                !file.is_file() && !file.with_extension(saga_db::file::ABSENT).exists()
            })
    }
}

/// `is_valid_type` of gramps/gen/mime: not a directory or a special file.
pub fn is_valid_type(mime: &str) -> bool {
    let base = mime.split('/').next().unwrap_or_default();
    !matches!(base, "x-directory" | "x-special")
}

/// A media object for a file, as `MediaView.drag_data_received` makes it: checksum, path relative to the media base path when that directory exists, MIME type, and the file name without its extension as title. `None` for a type Gramps does not take.
pub fn media_for_file(paths: &MediaPaths, file: &Path) -> Option<Media> {
    let name = path::text(file);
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
    let basename = path::basename(&path).to_owned();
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

/// A file to attach to a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordFile {
    /// As the user chose it: an image, or a PDF whose scans are to be taken.
    Chosen(PathBuf),
    /// A scan taken from a PDF, or the image downloaded from an archive, in the media folder already: on a guest's computer it was sent before the tree is changed.
    Scan(PathBuf),
}

impl RecordFile {
    pub fn path(&self) -> &Path {
        match self {
            RecordFile::Chosen(path) | RecordFile::Scan(path) => path,
        }
    }

    pub fn into_path(self) -> PathBuf {
        match self {
            RecordFile::Chosen(path) | RecordFile::Scan(path) => path,
        }
    }
}

impl From<PathBuf> for RecordFile {
    fn from(path: PathBuf) -> Self {
        RecordFile::Chosen(path)
    }
}

/// The files chosen as the images of a record, each a media object of the tree or a new one: a file the tree has already is not added twice, and a PDF gives its scans ([`record_image::pdf_media`]).
pub(crate) struct RecordFiles {
    known: Vec<String>,
    new: Vec<Media>,
    /// The paths of the scans. They are images of records: they get the tag "Record".
    scans: Vec<String>,
}

impl RecordFiles {
    /// The files as images of the record of `citation`, without those it refers to already.
    pub(crate) fn of(
        db: &DbGeneric,
        citation: &Citation,
        files: &[RecordFile],
    ) -> Result<Self, SaveError> {
        let paths = MediaPaths::of(db);
        let mut found = Self {
            known: Vec::new(),
            new: Vec::new(),
            scans: Vec::new(),
        };
        let mut chosen: Vec<Media> = Vec::new();
        for file in files {
            let scans = match file {
                RecordFile::Chosen(file) if !record_image::is_pdf(file) => {
                    chosen.extend(media_for_file(&paths, file));
                    continue;
                }
                RecordFile::Chosen(pdf) => record_image::pdf_media(db, citation, pdf)?,
                RecordFile::Scan(file) => record_image::scan_media(db, &paths, citation, file)
                    .into_iter()
                    .collect(),
            };
            let paths = scans.iter().map(|m| m.get_path().clone());
            found.scans.extend(paths);
            chosen.extend(scans);
        }
        for media in chosen {
            let there = db
                .iter_media()
                .filter_map(Result::ok)
                .find(|m| m.get_path() == media.get_path())
                .and_then(|m| m.handle);
            match there {
                Some(handle) => {
                    let has = |r: &MediaRef| r.r#ref.as_ref() == Some(&handle);
                    if !citation.get_media_list().iter().any(has) && !found.known.contains(&handle)
                    {
                        found.known.push(handle);
                    }
                }
                None if found.new.iter().any(|m| m.get_path() == media.get_path()) => {}
                None => found.new.push(media),
            }
        }
        Ok(found)
    }

    /// Add the new media objects to the tree: the references to all of them.
    pub(crate) fn write(
        mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
    ) -> Result<Vec<MediaRef>, SaveError> {
        for media in &mut self.new {
            if self.scans.contains(media.get_path())
                && let Some(tag) = record_image::ensure_record_tag(db, trans)?
            {
                media.add_tag(tag);
            }
            self.known.push(db.add_media(media, trans, true)?);
        }
        let refer = |handle| {
            let mut media_ref = MediaRef::new();
            media_ref.r#ref = Some(handle);
            media_ref
        };
        Ok(self.known.into_iter().map(refer).collect())
    }
}

/// Add files to a citation's gallery, after its images: the other pages of a record (a Saga addition), as [`RecordFiles`] takes them. One transaction; `None` when the citation has them all.
pub fn add_citation_files<F: Clone + Into<RecordFile>>(
    db: &mut DbGeneric,
    citation: &str,
    files: &[F],
) -> Saved {
    let Ok(mut owner) = db.get_citation_from_handle(citation) else {
        return Ok(None);
    };
    let files: Vec<RecordFile> = files.iter().cloned().map(Into::into).collect();
    let files = RecordFiles::of(db, &owner, &files)?;
    let msg = match files.new.as_slice() {
        [] if files.known.is_empty() => return Ok(None),
        [] => tr("Edit Citation (%s)").replace("%s", owner.get_page()),
        [one] => tr("Add Media Object (%s)").replace("%s", &one.desc),
        new => tr("Add %d media objects").replace("%d", &new.len().to_string()),
    };
    db.with_txn(&msg, |db, trans| {
        for media_ref in files.write(db, trans)? {
            owner.add_media_reference(media_ref);
        }
        db.commit_citation(&mut owner, trans, None);
        Ok(Some(msg.clone()))
    })
}

/// Whether a media's image can be fetched: a URL whose MIME type is an image, Gramps' `REMOTE_MIME`, or "unknown" (as GeneWeb and some GEDCOM imports leave it).
pub fn wants_image(path: &str, mime: &str) -> bool {
    is_remote(path)
        && (mime.starts_with("image/") || mime == saga_xml::mime::REMOTE_MIME || mime == "unknown")
}

/// A media whose image is on the web.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebMedia {
    pub handle: String,
    pub url: String,
    pub title: String,
}

/// The media whose image is on the web ([`wants_image`]).
pub fn web_media(db: &DbGeneric) -> Vec<WebMedia> {
    db.iter_media()
        .filter_map(Result::ok)
        .filter(|m| wants_image(&m.path, &m.mime))
        .filter_map(|m| {
            Some(WebMedia {
                handle: m.handle?,
                url: m.path,
                title: m.desc,
            })
        })
        .collect()
}

/// The image of a web media, in the media folder: the file, and what the media object takes from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebImage {
    pub handle: String,
    pub url: String,
    pub file: PathBuf,
    pub path: String,
    pub mime: String,
    pub checksum: String,
}

/// [`write_image_in`] the folder of the image's site, as the images of records ([`record_image::image_folder`]).
pub(crate) fn write_image(
    paths: &MediaPaths,
    url: &str,
    title: &str,
    extension: &str,
    checksum: &str,
    write: impl Fn(&Path) -> std::io::Result<()>,
) -> std::io::Result<PathBuf> {
    let folder = record_image::image_folder(url);
    write_image_in(paths, &folder, title, extension, checksum, write)
}

/// Write an image into a folder of the media folder, named after its title. A file of that name is used when it is the same image (`checksum`); another image gets a number. One image at a time: a guest of a shared tree may send one while another is written here under the same name.
pub(crate) fn write_image_in(
    paths: &MediaPaths,
    folder: &str,
    title: &str,
    extension: &str,
    checksum: &str,
    write: impl Fn(&Path) -> std::io::Result<()>,
) -> std::io::Result<PathBuf> {
    let title = title.trim();
    let title = match title.rsplit_once('.') {
        Some((stem, end)) if end.eq_ignore_ascii_case(extension) => stem,
        _ => title,
    };
    // A file name holds 255 bytes at most.
    let title: String = title.chars().take(60).collect();
    let stem = record_image::safe_name(&title);
    static WRITING: Mutex<()> = Mutex::new(());
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut number = 1;
    loop {
        let name = match number {
            1 => format!("{stem}.{extension}"),
            n => format!("{stem} ({n}).{extension}"),
        };
        let file = record_image::path_in(paths, folder, &name);
        if !file.exists() {
            if let Some(dir) = file.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let part = file.with_extension("part");
            write(&part)?;
            std::fs::rename(&part, &file)?;
            return Ok(file);
        }
        if saga_db::file::create_checksum(&path::text(&file)) == checksum {
            return Ok(file);
        }
        number += 1;
    }
}

/// A file kept in the media folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptFile {
    pub file: PathBuf,
    /// The path of its media object.
    pub path: String,
    /// It was not there before.
    pub new: bool,
}

/// Keep a file another computer sends to the tree (`port/notes.md`, M9): the image of a record in the folder of its archive, as the ones downloaded here, any other in "Received images". Neither its name nor the address of its record can lead out of the media folder, and a file that is there is never replaced ([`write_image_in`]).
pub fn keep_received(
    paths: &MediaPaths,
    record: Option<&str>,
    stem: &str,
    extension: &str,
    bytes: &[u8],
) -> std::io::Result<KeptFile> {
    use std::io::{Error, ErrorKind};
    // Without its folder, `path_in` would choose another one.
    let base = saga_db::file::expand_media_path(
        paths.mediapath.as_deref(),
        paths.save_path.as_deref(),
        &paths.env,
    );
    base.map_err(|variable| Error::new(ErrorKind::NotFound, variable.0))?;
    let folder = record.map_or_else(|| tr("Received images"), record_image::image_folder);
    let checksum = saga_db::file::md5_hex(bytes);
    let new = std::cell::Cell::new(false);
    let file = write_image_in(paths, &folder, stem, extension, &checksum, |part| {
        new.set(true);
        std::fs::write(part, bytes)
    })?;
    let media = media_for_file(paths, &file).ok_or(ErrorKind::InvalidData)?;
    Ok(KeptFile {
        file,
        path: media.path,
        new: new.get(),
    })
}

/// Copy the downloaded image `source` of a web media into the media folder ([`write_image`]). It reads no tree, so that it runs on a background thread.
pub fn save_web_image(
    paths: &MediaPaths,
    web: &WebMedia,
    source: &Path,
) -> std::io::Result<WebImage> {
    let extension = source.extension().unwrap_or_default().to_string_lossy();
    let checksum = saga_db::file::create_checksum(&path::text(source));
    let file = write_image(paths, &web.url, &web.title, &extension, &checksum, |part| {
        std::fs::copy(source, part).map(drop)
    })?;
    let media = media_for_file(paths, &file).ok_or(std::io::ErrorKind::InvalidData)?;
    Ok(WebImage {
        handle: web.handle.clone(),
        url: web.url.clone(),
        file,
        path: media.path,
        mime: media.mime,
        checksum: media.checksum,
    })
}

/// The files take the place of the URLs of their media, in one transaction; the URL is kept as an attribute, "Web address". A media whose path changed meanwhile is left as it is; `None` when all did.
pub fn keep_web_images(db: &mut DbGeneric, images: &[WebImage]) -> Saved {
    let changed: Vec<Media> = images
        .iter()
        .filter_map(|image| {
            let mut media = db.get_media_from_handle(&image.handle).ok()?;
            if media.path != image.url {
                return None;
            }
            media.path = image.path.clone();
            media.mime = image.mime.clone();
            media.checksum = image.checksum.clone();
            let mut address = Attribute::new();
            address.r#type = AttributeType::from_string(&tr("Web address"));
            address.value = image.url.clone();
            media.attribute_list_mut().push(address);
            Some(media)
        })
        .collect();
    if changed.is_empty() {
        return Ok(None);
    }
    let msg = tr("Download the web images (%d)").replace("%d", &changed.len().to_string());
    db.with_txn(&msg, |db, trans| {
        for mut media in changed {
            db.commit_media(&mut media, trans, None);
        }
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
