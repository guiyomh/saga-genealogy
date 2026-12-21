//! `CallbackManager` (gramps/gen/utils/callman.py) on example.gramps. Gramps has no test of its own for it.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::example_db;
use saga_app::callman::{
    Callback, CallbackManager, FAMILYKEY, KEYS, PERSONKEY, directhandledict, handledict,
};
use saga_model::baseobj::Handle;
use saga_model::eventbase::EventBase;
use saga_model::person::Person;

type Log = Rc<RefCell<Vec<(String, Vec<Handle>)>>>;

fn recorder(log: &Log, name: &str) -> Callback {
    let log = Rc::clone(log);
    let name = name.to_owned();
    Rc::new(move |handles: &[Handle]| log.borrow_mut().push((name.clone(), handles.to_vec())))
}

/// A callback is called for the handles registered only, once per signal, and no more once disconnected or unregistered.
#[test]
fn callbacks_follow_registered_handles() {
    let mut db = example_db();
    let home: Person = db.get_default_person().expect("read").expect("home");
    let home_handle = home.handle.clone().expect("handle");
    let other: Person = db
        .get_person_from_gramps_id("I0001")
        .expect("read")
        .expect("I0001");
    let other_handle = other.handle.clone().expect("handle");

    let log: Log = Rc::default();
    let mut callman = CallbackManager::new();
    callman.register_handles(
        &[(PERSONKEY, vec![home_handle.clone()])]
            .into_iter()
            .collect(),
    );
    callman.register_callbacks(
        &mut db,
        &[
            (PERSONKEY, recorder(&log, "person")),
            ("person-update", recorder(&log, "update")),
        ],
    );
    // Nothing is called before `connect_all`.
    let mut trans = db.transaction_begin("edit", false);
    let mut p = home.clone();
    db.commit_person(&mut p, &mut trans, None);
    db.transaction_commit(&mut trans).expect("commit");
    assert!(log.borrow().is_empty());

    callman.connect_all(&mut db, &KEYS);
    let mut trans = db.transaction_begin("edit", false);
    let mut p = home.clone();
    db.commit_person(&mut p, &mut trans, None);
    let mut o = other.clone();
    db.commit_person(&mut o, &mut trans, None);
    db.transaction_commit(&mut trans).expect("commit");
    // The signal's own callback replaced the key's; the other person is not tracked.
    assert_eq!(
        *log.borrow(),
        vec![("update".to_owned(), vec![home_handle.clone()])]
    );

    // Connecting twice does not call twice.
    callman.connect_all(&mut db, &[PERSONKEY]);
    log.borrow_mut().clear();
    let mut trans = db.transaction_begin("edit", false);
    let mut p = home.clone();
    db.commit_person(&mut p, &mut trans, None);
    db.transaction_commit(&mut trans).expect("commit");
    assert_eq!(log.borrow().len(), 1);

    // Unregistered handles and a disconnected manager call nothing.
    callman.register_handles(
        &[(PERSONKEY, vec![other_handle.clone()])]
            .into_iter()
            .collect(),
    );
    callman.unregister_handles(
        &[(PERSONKEY, vec![home_handle.clone()])]
            .into_iter()
            .collect(),
    );
    assert_eq!(callman.registered(PERSONKEY), vec![other_handle.clone()]);
    log.borrow_mut().clear();
    let mut trans = db.transaction_begin("edit", false);
    let mut p = home.clone();
    db.commit_person(&mut p, &mut trans, None);
    db.transaction_commit(&mut trans).expect("commit");
    assert!(log.borrow().is_empty());
    callman.disconnect_all(&mut db);
    let mut trans = db.transaction_begin("edit", false);
    let mut o = other.clone();
    db.commit_person(&mut o, &mut trans, None);
    db.transaction_commit(&mut trans).expect("commit");
    assert!(log.borrow().is_empty());
    callman.unregister_all();
    assert!(callman.registered(PERSONKEY).is_empty());
}

/// `register_obj` tracks the families a person belongs to, and through the event references the events and their citations.
#[test]
fn register_obj_tracks_referenced_objects() {
    let db = example_db();
    let home: Person = db.get_default_person().expect("read").expect("home");
    let direct = directhandledict(&home);
    assert_eq!(
        direct[FAMILYKEY].len(),
        home.get_family_handle_list().len() + home.get_parent_family_handle_list().len()
    );
    assert!(
        direct["event"].is_empty(),
        "events are referenced through the event references"
    );
    let all = handledict(&home);
    assert_eq!(all["event"].len(), home.get_event_ref_list().len());
    let mut callman = CallbackManager::new();
    callman.register_obj(&home, false);
    assert_eq!(
        callman.registered("event").len(),
        home.get_event_ref_list().len()
    );
}
