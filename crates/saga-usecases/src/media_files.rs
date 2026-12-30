//! Where the files of the media are kept, and under what name: a Saga addition (`port/notes.md`, M9); Gramps leaves a file where the user has it.
//!
//! What is added to a tree is copied into its media folder, under a name that says who and what it is of: `Records/MOREAU/MOREAU Louis (I0123) - 1765 baptism - O0456.jpg`. The file the user gave is never moved nor changed, and no file takes the place of another. [`with_files`] does it for all that adds files, at the end of the transaction, when the tree says who the media is of.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use saga_calc::civil_year;
use saga_calc::remotemedia::is_remote;
use saga_calc::tool::duplicaterecords::{RecordKind, Subject, subjects};
use saga_db::dbconst::MEDIA_KEY;
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::path;
use saga_model::surnamebase::SurnameBase;
use saga_model::tagbase::TagBase;

use crate::edit::{SaveError, gid};
use crate::i18n::tr;
use crate::media::MediaPaths;
use crate::record_image::{record_tag, safe_name};
use crate::transcription::records_on;

/// The bytes a name of someone takes at most, and all that comes before the ID of the media: a file name holds 255.
const NAME_BYTES: usize = 80;
const STEM_BYTES: usize = 200;

/// The first characters of a text that hold in so many bytes.
fn cut(text: &str, bytes: usize) -> &str {
    let mut end = text.len().min(bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].trim_end()
}

/// What a file is: its folder, and its quick filter in the media list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    Record,
    Photo,
    #[default]
    Other,
}

impl Kind {
    fn folder(self) -> String {
        tr(match self {
            Kind::Record => "Records",
            Kind::Photo => "Photos",
            Kind::Other => "Other files",
        })
    }
}

/// Someone in the name of a file: the surname, in capitals, and all of "MOREAU Louis (I0123)".
fn person(db: &DbGeneric, handle: &str) -> Option<(String, String)> {
    let person = db.get_person_from_handle(handle).ok()?;
    let name = &person.primary_name;
    let surname = match name.get_surname().trim() {
        "" => tr("Unknown surname"),
        surname => surname.to_uppercase(),
    };
    let surname = cut(&surname, NAME_BYTES).to_owned();
    let whole = format!("{surname} {}", name.get_first_name().trim());
    let whole = format!("{} ({})", cut(whole.trim(), NAME_BYTES), gid(&person));
    Some((surname, whole))
}

/// Whether what uses the media is a couple's: its file has both names.
pub(crate) fn of_couple(db: &DbGeneric, subject: &Subject) -> bool {
    match &subject.event {
        Some((kind, ..)) => {
            *kind == RecordKind::Marriage
                || !db
                    .find_backlink_handles(&subject.handle, Some(&["Family"]))
                    .is_empty()
        }
        None => subject.class == "Family",
    }
}

/// The event a record is of, among those it proves: the one of its year, else the last one, as a record speaks of what came before it.
fn main_event(found: Vec<Subject>, year: i64) -> Option<Subject> {
    let of = |s: &Subject| s.event.as_ref().map_or(0, |(_, _, year)| *year);
    found
        .into_iter()
        .filter(|s| s.event.is_some() && !s.people.is_empty())
        .rev()
        .max_by_key(|s| (year != 0 && of(s) == year, of(s)))
}

/// What a media is, and who and what it is of; `record` is the tag of the records ([`record_tag`]).
pub(crate) fn about(
    db: &DbGeneric,
    media: &Media,
    handle: &str,
    record: Option<&Handle>,
) -> (Kind, Option<Subject>) {
    let tagged = record.is_some_and(|tag| media.get_tag_list().contains(tag));
    let records = records_on(db, handle);
    let mut someone = None;
    for record in &records {
        let citation = db.get_citation_from_handle(record).ok();
        let year = citation.map_or(0, |c| civil_year(c.get_date_object()));
        let found = subjects(db, record);
        let named = found.iter().find(|s| !s.people.is_empty()).cloned();
        if let Some(event) = main_event(found, year) {
            return (Kind::Record, Some(event));
        }
        someone = someone.or(named);
    }
    let kind = if tagged || !records.is_empty() {
        Kind::Record
    } else if media.mime.starts_with("image/") {
        Kind::Photo
    } else {
        Kind::Other
    };
    if someone.is_none() {
        let direct = subjects(db, handle);
        // An event without a source has the images of its record itself.
        let year = civil_year(media.get_date_object());
        if let Some(event) = main_event(direct.clone(), year) {
            return (Kind::Record, Some(event));
        }
        someone = direct.into_iter().find(|s| !s.people.is_empty());
    }
    (kind, someone)
}

