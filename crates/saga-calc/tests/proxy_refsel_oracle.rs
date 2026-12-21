//! `ReferencedBySelectionProxyDb` (gramps/gen/proxy/referencedbyselection.py) against Gramps: `port/tools/oracle/proxy_refsel_fixture.py` makes the proxy over the example database, with `all_people` true and false, and over `HidePeople`, a test proxy that hides the people whose Gramps ID is past I0100; it records what each proxy shows. Gramps has no test of this proxy.

mod common;

use std::collections::{BTreeSet, HashSet};

use common::{fixture, shared_example_db};
use saga_calc::ReadDb;
use saga_calc::proxy::{ProxyDbBase, ReferencedBySelectionProxyDb};
use saga_model::baseobj::Handle;
use serde_json::{Value, json};

/// The test proxy of the fixture: it hides the people whose Gramps ID is past I0100.
struct HidePeople<'a> {
    db: &'a dyn ReadDb,
    shown: HashSet<Handle>,
}

impl<'a> HidePeople<'a> {
    fn new(db: &'a dyn ReadDb) -> Self {
        let shown = db
            .iter_people()
            .map(Result::unwrap)
            .filter(|p| p.gramps_id.as_deref().unwrap_or_default() <= "I0100")
            .filter_map(|p| p.handle)
            .collect();
        HidePeople { db, shown }
    }
}

impl ProxyDbBase for HidePeople<'_> {
    fn db(&self) -> &dyn ReadDb {
        self.db
    }

    fn include_person(&self, handle: &str) -> bool {
        self.shown.contains(handle)
    }
}

/// A sorted list of handles.
fn sorted(handles: impl IntoIterator<Item = Handle>) -> Vec<Handle> {
    handles
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The counts and the shown or hidden handles of one object type, as the fixture records them.
fn kind(count: usize, shown: Vec<Handle>, every: Vec<Handle>, expected: &Value) -> Value {
    let shown_set: HashSet<&Handle> = shown.iter().collect();
    let hidden: Vec<Handle> = every
        .iter()
        .filter(|h| !shown_set.contains(h))
        .cloned()
        .collect();
    if expected.get("shown").is_some() {
        json!({ "count": count, "shown": sorted(shown) })
    } else {
        json!({ "count": count, "hidden": sorted(hidden) })
    }
}

/// `record` of the fixture.
fn record(proxy: &dyn ReadDb, base: &dyn ReadDb, expected: &Value) -> Value {
    let mut out = serde_json::Map::new();
    macro_rules! kinds {
        ($($plural:literal, $iter:ident, $count:ident;)*) => {
            $(
                out.insert(
                    $plural.to_owned(),
                    kind(
                        proxy.$count(),
                        proxy.$iter().collect(),
                        base.$iter().collect(),
                        &expected[$plural],
                    ),
                );
            )*
        };
    }
    kinds!(
        "people", iter_person_handles, get_number_of_people;
        "families", iter_family_handles, get_number_of_families;
        "events", iter_event_handles, get_number_of_events;
        "places", iter_place_handles, get_number_of_places;
        "sources", iter_source_handles, get_number_of_sources;
        "citations", iter_citation_handles, get_number_of_citations;
        "repositories", iter_repository_handles, get_number_of_repositories;
        "media", iter_media_handles, get_number_of_media;
        "notes", iter_note_handles, get_number_of_notes;
        "tags", iter_tag_handles, get_number_of_tags;
    );
    let probes: Vec<Value> = expected["probes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|probe| {
            let handle = probe["handle"].as_str().unwrap();
            let has = match probe["type"].as_str().unwrap() {
                "person" => proxy.has_person_handle(handle),
                "family" => proxy.has_family_handle(handle),
                "event" => proxy.has_event_handle(handle),
                "place" => proxy.has_place_handle(handle),
                "source" => proxy.has_source_handle(handle),
                "citation" => proxy.has_citation_handle(handle),
                "repository" => proxy.has_repository_handle(handle),
                "media" => proxy.has_media_handle(handle),
                "note" => proxy.has_note_handle(handle),
                other => panic!("{other}"),
            };
            let backlinks: BTreeSet<(String, Handle)> = proxy
                .find_backlink_handles(handle, None)
                .into_iter()
                .collect();
            let backlinks: Vec<Value> = backlinks.into_iter().map(|(c, h)| json!([c, h])).collect();
            json!({
                "type": probe["type"],
                "handle": handle,
                "has": has,
                "backlinks": backlinks,
            })
        })
        .collect();
    out.insert("probes".to_owned(), Value::Array(probes));
    out.insert(
        "initial_person".to_owned(),
        json!(proxy.find_initial_person().unwrap().and_then(|p| p.handle)),
    );
    out.insert(
        "default_person".to_owned(),
        json!(proxy.get_default_person().unwrap().and_then(|p| p.handle)),
    );
    Value::Object(out)
}

