//! The text of a record beside its image, in place of the information panel of the document view: the text in its own language, its translation or both side by side, with what is looked for and the uncertain words marked, and corrected where it is read. A Saga addition (`port/notes.md`): Gramps shows a transcription in its note editor.
//!
//! The view gives the pane its width, shows the image on the frame of the record, and saves what is corrected ([`RecordTextEvent`]).

pub mod model;

use std::ops::Range;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, EventEmitter, FontWeight, HighlightStyle,
    Role, ScrollHandle, SharedString, Window, div, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use saga_usecases::transcription::Text;

use crate::i18n::tr;
use crate::ui::form::{button, link, small_button, text_input, value};
use crate::ui::picture::icon;
use crate::ui::selectable::{selectable_styled, selection_page};
use crate::ui::{fonts, theme};
use model::{Mark, Paragraph, Side, Tab};

/// The amber of the uncertain words: their ground, that of the current one, and the text that counts them.
const UNCERTAIN: u32 = 0xfbe8bd;
const UNCERTAIN_NOW: u32 = 0xf8c963;
const UNCERTAIN_TEXT: u32 = 0x7a4d00;
/// The ground of what is looked for, and of the current place.
const FOUND: u32 = 0xcfe8e3;
const FOUND_NOW: u32 = 0x8fcfc4;

/// What the pane asks of the view that shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordTextEvent {
    /// Back to the card of the record.
    Close,
    /// What was typed is given up, and the view goes where it was asked to.
    Discarded,
    /// Keep the text and its translation as corrected.
    Correct {
        original: String,
        translation: Option<String>,
    },
    /// Show this part of the record on the image, or the image it is on.
    Part(usize),
}

/// Why the pane asks about a text that is not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asking {
    /// The pane is to be closed.
    Close,
    /// The view is to show something else.
    Leave,
}

/// What the text is of, for the top of the pane.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heading {
    pub title: String,
    pub details: String,
    /// The parts of a record that has several, and whether each is the one shown.
    pub parts: Vec<(String, bool)>,
}

/// The two texts being corrected.
struct Typed {
    /// What the fields had at first: a text the user leaves as it was follows the tree.
    first: (String, Option<String>),
    original: Entity<TextareaState>,
    translation: Entity<TextareaState>,
}

/// The pane.
pub struct RecordText {
    text: Text,
    heading: Heading,
    writable: bool,
    tab: Tab,
    size: i64,
    search: Entity<InputState>,
    /// The uncertain word and the place found the arrows are on.
    word: Option<usize>,
    hit: usize,
    typed: Option<Typed>,
    asking: Option<Asking>,
    copied: bool,
    scroll: ScrollHandle,
}

impl EventEmitter<RecordTextEvent> for RecordText {}

impl RecordText {
    pub fn new(
        text: Text,
        heading: Heading,
        writable: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = text_input(window, cx, "", tr("Look for a name, a place…"));
        cx.subscribe(&search, |this, _, event: &InputEvent, cx| match event {
            InputEvent::Change => {
                this.hit = 0;
                this.show_hit(cx);
            }
            InputEvent::PressEnter { .. } => this.next_hit(cx),
            _ => {}
        })
        .detach();
        // The translation is read first: the user asked for it.
        let tab = match text.translation {
            Some(_) => Tab::Translation,
            None => Tab::Original,
        };
        RecordText {
            text,
            heading,
            writable,
            tab,
            size: crate::settings::record_text_size(),
            search,
            word: None,
            hit: 0,
            typed: None,
            asking: None,
            copied: false,
            scroll: ScrollHandle::new(),
        }
    }

