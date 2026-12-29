//! The image of a record: a Saga addition, Gramps has no such feature (`port/plans/record-image.md`, `port/notes.md`, M7).
//!
//! A citation whose link is an ARK permalink of an archive that publishes its registers as IIIF manifests (the IIIF Presentation API, versions 2 and 3) can fetch the image of its record: the manifest of the register is `<permalink up to ark:/NAAN/id>/manifest`; its canvas is the one the link names (the `id` parameter of the Ligeo viewers' links), else the canvas of the link's view; its image is the full image of the canvas' IIIF Image API service (`full/full/0/default.jpg`, `full/max/0/default.jpg` in version 3), else the canvas' image itself. One record per request: no register is ever fetched whole.
//!
//! An archive without manifests, whose permalinks name the image itself, has a line in [`DIRECT_IMAGES`]: the address of the image comes from the link alone. So does it for the archives on Arkothèque ([`ARKOTHEQUE`]), whose viewer writes in the link the view it shows.
//!
//! [`image_request`] reads a link without the network; [`read_manifest`] and [`canvas_image`] read a manifest; `saga_net::recordimage::fetch` makes the requests.

use serde_json::Value;

use super::normalizesources::{RegisterKind, number, parse_link, query_value, site_of};

/// The archives whose permalinks (`ark:/NAAN/id/uuid`) name the image itself: the key of the site ([`super::normalizesources::SITES`]), and the address of its images, `{uuid}` being the identifier the link names.
const DIRECT_IMAGES: &[(&str, &str)] = &[(
    "ad59",
    "https://archivesdepartementales.lenord.fr/images/{uuid}.jpg",
)];

/// The archives whose viewer is Arkothèque's, by the key of their site: the address of the page the viewer is opened from tells which image it shows ([`arkotheque_image`]).
const ARKOTHEQUE: &[&str] = &["ad44"];

/// What fetching a record's image asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageRequest {
    /// The register's manifest, then the image it names.
    Manifest(ManifestRequest),
    /// The image, whose address the link gives.
    Direct(ImageAddress),
}

/// The register's manifest, and which canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestRequest {
    pub manifest: String,
    /// The canvas the link names.
    pub canvas: Option<String>,
    /// The view the link shows, counted from 1.
    pub view: Option<u64>,
}

/// Where to fetch an image, and the file name to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAddress {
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
    /// The site refuses the request, with this HTTP status.
    Refused(u16),
    /// The site asks to slow down, or is unavailable for a moment; for this many seconds, if it says so.
    SlowDown(Option<u64>),
    /// The request failed.
    Network(String),
}

/// What to fetch for a link: the image an Arkothèque viewer shows, or, for an ARK permalink, its image for an archive of [`DIRECT_IMAGES`], else its manifest and canvas. `None` for another link, and for a permalink of such an archive that names no image.
pub fn image_request(url: &str) -> Option<ImageRequest> {
    if let Some(image) = arkotheque_image(url) {
        return Some(ImageRequest::Direct(image));
    }
    let link = parse_link(url)?;
    // Only of the archives known to answer it.
    if link.kind != RegisterKind::Ark || site_of(url).is_none() {
        return None;
    }
    let base = url.split(['?', '#']).next().unwrap_or(url);
    let at = base.find("ark:/")?;
    let id = link.register.strip_prefix("ark:/")?;
    let end = at + "ark:/".len() + id.len();
    if base.get(at + "ark:/".len()..end) != Some(id) {
        return None;
    }
    if let Some((_, address)) = DIRECT_IMAGES.iter().find(|(key, _)| *key == link.site.key) {
        let uuid = base[end..].split('/').nth(1).filter(|s| is_uuid(s))?;
        let url = address.replace("{uuid}", uuid);
        return Some(ImageRequest::Direct(ImageAddress {
            file_name: file_name(&url),
            url,
        }));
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
    Some(ImageRequest::Manifest(ManifestRequest {
        manifest: format!("{}/manifest", &base[..end]),
        canvas,
        view: link.view,
    }))
}

/// The image an Arkothèque viewer shows, at the address its "Save" link gives: `/_recherche-images/download/<record>/image/<images>/<n>`.
///
/// The link is `<page>?detail=<record>#visionneuse-manual|<path>|<group>|<n>`, its `|` encoded or not, where the path ends in `/image/<images>`, then maybe the view the viewer was opened at; `n`, counted from 0, is the view it shows now. Only the first group (0) is read: the path names the images of no other.
fn arkotheque_image(url: &str) -> Option<ImageAddress> {
    let site = site_of(url).filter(|site| ARKOTHEQUE.contains(&site.key))?;
    let (page, fragment) = url.split_once('#')?;
    let (_, query) = page.split_once('?')?;
    let record = number(query_value(query, "detail")?)?;
    let fragment = percent_decode(fragment);
    let parts: Vec<&str> = fragment.split('|').collect();
    let ["visionneuse-manual", path, "0", shown] = parts.as_slice() else {
        return None;
    };
    let (_, images) = path
        .strip_prefix("/_recherche-api/visionneuse-infos/")?
        .split_once("/image/")?;
    let images = number(images.split('/').next()?)?;
    let shown = number(shown)?;
    Some(ImageAddress {
        url: format!(
            "{}_recherche-images/download/{record}/image/{images}/{shown}",
            site.home
        ),
        file_name: format!("{images}_{:04}.jpg", shown.checked_add(1)?),
    })
}

/// Whether the text is a UUID: 8, 4, 4, 4 and 12 hexadecimal digits.
fn is_uuid(text: &str) -> bool {
    text.split('-').map(str::len).eq([8, 4, 4, 4, 12])
        && text.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit())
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
) -> Option<ImageAddress> {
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
        return Some(ImageAddress {
            url: format!("{base}/full/{size}/0/default.jpg"),
            file_name: name,
        });
    }
    let url = id_of(resource)?;
    let mut name = file_name(url);
    if name.is_empty() {
        name = "image.jpg".to_owned();
    }
    Some(ImageAddress {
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

/// The image to fetch for a request, from the bytes of its register's manifest.
pub fn read_manifest(
    manifest: &[u8],
    request: &ManifestRequest,
) -> Result<ImageAddress, ImageError> {
    let manifest: Value = serde_json::from_slice(manifest).map_err(|_| ImageError::NotIiif)?;
    if canvases(&manifest).is_empty() {
        return Err(ImageError::NotIiif);
    }
    canvas_image(&manifest, request.canvas.as_deref(), request.view).ok_or(ImageError::NoImage)
}
