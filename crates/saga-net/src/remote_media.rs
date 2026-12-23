//! The download of the image of a media whose path is an http(s) URL: a Saga addition (`port/notes.md`, M7).
//!
//! Which media are fetched, the copy kept and the URLs not tried again are the caller's, `saga_app::remote_media`.

use crate::http;

/// The largest image downloaded, in bytes.
pub const MAX_BYTES: u64 = 20_000_000;

/// Download what `url` gives. Blocking: run it on a background thread.
pub fn download(url: &str) -> Result<Vec<u8>, String> {
    let agent = http::config(15, 60, concat!("Saga/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent();
    http::get(&agent, url, MAX_BYTES)
}
