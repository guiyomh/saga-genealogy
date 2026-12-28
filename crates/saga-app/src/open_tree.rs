//! What a screen reads of the open tree when it computes: the main window gives it an [`OpenTree`], so that the screen does not know the window.
//!
//! A Saga addition, not a port.

use std::rc::Rc;

use gpui::App;

use crate::session::Tree;

/// The tree open now, with what is shown of it.
pub struct Opened<'a> {
    pub tree: &'a Tree,
    /// The handle of the active person.
    pub person: Option<&'a str>,
    /// The handle of the family shown.
    pub family: Option<&'a str>,
}

type Read = dyn for<'a> Fn(&'a App) -> Option<Opened<'a>>;

/// Reads what the main window has open, at the time of the call: another tree may be open at the next one, or none.
#[derive(Clone)]
pub struct OpenTree(Rc<Read>);

impl OpenTree {
    pub fn new(read: impl for<'a> Fn(&'a App) -> Option<Opened<'a>> + 'static) -> Self {
        OpenTree(Rc::new(read))
    }

    /// What is open. As any reading of an entity, it panics while the main window is being changed.
    pub fn read<'a>(&self, cx: &'a App) -> Option<Opened<'a>> {
        (self.0)(cx)
    }

    /// The tree alone.
    pub fn tree<'a>(&self, cx: &'a App) -> Option<&'a Tree> {
        self.read(cx).map(|opened| opened.tree)
    }
}
