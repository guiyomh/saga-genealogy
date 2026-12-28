//! The page of a tree without a person, in the main window.

use gpui::prelude::*;

use crate::i18n::tr;
use crate::ui::empty_state::{Action, EmptyState, render};

/// What the empty tree (D30) says: its title, why to start with one person, the main action and the next steps.
pub(super) fn empty_tree(title: &str) -> EmptyState {
    EmptyState {
        title: tr("“%s” is empty").replace("%s", title),
        text: tr(
            "Start with yourself or with the ancestor you know best: Saga will make this person the home person, and the tree will grow from them.",
        ),
        action: Some(tr("+ Add the first person")),
        steps: vec![
            tr("Add the parents from the person's sheet, then the brothers and sisters."),
            tr("For each date, note where it comes from: a source and its confidence."),
            tr("Attach the photographs of records to the events: they show as thumbnails."),
        ],
    }
}

/// The empty tree's page in the workspace: "Add the first person" opens the person editor, "Import a file…" the import into the tree.
pub(super) fn render_empty_tree(
    ws: &crate::shell::Workspace,
    cx: &mut gpui::Context<crate::shell::Workspace>,
) -> gpui::AnyElement {
    let title = ws.tree().map(|t| t.title.clone()).unwrap_or_default();
    let writable = ws.tree().is_some_and(|t| !t.readonly);
    let add: Option<Action> = writable.then(|| -> Action {
        Box::new(cx.listener(|this, _, window, cx| this.edit_person(None, window, cx)))
    });
    let import: Option<Action> = writable.then(|| -> Action {
        Box::new(cx.listener(|this, _, window, cx| this.import_dialog(window, cx)))
    });
    render(&empty_tree(&title), add, import).into_any_element()
}

/// The tree has no people: the person view shows the empty tree (D30).
pub fn is_empty_tree(ws: &crate::shell::Workspace) -> bool {
    ws.tree().is_some_and(|t| t.people.is_empty())
}
