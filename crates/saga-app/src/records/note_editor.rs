//! The note editor (D22): port of gramps/gui/editors/editnote.py (`EditNote`): the text, the type (`MonitoredDataType` with the note types Gramps does not ignore), "Preformatted" (`set_format`), the tags, Private, the Gramps ID, and the objects the note is attached to (`NoteBackRefList`). The save rules are `saga_usecases::edit::save_note`.
//!
//! The text keeps its styles as Gramps' `StyledTextBuffer` keeps its tags (gramps/gui/widgets/styledtextbuffer.py): each change of the text field is one deletion and one insertion ([`edit_styled`]); the ranges after the change move with the text, a range around an insertion grows, and the inserted text takes the styles of the character before it (`do_mark_set`, `after_insert_text`), or of the character after it at the start of a line. The styles are shown under the field; the formatting toolbar of the mockup (`StyledTextEditor`, gramps/gui/widgets/styledtexteditor.py) is not built (`port/notes.md`, M7).

use gpui::{
    Context, Entity, EventEmitter, FontStyle, FontWeight, HighlightStyle, Role, StrikethroughStyle,
    UnderlineStyle, Window, div, prelude::*, px, rgb,
};
use gpui_component::input::{InputEvent, InputState, Textarea, TextareaState};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};

use crate::i18n::{gramps, tr};
use crate::records::editor::choices::back_references;
use crate::records::editor::frame::{EditorEvent, frame, header};
use crate::records::editor::sections::{
    RefList, SectionRequest, Sections, TagField, backref_section,
};
use crate::ui::form::{chip, error_banner, label, text_input, two_columns, value};
use crate::ui::theme;

// ---- The styles of an edited text ------------------------------------

/// The offsets after a deletion of `[at, at + len)`.
fn after_delete(x: i64, at: i64, len: i64) -> i64 {
    if x <= at {
        x
    } else if x <= at + len {
        at
    } else {
        x - len
    }
}

/// The ranges of one tag, sorted, with the overlapping and touching ones merged, as `_get_tag_from_range` reads them back from the buffer.
fn merge_ranges(mut ranges: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    ranges.retain(|(s, e)| e > s);
    ranges.sort();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (s, e) in ranges {
        match merged.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => merged.push((s, e)),
        }
    }
    merged
}

/// The text `new_text` with the styles of `old` kept as `StyledTextBuffer` keeps its tags through the edit that turns `old`'s text into it: the common start and end are kept, the middle is deleted then inserted.
pub fn edit_styled(old: &StyledText, new_text: &str) -> StyledText {
    if old.string == new_text {
        return old.clone();
    }
    let a: Vec<char> = old.string.chars().collect();
    let b: Vec<char> = new_text.chars().collect();
    let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let room = a.len().min(b.len()) - prefix;
    let suffix = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(room)
        .take_while(|(x, y)| x == y)
        .count();
    let at = prefix as i64;
    let deleted = (a.len() - prefix - suffix) as i64;
    let inserted = (b.len() - prefix - suffix) as i64;
    let mut tags: Vec<StyledTextTag> = old
        .tags
        .iter()
        .map(|t| {
            let mut t = t.clone();
            t.ranges = t
                .ranges
                .iter()
                .map(|&(s, e)| (after_delete(s, at, deleted), after_delete(e, at, deleted)))
                .filter(|(s, e)| e > s)
                .collect();
            t
        })
        .collect();
    if inserted > 0 {
        // `do_mark_set`: the styles of the character before the cursor, or of the one after it at the start of a line; the links are not carried.
        let line_start = at == 0 || a[prefix - 1] == '\n';
        let probe = if line_start { at } else { at - 1 };
        let carried: Vec<bool> = tags
            .iter()
            .map(|t| {
                t.name.value() != StyledTextTagType::LINK
                    && t.ranges.iter().any(|&(s, e)| s <= probe && probe < e)
            })
            .collect();
        for (tag, carry) in tags.iter_mut().zip(carried) {
            tag.ranges = tag
                .ranges
                .iter()
                .map(|&(s, e)| {
                    if at <= s {
                        (s + inserted, e + inserted)
                    } else if at < e {
                        (s, e + inserted)
                    } else {
                        (s, e)
                    }
                })
                .collect();
            if carry {
                tag.ranges.push((at, at + inserted));
            }
        }
    }
    // `get_text`: one tag per style and value, its ranges merged, in the order of the text.
    let mut grouped: Vec<StyledTextTag> = Vec::new();
    for tag in tags {
        match grouped
            .iter_mut()
            .find(|g| g.name == tag.name && g.value == tag.value)
        {
            Some(g) => g.ranges.extend(tag.ranges),
            None => grouped.push(tag),
        }
    }
    for tag in &mut grouped {
        tag.ranges = merge_ranges(std::mem::take(&mut tag.ranges));
    }
    grouped.retain(|t| !t.ranges.is_empty());
    grouped.sort_by_key(|t| t.ranges[0].0);
    StyledText {
        string: new_text.to_owned(),
        tags: grouped,
    }
}