    /// The text as the tree has it now. The fields are left when it is what they say: it was kept.
    pub fn set_text(&mut self, text: Text, heading: Heading, cx: &mut Context<Self>) {
        self.heading = heading;
        self.text = text;
        if self.typed.is_some() && !self.is_changed(cx) {
            self.typed = None;
            self.asking = None;
        }
        if self.text.translation.is_none() && self.typed.is_none() {
            self.tab = Tab::Original;
        }
        self.word = None;
        cx.notify();
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn show(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.word = None;
        self.hit = 0;
        cx.notify();
    }

    pub fn is_editing(&self) -> bool {
        self.typed.is_some()
    }

    fn side(&self, side: Side) -> &str {
        match side {
            Side::Original => &self.text.original,
            Side::Translation => self.text.translation.as_deref().unwrap_or_default(),
        }
    }

    /// The texts shown, each with its paragraphs.
    fn columns(&self, cx: &App) -> Vec<Vec<Paragraph>> {
        let query = value(&self.search, cx);
        let mut first = 0;
        let sides = self.tab.sides().iter();
        sides
            .map(|side| {
                let read = model::read(self.side(*side), &query, first);
                first += read.iter().map(|p| p.found.len()).sum::<usize>();
                read
            })
            .collect()
    }

    /// How many uncertain words the arrows go through: side by side, those of one text are those of the other.
    pub fn uncertain(&self) -> usize {
        let sides = self.tab.sides().iter();
        let count = sides.map(|side| model::uncertain(self.side(*side)).len());
        count.max().unwrap_or(0)
    }

    /// How many places have what is looked for.
    pub fn found(&self, cx: &App) -> usize {
        let columns = self.columns(cx);
        columns.iter().flatten().map(|p| p.found.len()).sum()
    }

    /// Scroll to the first row with a paragraph that `is` what is wanted.
    fn scroll_to(&self, is: impl Fn(&Paragraph) -> bool, cx: &App) {
        let rows = model::rows(self.columns(cx));
        let mut rows = rows.iter();
        if let Some(row) = rows.position(|row| row.iter().flatten().any(&is)) {
            self.scroll.scroll_to_item(row);
        }
    }

    /// The next uncertain word, or the one before.
    pub fn step_word(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.uncertain();
        if count == 0 {
            return;
        }
        let word = match (self.word, forward) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
        };
        self.word = Some(word);
        self.scroll_to(|p| p.uncertain.iter().any(|(rank, _)| *rank == word), cx);
        cx.notify();
    }

    fn show_hit(&mut self, cx: &mut Context<Self>) {
        let hit = self.hit;
        self.scroll_to(|p| p.found.iter().any(|(rank, _)| *rank == hit), cx);
        cx.notify();
    }

    fn next_hit(&mut self, cx: &mut Context<Self>) {
        self.hit = (self.hit + 1) % self.found(cx).max(1);
        self.show_hit(cx);
    }

