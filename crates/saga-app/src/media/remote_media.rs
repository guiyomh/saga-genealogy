//! The images of media whose path is an http(s) URL.
//!
//! A Saga addition (`port/notes.md`, M7): Gramps draws the `gramps-url.png` icon for such a media (`get_thumbnail_path` of gramps/gen/utils/thumbnails.py) and never fetches it. Saga downloads the image once (`saga_net::remote_media`), on the thumbnail thread, into `remote/` under its thumbnail cache, named after the MD5 of the URL with the extension of the format found in the bytes; the thumbnails and previews are then made from that copy. A URL whose download fails is not tried again until Saga restarts.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use saga_calc::tool::recordimage::ImageError;
use saga_db::file::md5_hex;

use crate::failure::Failure;
use crate::i18n::tr;

pub use saga_calc::remotemedia::{cached, is_remote, remote_dir};
pub use saga_usecases::media::wants_image;

/// The URLs whose download failed in this run.
static FAILED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Whether the download of a URL failed earlier in this run.
pub fn failed(url: &str) -> bool {
    FAILED
        .lock()
        .ok()
        .and_then(|set| set.as_ref().map(|s| s.contains(url)))
        .unwrap_or(false)
}

fn mark_failed(url: &str) {
    if let Ok(mut set) = FAILED.lock() {
        set.get_or_insert_with(HashSet::new).insert(url.to_owned());
    }
}

/// The downloaded copy of a URL, fetched now if there is none. Blocking: run it on a background thread.
pub fn fetch(thumb_dir: &Path, url: &str) -> Result<PathBuf, Failure> {
    if let Some(path) = cached(thumb_dir, url) {
        return Ok(path);
    }
    if failed(url) {
        return Err(format!("{url}: failed earlier").into());
    }
    saga_net::remote_media::download(url)
        .map_err(|error| Failure(error_text(&error)))
        .and_then(|bytes| store(thumb_dir, url, &bytes))
        .inspect_err(|err| {
            log::warn!("Could not download {url}: {err}");
            mark_failed(url);
        })
}

/// Keep the image downloaded from a URL as its copy.
pub fn store(thumb_dir: &Path, url: &str, bytes: &[u8]) -> Result<PathBuf, Failure> {
    let format = image::guess_format(bytes).map_err(|_| "not an image".to_owned())?;
    let ext = format
        .extensions_str()
        .first()
        .ok_or_else(|| "not an image".to_owned())?;
    let dir = remote_dir(thumb_dir);
    std::fs::create_dir_all(&dir)?;
    let stem = md5_hex(url.as_bytes());
    let path = dir.join(format!("{stem}.{ext}"));
    let part = dir.join(format!("{stem}.part"));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, &path)?;
    Ok(path)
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
