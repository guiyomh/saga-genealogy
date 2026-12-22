//! The progress of the Gramps XML import and export (`UpdateCallback` of gramps/gen/updatecallback.py, as `GrampsParser` and `GrampsXmlWriter` use it), and the cancel of the import (Saga).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::user::User;
use saga_xml::exportxml::export_data_with_user;
use saga_xml::importxml::{ImportError, ImportOptions, import_data_with_user};

/// A user who records the percentages, and cancels after `cancel_after` callbacks.
#[derive(Default)]
struct Recorder {
    log: Rc<RefCell<Vec<i64>>>,
    cancel_after: Option<usize>,
}

impl User for Recorder {
    fn callback(&mut self, percentage: i64, _text: Option<&str>) {
        self.log.borrow_mut().push(percentage);
    }

    fn cancelled(&self) -> bool {
        self.cancel_after
            .is_some_and(|n| self.log.borrow().len() >= n)
    }
}

fn example() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/example/gramps/data.gramps")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn import_and_export_report_progress() {
    let mut user = Recorder::default();
    let mut db = DbGeneric::new();
    import_data_with_user(&mut db, &example(), &ImportOptions::default(), &mut user).unwrap();
    {
        let log = user.log.borrow();
        assert!(log.len() > 5, "{} callbacks", log.len());
        assert!(log.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(log.last(), Some(&100));
    }
    let dir = std::env::temp_dir().join(format!("saga-xml-progress-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out.gramps");
    let mut user = Recorder::default();
    let result = export_data_with_user(&db, &out.to_string_lossy(), false, &mut user);
    let _ = std::fs::remove_dir_all(&dir);
    result.unwrap();
    let log = user.log.borrow();
    assert!(log.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(log.last(), Some(&100));
}

#[test]
fn a_cancelled_import_rolls_back() {
    let mut user = Recorder {
        cancel_after: Some(3),
        ..Recorder::default()
    };
    let mut db = DbGeneric::new();
    let result = import_data_with_user(&mut db, &example(), &ImportOptions::default(), &mut user);
    assert_eq!(result.unwrap_err(), ImportError::Cancelled);
    assert_eq!(db.get_number_of(ObjKey::Person), 0);
    assert_eq!(db.get_number_of(ObjKey::Event), 0);
}
