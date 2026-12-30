//! Reading the handwriting of a record, beside its image in the document view and in the media editor: the part to read, what is known of the record, the wait, and the text to correct before it is kept. A Saga addition (`port/plans/transcribe.md`): Gramps has nothing like it. A record may spread over several images: they are read one after the other, and the text of each is corrected, and kept, apart.
//!
//! The model is `saga_transcribe`'s, installed from the Preferences (`crate::media::reading_model`); what the tree knows and the note are `saga_usecases::transcription`'s. When people are named to the model, the image is read a second time without them, and the words that differ are shown: a name may have been copied rather than read.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FontWeight, Role, SharedString, Window, div,
    prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use saga_model::mediaref::Rect;
use saga_transcribe::compare::{Difference, differences};
use saga_transcribe::{TranscribeError, Transcription};
use saga_usecases::transcription::Known;

use crate::failure::Failure;
use crate::i18n::tr;
use crate::media::imageutil;
use crate::media::reading_model::Installation;
use crate::ui::form::{button, error_banner, label, link, text_input, value};
use crate::ui::theme;

/// The most differences shown: two readings that have more are two texts.
const MOST_DIFFERENCES: usize = 40;

/// What the reading asks of the view that shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadingEvent {
    /// Frame the record on the image of this index.
    Frame(usize),
    /// Keep these texts as the transcriptions, one for each image; empty where nothing was read.
    Keep(Vec<String>),
    /// Open the Preferences, to install the model.
    Preferences,
    Close,
}

/// The second reading, without the people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// Nobody was named, or the user stopped it.
    None,
    Running,
    Done(Vec<Difference>),
    Failed,
}

/// One image of the record.
struct Image {
    file: PathBuf,
    /// Its name among the images: "vue 13".
    name: String,
    /// The part to read, in percent of the image; the whole image when `None`.
    area: Option<Rect>,
    /// Whether the view cannot show it to frame another part.
    kept: bool,
    text: Entity<TextareaState>,
    /// The text of the first reading, once there is one.
    read: Option<Transcription>,
}

/// The reading of the images of a record.
pub struct Reading {
    images: Vec<Image>,
    record: Entity<InputState>,
    people: Entity<InputState>,
    /// The image being read.
    at: usize,
    pub check: Check,
    /// Set while the first reading runs, and to stop either.
    running: bool,
    cancel: Arc<AtomicBool>,
    error: Option<(String, String)>,
    /// The user asked to leave with a text that is not kept: the panel asks again.
    leaving: bool,
}

impl EventEmitter<ReadingEvent> for Reading {}

