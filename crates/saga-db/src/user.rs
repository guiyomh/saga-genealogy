//! Port of gramps/gen/user.py: the progress part of `UserBase`, which the importers and exporters report to.
//!
//! Gramps hands every importer and exporter a `User` (`gramps/cli/user.py` on the command line, `gramps/gui/user.py` in the GUI). The importers and exporters report their progress through `user.callback(percentage, text)`, by way of `UpdateCallback` (`crate::updatecallback`); `begin_progress`, `step_progress` and `end_progress` are the progress meter of the other long operations. [`User`] is that interface, in `saga-db` so that `saga-xml` and `saga-gedcom` share it; every method does nothing by default, so a caller that passes [`NoUser`] sees what it saw before the hook.
//!
//! Deviations (`port/notes.md`, M7): only the progress methods are here (the prompts, warnings and errors are returned by the importers, as in M3 and M4); [`User::cancelled`] is a Saga addition, the "Cancel" of Gramps' `ProgressMeter` (`get_cancelled`, gramps/gui/utils.py), which the importers read where they report progress.

/// `UserBase`: how a long operation talks to the user.
pub trait User {
    /// `begin_progress(title, message, steps)`: start showing a progress meter; `steps` 0 means the end is unknown.
    fn begin_progress(&mut self, _title: &str, _message: &str, _steps: i64) {}

    /// `step_progress`: advance the progress meter.
    fn step_progress(&mut self) {}

    /// `end_progress`: stop showing the progress meter.
    fn end_progress(&mut self) {}

    /// `callback(percentage, text)`: show a percentage, with a text when there is one.
    fn callback(&mut self, _percentage: i64, _text: Option<&str>) {}

    /// Whether the user asked to stop (Saga; `ProgressMeter.get_cancelled` of gramps/gui/utils.py).
    fn cancelled(&self) -> bool {
        false
    }
}

/// A user who is shown nothing: the importers and exporters as they were before the hook.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoUser;

impl User for NoUser {}

impl<T: User + ?Sized> User for &mut T {
    fn begin_progress(&mut self, title: &str, message: &str, steps: i64) {
        (**self).begin_progress(title, message, steps);
    }

    fn step_progress(&mut self) {
        (**self).step_progress();
    }

    fn end_progress(&mut self) {
        (**self).end_progress();
    }

    fn callback(&mut self, percentage: i64, text: Option<&str>) {
        (**self).callback(percentage, text);
    }

    fn cancelled(&self) -> bool {
        (**self).cancelled()
    }
}

/// `UserBase.progress(title, message, steps)`: the context manager, as a function. `begin_progress`, then `f` with a step function, then `end_progress`, whatever `f` returns.
pub fn progress<R>(
    user: &mut dyn User,
    title: &str,
    message: &str,
    steps: i64,
    f: impl FnOnce(&mut dyn FnMut()) -> R,
) -> R {
    user.begin_progress(title, message, steps);
    let result = {
        let mut step = || user.step_progress();
        f(&mut step)
    };
    user.end_progress();
    result
}
