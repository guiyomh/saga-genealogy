//! The tiles of OpenStreetMap's standard tile server, for the maps of places: a Saga addition (`port/notes.md`, M7).
//!
//! The User-Agent names Saga, as the tile usage policy asks (<https://operations.osmfoundation.org/policies/tiles/>). The rest of the policy (the cache, one download at a time, a failed tile not asked again) is kept by the caller, `saga_app::places::osm_map`.

use crate::http::{self, HttpError};

/// The largest tile downloaded, in bytes.
const MAX_BYTES: u64 = 1_000_000;

/// The URL of a tile: zoom, column and row.
pub fn tile_url(z: u8, x: u32, y: u32) -> String {
    format!("https://tile.openstreetmap.org/{z}/{x}/{y}.png")
}

/// Download a tile. Blocking: run it on a background thread.
pub fn download(z: u8, x: u32, y: u32) -> Result<Vec<u8>, HttpError> {
    let agent = http::config(
        10,
        30,
        concat!(
            "Saga/",
            env!("CARGO_PKG_VERSION"),
            " (genealogy software; place map)"
        ),
    )
    .build()
    .new_agent();
    http::get(&agent, &tile_url(z, x, y), MAX_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_is_asked_by_zoom_column_and_row() {
        assert_eq!(
            tile_url(12, 2074, 1409),
            "https://tile.openstreetmap.org/12/2074/1409.png"
        );
    }
}