impl Drop for Reading {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// The part of an image to read, in a file of its own, removed when dropped; the image itself when it is whole and in a format the model's program knows.
struct Part {
    path: PathBuf,
    made: bool,
}

impl Part {
    fn of(image: &Path, area: Option<Rect>) -> Result<Self, Failure> {
        static PARTS: AtomicU64 = AtomicU64::new(0);
        let known = image
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .is_some_and(|e| matches!(e.as_str(), "jpg" | "jpeg" | "png"));
        if area.is_none() && known {
            return Ok(Part {
                path: image.to_owned(),
                made: false,
            });
        }
        let picture = imageutil::open(image)?;
        let part = Part {
            path: std::env::temp_dir().join(format!(
                "saga-reading-{}-{}.png",
                std::process::id(),
                PARTS.fetch_add(1, Ordering::Relaxed)
            )),
            made: true,
        };
        imageutil::crop_image(picture, area)
            .to_rgb8()
            .save(&part.path)?;
        Ok(part)
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        if self.made {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

impl Reading {
    /// The reading of the images in `files`, each with its name among them.
    pub fn new(
        files: Vec<(PathBuf, String)>,
        known: &Known,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let rows = if files.len() > 1 { 12 } else { 18 };
        Reading {
            images: files
                .into_iter()
                .map(|(file, name)| Image {
                    file,
                    name,
                    area: None,
                    kept: false,
                    text: cx.new(|cx| TextareaState::new(window, cx).rows(rows)),
                    read: None,
                })
                .collect(),
            record: text_input(window, cx, &known.record, tr("Kind of record, place, year")),
            people: text_input(window, cx, &known.people, tr("Names of the people")),
            at: 0,
            check: Check::None,
            running: false,
            cancel: Arc::default(),
            error: None,
            leaving: false,
        }
    }

    /// The part to read of the image at `index`.
    pub fn area(&self, index: usize) -> Option<Rect> {
        self.images.get(index)?.area
    }

    /// The parts to read, one for each image.
    pub fn areas(&self) -> Vec<Option<Rect>> {
        self.images.iter().map(|image| image.area).collect()
    }

    /// Read a part only of the image at `index`, or all of it.
    pub fn set_area(&mut self, index: usize, area: Option<Rect>, cx: &mut Context<Self>) {
        if let Some(image) = self.images.get_mut(index) {
            image.area = area;
            cx.notify();
        }
    }

    /// The view does not show the image at `index`: its part stays as it is.
    pub(crate) fn keep_area(&mut self, index: usize) {
        if let Some(image) = self.images.get_mut(index) {
            image.kept = true;
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn error(&self) -> Option<&(String, String)> {
        self.error.as_ref()
    }

    /// The text of each image as the user corrected it.
    pub fn texts(&self, cx: &App) -> Vec<String> {
        self.images
            .iter()
            .map(|image| image.text.read(cx).value().to_string())
            .collect()
    }

    fn is_read(&self) -> bool {
        self.images.iter().any(|image| image.read.is_some())
    }

    /// Whether leaving would lose a text.
    pub fn has_text(&self, cx: &App) -> bool {
        self.is_read() && self.texts(cx).iter().any(|text| !text.trim().is_empty())
    }

    /// Ask before a text that is not kept is lost.
    pub fn ask_to_leave(&mut self, cx: &mut Context<Self>) {
        self.leaving = true;
        cx.notify();
    }

    pub fn is_asking(&self) -> bool {
        self.leaving
    }

    /// Read the images in their order, then a second time without the people when some are named. All in the background; an image that cannot be read stops the reading, and the texts read before it stay.
    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let model = match Installation::shared(cx).read(cx).model() {
            Ok(model) => model,
            Err(error) => {
                self.fail(&error, cx);
                return;
            }
        };
        // A second reading still running for the text before.
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::default();
        self.running = true;
        self.error = None;
        self.check = Check::None;
        let record = value(&self.record, cx).trim().to_owned();
        let people = value(&self.people, cx).trim().to_owned();
        let context = [record.as_str(), people.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(". ");
        self.at = 0;
        let parts: Vec<_> = self
            .images
            .iter()
            .map(|image| (image.file.clone(), image.area))
            .collect();
        let cancel = self.cancel.clone();
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            let read = |index: usize, context: &str| {
                let (image, area): (PathBuf, Option<Rect>) = parts[index].clone();
                let (model, context, cancel) = (model.clone(), context.to_owned(), cancel.clone());
                executor.spawn(async move {
                    let part = Part::of(&image, area)
                        .map_err(|Failure(text)| TranscribeError::Failed(text))?;
                    model.read(&part.path, &context, &cancel)
                })
            };
            let mut texts = Vec::new();
            for index in 0..parts.len() {
                let result = read(index, &context).await;
                let text = result.as_ref().ok().map(|t| t.text.clone());
                let last = index + 1 == parts.len();
                let second = last && text.is_some() && !people.is_empty();
                let current = this.update_in(cx, |this, window, cx| {
                    // Another reading was started since.
                    if !Arc::ptr_eq(&this.cancel, &cancel) {
                        return false;
                    }
                    this.running = !last && result.is_ok();
                    match result {
                        Ok(transcription) => {
                            let image = &mut this.images[index];
                            image.text.update(cx, |state, cx| {
                                state.set_value(transcription.text.clone(), window, cx)
                            });
                            image.read = Some(transcription);
                            this.at = index + 1;
                            if second {
                                this.check = Check::Running;
                            }
                        }
                        Err(error) => this.fail(&error, cx),
                    }
                    cx.notify();
                    true
                });
                let (Ok(true), Some(text)) = (current, text) else {
                    return;
                };
                texts.push(text);
            }
            if people.is_empty() {
                return;
            }
            let mut check = Check::Done(Vec::new());
            for (index, text) in texts.iter().enumerate() {
                match read(index, &record).await {
                    Ok(without) => {
                        if let Check::Done(found) = &mut check {
                            found.extend(differences(text, &without.text));
                        }
                    }
                    Err(TranscribeError::Cancelled) => {
                        check = Check::None;
                        break;
                    }
                    Err(_) => {
                        check = Check::Failed;
                        break;
                    }
                }
            }
            let _ = this.update(cx, |this, cx| {
                if Arc::ptr_eq(&this.cancel, &cancel) {
                    this.check = check;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Stop the reading, or the second one; the text already read stays.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.cancel.store(true, Ordering::Relaxed);
        cx.notify();
    }

    fn fail(&mut self, error: &TranscribeError, cx: &mut Context<Self>) {
        let text = match error {
            TranscribeError::Cancelled => return,
            TranscribeError::NoProgram(_) | TranscribeError::NoModel(_) => {
                tr("The model that reads records is not installed.")
            }
            TranscribeError::NoImage(path) => {
                tr("The file is missing: %s").replace("%s", &path.display().to_string())
            }
            TranscribeError::NoText => tr("The model read no text on this image."),
            TranscribeError::Failed(message) => message.clone(),
        };
        let text = match self.images.get(self.at) {
            Some(image) if self.images.len() > 1 => format!("{}: {text}", image.name),
            _ => text,
        };
        self.error = Some((tr("The image could not be read."), text));
        cx.notify();
    }

    /// The part to read of one image, with its links.
    fn render_part(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let image = &self.images[index];
        let framed = image.area.is_some();
        let id = |name: &str| {
            if index == 0 {
                name.to_owned()
            } else {
                format!("{name}-{index}")
            }
        };
        let part = if framed {
            tr("The framed record")
        } else {
            tr("The whole image")
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_3()
            .text_size(px(14.))
            .when(self.images.len() > 1, |d| {
                d.child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(image.name.clone()),
                )
            })
            .child(part)
            .when(!image.kept, |d| {
                d.child(
                    link(id("reading-frame"), tr("Frame a record")).on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(ReadingEvent::Frame(index))),
                    ),
                )
            })
            .when(framed && !image.kept, |d| {
                d.child(
                    link(id("reading-whole"), tr("Whole image")).on_click(
                        cx.listener(move |this, _, _, cx| this.set_area(index, None, cx)),
                    ),
                )
            })
            .into_any_element()
    }

    fn render_check(&self) -> Option<AnyElement> {
        let small = |text: String| {
            div()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let status = |text: String| {
            small(text.clone())
                .id("reading-check")
                .role(Role::Status)
                .aria_label(text)
                .into_any_element()
        };
        match &self.check {
            Check::None => None,
            Check::Running => Some(status(tr(
                "Reading again without the names, to see what they changed…",
            ))),
            Check::Failed => Some(status(tr(
                "The second reading, without the names, did not succeed: check the names on the image.",
            ))),
            Check::Done(found) if found.is_empty() => Some(status(tr(
                "The names given changed nothing in the reading.",
            ))),
            Check::Done(found) => {
                let mut list = div().flex().flex_col().gap_1();
                for (i, difference) in found.iter().take(MOST_DIFFERENCES).enumerate() {
                    let side = |text: &str| {
                        if text.is_empty() {
                            "–".to_owned()
                        } else {
                            text.to_owned()
                        }
                    };
                    list = list.child(
                        div()
                            .id(SharedString::from(format!("reading-difference-{i}")))
                            .flex()
                            .gap_2()
                            .text_size(px(13.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(side(&difference.first)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(rgb(theme::MUTED))
                                    .child(side(&difference.second)),
                            ),
                    );
                }
                let more = found.len().saturating_sub(MOST_DIFFERENCES);
                Some(
                    div()
                        .id("reading-check")
                        .role(Role::Group)
                        .aria_label(tr("What the names changed"))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_3()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .bg(rgb(theme::PANEL))
                        .child(label(tr("What the names changed")))
                        .child(small(tr(
                            "The model may copy a name it was given. Check these words on the image.",
                        )))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(div().flex_1().child(small(tr("With the names"))))
                                .child(div().flex_1().child(small(tr("Without")))),
                        )
                        .child(list)
                        .when(more > 0, |d| {
                            d.child(small(
                                tr("and %d more").replace("%d", &more.to_string()),
                            ))
                        })
                        .into_any_element(),
                )
            }
        }
    }
}

impl Render for Reading {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = |text: String| {
            div()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let field = |text: String, input: AnyElement| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(label(text))
                .child(input)
        };
        let installed = Installation::shared(cx).read(cx).model().is_ok();
        let mut body = div()
            .id("reading-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_5()
            .py_4()
            .flex()
            .flex_col()
            .gap_4()
            .children(error_banner(&self.error));
        if self.leaving {
            body = body.child(
                div()
                    .id("reading-leaving")
                    .role(Role::Alert)
                    .aria_label(tr("This text is not kept yet."))
                    .p_3()
                    .rounded_md()
                    .bg(rgb(theme::ACCENT_TINT))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_sm()
                    .child(tr("This text is not kept yet."))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button("reading-back", tr("Go on correcting"), true).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.leaving = false;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                button("reading-discard", tr("Discard the text"), false).on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(ReadingEvent::Close)),
                                ),
                            ),
                    ),
            );
        }
        if !installed {
            body = body
                .child(hint(tr(
                    "A model reads the handwriting on this computer, and no image is sent over the Internet. It must be installed first, from the Preferences.",
                )))
                .child(div().flex().child(
                    button("reading-preferences", tr("Open the Preferences"), true)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ReadingEvent::Preferences))),
                ));
        } else {
            body = body
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(label(tr("Part to read")))
                        .children((0..self.images.len()).map(|i| self.render_part(i, cx)))
                        .child(hint(tr(
                            "Frame one record: on a double page, the model may leave a side out.",
                        ))),
                )
                .child(field(
                    tr("Known of the record"),
                    Input::new(&self.record).into_any_element(),
                ))
                .child(
                    field(
                        tr("People named"),
                        Input::new(&self.people).into_any_element(),
                    )
                    .child(hint(tr(
                        "The names help the model, which may also copy them: the record is then read a second time without them.",
                    ))),
                );
            let busy = self.running || self.check == Check::Running;
            let stopping = self.cancel.load(Ordering::Relaxed);
            body =
                body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .when(!self.running, |d| {
                            let again = self.is_read();
                            let text = if again { tr("Read again") } else { tr("Read") };
                            d.child(button("reading-start", text, !again).on_click(
                                cx.listener(|this, _, window, cx| this.start(window, cx)),
                            ))
                        })
                        .when(busy, |d| {
                            d.child(
                                button("reading-stop", tr("Stop"), false)
                                    .on_click(cx.listener(|this, _, _, cx| this.stop(cx))),
                            )
                        })
                        .when(self.running, |d| {
                            let text = if stopping {
                                tr("Stopping…")
                            } else if self.images.len() > 1 {
                                tr("Reading image %1$d of %2$d… It takes about half a minute for a page.")
                                    .replace("%1$d", &(self.at + 1).to_string())
                                    .replace("%2$d", &self.images.len().to_string())
                            } else {
                                tr("Reading… It takes about half a minute for a page.")
                            };
                            d.child(
                                hint(text.clone())
                                    .flex_1()
                                    .min_w_0()
                                    .id("reading-status")
                                    .role(Role::Status)
                                    .aria_label(text),
                            )
                        }),
                );
        }
        // Above the text, which fills the window: what to check comes first.
        body = body.children(self.render_check());
        if self.is_read() {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(tr("Text to correct")))
                    .child(hint(tr(
                        "Check the names, the dates and the ages: the model misreads them most.",
                    ))),
            );
        }
        for image in &self.images {
            let Some(read) = &image.read else {
                continue;
            };
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(self.images.len() > 1, |d| {
                        d.child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(image.name.clone()),
                        )
                    })
                    .child(Textarea::new(&image.text))
                    .when(!read.complete, |d| {
                        d.child(hint(tr(
                            "The model stopped before the end: frame a smaller part.",
                        )))
                    }),
            );
        }
        // Kept once every image is read, or the reading is stopped: a part of the record would pass for all of it.
        let keep = !self.running && self.has_text(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .px_5()
                    .pt_5()
                    .pb_4()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .font_family(crate::ui::fonts::TITLE)
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Read the handwriting")),
            )
            .child(body)
            .child(
                div()
                    .px_5()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .flex()
                    .gap_2()
                    .when(keep, |d| {
                        d.child(
                            button("reading-keep", tr("Keep the transcription"), true).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let texts = this.texts(cx);
                                    cx.emit(ReadingEvent::Keep(texts));
                                }),
                            ),
                        )
                    })
                    .child(
                        button("reading-close", tr("Cancel"), false).on_click(cx.listener(
                            |this, _, _, cx| {
                                if this.has_text(cx) && !this.leaving {
                                    this.ask_to_leave(cx);
                                } else {
                                    cx.emit(ReadingEvent::Close);
                                }
                            },
                        )),
                    ),
            )
    }
}
