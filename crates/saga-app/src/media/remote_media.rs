//! The images of media whose path is an http(s) URL.
//!
//! A Saga addition (`port/notes.md`, M7): Gramps draws the `gramps-url.png` icon for such a media (`get_thumbnail_path` of gramps/gen/utils/thumbnails.py) and never fetches it. Saga downloads the image once (`saga_net::remote_media`), on the thumbnail thread, into `remote/` under its thumbnail cache, named after the MD5 of the URL with the extension of the format found in the bytes; the thumbnails and previews are then made from that copy. A URL whose download fails is not tried again until Saga restarts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use saga_calc::tool::recordimage::ImageError;
use saga_calc::tool::recordimagebatch::only_on_request;
use saga_db::file::md5_hex;

use crate::failure::Failure;
use crate::i18n::tr;

pub use saga_calc::remotemedia::{cached, is_remote, remote_dir};
pub use saga_usecases::media::wants_image;

/// Why the image of a URL did not come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreceived {
    /// The site answered that it does not give it.
    pub refused: bool,
    pub reason: String,
}

impl Unreceived {
    pub(crate) fn of(error: &ImageError) -> Self {
        Unreceived {
            refused: matches!(error, ImageError::Refused(_)),
            reason: error_text(error),
        }
    }
}

/// The URLs whose download failed in this run.
static FAILED: Mutex<Option<HashMap<String, Unreceived>>> = Mutex::new(None);

/// Whether the download of a URL failed earlier in this run.
pub fn failed(url: &str) -> bool {
    failure(url).is_some()
}

/// Why the download of a URL failed earlier in this run.
pub fn failure(url: &str) -> Option<Unreceived> {
    FAILED.lock().ok()?.as_ref()?.get(url).cloned()
}

/// Remember how the last download of a URL ended.
pub(crate) fn remember(url: &str, failure: Option<Unreceived>) {
    if let Ok(mut failed) = FAILED.lock() {
        let failed = failed.get_or_insert_with(HashMap::new);
        match failure {
            Some(failure) => failed.insert(url.to_owned(), failure),
            None => failed.remove(url),
        };
    }
}

/// Remember that the thumbnail thread did not get a URL, unless a click asked for it meanwhile: the answer to the click stays.
fn remember_unasked(url: &str, failure: Unreceived) {
    if let Ok(mut failed) = FAILED.lock() {
        let failed = failed.get_or_insert_with(HashMap::new);
        failed.entry(url.to_owned()).or_insert(failure);
    }
}

/// The downloaded copy of a URL, fetched now if there is none, to draw a preview: a site asked only when the user asks ([`only_on_request`]) is left alone. Blocking: run it on a background thread.
pub fn fetch(thumb_dir: &Path, url: &str) -> Result<PathBuf, Failure> {
    if let Some(path) = cached(thumb_dir, url) {
        return Ok(path);
    }
    if only_on_request(url) {
        return Err(format!("{url}: waits for a click").into());
    }
    if failed(url) {
        return Err(format!("{url}: failed earlier").into());
    }
    let answer = saga_net::remote_media::download(url);
    let failure = answer.as_ref().err().map(Unreceived::of);
    let result = answer
        .map_err(|error| Failure(error_text(&error)))
        .and_then(|bytes| store(thumb_dir, url, &bytes));
    if let Err(Failure(reason)) = &result {
        log::warn!("Could not download {url}: {reason}");
        let unread = Unreceived {
            refused: false,
            reason: reason.clone(),
        };
        remember_unasked(url, failure.unwrap_or(unread));
    }
    result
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

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    /// The thumbnail thread can wait for a site longer than the click that asked for the same image: what the click was told is kept.
    #[test]
    fn a_late_thumbnail_keeps_the_answer_to_a_click() {
        let site = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/late.jpg", site.local_addr().unwrap());
        let refused = Unreceived::of(&ImageError::Refused(403));
        let (asked, answer) = (url.clone(), refused.clone());
        let click = std::thread::spawn(move || {
            let (connection, _) = site.accept().unwrap();
            remember(&asked, Some(answer));
            drop(connection);
        });
        let nowhere = std::env::temp_dir().join("saga-late-thumbnail");
        assert!(fetch(&nowhere, &url).is_err());
        click.join().unwrap();
        assert_eq!(failure(&url), Some(refused));
    }
}
