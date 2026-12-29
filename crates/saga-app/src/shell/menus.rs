//! The menu bar, its actions, and the main window that answers them.

use gpui::{
    Action, App, Global, Menu, MenuItem, SystemMenuType, WeakEntity, WindowHandle, actions,
};
use gpui_component::Root;
use gpui_component::input::Copy;

use crate::i18n::{menu_label, tr};
use crate::session;
use crate::shell::Workspace;

actions!(
    saga,
    [
        Quit,
        NewTree,
        OpenTree,
        CloseTree,
        ClearRecent,
        ImportFile,
        ExportFile,
        RenameTree,
        Undo,
        Redo,
        AddPerson,
        EditPerson,
        AddEvent,
        DeletePerson,
        SetHomePerson,
        Search,
        About,
        CheckForUpdates,
        OpenPreferences,
        GoBack,
        GoForward,
        GoHome
    ]
);

/// File > Open Recent > one tree.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = saga, no_json)]
pub struct OpenRecent {
    pub path: String,
}

/// The application's state: the main window's workspace.
#[derive(Default)]
pub struct SagaApp {
    pub workspace: Option<WeakEntity<Workspace>>,
    pub window: Option<WindowHandle<Root>>,
}

impl Global for SagaApp {}

/// Run `f` on the main window's workspace, if it is open.
pub(crate) fn with_workspace(
    cx: &mut App,
    f: impl FnOnce(&mut Workspace, &mut gpui::Window, &mut gpui::Context<Workspace>) + 'static,
) {
    // A menu item or a shortcut is dispatched while GPUI updates the window, which cannot be updated again from its handler (`window.update` fails, and the action did nothing): the workspace runs it right after.
    cx.defer(move |cx| {
        let state = cx.global::<SagaApp>();
        let (Some(workspace), Some(window)) = (
            state.workspace.as_ref().and_then(WeakEntity::upgrade),
            state.window,
        ) else {
            return;
        };
        let _ = window.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| f(ws, window, cx));
        });
    });
}

/// The menu bar: Saga, File, Edit, View, Go (Gramps' navigation menu), Window, Help. Rebuilt when the recent trees change, and after each change of the tree: Undo and Redo name the transaction they undo or redo, as Gramps' `undo_callback` and `redo_callback` set them.
pub fn set_menus(cx: &mut App) {
    let workspace = cx
        .try_global::<SagaApp>()
        .and_then(|state| state.workspace.as_ref())
        .and_then(WeakEntity::upgrade);
    let ((undo, redo), can_delete, can_add, can_search, busy) = workspace
        .map(|ws| {
            let ws = ws.read(cx);
            (
                ws.undo_labels(),
                ws.selected().is_some() && ws.tree().is_some_and(|t| !t.readonly),
                ws.tree().is_some_and(|t| !t.readonly),
                ws.tree().is_some(),
                ws.busy(),
            )
        })
        .unwrap_or(((None, None), false, false, false, false));
    let recent = session::recent_trees();
    let mut recent_items: Vec<MenuItem> = recent
        .iter()
        .map(|item| {
            MenuItem::action(
                item.name.clone(),
                OpenRecent {
                    path: item.path.clone(),
                },
            )
        })
        .collect();
    if !recent_items.is_empty() {
        recent_items.push(MenuItem::separator());
    }
    recent_items.push(MenuItem::action(tr("Clear Menu"), ClearRecent).disabled(recent.is_empty()));
    cx.set_menus([
        Menu::new("Saga").items([
            MenuItem::action(tr("About Saga"), About),
            MenuItem::action(tr("Check for Updates…"), CheckForUpdates),
            MenuItem::separator(),
            MenuItem::action(tr("Preferences…"), OpenPreferences),
            MenuItem::separator(),
            MenuItem::os_submenu(tr("Services"), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(tr("Quit Saga"), Quit),
        ]),
        Menu::new(tr("File")).items([
            MenuItem::action(tr("New Family Tree…"), NewTree),
            MenuItem::action(tr("Open…"), OpenTree),
            MenuItem::submenu(Menu::new(tr("Open Recent")).items(recent_items)),
            MenuItem::separator(),
            MenuItem::action(tr("Close"), CloseTree),
            MenuItem::separator(),
            MenuItem::action(tr("Rename Family Tree…"), RenameTree).disabled(!can_add || busy),
            MenuItem::separator(),
            MenuItem::action(tr("Import…"), ImportFile).disabled(busy),
            MenuItem::action(tr("Export…"), ExportFile).disabled(!can_search || busy),
        ]),
        Menu::new(menu_label("_Edit")).items([
            MenuItem::action(undo.clone().unwrap_or_else(|| tr("Undo")), Undo)
                .disabled(undo.is_none()),
            MenuItem::action(redo.clone().unwrap_or_else(|| tr("Redo")), Redo)
                .disabled(redo.is_none()),
            MenuItem::separator(),
            MenuItem::action(tr("Copy"), Copy),
            MenuItem::separator(),
            MenuItem::action(tr("Add Person…"), AddPerson).disabled(!can_add),
            MenuItem::action(tr("Edit Person…"), EditPerson).disabled(!can_delete),
            MenuItem::action(tr("Add Event…"), AddEvent).disabled(!can_delete),
            MenuItem::separator(),
            MenuItem::action(tr("Delete Person…"), DeletePerson).disabled(!can_delete),
            MenuItem::separator(),
            MenuItem::action(menu_label("Set _Home Person"), SetHomePerson).disabled(!can_delete),
            MenuItem::separator(),
            MenuItem::action(tr("Search…"), Search).disabled(!can_search),
        ]),
        Menu::new(tr("View")),
        Menu::new(menu_label("_Go")).items([
            MenuItem::action(menu_label("_Back"), GoBack),
            MenuItem::action(menu_label("_Forward"), GoForward),
            MenuItem::separator(),
            MenuItem::action(menu_label("_Home"), GoHome),
        ]),
        Menu::new(tr("Window")),
        Menu::new(tr("Help")).items([MenuItem::action(tr("About Saga"), About)]),
    ]);
}