/// The byte offset of a character offset.
fn byte_at(text: &str, chars: i64) -> usize {
    text.char_indices()
        .nth(chars.max(0) as usize)
        .map_or(text.len(), |(i, _)| i)
}

fn color_of(value: &Option<StyleValue>) -> Option<gpui::Hsla> {
    let Some(StyleValue::Str(text)) = value else {
        return None;
    };
    let hex = text.trim_start_matches('#');
    let hex = if hex.len() == 12 {
        // GTK's 16-bit channels: the high byte of each.
        format!("{}{}{}", &hex[0..2], &hex[4..6], &hex[8..10])
    } else {
        hex.to_owned()
    };
    u32::from_str_radix(&hex, 16).ok().map(|c| rgb(c).into())
}

/// The highlights GPUI draws for the styles: bold, italic, underline, strikethrough, colours, highlight and links. Font face, size, superscript and subscript have no GPUI highlight and are not drawn.
pub fn highlights(text: &StyledText) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let mut bounds: Vec<i64> = text
        .tags
        .iter()
        .flat_map(|t| t.ranges.iter().flat_map(|&(s, e)| [s, e]))
        .collect();
    bounds.sort_unstable();
    bounds.dedup();
    let mut out = Vec::new();
    for pair in bounds.windows(2) {
        let (s, e) = (pair[0], pair[1]);
        let mut style = HighlightStyle::default();
        let mut any = false;
        for tag in &text.tags {
            if !tag.ranges.iter().any(|&(a, b)| a <= s && e <= b) {
                continue;
            }
            any = true;
            match tag.name.value() {
                StyledTextTagType::BOLD => style.font_weight = Some(FontWeight::BOLD),
                StyledTextTagType::ITALIC => style.font_style = Some(FontStyle::Italic),
                StyledTextTagType::UNDERLINE => {
                    style.underline = Some(UnderlineStyle {
                        thickness: px(1.),
                        ..Default::default()
                    })
                }
                StyledTextTagType::STRIKETHROUGH => {
                    style.strikethrough = Some(StrikethroughStyle {
                        thickness: px(1.),
                        ..Default::default()
                    })
                }
                StyledTextTagType::FONTCOLOR => style.color = color_of(&tag.value),
                StyledTextTagType::HIGHLIGHT => style.background_color = color_of(&tag.value),
                StyledTextTagType::LINK => {
                    style.color = Some(rgb(0x2f6fde).into());
                    style.underline = Some(UnderlineStyle {
                        thickness: px(1.),
                        ..Default::default()
                    });
                }
                _ => {}
            }
        }
        if any {
            out.push((byte_at(&text.string, s)..byte_at(&text.string, e), style));
        }
    }
    out.retain(|(r, _)| !r.is_empty());
    out
}

// ---- The editor -------------------------------------------------------

/// The note types offered: `MonitoredDataType` without the types Gramps ignores, but the note's own (`get_ignore_list(extratype)`).
pub fn note_types(current: i32) -> Vec<i32> {
    let ignore = NoteType::get_ignore_list(&[current]);
    NoteType::DATAMAP
        .iter()
        .map(|row| row.value)
        .filter(|v| *v != NoteType::UNKNOWN && *v != NoteType::CUSTOM && !ignore.contains(v))
        .collect()
}

/// The D22 editor.
pub struct NoteEditor {
    base: Note,
    text: Entity<TextareaState>,
    /// The text with its styles, in step with the text field.
    styled: StyledText,
    /// The note's type (`NoteType` value); a custom type keeps its text in `base`.
    pub kind: i32,
    pub preformatted: bool,
    pub private: bool,
    tags: TagField,
    refs: Vec<RefList>,
    backrefs: Vec<(String, Handle, String)>,
    backrefs_open: bool,
    saga_id: Entity<InputState>,
    title: String,
    error: Option<(String, String)>,
}

impl EventEmitter<EditorEvent> for NoteEditor {}
impl EventEmitter<SectionRequest> for NoteEditor {}

impl Sections for NoteEditor {
    fn ref_lists(&mut self) -> &mut Vec<RefList> {
        &mut self.refs
    }
    fn tag_field(&mut self) -> &mut TagField {
        &mut self.tags
    }
}

