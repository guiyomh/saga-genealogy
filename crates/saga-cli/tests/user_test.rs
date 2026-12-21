//! Port of gramps/cli/test/user_test.py. Gramps replaces `_fileout` and `_input` with mocks; here a recorder keeps each `write` call, and the input is a closure that counts its calls.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use saga_cli::user::{InputFn, SPINNER, User};

const TITLE: &str = "Testing prompt";
const MSG: &str = "Choices are hard. Nevertheless, please choose!";
const ACCEPT: &str = "To be";
const REJECT: &str = "Not to be";

/// `Mock(spec=sys.stderr)`: the arguments of each `write` call.
#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Vec<String>>>);

impl Write for Recorder {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .borrow_mut()
            .push(String::from_utf8_lossy(buf).into_owned());
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Recorder {
    fn calls(&self) -> Vec<String> {
        self.0.borrow().clone()
    }

    fn last(&self) -> String {
        self.0.borrow().last().cloned().unwrap_or_default()
    }

    fn reset(&self) {
        self.0.borrow_mut().clear();
    }
}

/// `Mock(spec=input)` returning `reply` (`None` raises `EOFError`), and how many times it was called.
fn input(reply: Option<&str>) -> (InputFn, Rc<RefCell<usize>>) {
    let count = Rc::new(RefCell::new(0));
    let counter = count.clone();
    let reply = reply.map(str::to_owned);
    (
        Box::new(move || {
            *counter.borrow_mut() += 1;
            reply.clone()
        }),
        count,
    )
}

fn user(
    auto_accept: bool,
    quiet: bool,
    reply: Option<&str>,
) -> (User, Recorder, Rc<RefCell<usize>>) {
    let recorder = Recorder::default();
    let (input, count) = input(reply);
    let user = User::with_io(auto_accept, quiet, Box::new(recorder.clone()), input);
    (user, recorder, count)
}

#[test]
fn test_default_fileout_has_write() {
    // `User()` writes to standard error: a `Box<dyn Write>` always has `write`.
    let real_user = User::new(false, false);
    let _: &dyn Write = real_user.fileout.as_ref();
}

#[test]
fn test_default_input() {
    // `User()` reads with `input`: [`saga_cli::user::stdin_input`].
    let _: fn() -> Option<String> = saga_cli::user::stdin_input;
}

#[test]
fn test_prompt_returns_true_if_accept_entered() {
    let (mut user, _, count) = user(false, false, Some(ACCEPT));
    assert!(
        user.prompt(TITLE, MSG, ACCEPT, REJECT, None),
        "True expected!"
    );
    assert_eq!(*count.borrow(), 1);
}

#[test]
fn test_prompt_returns_false_if_reject_entered() {
    let (mut user, _, count) = user(false, false, Some(REJECT));
    assert!(
        !user.prompt(TITLE, MSG, ACCEPT, REJECT, None),
        "False expected!"
    );
    assert_eq!(*count.borrow(), 1);
}

fn assert_prompt_contains_text(text: &str, accept: &str, reject: &str) {
    let (mut user, recorder, _) = user(false, false, Some(REJECT));
    user.prompt(TITLE, MSG, accept, reject, None);
    assert!(
        recorder.calls().iter().any(|a| a.contains(text)),
        "'{text}' never printed in prompt: {:?}",
        recorder.calls()
    );
}

#[test]
fn test_prompt_contains_title_text() {
    assert_prompt_contains_text(TITLE, ACCEPT, REJECT);
}

#[test]
fn test_prompt_contains_msg_text() {
    assert_prompt_contains_text(MSG, ACCEPT, REJECT);
}

#[test]
fn test_prompt_contains_accept_text() {
    assert_prompt_contains_text(ACCEPT, ACCEPT, REJECT);
}

#[test]
fn test_prompt_contains_reject_text() {
    assert_prompt_contains_text(REJECT, ACCEPT, REJECT);
}

#[test]
fn test_prompt_strips_underscore_in_accept() {
    assert_prompt_contains_text("accepT", "accep_T", REJECT);
}

#[test]
fn test_prompt_strips_underscore_in_reject() {
    assert_prompt_contains_text("reJect", ACCEPT, "re_Ject");
}

#[test]
fn test_auto_accept_accepts_without_prompting() {
    let (mut u, recorder, _) = user(true, false, Some(REJECT));
    assert!(u.prompt(TITLE, MSG, ACCEPT, REJECT, None), "True expected!");
    assert_eq!(recorder.calls().len(), 0, "{:?}", recorder.calls());
}

#[test]
fn test_eoferror_in_prompt_caught_as_false() {
    let (mut user, _, count) = user(false, false, None);
    assert!(
        !user.prompt(TITLE, MSG, ACCEPT, REJECT, None),
        "False expected!"
    );
    assert_eq!(*count.borrow(), 1);
}

/// `TestUser_quiet.test_progress_can_begin_step_end`, with its `tearDown`.
#[test]
fn test_progress_can_begin_step_end() {
    let (mut user, recorder, _) = user(false, true, None);
    user.begin_progress("Foo", "Bar", 0);
    for _ in 0..10 {
        user.step_progress();
    }
    user.end_progress();
    assert_eq!(recorder.calls().len(), 0, "{:?}", recorder.calls());
}

fn progress_begin_step_end(user: &mut User) {
    user.begin_progress("Foo", "Bar", 0);
    for _ in 0..10 {
        user.step_progress();
    }
    user.end_progress();
}

#[test]
fn test_can_step_using_with() {
    let (mut user, recorder, _) = user(false, false, None);
    progress_begin_step_end(&mut user);
    let expected_output = recorder.calls();
    recorder.reset();
    assert_eq!(recorder.calls().len(), 0);
    user.progress("Foo", "Bar", 0, |user| {
        for _ in 0..10 {
            user.step_progress();
        }
    });
    assert_eq!(expected_output, recorder.calls());
}

#[test]
fn test_ends_progress_upon_exception_in_with() {
    // The body fails; `end_progress` still runs, and writes the final "\n".
    let (mut user, recorder, _) = user(false, false, None);
    let result: Result<(), ()> = user.progress("Foo", "Bar", 0, |_| Err(()));
    assert!(result.is_err());
    assert_eq!(recorder.last(), "\n");
}

#[test]
fn test_progress_percent() {
    let (mut user, recorder, _) = user(false, false, None);
    user.begin_progress("Foo", "Bar", 20);
    assert_eq!(recorder.last(), "Bar");
    for i in 0..20 {
        user.step_progress();
        let pct = (i + 1) * 5;
        assert_eq!(recorder.last(), format!("\r{pct:3}% "));
    }
    user.end_progress();
    assert_eq!(recorder.last(), "\n");
}

#[test]
fn test_progress_spinner() {
    let (mut user, recorder, _) = user(false, false, None);
    user.begin_progress("Foo", "Bar", 0);
    assert_eq!(recorder.last(), "Bar");
    for i in 0..5 {
        user.step_progress();
        let spn = SPINNER[(i + 1) % 4];
        assert_eq!(recorder.last(), format!("\r  {spn}  "));
    }
    user.end_progress();
    assert_eq!(recorder.last(), "\n");
}
