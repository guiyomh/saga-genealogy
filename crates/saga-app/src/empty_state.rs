//! The empty state of a view (D30): one sentence, one main action and an import shortcut, as every view of a tree without these objects shows it. Gramps has no such page: its views of an empty tree are empty lists (gramps/gui/viewmanager.py). A Saga addition, recorded in `port/notes.md`, M7. The empty tree (D30, [`empty_tree`]) offers to add the first person, who becomes the home person ([`first_person_saved`]), another Saga addition.

use gpui::{App, ClickEvent, FontWeight, Role, Window, div, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::{fonts, theme};

/// What an action of the empty state does.
pub type Action = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// What an empty view says.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EmptyState {
    /// The title ("No event yet").
    pub title: String,
    /// The sentence under it.
    pub text: String,
    /// The main action's label ("+ Add an event"), shown when the view gives the action.
    pub action: Option<String>,
    /// The numbered next steps, for the empty tree.
    pub steps: Vec<String>,
}

/// Draw an empty state; `action` is the main action, `import` the import shortcut.
pub fn render(
    state: &EmptyState,
    action: Option<Action>,
    import: Option<Action>,
) -> impl IntoElement {
    let mut buttons = div().flex().gap_3();
    if let (Some(label), Some(action)) = (state.action.clone(), action) {
        buttons = buttons.child(
            div()
                .id("empty-action")
                .debug_selector(|| "empty-action".to_owned())
                .role(Role::Button)
                .aria_label(label.clone())
                .px_5()
                .py_2()
                .rounded(px(12.))
                .bg(rgb(theme::ACCENT))
                .text_color(rgb(theme::PANEL))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .on_click(action)
                .child(label),
        );
    }
    if let Some(import) = import {
        let label = tr("Import a file…");
        buttons = buttons.child(
            div()
                .id("empty-import")
                .role(Role::Button)
                .aria_label(label.clone())
                .px_5()
                .py_2()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .text_color(rgb(theme::INK))
                .text_size(px(14.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(import)
                .child(label),
        );
    }
    div()
        .id("empty-state")
        .role(Role::Main)
        .flex_1()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_4()
        .p_8()
        .child(
            div()
                .font_family(fonts::TITLE)
                .text_size(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(state.title.clone()),
        )
        .child(
            div()
                .max_w(px(520.))
                .text_size(px(14.))
                .text_color(rgb(theme::MUTED))
                .text_center()
                .child(state.text.clone()),
        )
        .child(buttons)
        .when(!state.steps.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .pt_4()
                    .max_w(px(520.))
                    .children(state.steps.iter().enumerate().map(|(i, step)| {
                        div()
                            .flex()
                            .gap_3()
                            .text_size(px(13.))
                            .text_color(rgb(theme::INK))
                            .child(
                                div()
                                    .size(px(22.))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(rgb(theme::ACCENT_TINT))
                                    .text_color(rgb(theme::ACCENT))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.))
                                    .child((i + 1).to_string()),
                            )
                            .child(step.clone())
                    })),
            )
        })
}

/// What the empty tree (D30) says: its title, why to start with one person, the main action and the next steps.
pub fn empty_tree(title: &str) -> EmptyState {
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
pub fn render_empty_tree(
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

/// The first person of a tree becomes its home person (D30): after `handle` is saved, a tree without a home person whose only person it is takes it as home person. A Saga addition: Gramps never sets the home person by itself. Like Gramps' Set Home Person (`set_default_person_handle`), it is the tree's metadata, outside the undo history. Returns whether the home person was set.
pub fn first_person_saved(db: &mut saga_db::DbGeneric, handle: &str) -> bool {
    let has_home = db
        .get_default_handle()
        .is_some_and(|h| !h.is_empty() && db.has_handle(saga_db::dbconst::ObjKey::Person, &h));
    if has_home || db.get_number_of(saga_db::dbconst::ObjKey::Person) != 1 {
        return false;
    }
    if !db.has_handle(saga_db::dbconst::ObjKey::Person, handle) {
        return false;
    }
    db.set_default_person_handle(Some(handle));
    true
}
