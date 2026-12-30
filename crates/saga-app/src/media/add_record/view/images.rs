//! "Add a record": the images of the record, given at first or added from its card, and its frames on them.

use std::path::PathBuf;

use gpui::{Context, PathPromptOptions, Window};
use saga_model::baseobj::Handle;
use saga_model::mediaref::Rect;

use crate::failure::Failure;
use crate::i18n::tr;
use crate::media::add_record::model::given::{Given, names, take_out, thumbnail_of};
use crate::media::add_record::model::{Image, on_image};
use crate::media::add_record::view::{AddRecord, Proposed, Step};
use crate::media::record_card::{FRAME, OTHER_FRAME};
use crate::media::record_picture::Mark;
use crate::ui::form::value;

impl AddRecord {
    /// The images of the record, in the order they are read.
    pub fn given(&self) -> Vec<Image> {
        self.images.iter().map(|g| g.image.clone()).collect()
    }

    /// Whether the tree had an image given as a file.
    pub fn reused(&self) -> bool {
        self.images.iter().any(|given| given.reused)
    }

    /// The names of the images, on the card and under them.
    pub(super) fn image_names(&self) -> Vec<String> {
        names(&self.images)
    }

    /// The files shown; an empty path for an image whose file is missing.
    fn files(&self) -> Vec<PathBuf> {
        let files = self.images.iter().flat_map(Given::files);
        files.map(|f| f.cloned().unwrap_or_default()).collect()
    }

    /// Whether an image can be shown.
    pub(super) fn has_image(&self) -> bool {
        self.images.iter().flat_map(Given::files).flatten().count() > 0
    }

    /// The images of the tree that an image is, when it has them.
    pub(super) fn known(&self, given: Given, cx: &Context<Self>) -> Vec<Given> {
        match self.tree.tree(cx) {
            Some(tree) => given.or_of_tree(&tree.db),
            None => vec![given],
        }
    }

    /// Show the fields of the record, with these images after those it has. The first new one is ready to be framed.
    pub(super) fn show(&mut self, given: Vec<Given>, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.frames_len();
        for given in given {
            // An image given twice is there once.
            if self.images.iter().all(|there| there.image != given.image) {
                self.frames.add_images(given.image.count());
                self.images.push(given);
            }
        }
        if first == 0 {
            self.propose_of_image(window, cx);
        }
        self.step = Step::Fields;
        if self.proposed.is_none()
            && let Some(last) = self.last.clone()
        {
            self.propose(last, Proposed::Last, window, cx);
        }
        let shown = self.picture.read(cx).index();
        let new = self.frames_len() > first;
        self.show_files(if new { first } else { shown }, cx);
        if new {
            self.go_to_part(first, 0, cx);
        }
    }

    fn frames_len(&self) -> usize {
        self.images.iter().map(|given| given.image.count()).sum()
    }

