//! "Download the record's image" of a citation's detail panel: a Saga addition (`port/plans/record-image.md`, `port/notes.md`, M7).
//!
//! The image is fetched on a background thread (`saga_calc::tool::recordimage::fetch`), then [`attach`] keeps it under the media base path, in a folder named after the archive, as a media object referenced by the citation (`GalleryTab.add_button_clicked` of gramps/gui/editors/displaytabs/gallerytab.py, as the person's gallery does), in one transaction.

use std::path::{Path, PathBuf};

use saga_calc::tool::normalizesources::parse_link;
use saga_calc::tool::recordimage::{ImageError, RecordImage, image_request};
use saga_db::generic::DbGeneric;
use saga_model::datebase::DateBase;
use saga_model::mediabase::MediaBase;

use crate::document::MediaPaths;
use crate::edit::{SaveError, Saved};
use crate::i18n::tr;

/// The first link of a citation's notes whose record image can be fetched.
pub fn download_link(links: &[String]) -> Option<String> {
    links.iter().find(|l| image_request(l).is_some()).cloned()
}

/// The first image among a citation's media, as a file to draw, with its media object: the record's preview in the detail panel.
pub fn preview(
    db: &DbGeneric,
    citation: &saga_model::citation::Citation,
) -> Option<(PathBuf, String)> {
    let paths = MediaPaths::of(db);
    citation.media_list.iter().find_map(|r| {
        let handle = r.r#ref.clone()?;
        let media = db.get_media_from_handle(&handle).ok()?;
        if !media.mime.starts_with("image/") {
            return None;
        }
        let file = PathBuf::from(paths.full_path(&media.path).ok()?);
        file.is_file().then_some((file, handle))
    })
}

/// What the user is told when the image could not be fetched.
pub fn error_dialog(error: &ImageError) -> SaveError {
    let title = tr("Could not download the record's image");
    let text = match error {
        ImageError::NotIiif => tr(
            "This archive does not publish its registers in the IIIF format. Open the record in your browser and save its image there.",
        ),
        ImageError::NoImage => {
            tr("The archive's description of the register has no image for this record.")
        }
        ImageError::Network(error) => tr("The archive did not answer: %s").replace("%s", error),
    };
    SaveError::Dialog { title, text }
}

/// A file or folder name without the characters file systems refuse.
fn safe_name(name: &str) -> String {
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
    let cleaned = cleaned.trim().trim_start_matches('.').to_owned();
    if cleaned.is_empty() {
        "image".to_owned()
    } else {
        cleaned
    }
}

/// Where the image of `link` is kept: `<media base>/<archive>/<file name>`; the folder of the tree when the base path cannot be expanded.
pub fn image_path(paths: &MediaPaths, link: &str, file_name: &str) -> PathBuf {
    let base = saga_db::file::expand_media_path(
        paths.mediapath.as_deref(),
        paths.save_path.as_deref(),
        &paths.env,
    )
    .ok()
    .or_else(|| paths.save_path.clone())
    .unwrap_or_else(|| ".".to_owned());
    let folder = parse_link(link)
        .map(|l| l.site.name.to_owned())
        .unwrap_or_else(|| tr("Records"));
    Path::new(&base)
        .join(safe_name(&folder))
        .join(safe_name(file_name))
}

/// Keep the image of the citation `citation`'s record: the file (left as it is when one of that name is there), a media object titled after the source and the page, with the citation's date, and a reference from the citation; one transaction, "Add Media Object (title)". Nothing changes when the citation already refers to a media object of that file.
pub fn attach(db: &mut DbGeneric, citation: &str, link: &str, image: &RecordImage) -> Saved {
    let paths = MediaPaths::of(db);
    let file = image_path(&paths, link, &image.file_name);
    if !file.exists() {
        let write = || -> std::io::Result<()> {
            if let Some(dir) = file.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let part = file.with_extension("part");
            std::fs::write(&part, &image.bytes)?;
            std::fs::rename(&part, &file)
        };
        write().map_err(|error| SaveError::Dialog {
            title: tr("Could not download the record's image"),
            text: format!("{}: {error}", file.display()),
        })?;
    }
    let Ok(mut owner) = db.get_citation_from_handle(citation) else {
        return Ok(None);
    };
    let Some(mut media) = crate::media_list::media_for_file(&paths, &file) else {
        return Ok(None);
    };
    let already = owner.media_list.iter().any(|r| {
        r.r#ref
            .as_deref()
            .and_then(|h| db.get_media_from_handle(h).ok())
            .is_some_and(|m| m.path == media.path)
    });
    if already {
        return Err(SaveError::Dialog {
            title: tr("Image already attached"),
            text: tr("The citation already has this image."),
        });
    }
    let source = owner
        .source_handle
        .as_deref()
        .and_then(|h| db.get_source_from_handle(h).ok())
        .map(|s| s.title.replace('\n', " "))
        .unwrap_or_default();
    media.desc = [source.as_str(), owner.page.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    if media.desc.is_empty() {
        media.desc = image.file_name.clone();
    }
    media.set_date_object(owner.get_date_object().clone());
    let msg = tr("Add Media Object (%s)").replace("%s", &media.desc);
    let mut trans = db.transaction_begin(&msg, false);
    db.add_media(&mut media, &mut trans, true)?;
    let mut media_ref = saga_model::mediaref::MediaRef::new();
    media_ref.r#ref = media.handle.clone();
    owner.add_media_reference(media_ref);
    db.commit_citation(&mut owner, &mut trans, None);
    db.transaction_commit(&mut trans)?;
    Ok(Some(msg))
}
