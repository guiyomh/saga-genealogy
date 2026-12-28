//! The changes an AI assistant makes to the open tree (`saga mcp --write`), over `saga_net::assistant` and `saga_usecases::assistant`. A Saga addition (`port/notes.md`, M9).
//!
//! The user accepted them in the assistant's program: they are written here as what the user does, and undone the same way.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{TryRecvError, channel};
use std::time::Duration;

use gpui::Context;
use saga_db::DbError;
use saga_db::changes::Change;
use saga_net::assistant::{Door, Proposal, Refusal, Saved};

use crate::i18n::tr;
use crate::sharing::collaboration::Role;
use crate::sharing::joint_editing::handles;
use crate::shell::Workspace;

/// Between two looks at what an assistant sent.
const POLL: Duration = Duration::from_millis(200);

impl Workspace {
    /// Let the assistants of this computer change the tree that has just opened. A tree that cannot be written has no door, nor the copy of one that another computer shares.
    pub(crate) fn open_assistant_door(&mut self, cx: &mut Context<Self>) {
        self.assistant_door = None;
        let Some(tree) = self.tree.as_ref().filter(|tree| !tree.readonly) else {
            return;
        };
        if matches!(self.collaboration.role, Role::Guest(_)) {
            return;
        }
        let path: PathBuf = tree.path.clone();
        let (proposals, received) = channel();
        match Door::open(&path, proposals) {
            Ok(door) => self.assistant_door = Some(door),
            // An assistant then asks to close the tree.
            Err(error) => return log::warn!("the assistants' door: {error}"),
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                let proposal = match received.try_recv() {
                    Ok(proposal) => proposal,
                    Err(TryRecvError::Empty) => continue,
                    // The door is closed.
                    Err(TryRecvError::Disconnected) => return,
                };
                let written = this.update(cx, |this, cx| {
                    if proposal.take() {
                        this.write_accepted(&path, proposal, cx);
                    }
                });
                if written.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Write the changes prepared for the tree at `path`, up to the first one refused, and show them.
    fn write_accepted(&mut self, path: &Path, proposal: Proposal, cx: &mut Context<Self>) {
        let mut messages = Vec::new();
        let refusal = self.write_each(path, &proposal, &mut messages, cx).err();
        proposal.answer(Saved {
            written: messages.len(),
            refusal,
        });
        let Some(last) = messages.last() else {
            return;
        };
        let text = match messages.len() {
            1 => tr("The AI assistant has changed the tree: %s").replace("%s", last),
            n => tr("The AI assistant has made %d changes in the tree.")
                .replace("%d", &n.to_string()),
        };
        self.changed(Some(last.clone()), cx);
        self.toast(text, cx);
    }

    fn write_each(
        &mut self,
        path: &Path,
        proposal: &Proposal,
        messages: &mut Vec<String>,
        cx: &mut Context<Self>,
    ) -> Result<(), Refusal> {
        let changes: Option<Vec<Change>> = proposal.changes.iter().map(Change::from_json).collect();
        let changes = changes.ok_or(Refusal::Changed)?;
        let edited = self.edited_or_kept(cx);
        // During an import the tree is closed.
        let tree = self.tree.as_mut().filter(|tree| tree.path == path);
        let tree = tree.ok_or(Refusal::Busy)?;
        if tree.readonly {
            return Err(Refusal::ReadOnly);
        }
        if changes
            .iter()
            .flat_map(handles)
            .any(|h| edited.contains(&h))
        {
            return Err(Refusal::Editing);
        }
        for change in changes {
            saga_usecases::assistant::write(&mut tree.db, &change).map_err(|error| {
                log::info!("the change of an assistant is refused: {error}");
                match error {
                    DbError::Changed => Refusal::Changed,
                    error => Refusal::Other(error.to_string()),
                }
            })?;
            messages.push(change.message);
        }
        Ok(())
    }
}
