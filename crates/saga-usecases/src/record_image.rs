//! Keeping the image of a citation's record: a Saga addition (`port/plans/record-image.md`, `port/notes.md`, M7).
//!
//! [`attach`] and [`keep`] keep an image already fetched, or already on the disk, (`saga_calc::tool::recordimage`) under the media base path, in a folder named after the archive, as a media object referenced by the citation (`GalleryTab.add_button_clicked` of gramps/gui/editors/displaytabs/gallerytab.py, as the person's gallery does), in one transaction. The media object gets the tag "Record" ([`record_tag`]); [`tag_records`] gives it to those already in the tree.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use saga_calc::ReadDb;
use saga_calc::tool::normalizesources::site_of;
use saga_calc::tool::recordimage::RecordImage;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::tagbase::TagBase;

use crate::edit::{SaveError, Saved, new_tag};
use crate::i18n::tr;
use crate::media::{MediaPaths, TreeFiles, refer};
use crate::pdf_image::Scan;

/// A file or folder name without the characters file systems refuse.
pub(crate) fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut cleaned = cleaned.trim().trim_start_matches('.');
    if cfg!(windows) {
        // Windows drops them from a name, which is then another.
        cleaned = cleaned.trim_end_matches(['.', ' ']);
    }
    let cleaned = cleaned.to_owned();
    if cleaned.is_empty() {
        "image".to_owned()
    } else {
        cleaned
    }
}

/// The folder of the images of `link`, in the media folder: the name of its archive.
pub(crate) fn image_folder(link: &str) -> String {
    site_of(link)
        .map(|site| site.name.to_owned())
        .unwrap_or_else(|| tr("Records"))
}

/// Where the image of `link` is kept: `<media base>/<archive>/<file name>`; the folder of the tree when the base path cannot be expanded.
pub fn image_path(paths: &MediaPaths, link: &str, file_name: &str) -> PathBuf {
    path_in(paths, &image_folder(link), file_name)
}

/// `<media base>/<folder>/<file name>`, as [`image_path`].
pub(crate) fn path_in(paths: &MediaPaths, folder: &str, file_name: &str) -> PathBuf {
    let base = saga_db::file::expand_media_path(
        paths.mediapath.as_deref(),
        paths.save_path.as_deref(),
        &paths.env,
    )
    .ok()
    .or_else(|| paths.save_path.clone())
    .unwrap_or_else(|| ".".to_owned());
    Path::new(&base)
        .join(safe_name(folder))
        .join(safe_name(file_name))
}

/// The tag of the records' media: the one the tree has under that name, whatever its case.
pub(crate) fn record_tag(db: &dyn ReadDb) -> Option<Handle> {
    let name = tr("Record").to_lowercase();
    db.iter_tags()
        .filter_map(Result::ok)
        .find(|tag| tag.get_name().trim().to_lowercase() == name)
        .and_then(|tag| tag.handle)
}

/// [`record_tag`], added to the tree when it has none.
pub(crate) fn ensure_record_tag(
    db: &mut DbGeneric,
    trans: &mut saga_db::txn::DbTxn,
) -> Result<Option<Handle>, SaveError> {
    if let Some(handle) = record_tag(db) {
        return Ok(Some(handle));
    }
    let mut tag = new_tag(db, &tr("Record"));
    db.add(&mut tag, trans, true)?;
    Ok(tag.handle)
}

