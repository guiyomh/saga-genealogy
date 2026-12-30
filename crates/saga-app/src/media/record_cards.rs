//! "Records on this image": a card for each citation the media is the image of, beside the image in the document view and in the media editor. A Saga addition (`port/notes.md`): a register's view has several records, and Gramps shows neither on the media.
//!
//! One card is open at a time: whom the record is about, the events it proves, its citation and its images with their frames, then its actions, its page and its number. The view that shows the cards draws the frames, saves and opens what they ask for ([`CardsEvent`]).

mod card;

pub(crate) use card::subtitle;

use std::path::PathBuf;

use gpui::{App, Context, Entity, EventEmitter, PathPromptOptions, SharedString, Window};
use gpui_component::input::InputState;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::mediaref::Rect;
use saga_usecases::edit::RecordFields;

use crate::i18n::tr;
use crate::media::document::{DocCitation, DocFrame, DocRecord, Document, RecordPart};
use crate::media::record_card::{FRAME, OTHER_FRAME};
use crate::ui::form::{text_input, value};
use crate::ui::theme;

/// The most records of an image for the first one to be open at once: past that, the list of them comes first.
const FEW: usize = 3;

/// What a card asks of the view that shows it. A `usize` is the place of the record in [`Document::citations`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CardsEvent {
    /// The card open, or the frame shown, is another one.
    Picked,
    /// Open a person, an event or a citation.
    Open(ObjKey, Handle),
    /// Keep the pages, the numbers and the links typed.
    Save(Vec<RecordFields>),
    /// Leave without them.
    Discard,
    /// Draw the frame shown again, or the first one.
    Frame(usize),
    /// Draw one more frame, for the rest of the record; or give that up.
    Extend(usize),
    StopExtending,
    /// Take away the frame of this place on the image.
    Unframe(usize, usize),
    /// The rest of the record is on these other images.
    OtherImages(Handle, Vec<PathBuf>),
    /// Show another image of the record.
    Page(Handle, Handle),
    Read(Handle),
    TakeOff(Handle),
    /// Add another record of the image.
    Another,
    /// Read the text of the record of a citation.
    Text(Handle),
    EditNote(Handle),
}

/// A frame to draw on an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CardMark {
    pub(crate) rect: Rect,
    pub(crate) label: String,
    pub(crate) color: u32,
    /// Whether it is the current one of several, which has a tint.
    pub(crate) current: bool,
    /// The place in [`Document::people`], for the frame of a person's reference.
    pub(crate) person: Option<usize>,
    /// The citation of its record, and its place among the frames of that record on the image.
    pub(crate) record: Option<(Handle, usize)>,
}

/// The page, the number and the link of a record, being typed.
struct Fields {
    citation: Handle,
    /// The page of the citation when the fields were filled.
    written: String,
    place: Entity<InputState>,
    number: Entity<InputState>,
    /// The web address of a record that has none.
    address: Option<Entity<InputState>>,
    /// Whether its field is shown: after a click on "Add the link".
    adding: bool,
}

/// The cards of the records of an image.
pub struct RecordCards {
    document: Option<Document>,
    writable: bool,
    /// Whether the view has a Save button of its own for what is typed: the media editor.
    in_editor: bool,
    /// The person whose sheet opened the image: their record is the one open first.
    person: Option<Handle>,
    /// The record whose card is open.
    open: Option<Handle>,
    /// The image shown, among those of the record: the media itself, or another page in the editor.
    pub(crate) shown: Handle,
    /// The place of the current frame among those of the open record on the image shown.
    part: usize,
    /// One more frame is being drawn for the open record.
    pub(crate) extending: bool,
    /// Leaving was asked with something typed that is not saved.
    pub(crate) asking: bool,
    fields: Vec<Fields>,
    /// In the editor, the text of the open card is unfolded.
    whole_text: bool,
}

impl EventEmitter<CardsEvent> for RecordCards {}

impl RecordCards {
    pub(crate) fn new(writable: bool, in_editor: bool, person: Option<Handle>) -> Self {
        RecordCards {
            document: None,
            writable,
            in_editor,
            person,
            open: None,
            shown: String::new(),
            part: 0,
            extending: false,
            asking: false,
            fields: Vec::new(),
            whole_text: false,
        }
    }

