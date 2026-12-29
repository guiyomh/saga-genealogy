//! Several computers editing one tree (`crate::sharing::collaboration`, a Saga addition, `port/notes.md`, M9): the changes made here go to the others, theirs are written here, and what someone is editing is held for them.
//!
//! The computer that shares the tree keeps the order: a guest's change is written there first, then on the guest's own copy. Both sides hear of their own changes through the watch of the database (`saga_db::changes`), so that every editor, dialog and tool goes through it.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use saga_db::changes::{Change, Refused, Watch};
use saga_model::baseobj::Handle;
use saga_net::share::Refusal;
use saga_net::share::client::Visit;
use saga_net::share::server::Host;
use serde_json::Value;

use crate::i18n::tr;
use crate::sharing::shared_media::HostMedia;

/// Why something is refused, for the user.
pub(crate) fn refusal_text(refusal: &Refusal) -> String {
    match refusal {
        Refusal::Locked(name) => {
            tr("%s is editing this record. You can change it as soon as they have finished.")
                .replace("%s", name)
        }
        Refusal::Changed => {
            tr("Someone has just changed this record. Close it, then open it again.")
        }
        Refusal::ReadOnly => tr("You can read this tree, not change it."),
        Refusal::Media => tr(
            "The computer that shares the tree does not have one of these media files. Take it off, then add it again.",
        ),
        Refusal::Kind => tr("Saga takes PDF files, and JPEG, PNG, TIFF, WebP, GIF and BMP images."),
        Refusal::TooLong => tr("The file is too long: %d MB at most.").replace(
            "%d",
            &(saga_net::share::MAX_FILE / (1024 * 1024)).to_string(),
        ),
        Refusal::NotKept => tr("The file could not be written. The disk may be full."),
        Refusal::Earlier => tr(
            "The computer that shares the tree has an earlier version of Saga, which takes no image from the others.",
        ),
        Refusal::Busy => tr("The computer that shares the tree is busy. Try again in a moment."),
        Refusal::Cut => tr(
            "The connection is lost. What you typed stays here: save it when the connection is back.",
        ),
        Refusal::Revoked => tr("You are not invited to this tree any more. Ask for a new code."),
    }
}

pub(crate) fn handles(change: &Change) -> Vec<Handle> {
    change.objects.iter().map(|o| o.handle.clone()).collect()
}

/// A change for those who only have to write it: without what was there before.
pub(crate) fn told(change: &Change) -> Value {
    let mut value = change.to_json();
    for object in value["objects"].as_array_mut().into_iter().flatten() {
        object["old"] = Value::Null;
    }
    value
}

/// The changes made on the computer that shares the tree.
#[derive(Debug)]
pub(crate) struct HostWatch(pub(crate) Arc<Host>, pub(crate) Arc<HostMedia>);

impl Watch for HostWatch {
    fn ask(&mut self, change: &Change) -> Result<(), Refused> {
        let answer = self.0.start_change(None, handles(change));
        answer.map_err(|refusal| Refused(refusal_text(&refusal)))
    }

    fn done(&mut self, change: &Change, written: bool) {
        if written {
            self.1.written(change);
        }
        self.0.end_change(
            None,
            (written && !change.batch).then(|| told(change)).as_ref(),
        );
        if written && change.batch {
            self.0.changed();
        }
    }
}

/// What a guest's watch and window both know.
#[derive(Debug, Default)]
pub(crate) struct Link {
    /// The connection is lost.
    pub(crate) cut: bool,
    /// The numbers of the changes made here, already written on the copy.
    pub(crate) own: BTreeSet<u64>,
    /// The change sent when the connection was lost: whether it was written is known when it is back.
    pub(crate) unanswered: Option<Change>,
}

/// The changes made by a guest.
#[derive(Debug)]
pub(crate) struct GuestWatch {
    pub(crate) visit: Rc<Visit>,
    pub(crate) link: Rc<RefCell<Link>>,
    /// The change allowed last.
    pub(crate) number: u64,
}

impl Watch for GuestWatch {
    fn ask(&mut self, change: &Change) -> Result<(), Refused> {
        if change.batch {
            return Err(Refused(tr(
                "This changes the whole tree: it can only be done on the computer that shares it.",
            )));
        }
        let cut = self.link.borrow().cut;
        let answer = if cut {
            Err(Refusal::Cut)
        } else {
            self.visit.change(&change.to_json())
        };
        let mut link = self.link.borrow_mut();
        if answer == Err(Refusal::Cut) && !link.cut {
            link.unanswered = Some(change.clone());
        }
        self.number = answer.map_err(|refusal| Refused(refusal_text(&refusal)))?;
        link.own.insert(self.number);
        Ok(())
    }

    fn done(&mut self, _: &Change, written: bool) {
        if !written {
            // It is told to everyone, this computer too: it is then written as someone else's.
            self.link.borrow_mut().own.remove(&self.number);
        }
    }
}
