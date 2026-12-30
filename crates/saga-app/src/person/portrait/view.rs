//! The box of the portrait, beside the civil status: a zone to drop a photo on, then the photo with "Change", "Frame" and "Take off". Nothing is written before the page is saved ([`PortraitBox::change`]).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    Anchor, AnyElement, Context, Entity, EventEmitter, ExternalPaths, FontWeight, KeyDownEvent,
    ObjectFit, PathPromptOptions, Render, RenderImage, Role, SharedString, Window, anchored,
    deferred, div, img, prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::mediaref::Rect;
use saga_model::person::Person;
use saga_usecases::media::MediaPaths;
use saga_usecases::portrait::{Photo, PortraitChange};

use crate::i18n::tr;
use crate::media::document::{local_file, made_thumbs};
use crate::media::document_view::render_part;
use crate::media::record_media;
use crate::media::thumbnails::Thumbnails;
use crate::open_tree::OpenTree;
use crate::person::portrait::crop::{CropEvent, PortraitCrop};
use crate::person::portrait::model::{PhotoLine, photos_of, search};
use crate::ui::form::{button, link, text_input, value};
use crate::ui::picture::{icon, thumbnail};
use crate::ui::text::muted;
use crate::ui::{colors, fonts, theme};

/// The side of the box.
pub const SIDE: f32 = 224.;
/// The width of the panel that chooses a photo.
const PANEL: f32 = 372.;
/// The longest side of the photo to frame, twice its size there for a Retina screen.
const WHOLE: u32 = 1120;

/// What the box asks of the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortraitEvent {
    /// This file was chosen or dropped: it may have to be sent to another computer first.
    Chosen(PathBuf),
}

/// A photo in the box.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    photo: Photo,
    /// Where it is on this computer, if it is.
    file: Option<PathBuf>,
    rect: Option<Rect>,
}

pub struct PortraitBox {
    shown: Option<Shown>,
    /// The one taken off, to put it back.
    removed: Option<Shown>,
    /// The portrait in the tree, when the page opened.
    kept: Option<(Photo, Option<Rect>)>,
    /// The photo of the box, cut to its frame.
    picture: Option<Arc<RenderImage>>,
    /// Whether the file could not be read.
    unread: bool,
    /// The number of the last reading: an earlier one that ends later is dropped.
    reading: usize,
    /// Why the last file was refused.
    refused: Option<String>,
    /// The panel that chooses a photo of the tree is open.
    pub choosing: bool,
    photos: Vec<PhotoLine>,
    query: Entity<InputState>,
    found: Vec<PhotoLine>,
    thumbs: HashMap<Handle, PathBuf>,
    paths: MediaPaths,
    cache: Thumbnails,
    tree: OpenTree,
    /// The photo to frame, over the page.
    pub crop: Option<Entity<PortraitCrop>>,
    /// Whether the box is over the fields, on the left.
    pub(crate) on_the_left: bool,
}

impl EventEmitter<PortraitEvent> for PortraitBox {}

