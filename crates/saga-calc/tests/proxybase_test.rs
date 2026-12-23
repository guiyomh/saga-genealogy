//! The default behaviour of gramps/gen/proxy/proxybase.py, through a proxy that only hides the people whose Gramps ID ends in 0. Gramps has no test of its own for it; the proxies built on it have theirs.

mod common;

use common::shared_example_db;
use saga_calc::ReadDb;
use saga_calc::proxy::{ProxyDbBase, basedb};

/// A proxy that hides the people whose Gramps ID ends in 0.
struct NoZero<'a> {
    db: &'a dyn ReadDb,
}

impl ProxyDbBase for NoZero<'_> {
    fn db(&self) -> &dyn ReadDb {
        self.db
    }

    fn include_person(&self, handle: &str) -> bool {
        self.get_unfiltered_person(handle)
            .is_ok_and(|p| !p.gramps_id.as_deref().unwrap_or_default().ends_with('0'))
    }
}

#[test]
fn a_proxy_hides_what_its_predicate_refuses() {
    let db = shared_example_db();
    let proxy = NoZero { db };
    let shown: Vec<String> = db
        .get_person_handles()
        .into_iter()
        .filter(|h| {
            !db.get_person_from_handle(h)
                .unwrap()
                .gramps_id
                .as_deref()
                .unwrap_or_default()
                .ends_with('0')
        })
        .collect();
    let mut handles = ReadDb::get_person_handles(&proxy);
    handles.sort();
    let mut expected = shown.clone();
    expected.sort();
    assert_eq!(handles, expected);
    assert_eq!(ReadDb::get_number_of_people(&proxy), shown.len());
    assert_eq!(ReadDb::iter_people(&proxy).count(), shown.len());

    let i0010 = db.get_person_from_gramps_id("I0010").unwrap().unwrap();
    let handle = i0010.handle.clone().unwrap();
    assert!(ReadDb::get_person_from_handle(&proxy, &handle).is_err());
    assert!(!ReadDb::has_person_handle(&proxy, &handle));
    assert!(
        ReadDb::get_person_from_gramps_id(&proxy, "I0010")
            .unwrap()
            .is_none()
    );
    assert!(
        ReadDb::get_person_from_gramps_id(&proxy, "I0011")
            .unwrap()
            .is_some()
    );
    // `has_person_gramps_id` goes to the wrapped database, where Gramps raises `NotImplementedError`.
    assert!(ReadDb::has_person_gramps_id(&proxy, "I0010"));
    // The other objects are not filtered.
    assert_eq!(
        ReadDb::get_number_of_families(&proxy),
        db.get_number_of_families()
    );
}

#[test]
fn basedb_goes_through_every_proxy() {
    let db = shared_example_db();
    let inner = NoZero { db };
    let outer = NoZero { db: &inner };
    let base = basedb(&outer);
    assert_eq!(base.get_number_of_people(), db.get_number_of_people());
    assert!(basedb(db).proxied_db().is_none());
}

/// `ProxyDbBase.__init__` takes the name formats and every list of bookmarks of the database it wraps.
#[test]
fn a_proxy_passes_on_the_name_formats_and_bookmarks() {
    let mut db = saga_db::DbGeneric::new();
    let mark = |name: &str| vec![name.to_owned()];
    db.name_formats = vec![serde_json::json!([-1, "Mine", "SURNAME", true])];
    db.bookmarks.load(mark("person"));
    db.family_bookmarks.load(mark("family"));
    db.event_bookmarks.load(mark("event"));
    db.place_bookmarks.load(mark("place"));
    db.source_bookmarks.load(mark("source"));
    db.citation_bookmarks.load(mark("citation"));
    db.media_bookmarks.load(mark("media"));
    db.repo_bookmarks.load(mark("repository"));
    db.note_bookmarks.load(mark("note"));
    let inner = NoZero { db: &db };
    let outer = NoZero { db: &inner };
    let proxy: &dyn ReadDb = &outer;
    assert_eq!(proxy.name_formats(), db.name_formats);
    assert_eq!(proxy.get_bookmarks(), ["person"]);
    assert_eq!(proxy.get_family_bookmarks(), ["family"]);
    assert_eq!(proxy.get_event_bookmarks(), ["event"]);
    assert_eq!(proxy.get_place_bookmarks(), ["place"]);
    assert_eq!(proxy.get_source_bookmarks(), ["source"]);
    assert_eq!(proxy.get_citation_bookmarks(), ["citation"]);
    assert_eq!(proxy.get_media_bookmarks(), ["media"]);
    assert_eq!(proxy.get_repo_bookmarks(), ["repository"]);
    assert_eq!(proxy.get_note_bookmarks(), ["note"]);
}
