//! The progress of the GEDCOM import and export (`UpdateCallback` of gramps/gen/updatecallback.py, as `GedcomParser` and `GedcomWriter` use it), and the cancel of the import (Saga).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::user::User;
use saga_gedcom::exportgedcom::export_data_with_user;
use saga_gedcom::importgedcom::{GedcomOptions, import_data_with_user};

/// The percentages and texts a user was called back with.
type Log = Rc<RefCell<Vec<(i64, Option<String>)>>>;

/// A user who records the percentages and texts, and cancels after `cancel_after` callbacks.
#[derive(Clone, Default)]
struct Recorder {
    log: Log,
    cancel_after: Option<usize>,
}

impl User for Recorder {
    fn callback(&mut self, percentage: i64, text: Option<&str>) {
        self.log
            .borrow_mut()
            .push((percentage, text.map(str::to_owned)));
    }

    fn cancelled(&self) -> bool {
        self.cancel_after
            .is_some_and(|n| self.log.borrow().len() >= n)
    }
}

fn sample() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/example/gedcom/sample.ged")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn import_reports_progress_line_by_line() {
    let user = Recorder::default();
    let log = user.log.clone();
    let mut db = DbGeneric::new();
    let outcome =
        import_data_with_user(&mut db, &sample(), GedcomOptions::default(), Box::new(user));
    assert!(outcome.info.is_some());
    assert!(!outcome.cancelled);
    let log = log.borrow();
    assert!(log.len() > 10, "{} callbacks", log.len());
    assert!(log.windows(2).all(|w| w[0].0 <= w[1].0));
    // Gramps counts lines read against the lines of stage one, which ends a little short of 100.
    assert!(log.last().is_some_and(|e| e.0 >= 95));
}

#[test]
fn a_cancelled_import_rolls_back() {
    let user = Recorder {
        cancel_after: Some(5),
        ..Recorder::default()
    };
    let mut db = DbGeneric::new();
    let outcome =
        import_data_with_user(&mut db, &sample(), GedcomOptions::default(), Box::new(user));
    assert!(outcome.cancelled);
    assert!(outcome.info.is_none());
    assert_eq!(db.get_number_of(ObjKey::Person), 0);
    assert_eq!(db.get_number_of(ObjKey::Family), 0);
}

#[test]
fn export_reports_progress_by_record() {
    let mut db = DbGeneric::new();
    let outcome = import_data_with_user(
        &mut db,
        &sample(),
        GedcomOptions::default(),
        Box::new(Recorder::default()),
    );
    assert!(outcome.info.is_some());
    let dir = std::env::temp_dir().join(format!("saga-gedcom-progress-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out.ged");
    let mut user = Recorder::default();
    let exported = export_data_with_user(
        &db,
        &out.to_string_lossy(),
        GedcomOptions::default(),
        &mut user,
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert!(exported.ok, "{:?}", exported.errors);
    let log = user.log.borrow();
    let texts: Vec<&str> = log.iter().filter_map(|e| e.1.as_deref()).collect();
    assert!(texts.contains(&"Writing individuals"));
    assert!(texts.contains(&"Writing families"));
    assert!(log.iter().any(|e| e.0 >= 99));
}
