//! Changing the media folder of the open tree: the question whether its files are to be moved there, then the move (`saga_usecases::media_folder`). A Saga addition.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    Context, IntoElement, ParentElement, Role, StatefulInteractiveElement, Styled, Window, div, px,
    rgb,
};
use saga_usecases::edit::SaveError;
use saga_usecases::media::MediaPaths;
use saga_usecases::media_folder::{self, Copied, Move};
use saga_usecases::settings;

use crate::failure::Failure;
use crate::i18n::tr;
use crate::shell::Workspace;
use crate::start::lock_dialog::{button, details, frame, heading};
use crate::start::updates::model::size_text;

/// Why the question is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reason {
    /// The tree opens, and Saga now keeps the files beside it.
    Opening,
    /// The folder is changed in the Preferences.
    Change,
    /// The Preferences say that files are still elsewhere.
    Rest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    Asked,
    Moving,
    Moved(usize),
    Failed(String),
}

/// The question, then the move.
pub(crate) struct MediaMove {
    tree: PathBuf,
    plan: Move,
    reason: Reason,
    stage: Stage,
}

impl MediaMove {
    fn title(&self) -> String {
        match &self.stage {
            Stage::Asked => tr("Move the images and documents of the tree?"),
            Stage::Moving => tr("Moving the files…"),
            Stage::Moved(_) => tr("The files are in the new folder"),
            Stage::Failed(_) => tr("The files were not moved"),
        }
    }

    fn text(&self) -> String {
        match &self.stage {
            Stage::Asked if self.reason == Reason::Opening => tr(
                "Saga now keeps the files of a tree in a folder beside it. Those of this tree are still in the folder where it kept them before.",
            ),
            Stage::Asked => tr("The files of this tree are in another folder."),
            Stage::Moving => tr("Your tree changes once all the files are copied."),
            Stage::Moved(count) => {
                tr("Files in the new folder: %d.").replace("%d", &count.to_string())
            }
            Stage::Failed(why) => why.clone(),
        }
    }

    /// What the user should know before answering.
    fn warning(&self) -> String {
        let mut told = Vec::new();
        let staying = self.plan.staying();
        if staying > 0 {
            told.push(
                tr("%d of these files are your own originals: they are copied, and stay where they are.")
                    .replace("%d", &staying.to_string()),
            );
        }
        if staying < self.plan.count() {
            told.push(tr(
                "Another tree that uses the same files will not find those that are moved.",
            ));
        }
        if self.reason == Reason::Change {
            told.push(tr(
                "Change without moving only if you have put the files in the new folder yourself.",
            ));
        }
        told.join(" ")
    }
}

impl Workspace {
    /// The files of a tree that Saga kept elsewhere before: offer to put them beside it, when it opens.
    pub(super) fn offer_media_folder(&mut self) {
        self.media_move = None;
        let Some(tree) = self.tree.as_ref().filter(|tree| !tree.readonly) else {
            return;
        };
        if let Some(plan) = media_folder::offer(&tree.db) {
            self.media_move = Some(MediaMove {
                tree: tree.path.clone(),
                plan,
                reason: Reason::Opening,
                stage: Stage::Asked,
            });
        }
    }

    /// The media folder set in the Preferences, `None` for the one beside the tree: at once when there is no file to take there, else once the user has answered.
    pub(super) fn change_media_folder(
        &mut self,
        setting: Option<String>,
        reason: Reason,
        cx: &mut Context<Self>,
    ) {
        if self.only_at_host(cx) {
            return;
        }
        let moving = |m: &MediaMove| m.stage == Stage::Moving;
        if self.media_move.as_ref().is_some_and(moving) {
            return;
        }
        let Some(tree) = self.tree.as_ref().filter(|tree| !tree.readonly) else {
            return;
        };
        match media_folder::plan(&tree.db, setting.as_deref()) {
            Ok(plan) if plan.is_empty() => {
                // Nothing to copy, but the paths that lead out of the folder follow.
                let done = self.finish_media_move(plan, Copied::default(), cx);
                if let Err(why) = done {
                    self.toast(why.0, cx);
                }
            }
            Ok(plan) => {
                self.media_move = Some(MediaMove {
                    tree: tree.path.clone(),
                    plan,
                    reason,
                    stage: Stage::Asked,
                });
            }
            // The path names a variable this computer does not have: it is kept as typed, as in Gramps.
            Err(_) => self.set_media_folder(setting.as_deref(), cx),
        }
        cx.notify();
    }

    fn set_media_folder(&mut self, setting: Option<&str>, cx: &mut Context<Self>) {
        if let Some(tree) = self.tree.as_mut() {
            settings::set_media_path(&mut tree.db, setting);
        }
        self.media_folder_changed(cx);
    }