    /// Propose the source and the page of a record the first image shows, unless they are known by the link or the record before, or were typed.
    fn propose_of_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cited = self.images.first().and_then(|given| given.cited.clone());
        let (source, place, _) = self.fields(cx);
        let known = match &self.proposed {
            Some((_, Proposed::Link | Proposed::Before)) => true,
            Some((title, _)) => *title != source,
            None => !source.is_empty(),
        };
        if let Some((title, page)) = cited.filter(|_| !known) {
            self.propose(title, Proposed::Image, window, cx);
            if place.is_empty() {
                self.place.update(cx, |s, cx| s.set_value(page, window, cx));
            }
        }
    }

    /// Give the picture the files of the images, the one at `index` shown, and make their thumbnails.
    fn show_files(&mut self, index: usize, cx: &mut Context<Self>) {
        let files = self.files();
        let index = index.min(files.len().saturating_sub(1));
        self.part = 0;
        self.stop_framing(cx);
        self.picture.update(cx, |picture, cx| {
            picture.set_files(files.clone(), index, cx)
        });
        self.show_frames(cx);
        if files.len() < 2 {
            return;
        }
        let missing = files.into_iter().filter(|f| !self.strip.contains_key(f));
        let missing: Vec<PathBuf> = missing.collect();
        let task = cx.background_executor().spawn(async move {
            let made = missing.into_iter();
            made.filter_map(|file| Some((thumbnail_of(&file)?, file)))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let made = task.await;
            let _ = this.update(cx, |this, cx| {
                this.strip
                    .extend(made.into_iter().map(|(thumbnail, file)| (file, thumbnail)));
                cx.notify();
            });
        })
        .detach();
    }

    /// Choose an image of the tree.
    pub fn choose_tree_image(
        &mut self,
        media: &Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(known) = self.tree.tree(cx).map(|tree| on_image(&tree.db, media)) {
            self.show(vec![Given::of_tree(media.clone(), known)], window, cx);
        }
    }

    /// Take the files chosen or dropped, after the images the record has: those the tree has already are used again, and a PDF gives its scans.
    pub fn choose_files(
        &mut self,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if files.is_empty() {
            return;
        }
        self.error = None;
        let given = files.iter().map(|file| Given::of_file(file));
        match given.collect::<Result<Vec<_>, _>>() {
            Ok(given) => {
                let given = given.into_iter().flat_map(|given| self.known(given, cx));
                let given = given.collect();
                self.show(given, window, cx);
            }
            Err(why) => self.unreadable(why, cx),
        }
    }

    fn unreadable(&mut self, Failure(text): Failure, cx: &mut Context<Self>) {
        self.error = Some((tr("The image could not be read."), text));
        cx.notify();
    }

    /// Open the file dialog.
    pub(super) fn pick_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr("Add an image").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(files))) = paths.await {
                let _ = this.update_in(cx, |this, window, cx| this.choose_files(files, window, cx));
            }
        })
        .detach();
    }

    /// Take the image shown off the record, with its frames.
    pub(super) fn take_off(&mut self, cx: &mut Context<Self>) {
        let shown = self.picture.read(cx).index();
        match take_out(&mut self.images, shown) {
            Ok(()) => {
                self.frames.take_out(shown);
                self.show_files(shown, cx);
            }
            Err(why) => self.unreadable(why, cx),
        }
    }

    // ---- The frames ---------------------------------------------------------

    /// Show a frame of the record; an image without one is ready to be framed.
    pub(super) fn go_to_part(&mut self, image: usize, part: usize, cx: &mut Context<Self>) {
        self.stop_framing(cx);
        self.part = part;
        let framed = !self.frames.of(image).is_empty();
        let there = self.has_image();
        self.picture.update(cx, |picture, cx| {
            if framed || !there {
                picture.show(image, cx);
            } else {
                picture.start_framing(image, cx);
            }
        });
        self.show_frames(cx);
    }

    /// Keep a frame drawn on the image at `index`: again, or one more when the record goes on. The frames of the other images stay.
    pub fn set_frame(&mut self, index: usize, rect: Rect, cx: &mut Context<Self>) {
        let place = (!std::mem::take(&mut self.extending)).then_some(self.part);
        self.part = self.frames.draw(index, place, rect);
        self.show_frames(cx);
    }

    /// Take away a frame of the rest of the record.
    pub(super) fn unframe(&mut self, image: usize, place: usize, cx: &mut Context<Self>) {
        self.frames.remove(image, place);
        self.go_to_part(image, 0, cx);
    }

    /// Draw the frames of the images, those of the record being added first.
    pub(super) fn show_frames(&mut self, cx: &mut Context<Self>) {
        let name = self.name.clone().unwrap_or_else(|| tr("New record"));
        let shown = self.picture.read(cx).index();
        let labels = self.frames.labels(&name);
        let several = self.frames.of(shown).len() > 1;
        let current = self.frames.of(shown).get(self.part).copied();
        let own = self.frames.all().into_iter().zip(labels);
        let own = own.map(|((image, rect), label)| Mark {
            image,
            rect,
            label,
            color: FRAME,
            current: several && image == shown && Some(rect) == current,
        });
        let mut marks: Vec<Mark> = own.collect();
        let mut first = 0;
        for given in &self.images {
            marks.extend(given.others.iter().map(|(rect, label)| Mark {
                image: first,
                rect: *rect,
                label: label.clone(),
                color: OTHER_FRAME,
                current: false,
            }));
            first += given.image.count();
        }
        self.picture
            .update(cx, |picture, cx| picture.set_marks(marks, cx));
        cx.notify();
    }

    /// A click on a frame of the image: one of the record is the current one.
    pub(super) fn pick_mark(&mut self, mark: usize, cx: &mut Context<Self>) {
        let all = self.frames.all();
        if let Some((image, _)) = all.get(mark) {
            self.part = all[..mark].iter().filter(|(i, _)| i == image).count();
            self.show_frames(cx);
        }
    }

    /// Frame the record on the image shown; the frame it has there stays until the new one is drawn.
    pub(super) fn frame_shown(&mut self, cx: &mut Context<Self>) {
        self.extending = false;
        self.picture
            .update(cx, |picture, cx| picture.start_framing(picture.index(), cx));
        cx.notify();
    }

    /// The record goes on: the next image without a frame is framed, else one more frame is drawn on the image shown.
    pub(super) fn extend(&mut self, cx: &mut Context<Self>) {
        let shown = self.picture.read(cx).index();
        match self.frames.next_unframed(shown) {
            Some(next) => self.go_to_part(next, 0, cx),
            None => {
                self.frame_shown(cx);
                self.extending = true;
            }
        }
    }

    /// Give up the frame being drawn; whether one was.
    pub(super) fn stop_framing(&mut self, cx: &mut Context<Self>) -> bool {
        self.extending = false;
        cx.notify();
        self.picture.update(cx, |p, cx| p.stop_framing(cx))
    }

    /// Show the field of the link on the card.
    pub(super) fn ask_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.adding_link = true;
        let empty = value(&self.link_input, cx).is_empty();
        self.link_input.update(cx, |state, cx| {
            if !empty {
                state.set_value(String::new(), window, cx);
            }
            state.focus(window, cx);
        });
        cx.notify();
    }
}
