//! Reading the handwriting of a record, beside its image in the document view: the part to read, what is known of the record, the wait, and the text to correct before it is kept. A Saga addition (`port/plans/transcribe.md`): Gramps has nothing like it.
//!
//! The model is `saga_transcribe`'s, installed from the Preferences (`crate::reading_model`); what the tree knows and the note are `saga_usecases::transcription`'s. When people are named to the model, the image is read a second time without them, and the words that differ are shown: a name may have been copied rather than read.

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
use saga_transcribe::{Model, TranscribeError, Transcription};
use saga_usecases::transcription::Known;

use crate::editor::{button, error_banner, label, link, text_input, value};
use crate::i18n::tr;
use crate::reading_model::Installation;
use crate::{imageutil, theme};

/// The most differences shown: two readings that have more are two texts.
const MOST_DIFFERENCES: usize = 40;

/// What the reading asks of the document view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadingEvent {
    /// Frame the record on the image.
    Frame,
    /// Keep this text as the transcription.
    Keep(String),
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

/// The reading of one image.
pub struct Reading {
    image: PathBuf,
    /// The part to read, in percent of the image; the whole image when `None`.
    pub area: Option<Rect>,
    record: Entity<InputState>,
    people: Entity<InputState>,
    text: Entity<TextareaState>,
    /// The text of the first reading, once there is one.
    read: Option<Transcription>,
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
    fn of(image: &Path, area: Option<Rect>) -> Result<Self, String> {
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
        let picture = imageutil::open(image).map_err(|e| e.to_string())?;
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
            .save(&part.path)
            .map_err(|e| e.to_string())?;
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
    pub fn new(image: PathBuf, known: &Known, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Reading {
            image,
            area: None,
            record: text_input(window, cx, &known.record, tr("Kind of record, place, year")),
            people: text_input(window, cx, &known.people, tr("Names of the people")),
            text: cx.new(|cx| TextareaState::new(window, cx).rows(18)),
            read: None,
            check: Check::None,
            running: false,
            cancel: Arc::default(),
            error: None,
            leaving: false,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn error(&self) -> Option<&(String, String)> {
        self.error.as_ref()
    }

    /// The text as the user corrected it.
    pub fn text(&self, cx: &App) -> String {
        self.text.read(cx).value().to_string()
    }

    /// Whether leaving would lose a text.
    pub fn has_text(&self, cx: &App) -> bool {
        self.read.is_some() && !self.text(cx).trim().is_empty()
    }

    /// Ask before a text that is not kept is lost.
    pub fn ask_to_leave(&mut self, cx: &mut Context<Self>) {
        self.leaving = true;
        cx.notify();
    }

    pub fn is_asking(&self) -> bool {
        self.leaving
    }

    /// Read the image, then a second time without the people when some are named. Both in the background.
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
        let (image, area) = (self.image.clone(), self.area);
        let cancel = self.cancel.clone();
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            let read = |model: Model, context: String, cancel: Arc<AtomicBool>| {
                let image = image.clone();
                executor.spawn(async move {
                    let part = Part::of(&image, area).map_err(TranscribeError::Failed)?;
                    model.read(&part.path, &context, &cancel)
                })
            };
            let first = read(model.clone(), context, cancel.clone()).await;
            let first_text = first.as_ref().ok().map(|t| t.text.clone());
            let second = first_text.is_some() && !people.is_empty();
            let current = this.update_in(cx, |this, window, cx| {
                // Another reading was started since.
                if !Arc::ptr_eq(&this.cancel, &cancel) {
                    return false;
                }
                this.running = false;
                match first {
                    Ok(transcription) => {
                        this.text.update(cx, |state, cx| {
                            state.set_value(transcription.text.clone(), window, cx)
                        });
                        this.read = Some(transcription);
                        if second {
                            this.check = Check::Running;
                        }
                    }
                    Err(error) => this.fail(&error, cx),
                }
                cx.notify();
                true
            });
            let (Ok(true), true, Some(first_text)) = (current, second, first_text) else {
                return;
            };
            let without = read(model, record, cancel.clone()).await;
            let _ = this.update(cx, |this, cx| {
                if !Arc::ptr_eq(&this.cancel, &cancel) {
                    return;
                }
                this.check = match without {
                    Ok(without) => Check::Done(differences(&first_text, &without.text)),
                    Err(TranscribeError::Cancelled) => Check::None,
                    Err(_) => Check::Failed,
                };
                cx.notify();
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
        self.error = Some((tr("The image could not be read."), text));
        cx.notify();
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
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .text_size(px(14.))
                                .child(if self.area.is_some() {
                                    tr("The framed record")
                                } else {
                                    tr("The whole image")
                                })
                                .child(
                                    link("reading-frame", tr("Frame a record")).on_click(
                                        cx.listener(|_, _, _, cx| cx.emit(ReadingEvent::Frame)),
                                    ),
                                )
                                .when(self.area.is_some(), |d| {
                                    d.child(link("reading-whole", tr("Whole image")).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.area = None;
                                            cx.notify();
                                        }),
                                    ))
                                }),
                        )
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
                            let again = self.read.is_some();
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
                            } else {
                                tr("Reading… It takes about half a minute for a page.")
                            };
                            d.child(
                                hint(text.clone())
                                    .id("reading-status")
                                    .role(Role::Status)
                                    .aria_label(text),
                            )
                        }),
                );
        }
        // Above the text, which fills the window: what to check comes first.
        body = body.children(self.render_check());
        if let Some(read) = &self.read {
            body = body.child(
                field(
                    tr("Text to correct"),
                    Textarea::new(&self.text).into_any_element(),
                )
                .when(!read.complete, |d| {
                    d.child(hint(tr(
                        "The model stopped before the end: frame a smaller part.",
                    )))
                })
                .child(hint(tr(
                    "Check the names, the dates and the ages: the model misreads them most.",
                ))),
            );
        }
        let has_text = self.has_text(cx);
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
                    .font_family(crate::fonts::TITLE)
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
                    .when(has_text, |d| {
                        d.child(
                            button("reading-keep", tr("Keep the transcription"), true).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let text = this.text(cx);
                                    cx.emit(ReadingEvent::Keep(text));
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
