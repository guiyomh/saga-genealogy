//! "Download the record's image" of a citation's detail panel: a Saga addition (`port/plans/record-image.md`, `port/notes.md`, M7).
//!
//! The image is fetched on a background thread (`saga_net::recordimage::fetch`), then `saga_usecases::record_image::attach` keeps it. Here: whether the panel offers the download, the preview, and what the user is told when it fails.

use std::path::PathBuf;

use saga_calc::tool::recordimage::{ImageError, image_request};
use saga_db::generic::DbGeneric;
use saga_usecases::edit::SaveError;
use saga_usecases::media::MediaPaths;

use crate::i18n::tr;

/// The first link of a citation's notes whose record image can be fetched.
pub fn download_link(links: &[String]) -> Option<String> {
    links.iter().find(|l| image_request(l).is_some()).cloned()
}

/// The web links of a citation's notes.
pub fn links(db: &DbGeneric, citation: &saga_model::citation::Citation) -> Vec<String> {
    citation
        .note_list
        .iter()
        .filter_map(|h| db.get_note_from_handle(h).ok())
        .flat_map(|note| crate::sheet::note_links(&note))
        .collect()
}

/// The first image among a citation's media, as a file to draw, with its media object: the record's preview in the detail panel.
pub fn preview(
    db: &DbGeneric,
    citation: &saga_model::citation::Citation,
) -> Option<(PathBuf, String)> {
    images(db, citation).into_iter().next()
}

/// The images among a citation's media whose file is there, each with its media object.
pub fn images(db: &DbGeneric, citation: &saga_model::citation::Citation) -> Vec<(PathBuf, String)> {
    let paths = MediaPaths::of(db);
    let image = |r: &saga_model::mediaref::MediaRef| {
        let handle = r.r#ref.clone()?;
        let media = db.get_media_from_handle(&handle).ok()?;
        if !media.mime.starts_with("image/") {
            return None;
        }
        let file = PathBuf::from(paths.full_path(&media.path).ok()?);
        file.is_file().then_some((file, handle))
    };
    citation.media_list.iter().filter_map(image).collect()
}

/// The images of a citation's whole record, in the order of the views, and the place of the citation's first one: its own, and those of the citations of the same source for the same events, the other pages of the record, as the person sheet joins them (`crate::sheet::RecordMedia`). None when the citation itself has no image.
pub fn pages(
    db: &DbGeneric,
    citation: &saga_model::citation::Citation,
) -> (Vec<(PathBuf, String)>, usize) {
    let own = images(db, citation);
    let Some(first) = own.first().cloned() else {
        return (own, 0);
    };
    let events = |handle: &str| {
        let mut events = db.find_backlink_handles(handle, Some(&["Event"]));
        events.sort();
        events.dedup();
        events
    };
    let about = citation.handle.as_deref().map(events).unwrap_or_default();
    let mut found = vec![(crate::sheet::view_number(&citation.page), own)];
    if let Some(event) = about
        .first()
        .and_then(|(_, h)| db.get_event_from_handle(h).ok())
    {
        for handle in &event.citation_list {
            if Some(handle) == citation.handle.as_ref() || events(handle) != about {
                continue;
            }
            if let Ok(other) = db.get_citation_from_handle(handle)
                && other.source_handle == citation.source_handle
            {
                found.push((crate::sheet::view_number(&other.page), images(db, &other)));
            }
        }
    }
    found.sort_by_key(|(view, _)| *view);
    let mut pages: Vec<(PathBuf, String)> = Vec::new();
    for page in found.into_iter().flat_map(|(_, images)| images) {
        // The same file twice is one page.
        if pages.iter().all(|(file, _)| *file != page.0) {
            pages.push(page);
        }
    }
    let at = pages.iter().position(|(file, _)| *file == first.0);
    (pages, at.unwrap_or_default())
}

/// The images of one record: those of a citation, in its order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordImages {
    pub citation: String,
    /// The page of the citation, else its whole label: the images are few, and the source is in the citation.
    pub label: String,
    /// The files, each with its media object and its name among them.
    pub images: Vec<(PathBuf, String, String)>,
}

/// The records a media object shows: the citations that refer to it, those with the most images first. An image may show the end of one record and the start of the next.
pub fn records_of(db: &DbGeneric, media: &str) -> Vec<RecordImages> {
    let mut records: Vec<RecordImages> = crate::editor::back_references(db, media)
        .into_iter()
        .filter(|(class, _, _)| class == "Citation")
        .filter_map(|(_, citation, label)| {
            let stored = db.get_citation_from_handle(&citation).ok()?;
            let label = Some(stored.page.trim().to_owned())
                .filter(|page| !page.is_empty())
                .unwrap_or(label);
            let images = images(db, &stored)
                .into_iter()
                .enumerate()
                .map(|(i, (file, handle))| {
                    let title = db
                        .get_media_from_handle(&handle)
                        .map(|m| m.desc)
                        .unwrap_or_default();
                    let name = image_name(&title, i);
                    (file, handle, name)
                })
                .collect();
            Some(RecordImages {
                citation,
                label,
                images,
            })
        })
        .collect();
    records.sort_by_key(|record| std::cmp::Reverse(record.images.len()));
    records
}

/// The short name of an image among those of its record: the end of its title when it is short, "vue 13" of "Archives, Valbrune, 1904, vue 13", else its number.
pub fn image_name(title: &str, index: usize) -> String {
    match title.rsplit_once(", ") {
        Some((_, end)) if (1..=16).contains(&end.trim().chars().count()) => end.trim().to_owned(),
        _ => tr("Image %d").replace("%d", &(index + 1).to_string()),
    }
}

/// What the user is told when the image could not be fetched.
pub fn error_dialog(error: &ImageError) -> SaveError {
    SaveError::Dialog {
        title: tr("Could not download the record's image"),
        text: error_text(error),
    }
}

/// Why the image could not be fetched.
pub fn error_text(error: &ImageError) -> String {
    match error {
        ImageError::NotIiif => tr(
            "This archive does not publish its registers in the IIIF format. Open the record in your browser and save its image there.",
        ),
        ImageError::NoImage => {
            tr("The archive's description of the register has no image for this record.")
        }
        ImageError::Refused(status) => {
            tr("The archive refuses the request (HTTP %d).").replace("%d", &status.to_string())
        }
        ImageError::SlowDown(_) => {
            tr("The archive asks to slow down, or is unavailable for a moment. Try again later.")
        }
        ImageError::Network(error) => tr("The archive did not answer: %s").replace("%s", error),
    }
}
