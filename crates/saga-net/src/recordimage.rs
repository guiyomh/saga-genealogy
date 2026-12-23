//! Fetching the image of a record: a Saga addition, Gramps has no such feature (`port/plans/record-image.md`, `port/notes.md`, M7).
//!
//! [`saga_calc::tool::recordimage`] reads the link and the manifest; [`fetch`] makes the requests, the manifest if there is one, then the image, one record at a time: no register is ever fetched whole.

use saga_calc::tool::recordimage::{
    ImageAddress, ImageError, ImageRequest, RecordImage, is_image, read_manifest,
};

use crate::http;

/// The largest manifest read, in bytes.
pub const MAX_MANIFEST: u64 = 20_000_000;
/// The largest image read, in bytes.
pub const MAX_IMAGE: u64 = 60_000_000;

/// Fetch the image of the record a link shows: its register's manifest, if that is what names the image, then the image. Blocking: run it on a background thread.
pub fn fetch(request: &ImageRequest) -> Result<RecordImage, ImageError> {
    let address = match request {
        ImageRequest::Manifest(request) => read_manifest(&manifest(&request.manifest)?, request)?,
        ImageRequest::Direct(address) => address.clone(),
    };
    image(&address)
}

/// Fetch a register's manifest, one request. Blocking.
pub fn manifest(url: &str) -> Result<Vec<u8>, ImageError> {
    get(url, MAX_MANIFEST)
}

/// Fetch an image, one request. Blocking.
pub fn image(address: &ImageAddress) -> Result<RecordImage, ImageError> {
    let bytes = get(&address.url, MAX_IMAGE)?;
    if !is_image(&bytes) {
        return Err(ImageError::NoImage);
    }
    Ok(RecordImage {
        bytes,
        file_name: address.file_name.clone(),
    })
}

/// The body at `url`, telling a refusal (401, 403) and a request to slow down (429, 503, with the seconds of `Retry-After`) from the other failures.
fn get(url: &str, limit: u64) -> Result<Vec<u8>, ImageError> {
    let network = |e: ureq::Error| ImageError::Network(e.to_string());
    let agent = http::config(
        15,
        120,
        concat!("Saga/", env!("CARGO_PKG_VERSION"), " (genealogy software)"),
    )
    .http_status_as_error(false)
    .build()
    .new_agent();
    let mut response = agent.get(url).call().map_err(network)?;
    match response.status().as_u16() {
        status @ (401 | 403) => return Err(ImageError::Refused(status)),
        429 | 503 => {
            let after = response.headers().get("retry-after");
            return Err(ImageError::SlowDown(
                after.and_then(|v| v.to_str().ok()?.trim().parse().ok()),
            ));
        }
        status @ 400.. => return Err(ImageError::Network(format!("http status: {status}"))),
        _ => {}
    }
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(network)
}