    /// Look for a text; for the tests.
    pub fn look_for(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |state, cx| {
            state.set_value(query.to_owned(), window, cx)
        });
    }

    fn resize_text(&mut self, by: i64, cx: &mut Context<Self>) {
        self.size = (self.size + by).clamp(*model::SIZES.start(), *model::SIZES.end());
        crate::settings::set_record_text_size(self.size);
        cx.notify();
    }

    /// The texts shown, on the clipboard.
    pub fn copy(&mut self, cx: &mut Context<Self>) {
        let sides = self.tab.sides().iter().map(|side| self.side(*side));
        let text = sides.collect::<Vec<_>>().join("\n\n");
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let _ = this.update(cx, |this, cx| {
                this.copied = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Correct the texts where they are read.
    pub fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.writable || self.typed.is_some() {
            return;
        }
        let mut field = |side: Side| {
            let text = self.side(side).to_owned();
            let state = cx.new(|cx| TextareaState::new(window, cx).default_value(text));
            // "Leaving" asks only while something is changed.
            cx.observe(&state, |_, _, cx| cx.notify()).detach();
            state
        };
        self.typed = Some(Typed {
            first: (self.text.original.clone(), self.text.translation.clone()),
            original: field(Side::Original),
            translation: field(Side::Translation),
        });
        cx.notify();
    }

    /// Type a translation for a record that has none.
    fn add_translation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = Tab::Both;
        self.edit(window, cx);
    }

    /// The texts typed; those of the tree when nothing is being corrected.
    fn values(&self, cx: &App) -> (String, Option<String>) {
        match &self.typed {
            Some(typed) => {
                let said = |state: &Entity<TextareaState>| state.read(cx).value().trim().to_owned();
                let mut original = said(&typed.original);
                if original == typed.first.0 {
                    original.clone_from(&self.text.original);
                }
                let mut translation =
                    Some(said(&typed.translation)).filter(|text| !text.is_empty());
                if translation == typed.first.1 {
                    translation.clone_from(&self.text.translation);
                }
                (original, translation)
            }
            None => (self.text.original.clone(), self.text.translation.clone()),
        }
    }

    /// Whether something typed is not in the tree.
    pub fn is_changed(&self, cx: &App) -> bool {
        self.typed.is_some()
            && self.values(cx) != (self.text.original.clone(), self.text.translation.clone())
    }

    /// Type a text; for the tests.
    pub fn type_text(
        &mut self,
        side: Side,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(typed) = &self.typed {
            let state = match side {
                Side::Original => &typed.original,
                Side::Translation => &typed.translation,
            };
            state.update(cx, |state, cx| state.set_value(text.to_owned(), window, cx));
        }
    }

    /// Keep what is typed: the view writes it, then gives the text back ([`RecordText::set_text`]).
    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.is_changed(cx) {
            let (original, translation) = self.values(cx);
            cx.emit(RecordTextEvent::Correct {
                original,
                translation,
            });
        } else {
            self.stop_editing(cx);
        }
    }

    fn stop_editing(&mut self, cx: &mut Context<Self>) {
        self.typed = None;
        self.asking = None;
        if self.text.translation.is_none() {
            self.tab = Tab::Original;
        }
        cx.notify();
    }

    /// Back to the card, after a question when something typed is not kept.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.is_changed(cx) {
            self.asking = Some(Asking::Close);
            cx.notify();
        } else {
            cx.emit(RecordTextEvent::Close);
        }
    }

    /// The Escape key: out of the fields first, then of the pane.
    pub fn escape(&mut self, cx: &mut Context<Self>) {
        if self.typed.is_some() && !self.is_changed(cx) {
            self.stop_editing(cx);
        } else {
            self.close(cx);
        }
    }

    /// The view is to show something else while something typed is not kept: ask.
    pub fn ask_to_leave(&mut self, cx: &mut Context<Self>) {
        self.asking = Some(Asking::Leave);
        cx.notify();
    }

    pub fn is_asking(&self) -> bool {
        self.asking.is_some()
    }

    pub fn discard(&mut self, cx: &mut Context<Self>) {
        // Said first: the view forgets where it was going once nothing is asked.
        cx.emit(match self.asking {
            Some(Asking::Close) => RecordTextEvent::Close,
            _ => RecordTextEvent::Discarded,
        });
        self.stop_editing(cx);
    }

    fn render_top(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = self.heading.parts.iter().enumerate();
        let parts: Vec<_> = parts
            .map(|(i, (name, here))| {
                link(format!("record-text-part-{i}"), name.clone())
                    .text_size(px(12.))
                    .when(*here, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(RecordTextEvent::Part(i))))
            })
            .collect();
        let back = tr("Back to the record");
        div()
            .flex_none()
            .px_4()
            .py_3()
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .id("record-text-back")
                    .debug_selector(|| "record-text-back".to_owned())
                    .role(Role::Button)
                    .aria_label(back)
                    .size(px(34.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .text_size(px(24.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
                    .child("‹"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.heading.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x_3()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .when(!self.heading.details.is_empty(), |d| {
                                d.child(self.heading.details.clone())
                            })
                            .children(parts),
                    ),
            )
    }

    /// The choice of the text, and its size.
    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = |id: &'static str, text: String, tab: Tab| {
            let on = self.tab == tab;
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Tab)
                .aria_label(text.clone())
                .aria_selected(on)
                .px_3()
                .py_1()
                .rounded(px(8.))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(rgb(theme::PANEL)).text_color(rgb(theme::ACCENT))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.show(tab, cx)))
                .child(text)
        };
        let two = self.text.translation.is_some() || self.typed.is_some() && self.tab == Tab::Both;
        let size = |id: &'static str, name: String, text: &'static str, by: i64, points: f32| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(name)
                .size(px(34.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .text_size(px(points))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |this, _, _, cx| this.resize_text(by, cx)))
                .child(text)
        };
        div()
            .flex_none()
            .px_5()
            .py_2()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .when(two, |d| {
                d.child(
                    div()
                        .id("record-text-tabs")
                        .role(Role::TabList)
                        .flex()
                        .gap_0p5()
                        .p(px(3.))
                        .rounded(px(10.))
                        .bg(rgb(theme::HOVER))
                        .child(tab(
                            "record-text-original",
                            tr("Original text"),
                            Tab::Original,
                        ))
                        .child(tab(
                            "record-text-translation",
                            tr("Translation"),
                            Tab::Translation,
                        ))
                        .child(tab("record-text-both", tr("Both"), Tab::Both)),
                )
            })
            .when(!two && self.writable, |d| {
                d.child(
                    link("record-text-add", tr("+ Add the translation")).on_click(
                        cx.listener(|this, _, window, cx| this.add_translation(window, cx)),
                    ),
                )
            })
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .child(size(
                        "record-text-smaller",
                        tr("Smaller text"),
                        "A−",
                        -1,
                        13.,
                    ))
                    .child(size("record-text-larger", tr("Larger text"), "A+", 1, 17.)),
            )
    }

    fn render_tools(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let looked = !value(&self.search, cx).trim().is_empty();
        let found = self.found(cx);
        let said = match found {
            0 => tr("not found"),
            _ => format!("{} / {found}", self.hit + 1),
        };
        let copy = if self.copied {
            tr("Copied")
        } else {
            tr("Copy")
        };
        div()
            .flex_none()
            .px_5()
            .py_2()
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.search).cleanable(true).prefix(icon(
                        "search",
                        15.,
                        theme::MUTED,
                    )),
                ),
            )
            .when(looked, |d| {
                d.child(
                    div()
                        .id("record-text-found")
                        .role(Role::Status)
                        .aria_label(said.clone())
                        .text_size(px(12.))
                        .text_color(rgb(theme::MUTED))
                        .whitespace_nowrap()
                        .child(said),
                )
            })
            .child(
                small_button("record-text-copy", copy)
                    .on_click(cx.listener(|this, _, _, cx| this.copy(cx))),
            )
            .when(self.writable, |d| {
                d.child(
                    small_button("record-text-edit", tr("Correct"))
                        .on_click(cx.listener(|this, _, window, cx| this.edit(window, cx))),
                )
            })
    }

    fn render_paragraph(&self, id: String, paragraph: Paragraph) -> impl IntoElement {
        let on = |ranks: &[(usize, Range<usize>)], now: Option<usize>| -> Vec<_> {
            let ranks = ranks.iter();
            ranks
                .map(|(rank, range)| (range.clone(), Some(*rank) == now))
                .collect()
        };
        let marks = model::marks(
            &on(&paragraph.uncertain, self.word),
            &on(&paragraph.found, Some(self.hit)),
        );
        let marks = marks.into_iter().map(|(range, mark)| {
            let ground = match mark {
                Mark::Uncertain(false) => UNCERTAIN,
                Mark::Uncertain(true) => UNCERTAIN_NOW,
                Mark::Found(false) => FOUND,
                Mark::Found(true) => FOUND_NOW,
            };
            let style = HighlightStyle {
                background_color: Some(rgb(ground).into()),
                ..Default::default()
            };
            (range, style)
        });
        selectable_styled(id, paragraph.text, marks.collect())
    }

    /// The names of the two texts over their columns.
    fn render_names(&self) -> impl IntoElement {
        let name = |text: String| {
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        div()
            .flex_none()
            .px_5()
            .pt_3()
            .flex()
            .gap_6()
            .child(name(tr("Original text")))
            .child(name(tr("Translation")))
    }

    fn render_text(&self, cx: &mut Context<Self>) -> AnyElement {
        let size = self.size as f32;
        let rows = model::rows(self.columns(cx)).into_iter().enumerate();
        let rows = rows.map(|(i, row)| {
            let columns = row.into_iter().enumerate().map(|(j, column)| {
                let paragraphs = column.into_iter().enumerate().map(|(k, paragraph)| {
                    self.render_paragraph(format!("record-text-{i}-{j}-{k}"), paragraph)
                });
                div()
                    .flex_1()
                    .min_w_0()
                    // A longer line is hard to follow.
                    .max_w(px(size * 42.))
                    .flex()
                    .flex_col()
                    .gap(px(size * 0.9))
                    .children(paragraphs)
            });
            div().flex_none().flex().gap_6().children(columns)
        });
        let text = div()
            .id("record-text")
            .debug_selector(|| "record-text".to_owned())
            .role(Role::Document)
            .aria_label(self.heading.title.clone())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px_5()
            .py_4()
            .flex()
            .flex_col()
            .gap(px(size * 0.9))
            .text_size(px(size))
            .line_height(px((size * 1.6).round()))
            .children(rows);
        selection_page("record-text-page", text).into_any_element()
    }

    fn render_fields(&self, typed: &Typed) -> AnyElement {
        let size = self.size as f32;
        let field = |side: &Side| {
            let (state, name) = match side {
                Side::Original => (&typed.original, tr("Original text")),
                Side::Translation => (&typed.translation, tr("Translation")),
            };
            div().flex_1().min_w_0().h_full().child(
                Textarea::new(state)
                    .h(gpui::relative(1.))
                    .text_size(px(size))
                    .line_height(px((size * 1.6).round()))
                    .aria_label(name),
            )
        };
        div()
            .flex_1()
            .min_h_0()
            .px_5()
            .py_3()
            .flex()
            .gap_6()
            .children(self.tab.sides().iter().map(field))
            .into_any_element()
    }

    fn render_question(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = tr("This text is not kept yet.");
        div()
            .id("record-text-asking")
            .role(Role::Alert)
            .aria_label(text.clone())
            .flex_none()
            .mx_5()
            .mt_3()
            .p_3()
            .rounded_md()
            .bg(rgb(theme::ACCENT_TINT))
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(text)
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("record-text-go-on", tr("Go on correcting"), true).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.asking = None;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        button("record-text-discard", tr("Discard the text"), false)
                            .on_click(cx.listener(|this, _, _, cx| this.discard(cx))),
                    ),
            )
    }

    fn render_words(&self, count: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let text = match self.word {
            Some(at) => tr("Uncertain word %1$d of %2$d")
                .replace("%1$d", &(at + 1).to_string())
                .replace("%2$d", &count.to_string()),
            None => uncertain_words(count),
        };
        let arrow = |id: &'static str, name: String, picture: &'static str, forward: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(name)
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(UNCERTAIN)))
                .on_click(cx.listener(move |this, _, _, cx| this.step_word(forward, cx)))
                .child(icon(picture, 16., UNCERTAIN_TEXT))
        };
        div()
            .flex_none()
            .pl_5()
            .pr_3()
            .py_1()
            .flex()
            .items_center()
            .border_t_1()
            .border_color(rgb(UNCERTAIN))
            .bg(rgb(0xfdf5e2))
            .text_size(px(13.))
            .text_color(rgb(UNCERTAIN_TEXT))
            .child(
                div()
                    .id("record-text-words")
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .flex_1()
                    .child(text),
            )
            .child(arrow(
                "record-text-word-before",
                tr("Previous uncertain word"),
                "chevron-up",
                false,
            ))
            .child(arrow(
                "record-text-word-after",
                tr("Next uncertain word"),
                "chevron-down",
                true,
            ))
    }

    fn render_foot(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .px_5()
            .py_3()
            .flex()
            .items_center()
            .gap_2()
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("Write [?] after a word you are not sure of, and take it away once you are.")),
            )
            .child(
                button("record-text-cancel", tr("Cancel"), false)
                    .on_click(cx.listener(|this, _, _, cx| this.stop_editing(cx))),
            )
            .child(
                button("record-text-save", tr("Save"), true)
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            )
    }
}

