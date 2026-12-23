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
