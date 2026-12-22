//! The progress hook: `saga_db::user` (gramps/gen/user.py) and `saga_db::updatecallback` (gramps/gen/updatecallback.py).

use std::cell::RefCell;
use std::rc::Rc;

use saga_db::updatecallback::UpdateCallback;
use saga_db::user::{NoUser, User, progress};

/// A user who records what they are shown.
#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Vec<String>>>);

impl User for Recorder {
    fn begin_progress(&mut self, title: &str, message: &str, steps: i64) {
        self.0
            .borrow_mut()
            .push(format!("begin {title} {message} {steps}"));
    }

    fn step_progress(&mut self) {
        self.0.borrow_mut().push("step".to_owned());
    }

    fn end_progress(&mut self) {
        self.0.borrow_mut().push("end".to_owned());
    }

    fn callback(&mut self, percentage: i64, text: Option<&str>) {
        self.0
            .borrow_mut()
            .push(format!("{percentage}% {}", text.unwrap_or("-")));
    }
}

// `test_can_step_using_with` of gramps/cli/test/user_test.py, on the trait.
#[test]
fn progress_begins_steps_and_ends() {
    let mut user = Recorder::default();
    let log = user.0.clone();
    progress(&mut user, "Foo", "Bar", 3, |step| {
        for _ in 0..3 {
            step();
        }
    });
    assert_eq!(
        *log.borrow(),
        ["begin Foo Bar 3", "step", "step", "step", "end"]
    );
}

#[test]
fn no_user_is_shown_nothing() {
    let mut user = NoUser;
    progress(&mut user, "Foo", "Bar", 0, |step| step());
    assert!(!user.cancelled());
}

// `UpdateCallback.update_real`: the user is called when the percentage changes (and, with an interval, when time has passed).
#[test]
fn update_calls_back_when_the_percentage_changes() {
    let user = Recorder::default();
    let log = user.0.clone();
    let mut callback = UpdateCallback::with_interval(Box::new(user), 0.0);
    callback.set_total(4.0);
    for _ in 0..4 {
        callback.update(None);
    }
    callback.set_text("Writing");
    callback.update(Some(4));
    assert_eq!(
        *log.borrow(),
        ["25% -", "50% -", "75% -", "100% -", "100% Writing"]
    );
}

#[test]
fn update_with_a_total_of_zero_counts_one() {
    let user = Recorder::default();
    let log = user.0.clone();
    let mut callback = UpdateCallback::with_interval(Box::new(user), 0.0);
    callback.set_total(0.0);
    callback.update(None);
    assert_eq!(*log.borrow(), ["100% -"]);
}

#[test]
fn reset_counts_from_zero() {
    let user = Recorder::default();
    let log = user.0.clone();
    let mut callback = UpdateCallback::new(Box::new(user));
    callback.set_total(2.0);
    callback.update(None);
    callback.reset("Again");
    callback.update(None);
    assert_eq!(callback.count, 1);
    assert_eq!(*log.borrow(), ["50% -", "50% Again"]);
}