    /// The records of an image, read again or of another one. The card open stays so while its record is there; else it is that of the person the image was opened from, or the first one of a few.
    pub(crate) fn set_document(&mut self, document: Option<Document>, cx: &mut Context<Self>) {
        let before = self.document.as_ref().map(|d| d.handle.clone());
        let now = document.as_ref().map(|d| d.handle.clone());
        self.document = document;
        if before != now {
            self.shown = now.clone().unwrap_or_default();
            self.part = 0;
        }
        let there = |open: &Handle| self.records().any(|(_, c, _)| c.handle == *open);
        let kept = match &self.open {
            Some(open) => there(open),
            // All folded by the user.
            None => before == now,
        };
        if !kept {
            let named = self.person.as_ref().and_then(|person| {
                self.records()
                    .find(|(_, _, record)| record.people.contains(person))
            });
            let few = self.records().count() <= FEW;
            let first = named.or_else(|| self.records().next().filter(|_| few));
            self.open = first.map(|(_, citation, _)| citation.handle.clone());
            self.part = 0;
        }
        if self.part >= self.frames_shown() {
            self.part = 0;
        }
        cx.notify();
    }

    fn records(&self) -> impl Iterator<Item = (usize, &DocCitation, &DocRecord)> {
        self.document.iter().flat_map(Document::records)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.records().next().is_none()
    }

    /// The place, among the citations, of the record whose card is open.
    pub fn opened(&self) -> Option<usize> {
        let open = self.open.as_ref()?;
        let mut records = self.records();
        records
            .find(|(_, c, _)| c.handle == *open)
            .map(|(i, _, _)| i)
    }

    /// The citation of the record whose card is open.
    pub(crate) fn opened_citation(&self) -> Option<&Handle> {
        self.open.as_ref()
    }

    /// The place of the current frame on the image shown.
    pub(crate) fn part(&self) -> usize {
        self.part
    }

    /// How many frames the open record has on the image shown.
    fn frames_shown(&self) -> usize {
        let parts = match (self.opened(), &self.document) {
            (Some(i), Some(document)) => document.parts_of(i),
            _ => return 0,
        };
        let on_it = parts.iter().filter(|p| p.media == self.shown);
        on_it.filter(|p| p.area.is_some()).count()
    }

    /// Open the card of a record, on one of its frames.
    pub(crate) fn pick(&mut self, citation: &str, part: usize, cx: &mut Context<Self>) {
        if self.open.as_deref() != Some(citation) {
            self.whole_text = false;
        }
        self.open = Some(citation.to_owned());
        self.part = part;
        cx.emit(CardsEvent::Picked);
        cx.notify();
    }

