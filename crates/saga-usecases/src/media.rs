//! The media files of a tree: their full paths (`media_path_full` of gramps/gen/utils/file.py, over `saga_db::file`), and adding files.
//!
//! Adding files makes one media object per file as `MediaView.drag_data_received` of gramps/plugins/view/mediaview.py does for dropped files (and `AddMedia.save` of gramps/gui/editors/addmedia.py for one): the MIME type from the name, the checksum, the path relative to the media base path when that directory exists, the title from the file name without its extension; all the files in one transaction.
//!
//! The region of a person on a picture is the rectangle of their media reference, as in gramps/gui/editors/editmediaref.py.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use saga_calc::remotemedia::is_remote;
use saga_db::file::{FileEnv, UnknownVariable, expand_media_path, expand_media_path_full};
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::attrbase::AttributeRootBase;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::{MediaRef, Rect};
use saga_model::path;
use saga_model::tagbase::TagBase;

use crate::edit::{self, SaveError, Saved};
use crate::i18n::tr;
use crate::media_files::with_files;
use crate::record_frame::frame_on;
use crate::record_image::{self, PdfScan};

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

    /// The media folder, whole and without `..`; `None` when its path names a variable that is not set.
    pub fn base(&self) -> Option<PathBuf> {
        let base = expand_media_path(
            self.mediapath.as_deref(),
            self.save_path.as_deref(),
            &self.env,
        );
        Some(PathBuf::from(path::normpath(&base.ok()?)))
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

/// The media objects of the tree by their files, to recognise a file it has already under any name: the same path first, else the same content. A Saga addition (`port/notes.md`): Gramps makes a new media object each time.
pub(crate) struct TreeFiles {
    paths: HashMap<String, Handle>,
    checksums: HashMap<String, Handle>,
    /// Those whose checksum the tree does not have, as after some imports: their files are read when their length is the one looked for.
    unread: Vec<(Handle, PathBuf)>,
}

impl TreeFiles {
    pub(crate) fn of(db: &DbGeneric) -> Self {
        let places = MediaPaths::of(db);
        let mut found = Self {
            paths: HashMap::new(),
            checksums: HashMap::new(),
            unread: Vec::new(),
        };
        for media in db.iter_media().filter_map(Result::ok) {
            let Some(handle) = media.handle else {
                continue;
            };
            if media.checksum.is_empty() {
                if !is_remote(&media.path)
                    && let Ok(full) = places.full_path(&media.path)
                {
                    found.unread.push((handle.clone(), PathBuf::from(full)));
                }
            } else {
                let sums = &mut found.checksums;
                sums.entry(media.checksum).or_insert_with(|| handle.clone());
            }
            found.paths.entry(media.path).or_insert(handle);
        }
        found
    }

    /// The media object of a file, given as [`media_for_file`] makes it.
    pub(crate) fn find(&self, media: &Media, file: &Path) -> Option<Handle> {
        if let Some(handle) = self.paths.get(&media.path) {
            return Some(handle.clone());
        }
        let length = std::fs::metadata(file).ok()?.len();
        self.with_content(&media.checksum, length)
    }

    /// The media object of the content of this checksum and this length.
    pub(crate) fn with_content(&self, checksum: &str, length: u64) -> Option<Handle> {
        // Two empty files, or two that cannot be read, are not the same image.
        if checksum.is_empty() || length == 0 {
            return None;
        }
        if let Some(handle) = self.checksums.get(checksum) {
            return Some(handle.clone());
        }
        let same = |file: &Path| {
            std::fs::metadata(file).is_ok_and(|m| m.len() == length)
                && saga_db::file::create_checksum(&path::text(file)) == checksum
        };
        let mut unread = self.unread.iter();
        unread
            .find(|(_, file)| same(file))
            .map(|(handle, _)| handle.clone())
    }
}

/// The media object that has the file already, under any name.
pub fn known_file(db: &DbGeneric, file: &Path) -> Option<Handle> {
    let media = media_for_file(&MediaPaths::of(db), file)?;
    TreeFiles::of(db).find(&media, file)
}

/// How many of these files the tree has already: they are used again instead of being added twice, and the user is told.
pub fn known_files<'a>(db: &DbGeneric, files: impl Iterator<Item = &'a Path>) -> usize {
    let paths = MediaPaths::of(db);
    let tree = TreeFiles::of(db);
    files
        .filter(|file| media_for_file(&paths, file).is_some_and(|m| tree.find(&m, file).is_some()))
        .count()
}

