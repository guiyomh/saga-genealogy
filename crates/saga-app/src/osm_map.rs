//! The map of a place in the detail panel, from OpenStreetMap's tiles.
//!
//! A Saga addition (`port/notes.md`, M7): Gramps shows a place on a map only in the Geography view (gramps/plugins/view/geoplaces.py, over osm-gps-map). Saga draws a small map with a marker in the place's detail panel when the place has coordinates. The tiles come from OpenStreetMap's standard tile server and follow its tile usage policy (<https://operations.osmfoundation.org/policies/tiles/>): a User-Agent that names Saga, one download at a time, a disk cache kept 30 days (the policy asks for 7 at least) and shared by every tree, a stale tile used when the server cannot be reached, a tile that failed not asked again in the same run, and the attribution "© OpenStreetMap contributors" on the map.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use saga_calc::utils_place::{LatLon, conv_lat_lon};

/// The size of a tile, in pixels.
pub const TILE: f64 = 256.;
/// The size of the map in the panel, in pixels.
pub const WIDTH: f64 = 300.;
pub const HEIGHT: f64 = 200.;
/// The zoom levels offered: a region to a street.
pub const MIN_ZOOM: u8 = 5;
pub const MAX_ZOOM: u8 = 17;
/// The zoom first shown: a commune and its neighbours.
pub const ZOOM: u8 = 12;
/// How long a downloaded tile is used before it is asked again.
pub const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
/// The attribution the tiles require, and where it leads.
pub const ATTRIBUTION: &str = "© OpenStreetMap contributors";
pub const COPYRIGHT_URL: &str = "https://www.openstreetmap.org/copyright";

/// A tile: zoom, column and row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileId {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

/// A tile of the map, and where its top left corner falls in the map, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub id: TileId,
    pub left: f64,
    pub top: f64,
}

/// A place's coordinates as decimal degrees, from the texts Gramps keeps (any format `conv_lat_lon` reads); `None` when they do not convert.
pub fn decimal(lat: &str, long: &str) -> Option<(f64, f64)> {
    if lat.trim().is_empty() || long.trim().is_empty() {
        return None;
    }
    match conv_lat_lon(lat, long, "D.D8") {
        Ok(LatLon::Pair(Some(lat), Some(long))) => Some((lat.parse().ok()?, long.parse().ok()?)),
        _ => None,
    }
}

/// The position of a point on the world map at `zoom`, in tile units (Web Mercator, as the tiles are drawn).
pub fn world(lat: f64, long: f64, zoom: u8) -> (f64, f64) {
    let n = f64::from(1u32 << zoom);
    let lat = lat.clamp(-85.0511, 85.0511).to_radians();
    let x = (long + 180.) / 360. * n;
    let y = (1. - (lat.tan() + 1. / lat.cos()).ln() / std::f64::consts::PI) / 2. * n;
    (x, y)
}

/// The tiles of a map of `width` by `height` pixels centred on a point, each with its place in the map.
pub fn tiles(lat: f64, long: f64, zoom: u8, width: f64, height: f64) -> Vec<Placed> {
    let (x, y) = world(lat, long, zoom);
    tiles_around(x * TILE, y * TILE, zoom, width, height)
}

/// The tiles of a map of `width` by `height` pixels centred on a point of the world map at `zoom`, given in pixels.
pub fn tiles_around(
    centre_x: f64,
    centre_y: f64,
    zoom: u8,
    width: f64,
    height: f64,
) -> Vec<Placed> {
    let n = 1i64 << zoom;
    let left = centre_x - width / 2.;
    let top = centre_y - height / 2.;
    let first_x = (left / TILE).floor() as i64;
    let last_x = ((left + width) / TILE).ceil() as i64 - 1;
    let first_y = ((top / TILE).floor() as i64).max(0);
    let last_y = (((top + height) / TILE).ceil() as i64 - 1).min(n - 1);
    let mut placed = Vec::new();
    for ty in first_y..=last_y {
        for tx in first_x..=last_x {
            placed.push(Placed {
                id: TileId {
                    z: zoom,
                    x: tx.rem_euclid(n) as u32,
                    y: ty as u32,
                },
                left: tx as f64 * TILE - left,
                top: ty as f64 * TILE - top,
            });
        }
    }
    placed
}

