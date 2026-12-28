//! The download of the image of a media whose path is an http(s) URL: a Saga addition (`port/notes.md`, M7).
//!
//! Which media are fetched, the copy kept and the URLs not tried again are the caller's, `saga_app::media::remote_media`.

use saga_calc::tool::recordimage::ImageError;

use crate::http;

/// The largest image downloaded, in bytes.
pub const MAX_BYTES: u64 = 20_000_000;

/// Download what `url` gives. Blocking: run it on a background thread.
pub fn download(url: &str) -> Result<Vec<u8>, ImageError> {
    let agent = http::config(15, 60, concat!("Saga/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent();
    http::get_image(&agent, url, MAX_BYTES)
}