/// The folder and the name of a media's file in the media folder, without its extension.
fn place_of(db: &DbGeneric, media: &Media, handle: &str) -> PathBuf {
    let id = gid(media);
    let (kind, subject) = about(db, media, handle, record_tag(db).as_ref());
    // Without anyone to name, a file goes with the others.
    let kind = if subject.is_some() { kind } else { Kind::Other };
    let people = subject.as_ref().map_or_else(Vec::new, |subject| {
        let people = subject.people.iter().filter_map(|(h, _)| person(db, h));
        let count = if of_couple(db, subject) { 2 } else { 1 };
        people.take(count).collect()
    });
    let mut folder = PathBuf::from(safe_name(&kind.folder()));
    let stem = match (subject, people.first()) {
        (Some(subject), Some((surname, _))) => {
            folder.push(safe_name(surname));
            let who: Vec<&str> = people.iter().map(|(_, whole)| whole.as_str()).collect();
            let own = civil_year(media.get_date_object());
            let (label, year) = match (kind, subject.event) {
                (Kind::Record, Some((_, name, year))) => (name.to_lowercase(), year),
                (Kind::Record, None) => (tr("record (in a file name)"), own),
                (Kind::Photo, _) => (tr("photo (in a file name)"), own),
                (Kind::Other, _) => (tr("document (in a file name)"), own),
            };
            let label = label.trim_end_matches(" (in a file name)");
            let year = if year == 0 {
                String::new()
            } else {
                format!("{year} ")
            };
            format!("{} - {year}{label}", who.join(" x "))
        }
        _ => cut(media.desc.trim(), NAME_BYTES).to_owned(),
    };
    let stem = safe_name(cut(&stem, STEM_BYTES));
    folder.join(safe_name(&format!("{stem} - {id}")))
}

/// The file of a media, and where it goes.
pub(crate) struct Target {
    /// Where it is, whole and without `..`.
    pub(crate) source: PathBuf,
    /// The media folder.
    pub(crate) base: PathBuf,
    /// Its folder, name and extension there.
    relative: PathBuf,
}

impl Target {
    /// `None` for a media on the web, one whose file is missing, and on the computer of a guest, whose files are the host's.
    pub(crate) fn of(db: &DbGeneric, paths: &MediaPaths, media: &Media) -> Option<Self> {
        let handle = media.handle.as_deref()?;
        if paths.shared() || media.path.is_empty() || is_remote(&media.path) {
            return None;
        }
        let source = PathBuf::from(path::normpath(&paths.full_path(&media.path).ok()?));
        if !source.is_file() {
            return None;
        }
        let base = paths.base()?;
        let mut relative = place_of(db, media, handle).into_os_string();
        if let Some(extension) = source.extension() {
            relative.push(".");
            relative.push(safe_name(&extension.to_string_lossy()));
        }
        Some(Target {
            source,
            base,
            relative: relative.into(),
        })
    }

    /// The file with a number after its name, but the first.
    fn numbered(&self, number: usize) -> PathBuf {
        let file = self.base.join(&self.relative);
        if number == 1 {
            return file;
        }
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        let mut name = format!("{stem} ({number})");
        if let Some(extension) = file.extension() {
            name = format!("{name}.{}", extension.to_string_lossy());
        }
        file.with_file_name(name)
    }

    /// Its folder and name in the media folder.
    pub(crate) fn name(&self) -> String {
        path::text(&self.relative)
    }

    /// Whether it is there already, under its name or that name and a number.
    pub(crate) fn reached(&self) -> bool {
        (1..10).any(|number| self.numbered(number) == self.source)
    }
}

pub(crate) fn failed(file: &Path, error: &std::io::Error) -> SaveError {
    SaveError::Dialog {
        title: tr("Could not copy the file"),
        text: format!("{}: {error}", file.display()),
    }
}

/// Whether two files have the same content.
pub(crate) fn same_content(one: &Path, other: &Path) -> bool {
    let length = |file: &Path| std::fs::metadata(file).map(|m| m.len()).ok();
    length(one) == length(other)
        && matches!((std::fs::read(one), std::fs::read(other)), (Ok(a), Ok(b)) if a == b)
}