    fn media_folder_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(tree) = &self.tree {
            let photos = MediaPaths::of(&tree.db);
            let thumbs = self.thumbs.clone();
            self.tree_view
                .update(cx, |view, _| view.set_photo_source(photos, thumbs));
        }
        self.changed(None, cx);
    }

    fn finish_media_move(
        &mut self,
        plan: Move,
        copied: Copied,
        cx: &mut Context<Self>,
    ) -> Result<usize, Failure> {
        let Some(tree) = self.tree.as_mut() else {
            return Ok(0);
        };
        let done = media_folder::finish(&mut tree.db, plan, copied).map_err(|e| why(&e))?;
        self.media_folder_changed(cx);
        Ok(done)
    }

    /// "Move the files": copied on a thread of their own, then the tree changes and the former ones go.
    pub fn move_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asked) = self.media_move.as_mut() else {
            return;
        };
        if asked.stage != Stage::Asked {
            return;
        }
        asked.stage = Stage::Moving;
        cx.notify();
        let (plan, path) = (asked.plan.clone(), asked.tree.clone());
        let asked = plan.clone();
        let rx = crate::background::thread(move || {
            let mut copied = Copied::default();
            media_folder::copy(&plan, &mut copied).map(|()| copied)
        });
        cx.spawn_in(window, async move |this, cx| {
            let every = Duration::from_millis(50);
            let copied = crate::background::answer(&rx, every, cx, |_| {}).await;
            let _ = this.update_in(cx, |ws, window, cx| {
                // The tree was closed meanwhile: the copies go, and nothing is changed.
                if ws.tree.as_ref().is_none_or(|tree| tree.path != path) {
                    return;
                }
                let done = match copied {
                    Some(Ok(copied)) => ws.finish_media_move(asked, copied, cx),
                    Some(Err(error)) => Err(why(&error)),
                    None => Err(Failure(tr("Could not copy the file"))),
                };
                if let Some(shown) = ws.media_move.as_mut() {
                    shown.stage = match done {
                        Ok(count) => Stage::Moved(count),
                        Err(why) => {
                            Stage::Failed(tr("Nothing was changed. %s").replace("%s", &why.0))
                        }
                    };
                }
                ws.refresh_preferences(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The files stay where they are: the folder changes without them, or the question is not asked again.
    pub fn leave_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asked) = self.media_move.take() else {
            return;
        };
        match asked.reason {
            Reason::Change => self.set_media_folder(asked.plan.setting.as_deref(), cx),
            Reason::Opening | Reason::Rest => {
                if let Some(tree) = self.tree.as_mut() {
                    media_folder::leave(&mut tree.db);
                }
            }
        }
        self.refresh_preferences(window, cx);
        cx.notify();
    }

    /// Close the question, or what came of it.
    pub fn close_media_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.media_move = None;
        // The field of the Preferences goes back to the folder of the tree.
        self.refresh_preferences(window, cx);
        cx.notify();
    }

    pub(super) fn render_media_move(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let shown = self.media_move.as_ref()?;
        let text = div()
            .text_size(px(14.))
            .text_color(rgb(0x3d474f))
            .child(shown.text())
            .into_any_element();
        let mut body = div().flex().flex_col().gap_4().child(heading(
            "🖼",
            0xe3efec,
            0x0b4f49,
            shown.title(),
            text,
        ));
        let mut buttons = div()
            .flex()
            .gap_2p5()
            .items_center()
            .pt_1()
            .child(div().flex_1());
        let close = cx.listener(|this, _, window, cx| this.close_media_move(window, cx));
        match shown.stage {
            Stage::Asked => {
                let count = format!("{} ({})", shown.plan.count(), size_text(shown.plan.size));
                body = body
                    .child(details(&[
                        (tr("Files"), count),
                        (tr("Present folder"), shown.plan.from.display().to_string()),
                        (tr("New folder"), shown.plan.to.display().to_string()),
                    ]))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(0x3d474f))
                            .child(shown.warning()),
                    );
                let (stay, later) = match shown.reason {
                    Reason::Opening => (Some(tr("Leave them there")), tr("Later")),
                    Reason::Change => (Some(tr("Change without moving")), tr("Cancel")),
                    Reason::Rest => (None, tr("Cancel")),
                };
                buttons = buttons
                    .child(button("media-move-later", later, false, false).on_click(close))
                    .children(stay.map(|text| {
                        button("media-move-leave", text, false, false).on_click(
                            cx.listener(|this, _, window, cx| this.leave_media(window, cx)),
                        )
                    }))
                    .child(
                        button("media-move-yes", tr("Move the files"), true, false).on_click(
                            cx.listener(|this, _, window, cx| this.move_media(window, cx)),
                        ),
                    );
            }
            Stage::Moving => {}
            Stage::Moved(_) | Stage::Failed(_) => {
                if matches!(shown.stage, Stage::Moved(_)) {
                    let to = shown.plan.to.display().to_string();
                    body = body.child(details(&[(tr("New folder"), to)]));
                }
                buttons = buttons
                    .child(button("media-move-close", tr("Close"), true, false).on_click(close));
            }
        }
        Some(frame(
            "media-move",
            shown.title(),
            Role::AlertDialog,
            640.,
            body.child(buttons),
        ))
    }
}

fn why(error: &SaveError) -> Failure {
    Failure(match error {
        SaveError::Dialog { title, text } => format!("{title}: {text}"),
        SaveError::Db(error) => error.to_string(),
    })
}