#[test]
fn referenced_by_selection_matches_gramps() {
    let expected = fixture("proxy_refsel_oracle.json");
    let db = shared_example_db();
    let hidden = HidePeople::new(db);
    let cases: [(&str, &dyn ReadDb, bool); 4] = [
        ("all_people", db, true),
        ("referenced_people", db, false),
        ("hidden_all_people", &hidden, true),
        ("hidden_referenced_people", &hidden, false),
    ];
    for (name, wrapped, all_people) in cases {
        let proxy = ReferencedBySelectionProxyDb::new(wrapped, all_people).unwrap();
        assert_eq!(
            record(&proxy, db, &expected[name]),
            expected[name],
            "{name}"
        );
    }
}

/// A database of one person, `I0001`, with a note whose link is `link`.
fn db_with_link(link: &str) -> saga_db::generic::DbGeneric {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<database xmlns="http://gramps-project.org/xml/1.7.2/">
  <people>
    <person handle="_p1" change="0" id="I0001">
      <gender>U</gender>
      <noteref hlink="_n1"/>
    </person>
  </people>
  <notes>
    <note handle="_n1" change="0" id="N0001" type="General">
      <text>x</text>
      <style name="link" value="{link}">
        <range start="0" end="1"/>
      </style>
    </note>
  </notes>
</database>
"#
    );
    let dir = std::env::temp_dir().join(format!("saga-refsel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{}.gramps", link.len()));
    std::fs::write(&path, xml).unwrap();
    let mut db = saga_db::generic::DbGeneric::new();
    saga_xml::importxml::import_data(
        &mut db,
        &path.to_string_lossy(),
        &saga_xml::importxml::ImportOptions::default(),
    )
    .unwrap();
    std::fs::remove_dir_all(&dir).ok();
    db
}

/// A note link by Gramps ID is not followed; one by handle queues the object, and raises the `HandleError` of an unknown one; a link without a value (the import drops the value of a link to an unknown class) raises the `AttributeError` of `None.startswith`, and one that does not split in three the `ValueError` of Python's unpacking, as in Gramps.
#[test]
fn note_links_are_followed() {
    let db = db_with_link("gramps://Person/gramps_id/I0001");
    let proxy = ReferencedBySelectionProxyDb::new(&db, true).unwrap();
    assert_eq!(ReadDb::get_number_of_notes(&proxy), 1);
    assert_eq!(ReadDb::get_number_of_people(&proxy), 1);

    let db = db_with_link("gramps://Note/handle/unknown");
    let err = ReferencedBySelectionProxyDb::new(&db, true).unwrap_err();
    assert_eq!(err.to_string(), "HandleError: Handle unknown not found");

    let db = db_with_link("gramps://Tag/handle/x");
    let err = ReferencedBySelectionProxyDb::new(&db, true).unwrap_err();
    // The import, like Gramps', keeps no value for a link to a class it does not know.
    assert_eq!(
        err.to_string(),
        "AttributeError: 'NoneType' object has no attribute 'startswith'"
    );

    let db = db_with_link("gramps://Person");
    let err = ReferencedBySelectionProxyDb::new(&db, true).unwrap_err();
    assert_eq!(
        err.to_string(),
        "ValueError: not enough values to unpack (expected 3, got 1)"
    );
}
