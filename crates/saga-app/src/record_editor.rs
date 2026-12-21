//! The editors of the records that people and events refer to: source (`EditSource`, gramps/gui/editors/editsource.py), citation (`EditCitation`, editcitation.py), place (`EditPlace`, editplace.py), repository (`EditRepository`, editrepository.py) and note (`EditNote`, editnote.py). Each shows the main fields of its Gramps editor; the save rules are those of `crate::edit`.
//!
//! They open over another editor: a new place or source from the event editor, a citation of the event, a new repository from the source editor, a note from the person editor; what they save goes back there.

use gpui::{Context, Entity, EventEmitter, Role, Window, div, prelude::*, px, rgb};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::datebase::DateBase;
use saga_model::grampstype::GrampsType;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::repotype::RepositoryType;
use saga_model::src::Source;

use crate::datefield;
use crate::editor::{
    EditorEvent, chip, confidence_labels, error_banner, frame, label, link, matches, text_input,
    value,
};
use crate::i18n::{gramps, tr};
use crate::theme;

/// A record of one of the five kinds.
// One record per editor, moved rarely: boxing the large variants would buy nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Record {
    Source(Source),
    Citation(Citation),
    Place(Place),
    Repository(Repository),
    Note(Note),
}

/// What a record editor asks besides saving: a new repository for the source, in the repository editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewRepository;

/// The place types offered as chips.
pub const PLACE_TYPES: [i32; 12] = [
    PlaceType::COUNTRY,
    PlaceType::STATE,
    PlaceType::REGION,
    PlaceType::PROVINCE,
    PlaceType::DEPARTMENT,
    PlaceType::COUNTY,
    PlaceType::MUNICIPALITY,
    PlaceType::CITY,
    PlaceType::TOWN,
    PlaceType::VILLAGE,
    PlaceType::PARISH,
    PlaceType::UNKNOWN,
];

/// The repository types offered as chips.
pub const REPOSITORY_TYPES: [i32; 10] = [
    RepositoryType::LIBRARY,
    RepositoryType::ARCHIVE,
    RepositoryType::CHURCH,
    RepositoryType::CEMETERY,
    RepositoryType::WEBSITE,
    RepositoryType::COLLECTION,
    RepositoryType::ALBUM,
    RepositoryType::BOOKSTORE,
    RepositoryType::SAFE,
    RepositoryType::UNKNOWN,
];

/// The note types offered as chips.
pub const NOTE_TYPES: [i32; 4] = [
    NoteType::GENERAL,
    NoteType::RESEARCH,
    NoteType::TRANSCRIPT,
    NoteType::SOURCE_TEXT,
];

/// A record editor.
pub struct RecordEditor {
    base: Record,
    /// The text fields, by name: the source's title, author, pubinfo and abbreviation; the citation's page and date; the place's name, latitude and longitude; the repository's name.
    fields: Vec<(&'static str, String, Entity<InputState>)>,
    /// The type chosen among the chips (place, repository, note).
    pub kind: i32,
    /// The text of a note, or a new note of a source or citation.
    text: Entity<TextareaState>,
    /// A place's enclosing place, or a source's repository.
    pub link: Option<(Handle, String)>,
    link_query: Entity<InputState>,
    choices: Vec<(Handle, String)>,
    pub confidence: i64,
    gramps_id: Entity<InputState>,
    title: String,
    error: Option<(String, String)>,
}

impl EventEmitter<EditorEvent> for RecordEditor {}
impl EventEmitter<NewRepository> for RecordEditor {}

fn gid_of(record: &Record) -> String {
    match record {
        Record::Source(o) => o.get_gramps_id(),
        Record::Citation(o) => o.get_gramps_id(),
        Record::Place(o) => o.get_gramps_id(),
        Record::Repository(o) => o.get_gramps_id(),
        Record::Note(o) => o.get_gramps_id(),
    }
    .cloned()
    .unwrap_or_default()
}

/// The tree's places with their titles.
pub fn place_choices(db: &DbGeneric) -> Vec<(Handle, String)> {
    db.iter_places()
        .filter_map(Result::ok)
        .filter_map(|p| {
            let title = saga_calc::display_place::displayer()
                .display(db, Some(&p), None, 0)
                .unwrap_or_default();
            Some((p.handle.clone()?, title))
        })
        .collect()
}

impl RecordEditor {
    /// An editor of `record`, of the tree or new.
    pub fn new(
        db: &DbGeneric,
        record: Record,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut fields = Vec::new();
        let mut field = |name: &'static str,
                         caption: String,
                         text: &str,
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            fields.push((name, caption.clone(), text_input(window, cx, text, caption)));
        };
        let mut kind = 0;
        let mut link = None;
        let mut choices = Vec::new();
        let mut confidence = Citation::CONF_NORMAL;
        let mut note_text = String::new();
        match &record {
            Record::Source(o) => {
                field("title", gramps("Title"), o.get_title(), window, cx);
                field("author", gramps("Author"), o.get_author(), window, cx);
                field(
                    "pubinfo",
                    tr("Pub. info."),
                    o.get_publication_info(),
                    window,
                    cx,
                );
                field(
                    "abbrev",
                    gramps("Abbreviation"),
                    o.get_abbreviation(),
                    window,
                    cx,
                );
                choices = db
                    .iter_repositories()
                    .filter_map(Result::ok)
                    .filter_map(|r| Some((r.handle.clone()?, r.get_name().to_owned())))
                    .collect();
                link = o
                    .get_reporef_list()
                    .first()
                    .and_then(|r| r.r#ref.clone())
                    .and_then(|h| choices.iter().find(|(c, _)| *c == h).cloned());
            }
            Record::Citation(o) => {
                field("page", gramps("Volume/Page"), o.get_page(), window, cx);
                let date = if o.get_date_object().is_empty() {
                    String::new()
                } else {
                    saga_date::datehandler::display(o.get_date_object())
                };
                field("date", gramps("Date"), &date, window, cx);
                confidence = o.get_confidence_level();
            }
            Record::Place(o) => {
                field("name", gramps("Name"), o.get_name().get_value(), window, cx);
                field("latitude", gramps("Latitude"), o.get_latitude(), window, cx);
                field(
                    "longitude",
                    gramps("Longitude"),
                    o.get_longitude(),
                    window,
                    cx,
                );
                kind = o.get_type().value();
                choices = place_choices(db)
                    .into_iter()
                    .filter(|(h, _)| Some(h) != o.handle.as_ref())
                    .collect();
                link = o
                    .get_placeref_list()
                    .first()
                    .and_then(|r| r.r#ref.clone())
                    .and_then(|h| choices.iter().find(|(c, _)| *c == h).cloned());
            }
            Record::Repository(o) => {
                field("name", gramps("Name"), o.get_name(), window, cx);
                kind = o.get_type().value();
            }
            Record::Note(o) => {
                kind = o.get_type().value();
                note_text = o.get();
            }
        }
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(tr("Add a note"))
                .rows(4)
                .default_value(note_text)
        });
        RecordEditor {
            fields,
            kind,
            text,
            link,
            link_query: text_input(window, cx, "", tr("Search")),
            choices,
            confidence,
            gramps_id: text_input(window, cx, &gid_of(&record), gramps("ID")),
            title,
            error: None,
            base: record,
        }
    }

