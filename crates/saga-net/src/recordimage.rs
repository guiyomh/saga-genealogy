//! Fetching the image of a record: a Saga addition, Gramps has no such feature (`port/plans/record-image.md`, `port/notes.md`, M7).
//!
//! [`saga_calc::tool::recordimage`] reads the link and the manifest; [`fetch`] makes the two requests, one record at a time: no register is ever fetched whole.

use saga_calc::tool::recordimage::{
    ImageError, ImageRequest, RecordImage, is_image, read_manifest,
};

use crate::http;

/// The largest manifest read, in bytes.
pub const MAX_MANIFEST: u64 = 20_000_000;
/// The largest image read, in bytes.
pub const MAX_IMAGE: u64 = 60_000_000;

/// Fetch the image of the record a link shows: its register's manifest, then the image. Blocking: run it on a background thread.
pub fn fetch(request: &ImageRequest) -> Result<RecordImage, ImageError> {
    let agent = http::config(
        15,
        120,
        concat!("Saga/", env!("CARGO_PKG_VERSION"), " (genealogy software)"),
    )
    .build()
    .new_agent();
    let manifest =
        http::get(&agent, &request.manifest, MAX_MANIFEST).map_err(ImageError::Network)?;
    let image = read_manifest(&manifest, request)?;
    let bytes = http::get(&agent, &image.url, MAX_IMAGE).map_err(ImageError::Network)?;
    if !is_image(&bytes) {
        return Err(ImageError::NoImage);
    }
    Ok(RecordImage {
        bytes,
        file_name: image.file_name,
    })
}