/// The place on openstreetmap.org, with a marker.
pub fn osm_url(lat: f64, long: f64, zoom: u8) -> String {
    format!(
        "https://www.openstreetmap.org/?mlat={lat:.5}&mlon={long:.5}#map={zoom}/{lat:.5}/{long:.5}"
    )
}

/// The URL of a tile on OpenStreetMap's standard tile server.
pub fn tile_url(id: TileId) -> String {
    format!(
        "https://tile.openstreetmap.org/{}/{}/{}.png",
        id.z, id.x, id.y
    )
}

/// The cache of the tiles, under Saga's user cache directory: `<USER_CACHE>/osm-tiles`.
pub fn default_cache() -> PathBuf {
    PathBuf::from(&saga_calc::config::user_dirs().user_cache).join("osm-tiles")
}

/// Where a tile is kept in a cache.
pub fn tile_path(cache: &Path, id: TileId) -> PathBuf {
    cache
        .join(id.z.to_string())
        .join(id.x.to_string())
        .join(format!("{}.png", id.y))
}

/// The tile kept in the cache and still fresh, if any.
pub fn fresh(cache: &Path, id: TileId) -> Option<PathBuf> {
    let path = tile_path(cache, id);
    let age = std::fs::metadata(&path)
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .ok()?;
    (age < MAX_AGE).then_some(path)
}

/// Whether tiles may be downloaded at all: the tests turn it off, so that no test reaches the tile server (`set_downloads`).
static DOWNLOADS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Allow or forbid every tile download of this run.
pub fn set_downloads(allowed: bool) {
    DOWNLOADS.store(allowed, std::sync::atomic::Ordering::Relaxed);
}

/// The tiles whose download failed in this run.
static FAILED: Mutex<Option<HashSet<TileId>>> = Mutex::new(None);

/// A tile, from the cache when it is fresh, else downloaded; a stale copy when the download fails. Blocking: run it on a background thread.
pub fn fetch(cache: &Path, id: TileId) -> Option<PathBuf> {
    fetch_with(cache, id, true)
}

/// `fetch`, or, with `download` false, only the cache, fresh or stale (tests, offline work).
pub fn fetch_with(cache: &Path, id: TileId, download: bool) -> Option<PathBuf> {
    if let Some(path) = fresh(cache, id) {
        return Some(path);
    }
    let path = tile_path(cache, id);
    if !download || !DOWNLOADS.load(std::sync::atomic::Ordering::Relaxed) {
        return path.is_file().then_some(path);
    }
    let failed = FAILED
        .lock()
        .ok()
        .is_some_and(|set| set.as_ref().is_some_and(|s| s.contains(&id)));
    if !failed {
        match get(&path, id) {
            Ok(()) => return Some(path),
            Err(err) => {
                log::warn!("Could not download the map tile {}: {err}", tile_url(id));
                if let Ok(mut set) = FAILED.lock() {
                    set.get_or_insert_with(HashSet::new).insert(id);
                }
            }
        }
    }
    path.is_file().then_some(path)
}

fn get(path: &Path, id: TileId) -> Result<(), String> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let agent = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent(concat!(
            "Saga/",
            env!("CARGO_PKG_VERSION"),
            " (genealogy software; place map)"
        ))
        .build()
        .new_agent();
    let mut response = agent.get(&tile_url(id)).call().map_err(|e| e.to_string())?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(1_000_000)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    if image::guess_format(&bytes).ok() != Some(image::ImageFormat::Png) {
        return Err("not a PNG".to_owned());
    }
    let dir = path.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let part = path.with_extension("part");
    std::fs::write(&part, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&part, path).map_err(|e| e.to_string())
}
