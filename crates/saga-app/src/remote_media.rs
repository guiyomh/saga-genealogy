//! The images of media whose path is an http(s) URL.
//!
//! A Saga addition (`port/notes.md`, M7): Gramps draws the `gramps-url.png` icon for such a media (`get_thumbnail_path` of gramps/gen/utils/thumbnails.py) and never fetches it. Saga downloads the image once, on the thumbnail thread, into `remote/` under its thumbnail cache, named after the MD5 of the URL with the extension of the format found in the bytes; the thumbnails and previews are then made from that copy. A URL whose download fails is not tried again until Saga restarts.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use saga_db::file::md5_hex;

/// The largest image downloaded, in bytes.
pub const MAX_BYTES: u64 = 20_000_000;

/// The URLs whose download failed in this run.
static FAILED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Whether a media path is an http(s) URL.
pub fn is_remote(path: &str) -> bool {
    path.starts_with("http://") || path.starts_with("https://")
}

/// Whether to fetch a media's image: a URL whose MIME type is an image, Gramps' `REMOTE_MIME`, or "unknown" (as GeneWeb and some GEDCOM imports leave it).
pub fn wants_image(path: &str, mime: &str) -> bool {
    is_remote(path)
        && (mime.starts_with("image/") || mime == saga_xml::mime::REMOTE_MIME || mime == "unknown")
}

/// The folder of the downloaded copies, under the thumbnail cache.
pub fn remote_dir(thumb_dir: &Path) -> PathBuf {
    thumb_dir.join("remote")
}

/// The downloaded copy of a URL, if there is one.
pub fn cached(thumb_dir: &Path, url: &str) -> Option<PathBuf> {
    let dir = remote_dir(thumb_dir);
    let stem = md5_hex(url.as_bytes());
    image::ImageFormat::all()
        .filter(|f| f.reading_enabled())
        .filter_map(|f| f.extensions_str().first().copied())
        .map(|ext| dir.join(format!("{stem}.{ext}")))
        .find(|p| p.is_file())
}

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
pub fn fetch(thumb_dir: &Path, url: &str) -> Result<PathBuf, String> {
    if let Some(path) = cached(thumb_dir, url) {
        return Ok(path);
    }
    if failed(url) {
        return Err(format!("{url}: failed earlier"));
    }
    download(thumb_dir, url).inspect_err(|err| {
        log::warn!("Could not download {url}: {err}");
        mark_failed(url);
    })
}

fn download(thumb_dir: &Path, url: &str) -> Result<PathBuf, String> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let agent = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(concat!("Saga/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent();
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    let format = image::guess_format(&bytes).map_err(|_| "not an image".to_owned())?;
    let ext = format
        .extensions_str()
        .first()
        .ok_or_else(|| "not an image".to_owned())?;
    let dir = remote_dir(thumb_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stem = md5_hex(url.as_bytes());
    let path = dir.join(format!("{stem}.{ext}"));
    let part = dir.join(format!("{stem}.part"));
    std::fs::write(&part, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
    Ok(path)
}
