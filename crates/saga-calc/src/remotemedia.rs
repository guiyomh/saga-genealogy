//! The downloaded copies of the media whose path is an http(s) URL: a Saga addition (`port/notes.md`, M7).
//!
//! The copies are made by `saga_app::media::remote_media`, under the thumbnail cache; the screens and the reports read them here.

use std::path::{Path, PathBuf};

use saga_db::file::md5_hex;

/// The extensions of the copies: one per image format Saga reads.
const EXTENSIONS: [&str; 6] = ["jpg", "png", "gif", "webp", "tiff", "bmp"];

/// Whether a media path is an http(s) URL.
pub fn is_remote(path: &str) -> bool {
    path.starts_with("http://") || path.starts_with("https://")
}

/// The folder of the downloaded copies, under the thumbnail cache.
pub fn remote_dir(thumb_dir: &Path) -> PathBuf {
    thumb_dir.join("remote")
}

/// The downloaded copy of a URL, if there is one: named after the MD5 of the URL.
pub fn cached(thumb_dir: &Path, url: &str) -> Option<PathBuf> {
    let dir = remote_dir(thumb_dir);
    let stem = md5_hex(url.as_bytes());
    EXTENSIONS
        .iter()
        .map(|ext| dir.join(format!("{stem}.{ext}")))
        .find(|p| p.is_file())
}