/// The copies made for a transaction: they are removed unless it is kept.
#[derive(Default)]
pub(crate) struct Copies {
    written: Vec<PathBuf>,
    /// The files copied, with the media folder they were read from.
    sources: Vec<PathBuf>,
}

impl Copies {
    /// Copy the file of a media where it goes, and tell the media. Nothing is done for a file that is there.
    pub(crate) fn place(
        &mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        paths: &MediaPaths,
        handle: &str,
    ) -> Result<bool, SaveError> {
        let mut media = db.get_media_from_handle(handle)?;
        let Some(target) = Target::of(db, paths, &media).filter(|target| !target.reached()) else {
            return Ok(false);
        };
        let source = &target.source;
        let mut number = 1;
        let file = loop {
            let file = target.numbered(number);
            if !file.exists() {
                self.copy(source, &file)
                    .map_err(|error| failed(&file, &error))?;
                break file;
            }
            if same_content(source, &file) {
                break file;
            }
            number += 1;
        };
        media.path = saga_db::file::relative_path(&path::text(&file), &path::text(&target.base));
        if media.checksum.is_empty() {
            media.checksum = saga_db::file::create_checksum(&path::text(&file));
        }
        db.commit_media(&mut media, trans, None);
        self.sources.push(target.source);
        Ok(true)
    }

    /// Copy a file whole: nobody sees half of it under its name.
    pub(crate) fn copy(&mut self, source: &Path, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let part = file.with_extension("part");
        let copied = std::fs::copy(source, &part).and_then(|_| std::fs::rename(&part, file));
        if copied.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        copied?;
        self.written.push(file.to_owned());
        Ok(())
    }

    /// The transaction is done: the copies stay, and what Saga wrote aside to copy it goes. The files they were made from.
    pub(crate) fn keep(mut self) -> Vec<PathBuf> {
        self.written.clear();
        let aside = aside();
        let sources = std::mem::take(&mut self.sources);
        let (ours, sources): (Vec<_>, _) = sources.into_iter().partition(|f| f.starts_with(&aside));
        for file in ours {
            let _ = std::fs::remove_file(&file);
            if let Some(folder) = file.parent() {
                let _ = std::fs::remove_dir(folder);
            }
        }
        sources
    }
}

impl Drop for Copies {
    fn drop(&mut self) {
        for file in &self.written {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// The media a transaction gave a file: those it added, and those whose path it changed.
fn given_a_file(trans: &DbTxn) -> Vec<Handle> {
    let mut found: Vec<Handle> = Vec::new();
    for record in &trans.records {
        let (Some(new), old) = (&record.new_data, &record.old_data) else {
            continue;
        };
        let changed = old.as_ref().is_none_or(|old| old["path"] != new["path"]);
        if record.obj_type == MEDIA_KEY as i32 && changed && !found.contains(&record.handle) {
            found.push(record.handle.clone());
        }
    }
    found
}

/// A transaction that may give files to the tree: at its end each one is copied where it goes, now that the tree says who and what it is of. When a copy fails nothing is changed, and the copies made are removed.
pub(crate) fn with_files<R>(
    db: &mut DbGeneric,
    msg: &str,
    body: impl FnOnce(&mut DbGeneric, &mut DbTxn) -> Result<R, SaveError>,
) -> Result<R, SaveError> {
    let mut copies = Copies::default();
    let result = db.with_txn(msg, |db, trans| -> Result<R, SaveError> {
        let result = body(db, trans)?;
        let paths = MediaPaths::of(db);
        for handle in given_a_file(trans) {
            if db.has_media_handle(&handle) {
                copies.place(db, trans, &paths, &handle)?;
            }
        }
        Ok(result)
    })?;
    copies.keep();
    Ok(result)
}

/// The folder of what Saga writes aside: each process has its own.
fn aside() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saga-media-{}", std::process::id()));
    PathBuf::from(path::normpath(&path::text(&folder)))
}

/// Write aside an image that has no file yet, one downloaded or taken out of a PDF, for a transaction to copy it where it goes ([`with_files`]).
pub fn write_aside(name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let folder = aside().join(number.to_string());
    std::fs::create_dir_all(&folder)?;
    let file = folder.join(safe_name(name));
    std::fs::write(&file, bytes)?;
    Ok(file)
}