/// "2 uncertain words to check".
fn uncertain_words(count: usize) -> String {
    match count {
        1 => tr("1 uncertain word to check"),
        n => tr("%d uncertain words to check").replace("%d", &n.to_string()),
    }
}

/// The text of a record on its card: all of a short one, the first lines of another, with what is to be checked. The translation when there is one: it is what the user reads.
pub(crate) fn preview(text: &Text, whole: bool) -> gpui::Div {
    let read = text.translation.as_ref().unwrap_or(&text.original);
    let (line, short) = model::excerpt(read);
    let count = model::uncertain(&text.original).len();
    let count = count.max(model::uncertain(read).len());
    let shown = div()
        .text_size(px(13.))
        .line_height(px(21.))
        .text_color(rgb(0x3d474f));
    let shown = if whole {
        let texts = [Some(&text.original), text.translation.as_ref()];
        let texts = texts.into_iter().flatten().enumerate();
        shown
            .flex()
            .flex_col()
            .gap_3()
            .children(texts.map(|(i, text)| {
                div()
                    .when(i > 0, |d| {
                        d.pt_3().border_t_1().border_color(rgb(theme::LINE))
                    })
                    .child(text.clone())
            }))
    } else if short {
        shown.child(read.clone())
    } else {
        shown.line_clamp(4).text_ellipsis().child(line)
    };
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(shown)
        .when(count > 0, |d| {
            d.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(UNCERTAIN_TEXT))
                    .child(uncertain_words(count)),
            )
        })
}

/// "Transcription and translation", or what there is of it.
pub(crate) fn preview_title(text: &Text) -> String {
    match text.translation {
        Some(_) => tr("Transcription and translation"),
        None => tr("Transcription"),
    }
}

/// The button that opens the pane.
pub(crate) fn open_button(id: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    button(id, tr("Open the text"), true).w_full().text_center()
}

impl Render for RecordText {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = match self.typed {
            Some(_) => 0,
            None => self.uncertain(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_top(cx))
            .child(self.render_tabs(cx))
            .when(self.typed.is_none(), |d| d.child(self.render_tools(cx)))
            .when(self.asking.is_some(), |d| d.child(self.render_question(cx)))
            .when(self.tab == Tab::Both, |d| d.child(self.render_names()))
            .child(match &self.typed {
                Some(typed) => self.render_fields(typed),
                None => self.render_text(cx),
            })
            .when(self.typed.is_some(), |d| d.child(self.render_foot(cx)))
            .when(words > 0, |d| d.child(self.render_words(words, cx)))
    }
}
