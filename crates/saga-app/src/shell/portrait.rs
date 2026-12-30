//! The portrait of a person in the window: the file chosen for it, from the page that edits them or from their sheet. A Saga addition (`saga_usecases::portrait`).

use saga_usecases::portrait::{self, Photo, PortraitChange, photo_of, region_on};

use super::*;
use crate::person::portrait::view::PortraitEvent;

/// A file chosen as a portrait: what it is for the tree, and the frame the person has on it already.
type Chosen = (Photo, Option<saga_model::mediaref::Rect>);

impl Workspace {
    /// Take the files the page of a person chooses for the portrait.
    pub(super) fn follow_portrait(
        &mut self,
        editor: &Entity<PersonEditor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let portrait = editor.read(cx).portrait.clone();
        let person = editor.read(cx).handle();
        cx.subscribe_in(
            &portrait,
            window,
            move |this, portrait, event: &PortraitEvent, window, cx| {
                let PortraitEvent::Chosen(file) = event;
                let portrait = portrait.clone();
                let shown = file.clone();
                this.with_portrait(person.clone(), file, window, cx, move |_, chosen, _, cx| {
                    portrait.update(cx, |portrait, cx| match chosen {
                        Ok((photo, rect)) => portrait.set_photo(photo, shown, rect, cx),
                        Err(why) => portrait.refuse(why, cx),
                    });
                });
            },
        )
        .detach();
    }

    /// Give `then` the photo a file is, or why it cannot be a portrait. On the computer of a guest, the file is sent first; `then` is not called when it could not be, which the user is told.
    fn with_portrait(
        &mut self,
        person: Option<Handle>,
        file: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Result<Chosen, String>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        // Refused before it is sent.
        if let Some(tree) = &self.tree
            && let Err(refusal) = photo_of(&tree.db, file)
        {
            return then(self, Err(refusal.to_string()), window, cx);
        }
        self.with_files(
            vec![file.to_owned()],
            None,
            window,
            cx,
            move |this, files, window, cx| {
                let (Some(tree), Some(file)) = (&this.tree, files.into_iter().next()) else {
                    return;
                };
                let chosen = photo_of(&tree.db, file.path())
                    .map(|photo| {
                        let own = person.and_then(|h| tree.db.get_person_from_handle(&h).ok());
                        let rect = match (&photo, own) {
                            (Photo::Tree(media), Some(own)) => region_on(&own, media),
                            _ => None,
                        };
                        (photo, rect)
                    })
                    .map_err(|refusal| refusal.to_string());
                then(this, chosen, window, cx);
            },
        );
    }

    /// The photo of someone who has none, from their sheet: the file dialog, then [`Self::add_portrait`].
    pub(super) fn ask_portrait(
        &mut self,
        person: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Choose"))),
        });
        let person = person.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(file) = paths.first()
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.add_portrait(&person, file, window, cx)
                });
            }
        })
        .detach();
    }

    /// Make a file the portrait of a person, in one undoable transaction, then show them again.
    pub fn add_portrait(
        &mut self,
        person: &str,
        file: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.as_ref().is_none_or(|t| t.readonly) {
            return;
        }
        let person = person.to_owned();
        self.with_portrait(
            Some(person.clone()),
            file,
            window,
            cx,
            move |this, chosen, window, cx| {
                let (photo, rect) = match chosen {
                    Ok(chosen) => chosen,
                    Err(why) => return this.toast(why, cx),
                };
                let Some(tree) = &mut this.tree else {
                    return;
                };
                let change = PortraitChange::Set(photo, rect);
                let result = portrait::save(&mut tree.db, &person, &change);
                if this.saved(result, window, cx) {
                    this.show(&person, cx);
                }
            },
        );
    }

    /// "Change the portrait", from the photo open: the page of the person, with the photos to choose from.
    pub(super) fn change_portrait(
        &mut self,
        person: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_person(Some(person.to_owned()), window, cx);
        if let Some(OpenEditor::Person(editor)) = self.editor().cloned() {
            let portrait = editor.read(cx).portrait.clone();
            portrait.update(cx, |portrait, cx| {
                if !portrait.choosing {
                    portrait.toggle_choosing(window, cx);
                }
            });
        }
    }
}