/// The files as media objects: those the tree has, and the new ones, each content once.
fn sorted(db: &DbGeneric, files: &[PathBuf]) -> (Vec<Handle>, Vec<Media>) {
    let paths = MediaPaths::of(db);
    let tree = TreeFiles::of(db);
    let (mut known, mut new) = (Vec::new(), Vec::new());
    for file in files {
        let Some(media) = media_for_file(&paths, file) else {
            continue;
        };
        match tree.find(&media, file) {
            Some(handle) if known.contains(&handle) => {}
            Some(handle) => known.push(handle),
            None if new.iter().any(|m| same_file(m, &media)) => {}
            None => new.push(media),
        }
    }
    (known, new)
}

/// Whether two media objects are of the same file, or of files with the same content.
fn same_file(one: &Media, other: &Media) -> bool {
    one.path == other.path || (!one.checksum.is_empty() && one.checksum == other.checksum)
}

/// "+ Add files": one media object per file, all in one transaction; "Add Media Object (title)" for one file. Files of a type Gramps does not take are skipped, and so are those the tree has already ([`TreeFiles`]).
pub fn add_files(db: &mut DbGeneric, files: &[PathBuf]) -> Saved {
    let (_, mut media) = sorted(db, files);
    if media.is_empty() {
        return Ok(None);
    }
    let msg = if media.len() == 1 {
        tr("Add Media Object (%s)").replace("%s", &media[0].desc)
    } else {
        tr("Add %d media objects").replace("%d", &media.len().to_string())
    };
    with_files(db, &msg, |db, trans| {
        for m in &mut media {
            db.add_media(m, trans, true)?;
        }
        Ok(Some(msg.clone()))
    })
}

/// Add files to a person's gallery: the media object the tree has of the file ([`TreeFiles`]), else a new one per file, as `AddMedia` makes it, and a reference to each on the person (the person editor's gallery tab, `GalleryTab.add_button_clicked` of gramps/gui/editors/displaytabs/gallerytab.py), all in one transaction, "Add Media Object (title)" for one file.
pub fn add_person_files(db: &mut DbGeneric, person: &str, files: &[PathBuf]) -> Saved {
    let (mut known, mut media) = sorted(db, files);
    let Ok(mut owner) = db.get_person_from_handle(person) else {
        return Ok(None);
    };
    known.retain(|handle| !has_media(&owner, handle));
    let msg = match media.as_slice() {
        [] if known.is_empty() => return Ok(None),
        [] => {
            let name = saga_calc::display_name::displayer().display(&owner);
            tr("Edit Person (%s)").replace("%s", &name.unwrap_or_default())
        }
        [one] => tr("Add Media Object (%s)").replace("%s", &one.desc),
        new => tr("Add %d media objects").replace("%d", &new.len().to_string()),
    };
    with_files(db, &msg, |db, trans| {
        for m in &mut media {
            known.push(db.add_media(m, trans, true)?);
        }
        for handle in known {
            owner.add_media_reference(refer(handle));
        }
        db.commit_person(&mut owner, trans, None);
        Ok(Some(msg.clone()))
    })
}

/// A reference to a whole media object.
pub(crate) fn refer(media: Handle) -> MediaRef {
    let mut media_ref = MediaRef::new();
    media_ref.r#ref = Some(media);
    media_ref
}

/// A file to attach to a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordFile {
    /// As the user chose it: an image, or a PDF whose scans are to be taken.
    Chosen(PathBuf),
    /// A scan taken from a PDF, or the image downloaded from an archive: written aside, or on a guest's computer sent before the tree is changed.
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

/// An image of a record.
enum RecordMedia {
    /// The tree has it.
    Known(Handle),
    New(Box<Media>),
}

