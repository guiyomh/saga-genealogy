//! Saga's tests of the database's signals (gramps/gen/db/generic.py, `DbGeneric.__signals__`) and of the bookmarks' (gramps/gen/db/bookmarks.py), which Gramps does not test.

use std::cell::RefCell;
use std::rc::Rc;

use saga_db::DbGeneric;
use saga_db::bookmarks::DbBookmarks;
use serde_json::json;

type Log = Rc<RefCell<Vec<(String, Vec<String>)>>>;

fn listen(db: &mut DbGeneric, log: &Log, signal: &str) -> Option<usize> {
    let log = Rc::clone(log);
    let name = signal.to_owned();
    db.connect(
        signal,
        Box::new(move |strings| log.borrow_mut().push((name.clone(), strings.to_vec()))),
    )
}

#[test]
fn declared_signals_are_grampss() {
    let db = DbGeneric::new();
    let signals: Vec<&str> = db.signals().signals().collect();
    assert_eq!(signals.len(), 45);
    for name in [
        "person-add",
        "tag-rebuild",
        "media-delete",
        "long-op-start",
        "long-op-heartbeat",
        "long-op-end",
        "home-person-changed",
        "person-groupname-rebuild",
    ] {
        assert!(signals.contains(&name), "{name}");
    }
}

#[test]
fn unknown_signal_gives_no_key() {
    let mut db = DbGeneric::new();
    let log: Log = Rc::default();
    assert_eq!(listen(&mut db, &log, "person-changed"), None);
    assert!(listen(&mut db, &log, "person-add").is_some());
}

#[test]
fn home_person_and_group_signals() {
    let mut db = DbGeneric::new();
    let log: Log = Rc::default();
    listen(&mut db, &log, "home-person-changed");
    listen(&mut db, &log, "person-groupname-rebuild");
    db.set_default_person_handle(Some("H1"));
    db.set_name_group_mapping("Smith", Some("Smyth"));
    db.set_name_group_mapping("Smith", None);
    assert_eq!(
        *log.borrow(),
        vec![
            ("home-person-changed".to_owned(), vec![]),
            (
                "person-groupname-rebuild".to_owned(),
                vec!["Smith".to_owned(), "Smyth".to_owned()]
            ),
            (
                "person-groupname-rebuild".to_owned(),
                vec!["Smith".to_owned(), String::new()]
            ),
        ]
    );
}

#[test]
fn rebuild_signals_in_grampss_order() {
    let mut db = DbGeneric::new();
    let log: Log = Rc::default();
    for class in [
        "person",
        "family",
        "event",
        "place",
        "repository",
        "source",
        "citation",
        "media",
        "note",
        "tag",
    ] {
        listen(&mut db, &log, &format!("{class}-rebuild"));
    }
    db.request_rebuild();
    let names: Vec<String> = log.borrow().iter().map(|(n, _)| n.clone()).collect();
    assert_eq!(
        names,
        [
            "person-rebuild",
            "family-rebuild",
            "place-rebuild",
            "source-rebuild",
            "citation-rebuild",
            "media-rebuild",
            "event-rebuild",
            "repository-rebuild",
            "note-rebuild",
            "tag-rebuild"
        ]
    );
}

#[test]
fn blocked_signals_are_lost() {
    let mut db = DbGeneric::new();
    let log: Log = Rc::default();
    let key = listen(&mut db, &log, "home-person-changed").unwrap();
    db.signals().disable_signals();
    db.set_default_person_handle(Some("H1"));
    db.signals().enable_signals();
    assert!(log.borrow().is_empty());
    db.set_default_person_handle(None);
    assert_eq!(log.borrow().len(), 1);
    db.disconnect(key);
    db.set_default_person_handle(Some("H2"));
    assert_eq!(log.borrow().len(), 1);
}

#[test]
fn features_and_bookmark_changes() {
    let mut db = DbGeneric::new();
    assert_eq!(db.get_feature("skip-import-additions"), None);
    db.set_feature("skip-import-additions", json!(true));
    assert_eq!(db.get_feature("skip-import-additions"), Some(&json!(true)));
    assert!(!db.db_has_bm_changes());
    db.report_bm_change();
    assert!(db.db_has_bm_changes());
    assert!(!db.requires_login());
    assert!(db.version_supported());
    assert_eq!(db.get_dbid(), None);
}

#[test]
fn bookmarks_emit_on_each_change_but_load() {
    let mut bookmarks = DbBookmarks::default();
    let count = Rc::new(RefCell::new(0));
    let c = Rc::clone(&count);
    let key = bookmarks
        .connect("bookmark-list-changed", move || *c.borrow_mut() += 1)
        .unwrap();
    assert_eq!(bookmarks.connect("other", || {}), None);
    bookmarks.load(vec!["A".into()]);
    assert_eq!(*count.borrow(), 0);
    bookmarks.set(vec!["A".into(), "B".into()]);
    bookmarks.append("C".into());
    bookmarks.append_list(vec!["D".into(), "E".into()]);
    bookmarks.insert(0, "Z".into());
    assert!(bookmarks.remove("B"));
    assert!(!bookmarks.remove("B"));
    assert_eq!(bookmarks.pop(-1), Some("E".to_owned()));
    assert_eq!(bookmarks.pop(9), None);
    assert_eq!(bookmarks.get(), ["Z", "A", "C", "D"]);
    assert_eq!(*count.borrow(), 6);
    bookmarks.disconnect(key);
    bookmarks.append("F".into());
    assert_eq!(*count.borrow(), 6);
    let copy = bookmarks.clone();
    assert_eq!(copy, bookmarks);
}

/// `marriage_from_eventref_list` of gramps/gen/db/base.py.
#[test]
fn marriage_from_eventref_list() {
    use saga_db::DbTxn;
    use saga_model::event::Event;
    use saga_model::eventref::EventRef;
    use saga_model::eventtype::EventType;
    use saga_model::grampstype::GrampsType;

    let mut db = DbGeneric::new();
    let mut trans: DbTxn = db.transaction_begin("", false);
    let mut refs = Vec::new();
    for (handle, value) in [
        ("E1", EventType::BIRTH),
        ("E2", EventType::MARRIAGE),
        ("E3", EventType::MARRIAGE),
    ] {
        let mut event = Event {
            handle: Some(handle.to_owned()),
            r#type: EventType::from_value(value),
            ..Event::default()
        };
        db.add(&mut event, &mut trans, false).unwrap();
        refs.push(EventRef {
            r#ref: Some(handle.to_owned()),
            ..EventRef::default()
        });
    }
    db.transaction_commit(&mut trans).unwrap();
    let marriage = db.marriage_from_eventref_list(&refs).unwrap();
    assert_eq!(marriage.handle.as_deref(), Some("E2"));
    assert!(db.marriage_from_eventref_list(&refs[..1]).is_none());
}
