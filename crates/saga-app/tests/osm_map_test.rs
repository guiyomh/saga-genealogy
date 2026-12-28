//! The map of a place in the detail panel (`saga_app::places::osm_map`): coordinates, tiles and their cache.

use saga_app::places::osm_map::{
    self, HEIGHT, MAX_AGE, TILE, TileId, WIDTH, decimal, fresh, osm_url, tile_path, tiles, world,
};

/// The texts Gramps keeps, in its formats, give decimal degrees; what does not convert gives no map.
#[test]
fn coordinates_in_gramps_formats_give_decimal_degrees() {
    assert_eq!(decimal("49.5", "3.25"), Some((49.5, 3.25)));
    let (lat, long) = decimal("49°43'53.00\"N", "3°39'02.00\"E").unwrap();
    assert!((lat - 49.731_389).abs() < 1e-5 && (long - 3.650_556).abs() < 1e-5);
    let (lat, long) = decimal("-33.5", "70.6W").unwrap();
    assert!((lat + 33.5).abs() < 1e-9 && (long + 70.6).abs() < 1e-9);
    assert_eq!(decimal("", "3.25"), None);
    assert_eq!(decimal("north", "3.25"), None);
}

/// Paris at zoom 12 is in tile 2074/1409, as on openstreetmap.org; the tiles cover the whole map, the point at its centre.
#[test]
fn the_tiles_cover_the_map_around_the_point() {
    let (x, y) = world(48.8566, 2.3522, 12);
    assert_eq!((x as u32, y as u32), (2074, 1409));
    let placed = tiles(48.8566, 2.3522, 12, WIDTH, HEIGHT);
    assert!(placed.iter().all(|p| p.id.z == 12));
    let covers = |px: f64, py: f64| {
        placed
            .iter()
            .any(|p| p.left <= px && px < p.left + TILE && p.top <= py && py < p.top + TILE)
    };
    for (px, py) in [
        (0., 0.),
        (WIDTH - 1., 0.),
        (0., HEIGHT - 1.),
        (WIDTH - 1., HEIGHT - 1.),
    ] {
        assert!(covers(px, py), "({px}, {py})");
    }
    let centre = placed
        .iter()
        .find(|p| {
            p.left <= WIDTH / 2.
                && WIDTH / 2. < p.left + TILE
                && p.top <= HEIGHT / 2.
                && HEIGHT / 2. < p.top + TILE
        })
        .unwrap();
    assert_eq!((centre.id.x, centre.id.y), (2074, 1409));
    assert!(placed.len() <= 6);
    // Across the antimeridian, the columns wrap.
    let fiji = tiles(-17.7, 179.99, 5, WIDTH, HEIGHT);
    assert!(fiji.iter().any(|p| p.id.x == 0) && fiji.iter().any(|p| p.id.x == 31));
    assert_eq!(
        osm_url(48.8566, 2.3522, 12),
        "https://www.openstreetmap.org/?mlat=48.85660&mlon=2.35220#map=12/48.85660/2.35220"
    );
}

/// A tile in the cache is used while it is fresh; an older one is asked again, and still served when the server cannot be reached.
#[test]
fn a_cached_tile_is_used_while_fresh() {
    let dir = std::env::temp_dir().join(format!("saga-osm-map-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let id = TileId { z: 3, x: 4, y: 2 };
    let path = tile_path(dir.as_path(), id);
    assert!(path.ends_with("3/4/2.png"));
    assert_eq!(fresh(dir.as_path(), id), None);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"png").unwrap();
    assert_eq!(fresh(dir.as_path(), id), Some(path.clone()));
    let old = std::time::SystemTime::now() - MAX_AGE - std::time::Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert_eq!(fresh(dir.as_path(), id), None);
    // A stale tile is still served when nothing may be downloaded.
    osm_map::set_downloads(false);
    assert_eq!(osm_map::fetch(dir.as_path(), id), Some(path.clone()));
    assert!(
        MAX_AGE.as_secs() >= 7 * 24 * 3600,
        "the tile usage policy asks for 7 days at least"
    );
    assert_eq!(osm_map::ATTRIBUTION, "© OpenStreetMap contributors");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The kinds of the markers: a stillbirth is a birth, a christening a baptism, the banns a marriage, a cremation a burial, a census another event.
#[test]
fn event_types_fall_into_the_kinds_of_the_markers() {
    use saga_app::places::place_map::Kind;
    use saga_model::eventtype::EventType;
    use saga_model::sagatype::SagaType;
    let kind = |value| Kind::of(&EventType::from_value(value));
    assert_eq!(kind(EventType::BIRTH), Kind::Birth);
    assert_eq!(kind(EventType::STILLBIRTH), Kind::Birth);
    assert_eq!(kind(EventType::CHRISTEN), Kind::Baptism);
    assert_eq!(kind(EventType::BAPTISM), Kind::Baptism);
    assert_eq!(kind(EventType::MARR_BANNS), Kind::Marriage);
    assert_eq!(kind(EventType::DEATH), Kind::Death);
    assert_eq!(kind(EventType::CREMATION), Kind::Burial);
    assert_eq!(kind(EventType::CENSUS), Kind::Other);
}

/// Framed, every point is in the map, at the largest zoom that holds them; one point alone is shown at zoom 14.
#[test]
fn framing_holds_every_place() {
    use saga_app::places::place_map::fit;
    let points = [(48.8566, 2.3522), (43.2965, 5.3698), (50.6292, 3.0573)];
    let (zoom, x, y) = fit(&points, 800., 600.);
    let inside = |zoom: u8, x: f64, y: f64| {
        points.iter().all(|&(lat, long)| {
            let (px, py) = world(lat, long, zoom);
            ((px * TILE) - x).abs() <= 400. && ((py * TILE) - y).abs() <= 300.
        })
    };
    assert!(inside(zoom, x, y));
    let (bx, by) = (x * 2., y * 2.);
    assert!(!inside(zoom + 1, bx, by), "zoom {zoom} is the largest");
    assert_eq!(fit(&points[..1], 800., 600.).0, 14);
}
