//! The image of a record: a Saga addition, Gramps has no such feature (`port/plans/record-image.md`, `port/notes.md`, M7).
//!
//! A citation whose link is an ARK permalink of an archive that publishes its registers as IIIF manifests (the IIIF Presentation API, versions 2 and 3) can fetch the image of its record: the manifest of the register is `<permalink up to ark:/NAAN/id>/manifest`; its canvas is the one the link names (the `id` parameter of the Ligeo viewers' links), else the canvas of the link's view; its image is the full image of the canvas' IIIF Image API service (`full/full/0/default.jpg`, `full/max/0/default.jpg` in version 3), else the canvas' image itself. One record per request: no register is ever fetched whole.
//!
//! [`image_request`] reads a link without the network; [`canvas_image`] reads a manifest; [`fetch`] does both requests.

use std::time::Duration;

use serde_json::Value;

use super::normalizesources::{RegisterKind, parse_link};

/// The largest manifest read, in bytes.
pub const MAX_MANIFEST: u64 = 20_000_000;
/// The largest image read, in bytes.
pub const MAX_IMAGE: u64 = 60_000_000;

/// What fetching a record's image asks: the register's manifest, and which canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRequest {
    pub manifest: String,
    /// The canvas the link names.
    pub canvas: Option<String>,
    /// The view the link shows, counted from 1.
    pub view: Option<u64>,
}

/// An image found in a manifest: where to fetch it, and the file name to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasImage {
    pub url: String,
    pub file_name: String,
}

/// A record's image, fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordImage {
    pub bytes: Vec<u8>,
    pub file_name: String,
}

/// Why a record's image could not be fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageError {
    /// The site publishes no IIIF manifest for the register.
    NotIiif,
    /// The manifest has no image for the record.
    NoImage,
    /// The request failed.
    Network(String),
}

/// The manifest and canvas of an ARK permalink, or `None` for another link.
pub fn image_request(url: &str) -> Option<ImageRequest> {
    let link = parse_link(url)?;
    if link.kind != RegisterKind::Ark {
        return None;
    }
    let base = url.split(['?', '#']).next().unwrap_or(url);
    let at = base.find("ark:/")?;
    let id = link.register.strip_prefix("ark:/")?;
    let end = at + "ark:/".len() + id.len();
    if base.get(at + "ark:/".len()..end) != Some(id) {
        return None;
    }
    let canvas = url
        .split_once('?')
        .map(|(_, query)| query.split('#').next().unwrap_or(query))
        .and_then(|query| {
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find(|(k, _)| *k == "id")
                .map(|(_, v)| percent_decode(v))
        })
        .filter(|c| c.contains("/canvas/"));
    Some(ImageRequest {
        manifest: format!("{}/manifest", &base[..end]),
        canvas,
        view: link.view,
    })
}

