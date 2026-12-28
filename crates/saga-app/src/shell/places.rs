//! Several places at once, and those that look alike: the main window answers the screens of `crate::places`.

use gpui::{AppContext, Context, Entity, Window};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_usecases::places;

use crate::places::alike_view::{AlikeEvent, AlikeView};
use crate::places::places_view::{Action, PlacesDialog, PlacesEvent, Question};
use crate::shell::Workspace;
use crate::shell::section::Section;
use crate::tools::model::ToolId;

impl Workspace {
    /// The page of the places that look alike, when it is open.
    pub fn alike_places(&self) -> Option<&Entity<AlikeView>> {
        self.alike_places
            .as_ref()
            .filter(|_| self.section() == Section::Places)
    }

    pub(crate) fn open_alike_places(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|_| AlikeView::default());
        cx.subscribe_in(&view, window, |this, _, event: &AlikeEvent, window, cx| {
            match event {
                AlikeEvent::Back => {
                    this.alike_places = None;
                    this.refresh_section(cx);
                }
                AlikeEvent::Merge(handles) => {
                    this.ask_about_places(Action::Merge, handles.clone(), window, cx)
                }
                AlikeEvent::Different(handles) => {
                    this.note_places(|db| places::set_distinct(db, handles), cx)
                }
                AlikeEvent::Forget => this.note_places(places::forget_distinct, cx),
            }
            cx.notify();
        })
        .detach();
        self.alike_places = Some(view);
        self.refresh_alike_places(cx);
        cx.notify();
    }

    /// Write which places are different, then propose again. It is no change of the tree: the list of places is told by hand to count again.
    fn note_places(&mut self, write: impl FnOnce(&mut DbGeneric), cx: &mut Context<Self>) {
        if let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) {
            write(&mut tree.db);
        }
        if let Some(list) = self.list(Section::Places) {
            list.update(cx, |list, _| list.invalidate());
        }
        self.refresh_section(cx);
    }

    /// Search again, after a change of the tree.
    pub(crate) fn refresh_alike_places(&self, cx: &mut Context<Self>) {
        if let (Some(tree), Some(view)) = (&self.tree, self.alike_places()) {
            view.update(cx, |view, cx| view.load(&tree.db, cx));
        }
    }
}

impl Workspace {
    /// Open "Tidy the places", with a link back to the places.
    pub(crate) fn tidy_places(&mut self, cx: &mut Context<Self>) {
        self.set_section(Section::Tools, cx);
        self.tools_view().clone().update(cx, |tools, cx| {
            tools.open(ToolId::NormalizePlaces, cx);
            tools.from_places = true;
        });
        cx.notify();
    }

    /// The dialog of the places ticked, open over the window.
    pub fn places_dialog(&self) -> Option<&Entity<PlacesDialog>> {
        self.places_dialog.as_ref()
    }

    /// Ask what `action` needs to know about the places ticked.
    pub(crate) fn open_places_dialog(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.list(Section::Places) else {
            return;
        };
        let handles = view.read(cx).checked_handles();
        self.ask_about_places(action, handles, window, cx);
    }

    /// Ask what `action` needs to know about these places, in a dialog over the window.
    fn ask_about_places(
        &mut self,
        action: Action,
        handles: Vec<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree().is_none_or(|t| t.readonly) || !self.hold(handles.clone(), window, cx) {
            return;
        }
        let Some(tree) = self.tree() else {
            return;
        };
        let mut dialog = None;
        let view = cx.new(|cx| {
            let made = PlacesDialog::new(&tree.db, action, &handles, window, cx);
            dialog = Some(made.is_some());
            made.unwrap_or(PlacesDialog {
                items: Vec::new(),
                question: Question::Delete { kept: Vec::new() },
            })
        });
        if dialog != Some(true) {
            return;
        }
        cx.subscribe_in(&view, window, |this, _, event: &PlacesEvent, window, cx| {
            match event {
                PlacesEvent::Cancel => this.places_dialog = None,
                PlacesEvent::Done => this.places_done(window, cx),
            }
            cx.notify();
        })
        .detach();
        if let Question::PutIn { query, .. } = &view.read(cx).question {
            let query = query.clone();
            query.update(cx, |state, cx| state.focus(window, cx));
        }
        self.places_dialog = Some(view);
        cx.notify();
    }

    /// Do what the dialog asks, then untick the places and show the one kept.
    pub fn places_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(dialog), Some(tree)) = (self.places_dialog.take(), &mut self.tree) else {
            return;
        };
        let dialog = dialog.read(cx);
        let result = dialog.apply(&mut tree.db);
        let kept = match &dialog.question {
            Question::Merge { keep, .. } => Some(dialog.items[*keep].handle.clone()),
            _ => None,
        };
        if self.saved(result, window, cx)
            && let Some(view) = self.list(Section::Places).cloned()
        {
            view.update(cx, |view, cx| {
                view.clear_checks(cx);
                if let Some(kept) = kept {
                    view.select(&kept, cx);
                }
            });
        }
    }
}