impl NoteEditor {
    pub fn new(
        db: &DbGeneric,
        note: Note,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let styled = note.get_styledtext().clone();
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(gramps("Note"))
                .rows(10)
                .default_value(styled.string.clone())
        });
        cx.subscribe(&text, |this: &mut Self, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.sync(cx);
                cx.notify();
            }
        })
        .detach();
        let backrefs = match &note.handle {
            Some(h) => back_references(db, h),
            None => Vec::new(),
        };
        NoteEditor {
            kind: note.get_type().value(),
            preformatted: note.get_format() == Note::FORMATTED,
            private: note.private,
            tags: TagField::new(db, &note.tag_list, window, cx),
            refs: Vec::new(),
            backrefs,
            backrefs_open: false,
            saga_id: text_input(
                window,
                cx,
                note.get_saga_id().map(String::as_str).unwrap_or(""),
                gramps("ID"),
            ),
            title,
            error: None,
            text,
            styled,
            base: note,
        }
    }

    /// Follow the text field: its change since the last one moves the styles.
    fn sync(&mut self, cx: &gpui::App) {
        let now = self.text.read(cx).value().to_string();
        self.styled = edit_styled(&self.styled, &now);
    }

    /// Write the text, as typing would.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.text
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        self.sync(cx);
        cx.notify();
    }

    /// The refusal of the last save.
    pub fn set_error(&mut self, title: String, text: String, cx: &mut Context<Self>) {
        self.error = Some((title, text));
        cx.notify();
    }

    /// The refusal of the last save.
    pub fn error(&self) -> Option<&(String, String)> {
        self.error.as_ref()
    }

    /// The objects the note is attached to.
    pub fn back_references(&self) -> &[(String, Handle, String)] {
        &self.backrefs
    }

    /// The text with its styles as the field shows it.
    pub fn styled(&self, cx: &gpui::App) -> StyledText {
        edit_styled(&self.styled, &self.text.read(cx).value())
    }

    /// The note as the editor shows it.
    pub fn note(&self, cx: &gpui::App) -> Note {
        let mut note = self.base.clone();
        note.set_styledtext(self.styled(cx));
        if self.kind != note.get_type().value() {
            note.set_type(NoteType::from_value(self.kind));
        }
        note.set_format(if self.preformatted {
            Note::FORMATTED
        } else {
            Note::FLOWED
        });
        note.private = self.private;
        note.tag_list = self.tags.chosen.clone();
        let gid = value(&self.saga_id, cx);
        note.set_saga_id((!gid.trim().is_empty()).then(|| gid.trim().to_owned()));
        note
    }
}

impl Render for NoteEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut types = div().flex().flex_wrap().gap_2();
        for value in note_types(self.base.get_type().value()) {
            types = types.child(
                chip(
                    format!("note-type-{value}"),
                    NoteType::from_value(value).to_string(),
                    self.kind == value,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.kind = value;
                    cx.notify();
                })),
            );
        }
        let styled = self.styled(cx);
        let shown = (!styled.tags.is_empty()).then(|| {
            let runs = highlights(&styled);
            div()
                .id("note-styles")
                .p_3()
                .rounded_md()
                .bg(rgb(theme::BG))
                .text_sm()
                .when(self.preformatted, |d| d.whitespace_nowrap())
                .child(gpui::StyledText::new(styled.string.clone()).with_highlights(runs))
        });
        let left = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(error_banner(&self.error))
            .child(label(gramps("Type")))
            .child(types)
            .child(
                chip(
                    "note-preformatted",
                    tr("Preformatted text"),
                    self.preformatted,
                )
                .role(Role::CheckBox)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.preformatted = !this.preformatted;
                    cx.notify();
                })),
            )
            .child(label(gramps("Note")))
            .child(Textarea::new(&self.text))
            .when_some(shown, |d, shown| {
                d.child(label(tr("Formatting"))).child(shown)
            })
            .child(self.tags.render(cx))
            .into_any_element();
        let right = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(backref_section(
                "note-backrefs",
                tr("Attached to"),
                &self.backrefs,
                self.backrefs_open,
                |this: &mut Self| this.backrefs_open = !this.backrefs_open,
                cx,
            ))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr(
                        "A note can be shared by several records: changing it here changes it wherever it appears.",
                    )),
            )
            .into_any_element();
        let head = header(
            self.private,
            &self.saga_id,
            |this: &mut Self| this.private = !this.private,
            cx,
        );
        frame(
            self.title.clone(),
            head,
            two_columns(left, right),
            false,
            cx,
        )
    }
}
