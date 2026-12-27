//! The map of a place in the detail panel, from OpenStreetMap's tiles.
//!
//! A Saga addition (`port/notes.md`, M7): Gramps shows a place on a map only in the Geography view (gramps/plugins/view/geoplaces.py, over osm-gps-map). Saga draws a small map with a marker in the place's detail panel when the place has coordinates. The tiles come from OpenStreetMap's standard tile server (`saga_net::osm_tiles`) and follow its tile usage policy (<https://operations.osmfoundation.org/policies/tiles/>): a User-Agent that names Saga, one download at a time, a disk cache kept 30 days (the policy asks for 7 at least) and shared by every tree, a stale tile used when the server cannot be reached, a tile that failed not asked again in the same run, and the attribution "© OpenStreetMap contributors" on the map.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

pub use saga_calc::tilemap::{MIN_ZOOM, Placed, TILE, TileId, decimal, tiles, tiles_around, world};

/// The size of the map in the panel, in pixels.
pub const WIDTH: f64 = 300.;
pub const HEIGHT: f64 = 200.;
/// The zoom levels offered go from a region (`MIN_ZOOM`) to a street.
pub const MAX_ZOOM: u8 = 17;
/// The zoom first shown: a commune and its neighbours.
pub const ZOOM: u8 = 12;
/// How long a downloaded tile is used before it is asked again.
pub const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
/// The attribution the tiles require, and where it leads.
pub const ATTRIBUTION: &str = "© OpenStreetMap contributors";
pub const COPYRIGHT_URL: &str = "https://www.openstreetmap.org/copyright";

/// The place on openstreetmap.org, with a marker.
pub fn osm_url(lat: f64, long: f64, zoom: u8) -> String {
    format!(
        "https://www.openstreetmap.org/?mlat={lat:.5}&mlon={long:.5}#map={zoom}/{lat:.5}/{long:.5}"
    )
}

/// The URL of a tile on OpenStreetMap's standard tile server.
pub fn tile_url(id: TileId) -> String {
    saga_net::osm_tiles::tile_url(id.z, id.x, id.y)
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
    let bytes = saga_net::osm_tiles::download(id.z, id.x, id.y).map_err(|e| e.to_string())?;
    if image::guess_format(&bytes).ok() != Some(image::ImageFormat::Png) {
        return Err("not a PNG".to_owned());
    }
    let dir = path.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let part = path.with_extension("part");
    std::fs::write(&part, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&part, path).map_err(|e| e.to_string())
}
