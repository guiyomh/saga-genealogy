//! Saga's test of gramps/gen/db/dbconst.py, which Gramps does not test: the keys and maps have Gramps' values.

use saga_db::dbconst::{ALL_KEYS, ARRAYSIZE, ObjKey, REFERENCE_KEY, TXNADD, TXNDEL, TXNUPD};

#[test]
fn keys_and_maps_match_gramps() {
    // (key, KEY_TO_CLASS_MAP, KEY_TO_NAME_MAP), as gramps/gen/db/dbconst.py sets them.
    let gramps = [
        (0, "Person", "person"),
        (1, "Family", "family"),
        (2, "Source", "source"),
        (3, "Event", "event"),
        (4, "Media", "media"),
        (5, "Place", "place"),
        (6, "Repository", "repository"),
        (8, "Note", "note"),
        (9, "Tag", "tag"),
        (10, "Citation", "citation"),
    ];
    assert_eq!(ALL_KEYS.len(), gramps.len());
    for (number, class, name) in gramps {
        let key = ObjKey::from_number(number).expect("key");
        assert_eq!(key.number(), number);
        assert_eq!(key.class_name(), class);
        assert_eq!(key.table_name(), name);
        assert_eq!(ObjKey::from_class_name(class), Some(key));
    }
    assert_eq!(REFERENCE_KEY, 7);
    assert_eq!(ObjKey::from_number(REFERENCE_KEY), None);
    assert_eq!((TXNADD, TXNUPD, TXNDEL), (0, 1, 2));
    assert_eq!(ARRAYSIZE, 1000);
}