/// The files chosen as the images of a record, in their order, each a media object of the tree or a new one: a file the tree has already, under any name, is not added twice ([`TreeFiles`]), and a PDF gives its scans ([`record_image::pdf_media`]).
pub(crate) struct RecordFiles {
    media: Vec<RecordMedia>,
    /// For each image given, the scans of a PDF one by one, its place in `media`: an image given twice is there once.
    places: Vec<usize>,
    /// The paths of the scans. They are images of records: they get the tag "Record".
    scans: Vec<String>,
}

impl RecordFiles {
    /// The files as images of the record of `citation`.
    pub(crate) fn of(
        db: &DbGeneric,
        citation: &Citation,
        files: &[RecordFile],
    ) -> Result<Self, SaveError> {
        let paths = MediaPaths::of(db);
        let mut found = Self {
            media: Vec::new(),
            places: Vec::new(),
            scans: Vec::new(),
        };
        let tree = TreeFiles::of(db);
        for file in files {
            match file {
                RecordFile::Chosen(file) if !record_image::is_pdf(file) => {
                    if let Some(media) = media_for_file(&paths, file) {
                        found.take(&tree, media, file);
                    }
                }
                RecordFile::Chosen(pdf) => {
                    for scan in record_image::pdf_media(db, &tree, citation, pdf)? {
                        match scan {
                            PdfScan::Known(handle) => found.reuse(handle),
                            PdfScan::New(media, file) => {
                                found.scans.push(media.path.clone());
                                found.take(&tree, *media, &file);
                            }
                        }
                    }
                }
                RecordFile::Scan(file) => {
                    if let Some(media) = record_image::scan_media(db, &paths, citation, file) {
                        found.scans.push(media.path.clone());
                        found.take(&tree, media, file);
                    }
                }
            }
        }
        Ok(found)
    }

    fn take(&mut self, tree: &TreeFiles, media: Media, file: &Path) {
        if let Some(handle) = tree.find(&media, file) {
            return self.reuse(handle);
        }
        let there = self
            .media
            .iter()
            .position(|m| matches!(m, RecordMedia::New(m) if same_file(m, &media)));
        self.places.push(there.unwrap_or(self.media.len()));
        if there.is_none() {
            self.media.push(RecordMedia::New(Box::new(media)));
        }
    }

    fn reuse(&mut self, handle: Handle) {
        let there = self
            .media
            .iter()
            .position(|m| matches!(m, RecordMedia::Known(known) if *known == handle));
        self.places.push(there.unwrap_or(self.media.len()));
        if there.is_none() {
            self.media.push(RecordMedia::Known(handle));
        }
    }

    /// The media objects to add to the tree.
    fn new_media(&self) -> Vec<&Media> {
        self.media
            .iter()
            .filter_map(|m| match m {
                RecordMedia::New(media) => Some(&**media),
                RecordMedia::Known(_) => None,
            })
            .collect()
    }

    /// Whether `citation` has them all.
    fn all_on(&self, citation: &Citation) -> bool {
        self.media
            .iter()
            .all(|m| matches!(m, RecordMedia::Known(handle) if has_media(citation, handle)))
    }

    /// Add the new media objects to the tree: the media object of each image given.
    pub(crate) fn write(
        self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
    ) -> Result<Vec<Handle>, SaveError> {
        let mut handles = Vec::new();
        for media in self.media {
            handles.push(match media {
                RecordMedia::Known(handle) => handle,
                RecordMedia::New(mut media) => {
                    if self.scans.contains(media.get_path())
                        && let Some(tag) = record_image::ensure_record_tag(db, trans)?
                    {
                        media.add_tag(tag);
                    }
                    db.add_media(&mut media, trans, true)?
                }
            });
        }
        let places = self.places.iter();
        Ok(places.map(|place| handles[*place].clone()).collect())
    }
}