impl PortraitBox {
    pub fn new(
        db: &DbGeneric,
        person: &Person,
        (tree, cache): (OpenTree, Thumbnails),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = text_input(window, cx, "", tr("A name, a year…"));
        cx.subscribe(&query, |this: &mut Self, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.look(cx);
            }
        })
        .detach();
        cx.on_release(|this, cx| {
            if let Some(picture) = this.picture.take() {
                cx.drop_image(picture, None);
            }
        })
        .detach();
        let paths = MediaPaths::of(db);
        let shown = record_media::portrait(db, person).map(|line| Shown {
            file: local_file(&paths, &cache, &line),
            rect: line.rect,
            photo: Photo::Tree(line.handle),
        });
        let mut portrait = PortraitBox {
            kept: shown.as_ref().map(|s| (s.photo.clone(), s.rect)),
            shown: None,
            removed: None,
            picture: None,
            unread: false,
            reading: 0,
            refused: None,
            choosing: false,
            photos: photos_of(db, person),
            query,
            found: Vec::new(),
            thumbs: HashMap::new(),
            paths,
            cache,
            tree,
            crop: None,
            on_the_left: false,
        };
        portrait.show(shown, cx);
        portrait
    }

    /// What the page changes of the portrait.
    pub fn change(&self) -> Option<PortraitChange> {
        let shown = self.shown.as_ref().map(|s| (s.photo.clone(), s.rect));
        if shown == self.kept {
            return None;
        }
        Some(match shown {
            Some((photo, rect)) => PortraitChange::Set(photo, rect),
            None => PortraitChange::TakeOff,
        })
    }

    fn show(&mut self, shown: Option<Shown>, cx: &mut Context<Self>) {
        self.shown = shown;
        self.removed = None;
        self.refused = None;
        self.choosing = false;
        self.crop = None;
        self.read(cx);
        cx.notify();
    }

    /// Read the photo of the box, cut to its frame, on a background thread.
    fn read(&mut self, cx: &mut Context<Self>) {
        self.reading += 1;
        self.unread = false;
        if let Some(picture) = self.picture.take() {
            cx.drop_image(picture, None);
        }
        let Some(shown) = &self.shown else {
            return;
        };
        let Some(file) = shown.file.clone() else {
            self.unread = true;
            return;
        };
        let (rect, reading) = (shown.rect, self.reading);
        let task = cx
            .background_executor()
            .spawn(async move { render_part(&file, rect, SIDE as u32 * 2) });
        cx.spawn(async move |this, cx| {
            let picture = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.reading != reading {
                    return;
                }
                this.unread = picture.is_err();
                this.picture = picture.ok();
                cx.notify();
            });
        })
        .detach();
    }

    /// Put a file the user chose in the box: `photo` is what `saga_usecases::portrait::photo_of` says it is, `rect` the frame the person has on it already.
    pub fn set_photo(
        &mut self,
        photo: Photo,
        file: PathBuf,
        rect: Option<Rect>,
        cx: &mut Context<Self>,
    ) {
        let file = Some(file);
        self.show(Some(Shown { photo, file, rect }), cx);
    }

    /// Say why a file cannot be the portrait.
    pub fn refuse(&mut self, why: String, cx: &mut Context<Self>) {
        self.refused = Some(why);
        cx.notify();
    }

    /// Why the last file was refused.
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    pub fn choose(&mut self, photo: &PhotoLine, cx: &mut Context<Self>) {
        let shown = Shown {
            photo: Photo::Tree(photo.line.handle.clone()),
            file: local_file(&self.paths, &self.cache, &photo.line),
            rect: photo.line.rect,
        };
        self.show(Some(shown), cx);
    }

    pub fn take_off(&mut self, cx: &mut Context<Self>) {
        let removed = self.shown.take();
        self.show(None, cx);
        self.removed = removed;
    }

    pub fn put_back(&mut self, cx: &mut Context<Self>) {
        let removed = self.removed.take();
        self.show(removed, cx);
    }

    /// The photos of the person in the tree, to choose.
    pub fn photos(&self) -> &[PhotoLine] {
        &self.photos
    }

    /// The photos a search found.
    pub fn found(&self) -> &[PhotoLine] {
        &self.found
    }

    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_owned();
        self.query.update(cx, |s, cx| s.set_value(text, window, cx));
        self.look(cx);
    }

    /// A media object was deleted from the tree.
    pub(crate) fn forget_media(&mut self, media: &str, cx: &mut Context<Self>) {
        let is = |photo: &Photo| matches!(photo, Photo::Tree(handle) if handle == media);
        self.photos.retain(|p| p.line.handle != media);
        self.found.retain(|p| p.line.handle != media);
        self.removed.take_if(|s| is(&s.photo));
        let kept = self.kept.as_ref().is_some_and(|(photo, _)| is(photo));
        if kept {
            self.kept = None;
        }
        if self.shown.as_ref().is_some_and(|s| is(&s.photo)) {
            self.show(None, cx);
        }
    }

    /// Open or close the panel that chooses a photo of the tree.
    pub fn toggle_choosing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.choosing = !self.choosing;
        if self.choosing {
            // Its keys are for it: Escape closes it, not the page.
            self.query.update(cx, |s, cx| s.focus(window, cx));
            self.make_thumbs(cx);
        }
        cx.notify();
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let query = value(&self.query, cx);
        if let Some(tree) = self.tree.tree(cx) {
            self.found = search(&tree.db, &query);
            self.make_thumbs(cx);
        }
        cx.notify();
    }

    fn make_thumbs(&self, cx: &mut Context<Self>) {
        let lines = self.photos.iter().chain(&self.found);
        let lines: Vec<_> = lines
            .filter(|p| !self.thumbs.contains_key(&p.line.handle))
            .map(|p| p.line.clone())
            .collect();
        let (paths, cache) = (self.paths.clone(), self.cache.clone());
        let task = cx
            .background_executor()
            .spawn(async move { made_thumbs(&paths, &cache, &lines) });
        cx.spawn(async move |this, cx| {
            let made = task.await;
            let _ = this.update(cx, |this, cx| {
                this.thumbs.extend(made);
                cx.notify();
            });
        })
        .detach();
    }

    /// Choose a file with the dialog of the system.
    fn ask_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("Choose").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let _ = this.update(cx, |this, cx| this.take_files(&paths, cx));
            }
        })
        .detach();
    }

    fn take_files(&mut self, files: &[PathBuf], cx: &mut Context<Self>) {
        if let Some(file) = files.first() {
            self.refused = None;
            cx.emit(PortraitEvent::Chosen(file.clone()));
        }
    }

    /// Open the whole photo, to frame the face.
    pub fn open_crop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.clone() else {
            return;
        };
        let Some(file) = shown.file else {
            return;
        };
        self.choosing = false;
        let (rect, reading) = (shown.rect, self.reading);
        let task = cx
            .background_executor()
            .spawn(async move { render_part(&file, None, WHOLE) });
        cx.spawn_in(window, async move |this, cx| {
            let picture = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Another photo took its place meanwhile.
                if this.reading != reading {
                    return;
                }
                let Ok(picture) = picture else {
                    this.unread = true;
                    return cx.notify();
                };
                let crop = cx.new(|cx| PortraitCrop::new(picture, rect, cx));
                cx.subscribe(&crop, |this: &mut Self, _, event: &CropEvent, cx| {
                    this.crop_event(event, cx)
                })
                .detach();
                window.focus(&gpui::Focusable::focus_handle(crop.read(cx), cx), cx);
                this.crop = Some(crop);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn crop_event(&mut self, event: &CropEvent, cx: &mut Context<Self>) {
        self.crop = None;
        if let (CropEvent::Keep(rect), Some(shown)) = (event, &mut self.shown) {
            shown.rect = *rect;
            self.read(cx);
        }
        cx.notify();
    }

    fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("portrait-add")
            .debug_selector(|| "portrait-add".to_owned())
            .role(Role::Button)
            .aria_label(tr("Add a photo"))
            .size(px(SIDE))
            .p_4()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_1p5()
            .rounded(px(12.))
            .border_2()
            .border_dashed()
            .border_color(rgb(colors::ZONE_BORDER))
            .bg(rgb(colors::ZONE))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
            .drag_over::<ExternalPaths>(|style, _, _, _| style.bg(rgb(theme::ACCENT_TINT)))
            .on_drop(
                cx.listener(|this, paths: &ExternalPaths, _, cx| {
                    this.take_files(paths.paths(), cx)
                }),
            )
            .on_click(cx.listener(|this, _, window, cx| this.ask_file(window, cx)))
            .child(icon("camera", 34., theme::ACCENT))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ACCENT))
                    .child(tr("Add a photo")),
            )
            .child(muted(tr("Click, or drop an image here")).text_center())
            .into_any_element()
    }

    fn render_photo(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("portrait-photo")
            .debug_selector(|| "portrait-photo".to_owned())
            .role(Role::Image)
            .aria_label(tr("Portrait"))
            .size(px(SIDE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(12.))
            .overflow_hidden()
            .bg(rgb(0xdfe9e6))
            .drag_over::<ExternalPaths>(|style, _, _, _| style.opacity(0.6))
            .on_drop(
                cx.listener(|this, paths: &ExternalPaths, _, cx| {
                    this.take_files(paths.paths(), cx)
                }),
            )
            .children(self.picture.clone().map(|picture| {
                img(picture)
                    .size(px(SIDE))
                    .rounded(px(12.))
                    .object_fit(ObjectFit::Contain)
            }))
            .when(self.unread, |d| {
                d.child(muted(tr("The photo cannot be shown.")).p_4().text_center())
            })
            .into_any_element()
    }

    fn render_actions(&self, cx: &mut Context<Self>) -> AnyElement {
        let row = div().flex().flex_wrap().gap_x_4().gap_y_1().px_0p5();
        if self.shown.is_some() {
            return row
                .justify_between()
                .child(
                    link("portrait-change", tr("Change")).on_click(
                        cx.listener(|this, _, window, cx| this.toggle_choosing(window, cx)),
                    ),
                )
                .when(self.picture.is_some(), |d| {
                    d.child(
                        link("portrait-frame", tr("Crop")).on_click(
                            cx.listener(|this, _, window, cx| this.open_crop(window, cx)),
                        ),
                    )
                })
                .child(
                    link("portrait-take-off", tr("Take off"))
                        .on_click(cx.listener(|this, _, _, cx| this.take_off(cx))),
                )
                .into_any_element();
        }
        let in_tree = self
            .removed
            .as_ref()
            .is_some_and(|s| matches!(s.photo, Photo::Tree(_)));
        row.flex_col()
            .when(in_tree, |d| {
                d.child(muted(tr("The photo stays in “Photos and records”.")))
            })
            .when(self.removed.is_some(), |d| {
                d.child(
                    link("portrait-put-back", tr("Put the photo back"))
                        .on_click(cx.listener(|this, _, _, cx| this.put_back(cx))),
                )
            })
            .child(
                link("portrait-from-tree", tr("Choose a photo of the tree…"))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_choosing(window, cx))),
            )
            .into_any_element()
    }

    fn render_photos(
        &self,
        id: &'static str,
        photos: &[PhotoLine],
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let current = self.shown.as_ref().map(|s| &s.photo);
        let cards: Vec<_> = photos
            .iter()
            .enumerate()
            .map(|(i, photo)| {
                let on = matches!(current, Some(Photo::Tree(h)) if *h == photo.line.handle);
                let selector = format!("{id}-{i}");
                let chosen = photo.clone();
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector)
                    .role(Role::Button)
                    .aria_label(format!("{} {}", photo.name, photo.note))
                    .w(px(104.))
                    .p_1()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .rounded(px(10.))
                    .border_2()
                    .border_color(rgb(if on { theme::ACCENT } else { theme::LINE }))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(&chosen, cx)))
                    .child(thumbnail(
                        self.thumbs.get(&photo.line.handle).cloned(),
                        92.,
                        84.,
                    ))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_clamp(2)
                            .child(photo.name.clone()),
                    )
                    .when(!photo.note.is_empty(), |d| {
                        d.child(muted(photo.note.clone()).text_size(px(11.)).line_clamp(2))
                    })
            })
            .collect();
        div().flex().flex_wrap().gap_2().children(cards)
    }

    fn render_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let searched = !value(&self.query, cx).trim().is_empty();
        let panel = div()
            .id("portrait-panel")
            .debug_selector(|| "portrait-panel".to_owned())
            .role(Role::Dialog)
            .aria_label(tr("Choose the portrait"))
            .occlude()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.choosing = false;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.choosing = false;
                cx.notify();
            }))
            .w(px(PANEL))
            .max_h(px(420.))
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Choose the portrait")),
                    )
                    .child(link("portrait-panel-close", tr("Close")).on_click(
                        cx.listener(|this, _, window, cx| this.toggle_choosing(window, cx)),
                    )),
            )
            .when(!self.photos.is_empty(), |d| {
                d.child(muted(tr("Photos of this person in the tree")))
                    .child(self.render_photos("portrait-own", &self.photos, cx))
            })
            .child(muted(tr("Look for another photo of the tree")))
            .child(Input::new(&self.query))
            .when(searched && self.found.is_empty(), |d| {
                d.child(muted(tr("No photo has this name.")))
            })
            .when(!self.found.is_empty(), |d| {
                d.child(self.render_photos("portrait-found", &self.found, cx))
            })
            .child(
                button(
                    "portrait-file",
                    tr("Choose a file on this computer…"),
                    false,
                )
                .text_center()
                .on_click(cx.listener(|this, _, window, cx| this.ask_file(window, cx))),
            );
        let place = div().absolute().top(px(SIDE + 32.));
        // Over the parts of the form that follow, on the side of the page, and whole in a low window.
        let (place, corner) = if self.on_the_left {
            (place.left_0(), Anchor::TopLeft)
        } else {
            (place.right_0(), Anchor::TopRight)
        };
        place.child(deferred(
            anchored()
                .anchor(corner)
                .snap_to_window_with_margin(px(12.))
                .child(panel),
        ))
    }
}

impl Render for PortraitBox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .w(px(SIDE))
            .flex()
            .flex_col()
            .gap_2()
            .child(match self.shown {
                Some(_) => self.render_photo(cx),
                None => self.render_empty(cx),
            })
            .child(self.render_actions(cx))
            .children(self.refused.clone().map(|why| {
                div()
                    .id("portrait-refused")
                    .role(Role::Alert)
                    .text_size(px(13.))
                    .text_color(rgb(theme::DANGER))
                    .child(why)
            }))
            .when(self.choosing, |d| d.child(self.render_panel(cx)))
    }
}
