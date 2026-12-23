//! Port of gramps/cli/user.py: how the command line talks to the user, with the part of gramps/gen/user.py (`UserBase`) it relies on.

use std::io::{BufRead, Write};

use crate::tr;

/// `_SPINNER`.
pub const SPINNER: [&str; 4] = ["|", "/", "-", "\\"];

/// `URL_BUGHOME` (gramps/gen/const.py): where Saga's bugs are reported.
pub const URL_BUGHOME: &str = "https://github.com/guiyomh/saga-genealogy/issues";

/// `error_function(title, message)`.
pub type ErrorFn = Box<dyn FnMut(&str, &str)>;
/// `callback_function(percentage, text)`.
pub type CallbackFn = Box<dyn FnMut(i64, Option<&str>)>;

/// What `input()` gives: a line without its end, or `None` for `EOFError`.
pub type InputFn = Box<dyn FnMut() -> Option<String>>;

/// `User(callback, error, auto_accept, quiet)`.
pub struct User {
    /// `_fileout`: standard error.
    pub fileout: Box<dyn Write>,
    /// `_input`: Python's `input`.
    pub input: InputFn,
    /// `error_function`: `notify_error` delegates to it when given.
    pub error_function: Option<ErrorFn>,
    /// `callback_function`.
    pub callback_function: Option<CallbackFn>,
    /// `auto_accept`: `prompt` answers yes without asking.
    pub auto_accept: bool,
    /// `quiet`: the progress methods and the default callback write nothing.
    pub quiet: bool,
    pub steps: i64,
    pub current_step: i64,
}

/// Python's `input()` on standard input.
pub fn stdin_input() -> Option<String> {
    let mut line = String::new();
    match std::io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line.trim_end_matches(['\n', '\r']).to_owned()),
    }
}

impl User {
    /// `User(auto_accept=..., quiet=...)`, writing to standard error and reading standard input.
    pub fn new(auto_accept: bool, quiet: bool) -> Self {
        User::with_io(
            auto_accept,
            quiet,
            Box::new(std::io::stderr()),
            Box::new(stdin_input),
        )
    }

    /// `User(...)` with other streams, as the tests replace `_fileout` and `_input`.
    pub fn with_io(
        auto_accept: bool,
        quiet: bool,
        fileout: Box<dyn Write>,
        input: InputFn,
    ) -> Self {
        User {
            fileout,
            input,
            error_function: None,
            callback_function: None,
            auto_accept,
            quiet,
            steps: 0,
            current_step: 0,
        }
    }

    fn write(&mut self, text: &str) {
        let _ = self.fileout.write_all(text.as_bytes());
        let _ = self.fileout.flush();
    }

    /// `begin_progress`.
    pub fn begin_progress(&mut self, _title: &str, message: &str, steps: i64) {
        if self.quiet {
            return;
        }
        self.steps = steps;
        self.current_step = 0;
        self.display_progress(false);
        self.write(message);
    }

    /// `step_progress`.
    pub fn step_progress(&mut self) {
        if self.quiet {
            return;
        }
        self.current_step += 1;
        self.display_progress(false);
    }

    /// `end_progress`.
    pub fn end_progress(&mut self) {
        if self.quiet {
            return;
        }
        self.display_progress(true);
    }

    /// `display_progress`.
    pub fn display_progress(&mut self, end: bool) {
        if end {
            self.steps = 1;
            self.current_step = 1;
        }
        if self.steps == 0 {
            self.current_step = self.current_step.rem_euclid(4);
            let spin = SPINNER[self.current_step as usize];
            self.write(&format!("\r  {spin}  "));
        } else {
            let percent = (self.current_step as f64 / self.steps as f64 * 100.0) as i64;
            self.write(&format!("\r{percent:3}% "));
        }
        if end {
            self.write("\n");
        }
    }

    /// `UserBase.progress`: `begin_progress`, the body, then `end_progress`, which runs even when the body fails.
    pub fn progress<R>(
        &mut self,
        title: &str,
        message: &str,
        steps: i64,
        body: impl FnOnce(&mut User) -> R,
    ) -> R {
        self.begin_progress(title, message, steps);
        let result = body(self);
        self.end_progress();
        result
    }

    /// `UserBase.callback`.
    pub fn callback(&mut self, percentage: i64, text: Option<&str>) {
        if let Some(f) = self.callback_function.as_mut() {
            f(percentage, text);
        } else {
            self.default_callback(percentage, text);
        }
    }

    /// `UserBase._default_callback`; nothing when quiet.
    fn default_callback(&mut self, percentage: i64, text: Option<&str>) {
        if self.quiet {
            return;
        }
        match text {
            None => self.write(&format!("\r{percentage:02}%")),
            Some(text) => self.write(&format!("\r{percentage:02}% {text}")),
        }
    }

    /// `prompt`. With no answer, Gramps returns `default == accept_label`, a boolean compared to a string: always false, kept.
    pub fn prompt(
        &mut self,
        title: &str,
        message: &str,
        accept_label: &str,
        reject_label: &str,
        default_label: Option<&str>,
    ) -> bool {
        if self.auto_accept {
            return true;
        }
        let mut accept_text = accept_label.replace('_', "");
        let mut reject_text = reject_label.replace('_', "");
        if default_label.is_none() || default_label == Some(accept_label) {
            accept_text = format!("[{accept_text}]");
        } else {
            reject_text = format!("[{reject_text}]");
        }
        let text = format!("{title}\n{message} ({accept_text}/{reject_text}): ");
        self.write(&text);
        self.write("\n");
        let reply = (self.input)().unwrap_or_default();
        if reply.is_empty() {
            false
        } else {
            reply == accept_label
        }
    }

    /// `warn`.
    pub fn warn(&mut self, title: &str, warning: &str) {
        self.write(&format!("{title}\n{warning}\n"));
    }

    /// `notify_error`.
    pub fn notify_error(&mut self, title: &str, error: &str) {
        if let Some(f) = self.error_function.as_mut() {
            f(title, error);
        } else {
            self.write(&format!("{title}\n{error}\n"));
        }
    }

    /// `notify_db_error`.
    pub fn notify_db_error(&mut self, error: &str) {
        let title = tr("Low level database corruption detected");
        let text = saga_i18n::own(
            "Gramps has detected a problem in the underlying database. This can sometimes be repaired from the Family Tree Manager. Select the database and click on the Repair button",
        );
        self.notify_error(&title, &format!("{text}\n\n{error}"));
    }

    /// `notify_db_repair`.
    pub fn notify_db_repair(&mut self, error: &str) {
        let title = tr("Error detected in database");
        let text = saga_i18n::own("Gramps has detected an error in the database. This can usually be resolved by running the \"Check and Repair Database\" tool.\n\nIf this problem continues to exist after running this tool, please file a bug report at %(gramps_bugtracker_url)s\n\n")
            .replace("%(gramps_bugtracker_url)s", URL_BUGHOME);
        self.notify_error(&title, &format!("{text}{error}\n\n"));
    }

    /// `info`.
    pub fn info(&mut self, msg1: &str, infotext: &str) {
        self.write(&format!("{msg1} {infotext}\n"));
    }
}