    /// The kind of record.
    pub fn record(&self) -> &Record {
        &self.base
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

    /// Write a field, as typing would.
    pub fn set_field(
        &mut self,
        name: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((_, _, state)) = self.fields.iter().find(|(n, _, _)| *n == name) {
            state.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
        cx.notify();
    }

    /// Write the note's text.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.text
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
    }

    /// Choose the enclosing place or the repository.
    pub fn set_link(&mut self, link: Option<(Handle, String)>, cx: &mut Context<Self>) {
        if let Some(choice) = &link
            && !self.choices.contains(choice)
        {
            self.choices.push(choice.clone());
        }
        self.link = link;
        cx.notify();
    }

    fn field(&self, name: &str, cx: &gpui::App) -> String {
        self.fields
            .iter()
            .find(|(n, _, _)| *n == name)
            .map(|(_, _, s)| value(s, cx))
            .unwrap_or_default()
    }

    /// The text of the note: the note itself, or the new note of a source or citation.
    pub fn note_text(&self, cx: &gpui::App) -> String {
        self.text.read(cx).value().to_string()
    }

    /// The record as the editor shows it.
    pub fn result(&self, cx: &gpui::App) -> Record {
        let gid = value(&self.gramps_id, cx);
        let gid = (!gid.trim().is_empty()).then(|| gid.trim().to_owned());
        let link = self.link.as_ref().map(|(h, _)| h.clone());
        match &self.base {
            Record::Source(o) => {
                let mut o = o.clone();
                o.set_title(self.field("title", cx));
                o.set_author(self.field("author", cx));
                o.set_publication_info(self.field("pubinfo", cx));
                o.set_abbreviation(self.field("abbrev", cx));
                let mut refs = o.get_reporef_list().clone();
                match (link, refs.is_empty()) {
                    (Some(h), true) => {
                        let mut r = RepoRef::new();
                        r.r#ref = Some(h);
                        refs.push(r);
                    }
                    (Some(h), false) => refs[0].r#ref = Some(h),
                    (None, false) => {
                        refs.remove(0);
                    }
                    (None, true) => {}
                }
                o.set_reporef_list(refs);
                o.set_gramps_id(gid);
                Record::Source(o)
            }
            Record::Citation(o) => {
                let mut o = o.clone();
                o.set_page(self.field("page", cx));
                let text = self.field("date", cx);
                let mut date = saga_date::date::Date::default();
                if !text.trim().is_empty() {
                    saga_date::datehandler::set_date(&mut date, &text);
                }
                o.set_date_object(date);
                o.set_confidence_level(self.confidence);
                o.set_gramps_id(gid);
                Record::Citation(o)
            }
            Record::Place(o) => {
                let mut o = o.clone();
                let mut name: PlaceName = o.get_name().clone();
                name.set_value(self.field("name", cx).trim().to_owned());
                o.set_name(name);
                o.set_latitude(self.field("latitude", cx).trim().to_owned());
                o.set_longitude(self.field("longitude", cx).trim().to_owned());
                o.set_type(PlaceType::from_value(self.kind));
                let mut refs = o.get_placeref_list().clone();
                match (link, refs.is_empty()) {
                    (Some(h), true) => {
                        let mut r = PlaceRef::new();
                        r.r#ref = Some(h);
                        refs.push(r);
                    }
                    (Some(h), false) => refs[0].r#ref = Some(h),
                    (None, false) => {
                        refs.remove(0);
                    }
                    (None, true) => {}
                }
                o.set_placeref_list(refs);
                o.set_gramps_id(gid);
                Record::Place(o)
            }
            Record::Repository(o) => {
                let mut o = o.clone();
                o.set_name(self.field("name", cx));
                o.set_type(RepositoryType::from_value(self.kind));
                o.set_gramps_id(gid);
                Record::Repository(o)
            }
            Record::Note(o) => {
                let mut o = o.clone();
                o.set(&self.note_text(cx));
                o.set_type(NoteType::from_value(self.kind));
                o.set_gramps_id(gid);
                Record::Note(o)
            }
        }
    }

    fn types(&self) -> &'static [i32] {
        match self.base {
            Record::Place(_) => &PLACE_TYPES,
            Record::Repository(_) => &REPOSITORY_TYPES,
            Record::Note(_) => &NOTE_TYPES,
            _ => &[],
        }
    }