/// `%xx` decoded.
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1), bytes.get(i + 2)) {
            (b'%', Some(&h), Some(&l)) if hex(h).is_some() && hex(l).is_some() => {
                out.push((hex(h).unwrap_or(0) * 16 + hex(l).unwrap_or(0)) as u8);
                i += 3;
            }
            (byte, ..) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The `@id` (version 2) or `id` (version 3) of a JSON-LD object.
fn id_of(value: &Value) -> Option<&str> {
    value
        .get("@id")
        .or_else(|| value.get("id"))
        .and_then(Value::as_str)
}

/// The canvases of a manifest: `sequences[0].canvases` (version 2) or `items` (version 3).
fn canvases(manifest: &Value) -> Vec<&Value> {
    let v2 = manifest
        .get("sequences")
        .and_then(|s| s.get(0))
        .and_then(|s| s.get("canvases"))
        .and_then(Value::as_array);
    let v3 = manifest.get("items").and_then(Value::as_array);
    v2.or(v3).map(|a| a.iter().collect()).unwrap_or_default()
}

/// The image resource of a canvas: `images[0].resource` (version 2) or `items[0].items[0].body` (version 3).
fn resource(canvas: &Value) -> Option<&Value> {
    let v2 = canvas
        .get("images")
        .and_then(|i| i.get(0))
        .and_then(|a| a.get("resource"));
    let v3 = || {
        canvas
            .get("items")
            .and_then(|i| i.get(0))
            .and_then(|page| page.get("items"))
            .and_then(|i| i.get(0))
            .and_then(|a| a.get("body"))
    };
    v2.or_else(v3)
}

/// The last segment of a URL's path, without its query.
fn file_name(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// The image of the canvas `canvas`, else of the view `view` (the canvas whose id ends in `/<view>`, else the view-th canvas).
pub fn canvas_image(
    manifest: &Value,
    canvas: Option<&str>,
    view: Option<u64>,
) -> Option<CanvasImage> {
    let all = canvases(manifest);
    let by_id = canvas.and_then(|c| all.iter().find(|v| id_of(v) == Some(c)));
    let by_view = || {
        let view = view?;
        let suffix = format!("/{view}");
        all.iter()
            .find(|c| id_of(c).is_some_and(|id| id.ends_with(&suffix)))
            .or_else(|| all.get(usize::try_from(view).ok()?.checked_sub(1)?))
    };
    let found = by_id.or_else(by_view)?;
    let resource = resource(found)?;
    let service = resource.get("service").map(|s| match s {
        Value::Array(list) => list.first().unwrap_or(s),
        _ => s,
    });
    if let Some(service) = service
        && let Some(base) = id_of(service)
    {
        let v3 = service
            .get("type")
            .and_then(Value::as_str)
            .is_some_and(|t| t == "ImageService3")
            || service
                .get("@context")
                .and_then(Value::as_str)
                .is_some_and(|c| c.contains("/image/3/"));
        let size = if v3 { "max" } else { "full" };
        let base = base.trim_end_matches('/');
        let mut name = file_name(base);
        if !name.contains('.') {
            name.push_str(".jpg");
        }
        return Some(CanvasImage {
            url: format!("{base}/full/{size}/0/default.jpg"),
            file_name: name,
        });
    }
    let url = id_of(resource)?;
    let mut name = file_name(url);
    if name.is_empty() {
        name = "image.jpg".to_owned();
    }
    Some(CanvasImage {
        url: url.to_owned(),
        file_name: name,
    })
}

/// Whether the bytes are a JPEG, PNG, TIFF or JPEG 2000 image.
pub fn is_image(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"\x89PNG")
        || bytes.starts_with(b"II*\0")
        || bytes.starts_with(b"MM\0*")
        || bytes.starts_with(&[0, 0, 0, 0x0C, b'j', b'P'])
}

fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(120)))
        .user_agent(concat!(
            "Saga/",
            env!("CARGO_PKG_VERSION"),
            " (genealogy software)"
        ))
        .build()
        .new_agent()
}

fn get(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, ImageError> {
    let mut response = agent
        .get(url)
        .call()
        .map_err(|e| ImageError::Network(e.to_string()))?;
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| ImageError::Network(e.to_string()))
}

/// Fetch the image of the record a link shows: its register's manifest, then the image. Blocking: run it on a background thread.
pub fn fetch(request: &ImageRequest) -> Result<RecordImage, ImageError> {
    let agent = agent();
    let manifest = get(&agent, &request.manifest, MAX_MANIFEST)?;
    let manifest: Value = serde_json::from_slice(&manifest).map_err(|_| ImageError::NotIiif)?;
    if canvases(&manifest).is_empty() {
        return Err(ImageError::NotIiif);
    }
    let image = canvas_image(&manifest, request.canvas.as_deref(), request.view)
        .ok_or(ImageError::NoImage)?;
    let bytes = get(&agent, &image.url, MAX_IMAGE)?;
    if !is_image(&bytes) {
        return Err(ImageError::NoImage);
    }
    Ok(RecordImage {
        bytes,
        file_name: image.file_name,
    })
}