/// The media of records without the tag "Record": those a citation of an event refers to.
pub fn untagged_records(db: &DbGeneric) -> Vec<Handle> {
    let tag = record_tag(db);
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for citation in db.iter_citations().filter_map(Result::ok) {
        let mut media: Vec<Handle> = citation
            .media_list
            .iter()
            .filter_map(|r| r.r#ref.clone())
            .filter(|h| !seen.contains(h))
            .collect();
        media.retain(|h| {
            db.get_media_from_handle(h)
                .is_ok_and(|m| tag.as_ref().is_none_or(|t| !m.get_tag_list().contains(t)))
        });
        let of_event = !media.is_empty()
            && citation
                .handle
                .as_deref()
                .is_some_and(|h| !db.find_backlink_handles(h, Some(&["Event"])).is_empty());
        if of_event {
            found.extend(media.into_iter().filter(|h| seen.insert(h.clone())));
        }
    }
    found
}

/// Give the tag "Record" to the media of [`untagged_records`], in one transaction.
pub fn tag_records(db: &mut DbGeneric) -> Saved {
    let records = untagged_records(db);
    if records.is_empty() {
        return Ok(None);
    }
    let msg = tr("Tag the images of records (%d)").replace("%d", &records.len().to_string());
    db.with_txn(&msg, |db, trans| {
        if let Some(tag) = ensure_record_tag(db, trans)? {
            for handle in &records {
                let mut media = db.get_media_from_handle(handle)?;
                media.add_tag(tag.clone());
                db.commit_media(&mut media, trans, None);
            }
        }
        Ok(Some(msg.clone()))
    })
}

/// The title of the image of a citation's record: its source and its page.
fn record_title(db: &DbGeneric, citation: &Citation) -> Option<String> {
    let source = citation
        .source_handle
        .as_deref()
        .and_then(|h| db.get_source_from_handle(h).ok())
        .map(|s| s.title.replace('\n', " "))
        .unwrap_or_default();
    let title = [source.as_str(), citation.page.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    (!title.is_empty()).then_some(title)
}

pub fn is_pdf(file: &Path) -> bool {
    file.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// The address of a citation's record, one of an archive Saga knows first; empty without one.
pub fn record_link(db: &DbGeneric, citation: &Citation) -> String {
    let links = saga_calc::tool::duplicaterecords::addresses(db, citation);
    let known = links.iter().position(|link| site_of(link).is_some());
    links
        .into_iter()
        .nth(known.unwrap_or_default())
        .unwrap_or_default()
}

/// The media object of a scan in the media folder, titled and dated as [`keep`] does.
pub(crate) fn scan_media(
    db: &DbGeneric,
    paths: &MediaPaths,
    citation: &Citation,
    file: &Path,
) -> Option<Media> {
    let mut media = crate::media::media_for_file(paths, file)?;
    if let Some(title) = record_title(db, citation) {
        media.desc = title;
    }
    media.set_date_object(citation.get_date_object().clone());
    Some(media)
}

/// The scans of a PDF; an error to show when it has none.
pub fn pdf_scans(pdf: &Path) -> Result<Vec<Scan>, SaveError> {
    let bytes = std::fs::read(pdf).map_err(|error| pdf_failed(pdf, &error.to_string()))?;
    let scans = crate::pdf_image::scans(&bytes);
    if scans.is_empty() {
        return Err(pdf_failed(pdf, &tr("no scan was found in it.")));
    }
    Ok(scans)
}

fn pdf_failed(pdf: &Path, text: &str) -> SaveError {
    SaveError::Dialog {
        title: tr("Could not take the image of the PDF"),
        text: format!("{}: {text}", pdf.display()),
    }
}

/// The scans of a PDF as images of a record.
pub(crate) struct PdfMedia {
    /// The media objects the tree has of them.
    pub(crate) known: Vec<Handle>,
    /// Those to add, with their files.
    pub(crate) new: Vec<(Media, PathBuf)>,
}

/// Write the scans of a PDF printed from an archive's site as image files, in the folder of the citation's archive ([`image_path`]), under the name of the PDF: the media objects to add, titled and dated as [`keep`] does. A file of that name with another content is never replaced nor taken for this one. A scan the tree has already is not written again.
pub(crate) fn pdf_media(
    db: &DbGeneric,
    tree: &TreeFiles,
    citation: &Citation,
    pdf: &Path,
) -> Result<PdfMedia, SaveError> {
    let scans = pdf_scans(pdf)?;
    let paths = MediaPaths::of(db);
    let link = record_link(db, citation);
    let stem = pdf.file_stem().unwrap_or_default().to_string_lossy();
    let mut found = PdfMedia {
        known: Vec::new(),
        new: Vec::new(),
    };
    let mut number = 1;
    for scan in scans {
        if let Some(handle) = in_tree(tree, &scan.bytes) {
            found.known.push(handle);
            continue;
        }
        let file = loop {
            let name = match number {
                1 => format!("{stem}.{}", scan.extension),
                n => format!("{stem}-{n}.{}", scan.extension),
            };
            number += 1;
            let file = image_path(&paths, &link, &name);
            match std::fs::read(&file) {
                Ok(there) if there == scan.bytes => break file,
                Ok(_) => continue,
                Err(_) if file.exists() => continue,
                Err(_) => {}
            }
            write_file(&file, &scan.bytes)
                .map_err(|error| pdf_failed(pdf, &format!("{}: {error}", file.display())))?;
            break file;
        };
        if let Some(media) = scan_media(db, &paths, citation, &file) {
            found.new.push((media, file));
        }
    }
    Ok(found)
}

/// The media object of the tree with this content.
fn in_tree(tree: &TreeFiles, bytes: &[u8]) -> Option<Handle> {
    let length = u64::try_from(bytes.len()).ok()?;
    tree.with_content(&saga_db::file::md5_hex(bytes), length)
}

/// Write a file whole: nobody sees half of it under its name.
fn write_file(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = file.with_extension("part");
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, file)
}

/// What keeping an image did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// A media object was added, by the transaction of this name.
    Added(String),
    /// The tree had the image: the citation now refers to its media object, by the transaction of this name.
    Reused(String),
    /// The citation already refers to a media object of that image.
    Already,
    /// There is no such citation any more.
    Gone,
}

/// Keep the image of the citation `citation`'s record, as [`keep`] does. An image the citation already has is an error to show.
pub fn attach(db: &mut DbGeneric, citation: &str, link: &str, image: &RecordImage) -> Saved {
    match keep(db, citation, link, &image.file_name, Some(&image.bytes))? {
        Kept::Added(message) | Kept::Reused(message) => Ok(Some(message)),
        Kept::Already => Err(SaveError::Dialog {
            title: tr("Image already attached"),
            text: tr("The citation already has this image."),
        }),
        Kept::Gone => Ok(None),
    }
}

/// Keep the image of the citation `citation`'s record: the file (left as it is when one of that name is there; `bytes` may be `None` then), a media object titled after the source and the page, with the citation's date and the tag "Record", and a reference from the citation; one transaction, "Add Media Object (title)". No media object is added when the tree has the image already, under any name: the citation refers to it ([`Kept::Reused`]), or did so before ([`Kept::Already`]).
pub fn keep(
    db: &mut DbGeneric,
    citation: &str,
    link: &str,
    file_name: &str,
    bytes: Option<&[u8]>,
) -> Result<Kept, SaveError> {
    let tree = TreeFiles::of(db);
    if let Some(known) = bytes.and_then(|bytes| in_tree(&tree, bytes)) {
        return reuse(db, citation, known);
    }
    let paths = MediaPaths::of(db);
    let file = image_path(&paths, link, file_name);
    if !file.exists() {
        let write = || -> std::io::Result<()> {
            let bytes = bytes.ok_or(std::io::ErrorKind::NotFound)?;
            write_file(&file, bytes)
        };
        write().map_err(|error| SaveError::Dialog {
            title: tr("Could not download the record's image"),
            text: format!("{}: {error}", file.display()),
        })?;
    }
    let Ok(mut owner) = db.get_citation_from_handle(citation) else {
        return Ok(Kept::Gone);
    };
    let Some(mut media) = crate::media::media_for_file(&paths, &file) else {
        return Ok(Kept::Gone);
    };
    if let Some(known) = tree.find(&media, &file) {
        return reuse(db, citation, known);
    }
    media.desc = record_title(db, &owner).unwrap_or_else(|| file_name.to_owned());
    media.set_date_object(owner.get_date_object().clone());
    let msg = tr("Add Media Object (%s)").replace("%s", &media.desc);
    db.with_txn(&msg, |db, trans| {
        if let Some(tag) = ensure_record_tag(db, trans)? {
            media.add_tag(tag);
        }
        let handle = db.add_media(&mut media, trans, true)?;
        owner.add_media_reference(refer(handle));
        db.commit_citation(&mut owner, trans, None);
        Ok::<(), SaveError>(())
    })?;
    Ok(Kept::Added(msg))
}

/// Refer to a media object of the tree from the citation of a record it shows too.
fn reuse(db: &mut DbGeneric, citation: &str, media: Handle) -> Result<Kept, SaveError> {
    let Ok(mut owner) = db.get_citation_from_handle(citation) else {
        return Ok(Kept::Gone);
    };
    let has = |r: &saga_model::mediaref::MediaRef| r.r#ref.as_ref() == Some(&media);
    if owner.media_list.iter().any(has) {
        return Ok(Kept::Already);
    }
    let msg = tr("Edit Citation (%s)").replace("%s", &owner.page);
    db.with_txn(&msg, |db, trans| {
        owner.add_media_reference(refer(media));
        db.commit_citation(&mut owner, trans, None);
        Ok::<(), SaveError>(())
    })?;
    Ok(Kept::Reused(msg))
}
