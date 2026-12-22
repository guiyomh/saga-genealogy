//! Port of gramps/gen/updatecallback.py: `UpdateCallback`, which calls `user.callback` every so often during a long operation.
//!
//! The importers and exporters of Gramps derive from it (`UpdateCallback.__init__(self, user.callback)`); here they hold one. Gramps chooses `update_empty` when the callback is not callable; `user.callback` always is, so `update` is always `update_real`, and [`crate::user::NoUser`] does nothing with what it gets.
//!
//! Deviation (`port/notes.md`, M7): [`UpdateCallback::cancelled`] passes on the user's [`crate::user::User::cancelled`], for the importers, which stop there.

use std::time::Instant;

use crate::user::User;

/// `UpdateCallback(callback, interval=1)`.
pub struct UpdateCallback<'a> {
    user: Box<dyn User + 'a>,
    /// `interval`: the most seconds between two calls, `0` for no limit.
    pub interval: f64,
    pub count: usize,
    pub oldval: i64,
    oldtime: Option<Instant>,
    pub text: String,
    /// `total`, a float as in Python (the GEDCOM export counts notes by fractions).
    pub total: f64,
}

impl std::fmt::Debug for UpdateCallback<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateCallback")
            .field("count", &self.count)
            .field("oldval", &self.oldval)
            .field("text", &self.text)
            .field("total", &self.total)
            .finish_non_exhaustive()
    }
}

impl<'a> UpdateCallback<'a> {
    /// `UpdateCallback(user.callback)`, with the default interval of one second.
    pub fn new(user: Box<dyn User + 'a>) -> Self {
        Self::with_interval(user, 1.0)
    }

    /// `UpdateCallback(user.callback, interval)`.
    pub fn with_interval(user: Box<dyn User + 'a>, interval: f64) -> Self {
        UpdateCallback {
            user,
            interval,
            count: 0,
            oldval: 0,
            oldtime: None,
            text: String::new(),
            total: 1.0,
        }
    }

    /// The user the callback reports to.
    pub fn user(&mut self) -> &mut (dyn User + 'a) {
        &mut *self.user
    }

    /// `reset(text)`: the count back to zero.
    pub fn reset(&mut self, text: &str) {
        self.count = 0;
        self.oldval = -1;
        self.oldtime = None;
        self.text = text.to_owned();
    }

    /// `set_text(text)`.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_owned();
        self.oldval = -1;
    }

    /// `set_total(total)`: a total of 0 becomes 1 (Gramps logs a warning).
    pub fn set_total(&mut self, total: f64) {
        self.total = if total == 0.0 { 1.0 } else { total };
    }

    /// `update(count)` (`update_real`): count one more step, or set the count, and call the user when the percentage changed or a second has passed.
    pub fn update(&mut self, count: Option<usize>) {
        self.count += 1;
        let count = count.unwrap_or(self.count);
        let newval = (100.0 * count as f64 / self.total) as i64;
        let now = Instant::now();
        let time_has_come = self.interval > 0.0
            && self
                .oldtime
                .is_none_or(|old| now.duration_since(old).as_secs_f64() > self.interval);
        if newval != self.oldval || time_has_come {
            let text = (!self.text.is_empty()).then_some(self.text.as_str());
            self.user.callback(newval, text);
            self.oldval = newval;
            self.oldtime = Some(now);
        }
    }

    /// Whether the user asked to stop (Saga).
    pub fn cancelled(&self) -> bool {
        self.user.cancelled()
    }
}

impl Default for UpdateCallback<'_> {
    /// A callback to [`crate::user::NoUser`].
    fn default() -> Self {
        UpdateCallback::new(Box::new(crate::user::NoUser))
    }
}