    fn type_name(&self, value: i32) -> String {
        match self.base {
            Record::Place(_) => PlaceType::from_value(value).to_string(),
            Record::Repository(_) => RepositoryType::from_value(value).to_string(),
            _ => NoteType::from_value(value).to_string(),
        }
    }
}

impl Render for RecordEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(error_banner(&self.error));
        for (name, caption, state) in &self.fields {
            body = body.child(label(caption.clone())).child(Input::new(state));
            if *name == "date" {
                let line = datefield::understood(&value(state, cx));
                body = body.when_some(line, |d, line| {
                    d.child(
                        div()
                            .id("record-date-understood")
                            .role(Role::Status)
                            .aria_label(line.clone())
                            .text_size(px(13.))
                            .text_color(rgb(theme::ACCENT))
                            .child(line),
                    )
                });
            }
        }
        let types = self.types();
        if !types.is_empty() {
            let mut row = div().flex().flex_wrap().gap_2();
            for &value in types {
                row = row.child(
                    chip(
                        format!("record-type-{value}"),
                        self.type_name(value),
                        self.kind == value,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.kind = value;
                        cx.notify();
                    })),
                );
            }
            body = body.child(label(gramps("Type"))).child(row);
        }
        if let Record::Citation(_) = self.base {
            let mut row = div().flex().flex_wrap().gap_1();
            for (level, text) in confidence_labels().into_iter().enumerate() {
                let level = level as i64;
                row = row.child(
                    chip(
                        format!("record-confidence-{level}"),
                        text,
                        self.confidence == level,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.confidence = level;
                        cx.notify();
                    })),
                );
            }
            body = body.child(label(gramps("Confidence"))).child(row);
        }
        if matches!(self.base, Record::Place(_) | Record::Source(_)) {
            let caption = match self.base {
                Record::Place(_) => gramps("Enclosed By"),
                _ => gramps("Repository"),
            };
            let mut list = div().flex().flex_col();
            for (i, (handle, text)) in matches(&self.choices, &value(&self.link_query, cx), 6)
                .into_iter()
                .enumerate()
            {
                let choice = (handle.clone(), text.clone());
                let query = self.link_query.clone();
                list = list.child(
                    div()
                        .id(("record-match", i))
                        .role(Role::ListBoxOption)
                        .aria_label(text.clone())
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .text_sm()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_link(Some(choice.clone()), cx);
                            query.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                        }))
                        .child(text.clone()),
                );
            }
            body =
                body.child(label(caption))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div().flex_1().text_sm().child(
                                    self.link
                                        .as_ref()
                                        .map_or_else(|| tr("Nothing"), |(_, t)| t.clone()),
                                ),
                            )
                            .when(self.link.is_some(), |d| {
                                d.child(link("record-link-clear", tr("Remove")).on_click(
                                    cx.listener(|this, _, _, cx| this.set_link(None, cx)),
                                ))
                            }),
                    )
                    .child(Input::new(&self.link_query))
                    .child(list)
                    .when(matches!(self.base, Record::Source(_)), |d| {
                        d.child(
                            link("record-new-repository", tr("New repository…"))
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(NewRepository))),
                        )
                    });
        }
        if !matches!(self.base, Record::Place(_) | Record::Repository(_)) {
            let caption = match self.base {
                Record::Note(_) => gramps("Note"),
                _ => tr("Add a note"),
            };
            body = body.child(label(caption)).child(Textarea::new(&self.text));
        }
        let header = div()
            .w(px(110.))
            .child(Input::new(&self.gramps_id))
            .into_any_element();
        frame(
            self.title.clone(),
            header,
            body.into_any_element(),
            false,
            cx,
        )
    }
}