/// Whether an object has the media object in its gallery.
fn has_media(owner: &impl MediaBase, media: &Handle) -> bool {
    let mut own = owner.get_media_list().iter();
    own.any(|r| r.r#ref.as_ref() == Some(media))
}

/// Refer to media objects after those an object has, each once.
pub(crate) fn refer_all(owner: &mut impl MediaBase, media: Vec<Handle>) {
    for handle in media {
        if !has_media(owner, &handle) {
            owner.add_media_reference(refer(handle));
        }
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
    if files.all_on(&owner) {
        return Ok(None);
    }
    let msg = match files.new_media().as_slice() {
        [] => tr("Edit Citation (%s)").replace("%s", owner.get_page()),
        [one] => tr("Add Media Object (%s)").replace("%s", &one.desc),
        new => tr("Add %d media objects").replace("%d", &new.len().to_string()),
    };
    with_files(db, &msg, |db, trans| {
        let media = files.write(db, trans)?;
        refer_all(&mut owner, media);
        db.commit_citation(&mut owner, trans, None);
        Ok(Some(msg.clone()))
    })
}

/// Take an image off a citation, for everything that uses the citation (a Saga addition); the media object and its file stay. `None` when the citation does not have it.
pub fn take_off_citation(db: &mut DbGeneric, citation: &str, media: &str) -> Saved {
    let mut owner = db.get_citation_from_handle(citation)?;
    if !has_media(&owner, &media.to_owned()) {
        return Ok(None);
    }
    owner
        .media_list_mut()
        .retain(|r| r.r#ref.as_deref() != Some(media));
    let msg = tr("Take an image off its source");
    db.with_txn(&msg, |db, trans| {
        db.commit_citation(&mut owner, trans, None);
        Ok(Some(msg.clone()))
    })
}

/// Whether a media's image can be fetched: a URL whose MIME type is an image, Gramps' `REMOTE_MIME`, or "unknown" (as GeneWeb and some GEDCOM imports leave it). The imports write that word in the user's language ("inconnu"), so it is told by what it is not: a MIME type has a "/", and a note has none at all.
pub fn wants_image(path: &str, mime: &str) -> bool {
    let unknown = !mime.is_empty() && !mime.contains('/');
    is_remote(path)
        && (mime.starts_with("image/") || mime == saga_xml::mime::REMOTE_MIME || unknown)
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

/// The image of a web media, downloaded: what the media object takes from its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebImage {
    pub handle: String,
    pub url: String,
    pub path: String,
    pub mime: String,
    pub checksum: String,
}

/// Write an image into a folder of the media folder, named after its title. A file of that name is used when it is the same image (`checksum`); another image gets a number. One image at a time: a guest of a shared tree may send one while another is written here under the same name.
fn write_image_in(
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

/// The downloaded image `source` of a web media, for [`keep_web_images`] to copy. It reads no tree, so that it runs on a background thread.
pub fn web_image(paths: &MediaPaths, web: &WebMedia, source: &Path) -> std::io::Result<WebImage> {
    let media = media_for_file(paths, source).ok_or(std::io::ErrorKind::InvalidData)?;
    if media.checksum.is_empty() {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    Ok(WebImage {
        handle: web.handle.clone(),
        url: web.url.clone(),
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
            let address = record_image::web_address(&image.url);
            media.attribute_list_mut().push(address);
            Some(media)
        })
        .collect();
    if changed.is_empty() {
        return Ok(None);
    }
    let msg = tr("Download the web images (%d)").replace("%d", &changed.len().to_string());
    with_files(db, &msg, |db, trans| {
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

/// Give the reference of a citation to a media the frame of its record, a Saga addition: the same as on the person's reference, it tells which of the frames of a person on the image is the one of this record. The first reference has it: the next ones frame the rest of a record that goes on over the page ([`frame_rest`]).
pub(crate) fn frame_record(citation: &mut Citation, media: &str, rect: Option<Rect>) {
    let mut refs = citation.media_list_mut().iter_mut();
    if let Some(media_ref) = refs.find(|r| r.r#ref.as_deref() == Some(media)) {
        media_ref.set_rectangle(rect);
    }
}

/// The places, among the media of a citation, of the references that frame the rest of its record on an image: those after the first one that have a frame.
pub(crate) fn rest_places(citation: &Citation, media: &str) -> Vec<usize> {
    let refs = citation.media_list.iter().enumerate();
    refs.filter(|(_, r)| r.r#ref.as_deref() == Some(media))
        .skip(1)
        .filter(|(_, r)| valid_rectangle(r.get_rectangle()).is_some())
        .map(|(place, _)| place)
        .collect()
}

/// The frames of the rest of a record on an image, after its first one, in the order they are read.
pub fn rest_of_record(citation: &Citation, media: &str) -> Vec<Rect> {
    let places = rest_places(citation, media).into_iter();
    places
        .filter_map(|place| citation.media_list[place].get_rectangle())
        .collect()
}

/// One more reference of a citation to an image, after those it has, for the rest of its record; whether it refers to the image at all.
pub(crate) fn add_rest(citation: &mut Citation, media: &str, rect: Rect) -> bool {
    let mut refs = citation.media_list.iter();
    let Some(last) = refs.rposition(|r| r.r#ref.as_deref() == Some(media)) else {
        return false;
    };
    let mut media_ref = refer(media.to_owned());
    media_ref.set_rectangle(Some(rect));
    citation.media_list_mut().insert(last + 1, media_ref);
    true
}

/// Frame the rest of a record that goes on over the page of the same image, a Saga addition: one more reference of its citation to the image, after those it has. With `index`, the frame at that place of [`rest_of_record`] is drawn again, or taken away without a region. `None` when nothing changes.
pub fn frame_rest(
    db: &mut DbGeneric,
    citation: &str,
    media: &str,
    index: Option<usize>,
    rect: Option<Rect>,
) -> Saved {
    let mut owner = db.get_citation_from_handle(citation)?;
    let rect = valid_rectangle(rect);
    let place = match index {
        Some(index) => match rest_places(&owner, media).get(index) {
            Some(place) => Some(*place),
            None => return Ok(None),
        },
        None => None,
    };
    match (place, rect) {
        (Some(place), Some(_)) => owner.media_list_mut()[place].set_rectangle(rect),
        (Some(place), None) => {
            owner.media_list_mut().remove(place);
        }
        (None, Some(rect)) => {
            if !add_rest(&mut owner, media, rect) {
                return Ok(None);
            }
        }
        (None, None) => return Ok(None),
    }
    let msg = tr("Edit Citation (%s)").replace("%s", owner.get_page());
    db.with_txn(&msg, |db, trans| {
        db.commit_citation(&mut owner, trans, None);
        Ok(Some(msg.clone()))
    })
}

/// The citations that take the new frame of a record: its own, and those that had the former one.
pub(crate) fn framed_alike(
    db: &DbGeneric,
    media: &str,
    former: Option<Rect>,
    record: Option<&str>,
) -> Vec<Citation> {
    db.find_backlink_handles(media, Some(&["Citation"]))
        .into_iter()
        .filter_map(|(_, h)| db.get_citation_from_handle(&h).ok())
        .filter(|c| {
            c.handle.as_deref() == record
                || former.is_some() && frame_on(&c.media_list, media) == former
        })
        .collect()
}

/// Save the region of a person's reference to a media (`ref_index` in their media list), or add a reference with that region when `ref_index` is `None`: one transaction "Edit Person (…)". A rectangle that is no region (`valid_rectangle`) clears it, as `EditMediaRef.save` does. `record` is the citation the frame is the one of; it takes the same region ([`frame_record`]), as those that had the former one do.
pub fn save_region(
    db: &mut DbGeneric,
    person: &str,
    media: &str,
    ref_index: Option<usize>,
    rect: Option<Rect>,
    record: Option<&str>,
) -> Saved {
    let mut person = db.get_person_from_handle(person).map_err(SaveError::Db)?;
    let rect = valid_rectangle(rect);
    let former = ref_index
        .and_then(|i| person.get_media_list().get(i))
        .and_then(|r| valid_rectangle(r.get_rectangle()));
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
    let mut framed = framed_alike(db, media, former, record);
    if framed.is_empty() {
        return edit::save_person(db, &mut person);
    }
    let msg = tr("Edit Person (%s)").replace("%s", &edit::person_name(&person));
    db.with_txn(&msg, |db, trans| {
        db.commit_person(&mut person, trans, None);
        for citation in &mut framed {
            frame_record(citation, media, rect);
            db.commit_citation(citation, trans, None);
        }
        Ok(Some(msg.clone()))
    })
}
