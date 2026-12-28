//! The geometry of a map made of square tiles (Web Mercator), shared by the maps of the application (`saga_app::places::osm_map`, `saga_app::places::place_map`) and those of the books (`saga_reports::themed`).
//!
//! A Saga addition (`port/notes.md`, M7): Gramps draws its maps with osm-gps-map.

use crate::utils_place::{LatLon, conv_lat_lon};

/// The size of a tile, in pixels.
pub const TILE: f64 = 256.;
/// The smallest zoom offered: a region.
pub const MIN_ZOOM: u8 = 5;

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

/// The zoom and centre, in pixels of the world map at that zoom, that show every point in `width` by `height` pixels, with a margin; the zoom from `MIN_ZOOM - 3` (a continent) to 14 (a town).
pub fn fit(points: &[(f64, f64)], width: f64, height: f64) -> (u8, f64, f64) {
    fit_within(points, width, height, 14)
}

/// `fit`, at most at `max_zoom`.
pub fn fit_within(points: &[(f64, f64)], width: f64, height: f64, max_zoom: u8) -> (u8, f64, f64) {
    let margin = 48.;
    let min_zoom = MIN_ZOOM.saturating_sub(3);
    let max_zoom = max_zoom.max(min_zoom);
    if points.is_empty() {
        let (x, y) = world(46.6, 2.4, 5);
        return (5, x * TILE, y * TILE);
    }
    let mut zoom = max_zoom;
    loop {
        let projected: Vec<(f64, f64)> = points
            .iter()
            .map(|&(lat, long)| world(lat, long, zoom))
            .collect();
        let min_x = projected.iter().map(|p| p.0).fold(f64::INFINITY, f64::min) * TILE;
        let max_x = projected
            .iter()
            .map(|p| p.0)
            .fold(f64::NEG_INFINITY, f64::max)
            * TILE;
        let min_y = projected.iter().map(|p| p.1).fold(f64::INFINITY, f64::min) * TILE;
        let max_y = projected
            .iter()
            .map(|p| p.1)
            .fold(f64::NEG_INFINITY, f64::max)
            * TILE;
        let fits = max_x - min_x <= (width - 2. * margin).max(1.)
            && max_y - min_y <= (height - 2. * margin).max(1.);
        if fits || zoom == min_zoom {
            return (zoom, (min_x + max_x) / 2., (min_y + max_y) / 2.);
        }
        zoom -= 1;
    }
}