    /// The frames to draw on an image of the records, `selected` being a person without a record. Beside records, orange is the one whose card is open; without them, everyone framed. On another page of the open record, only its own frames are known.
    pub(crate) fn marks(&self, media: &str, selected: Option<usize>) -> Vec<CardMark> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let opened = self.opened();
        if media != document.handle {
            let Some(citation) = opened.and_then(|i| document.citations.get(i)) else {
                return Vec::new();
            };
            let names = citation.record.iter().map(|r| r.names.join(", "));
            let name: String = names.collect();
            let parts = opened.map(|i| document.parts_of(i)).unwrap_or_default();
            let all = parts.len();
            let here = parts.into_iter().enumerate();
            return here
                .filter(|(_, part)| part.media == media)
                .filter_map(|(at, part)| Some((at, part.area?)))
                .enumerate()
                .map(|(n, (at, rect))| CardMark {
                    rect,
                    label: format!("{name} · {}/{all}", at + 1),
                    color: FRAME,
                    current: self.part == n,
                    person: None,
                    record: Some((citation.handle.clone(), n)),
                })
                .collect();
        }
        let records = !self.is_empty();
        let several = opened.is_some_and(|i| document.frames_of(i).len() > 1);
        let of = |frame: DocFrame| {
            let (open, current) = match frame.record {
                Some((at, n)) => {
                    let open = opened == Some(at);
                    (open, open && several && self.part == n)
                }
                None => {
                    let selected = frame.person.is_some() && frame.person == selected;
                    (selected, selected)
                }
            };
            CardMark {
                rect: frame.rect,
                label: frame.label,
                color: match (records, open) {
                    (true, false) => OTHER_FRAME,
                    (false, true) => theme::ACCENT,
                    _ => FRAME,
                },
                current,
                person: frame.person,
                record: frame.record.and_then(|(at, n)| {
                    let citation = document.citations.get(at)?;
                    Some((citation.handle.clone(), n))
                }),
            }
        };
        document.frames().into_iter().map(of).collect()
    }

    /// One more frame was drawn on the image shown: it is the current one once the tree has it.
    pub(crate) fn expect_frame(&mut self) {
        self.part = self.frames_shown();
    }

    /// Another image of the open record is shown.
    pub(crate) fn show(&mut self, media: &str, cx: &mut Context<Self>) {
        if self.shown != media {
            self.shown = media.to_owned();
            self.part = 0;
            cx.notify();
        }
    }

    /// The parts to read of the record of a citation.
    pub(crate) fn parts_of(&self, citation: &str) -> Vec<RecordPart> {
        let found = self.records().find(|(_, c, _)| c.handle == citation);
        let found = found.map(|(i, _, _)| i).zip(self.document.as_ref());
        found.map_or_else(Vec::new, |(i, document)| document.parts_of(i))
    }

    /// Open a card, or fold the one open.
    fn toggle(&mut self, citation: &Handle, cx: &mut Context<Self>) {
        if self.open.as_ref() == Some(citation) {
            self.open = None;
            cx.emit(CardsEvent::Picked);
            cx.notify();
        } else {
            self.pick(citation, 0, cx);
        }
    }

    /// Choose the images the open record goes on over, in the file dialog.
    pub(crate) fn choose_other_images(&self, cx: &mut Context<Self>) {
        let Some(citation) = self.open.clone() else {
            return;
        };
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(SharedString::from(tr("Add an image"))),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(files))) = paths.await {
                let _ = this.update(cx, |_, cx| {
                    cx.emit(CardsEvent::OtherImages(citation.clone(), files))
                });
            }
        })
        .detach();
    }

    /// The fields of the records shown: those of a record whose page or link changed in the tree are filled again.
    fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let same = self
            .records()
            .map(|(_, c, r)| (&c.handle, &r.written, c.line.links.is_empty()))
            .eq(self
                .fields
                .iter()
                .map(|f| (&f.citation, &f.written, f.address.is_some())));
        if same {
            return;
        }
        let records: Vec<_> = self
            .records()
            .map(|(_, c, r)| {
                let no_link = c.line.links.is_empty();
                (c.handle.clone(), r.written.clone(), r.page.clone(), no_link)
            })
            .collect();
        let mut before = std::mem::take(&mut self.fields);
        for (citation, written, page, no_link) in records {
            let kept = before.iter().position(|f| {
                f.citation == citation && f.written == written && f.address.is_some() == no_link
            });
            self.fields.push(match kept {
                Some(i) => before.swap_remove(i),
                None => {
                    let number = page.number.as_deref().unwrap_or_default();
                    let fields = Fields {
                        citation,
                        written,
                        place: text_input(window, cx, &page.place, tr("view 122")),
                        number: text_input(window, cx, number, String::new()),
                        address: no_link
                            .then(|| text_input(window, cx, "", "https://…".to_owned())),
                        adding: false,
                    };
                    // The view's own Save button follows what is typed.
                    let inputs = [Some(&fields.place), Some(&fields.number)];
                    for input in inputs
                        .into_iter()
                        .chain([fields.address.as_ref()])
                        .flatten()
                    {
                        cx.observe(input, |_, _, cx| cx.notify()).detach();
                    }
                    fields
                }
            });
        }
    }

    /// The pages, numbers and links typed that the tree does not have.
    pub(crate) fn changes(&self, cx: &App) -> Vec<RecordFields> {
        let of = |f: &Fields| {
            let (place, number) = (value(&f.place, cx), value(&f.number, cx));
            let mut records = self.records();
            let (_, citation, record) = records.find(|(_, c, _)| c.handle == f.citation)?;
            let address = f
                .address
                .as_ref()
                .filter(|_| citation.line.links.is_empty());
            let address = address.map_or_else(String::new, |a| value(a, cx).trim().to_owned());
            let changed = record.written == f.written
                && (record.page.place != place.trim()
                    || record.page.number.as_deref().unwrap_or_default() != number.trim()
                    || !address.is_empty());
            changed.then(|| RecordFields {
                citation: f.citation.clone(),
                place,
                number,
                address,
            })
        };
        self.fields.iter().filter_map(of).collect()
    }

    /// Forget what is typed.
    pub(crate) fn discard(&mut self, cx: &mut Context<Self>) {
        self.fields.clear();
        cx.notify();
    }

    /// Type the page and the number of the record at `index` of the cards; for the tests.
    pub fn type_record(
        &mut self,
        index: usize,
        place: &str,
        number: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_fields(window, cx);
        for (field, text) in [
            (&self.fields[index].place, place),
            (&self.fields[index].number, number),
        ] {
            field.update(cx, |state, cx| state.set_value(text.to_owned(), window, cx));
        }
    }

    /// Type the link of the record at `index` of the cards, which has none; for the tests.
    pub fn type_link(
        &mut self,
        index: usize,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_fields(window, cx);
        if let Some(field) = &self.fields[index].address {
            field.update(cx, |state, cx| {
                state.set_value(address.to_owned(), window, cx)
            });
        }
    }

    /// Keep the pages, numbers and links typed.
    pub(crate) fn save(&mut self, cx: &mut Context<Self>) {
        let changes = self.changes(cx);
        if !changes.is_empty() {
            cx.emit(CardsEvent::Save(changes));
        }
    }
}
