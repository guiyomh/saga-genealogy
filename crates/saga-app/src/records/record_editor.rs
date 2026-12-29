//! The editors of the place (D18), source (D19) and repository (D20), and of the citation.
//!
//! - Place: `EditPlace` (gramps/gui/editors/editplace.py): name, language, "Suggest with Wikidata" (a Saga addition, `saga_calc::tool::normalizeplaces::suggest`: the places Wikidata suggests for the name, one click fills the name, language, type, code, coordinates, other names, the Wikidata link and the enclosing place when the tree has it), type (a custom type such as "Commune" kept), code, latitude and longitude checked as `_validate_coordinate` checks them, "Paste coordinates" (`set_latlongitude`), the title `display_place` gives (`update_title`), enclosed by with dates (`PlaceRefEmbedList`, editplaceref.py), the other names with language and date (`PlaceNameEmbedList`, editplacename.py), and the tabs citations, notes, media, internet links (`WebEmbedList`, editurl.py) and references (`PlaceBackRefList`), the places it encloses shown apart. "Choose on the map" is not built.
//! - Source: `EditSource` (editsource.py): title, author, abbreviation, publication; the repositories with call number and media type (`RepoEmbedList`, editreporef.py); the tabs data (`SrcAttrEmbedList`), notes, media and the citations that use it (`CitedInTab`).
//! - Repository: `EditRepository` (editrepository.py): name, type, addresses (`AddrEmbedList`, editaddress.py), internet links, notes, and the sources it holds (`SourceBackRefList`).
//! - Citation: `EditCitation` (editcitation.py), its main fields and its source. The number of the record, which Gramps' page holds with the rest, has a field of its own (a Saga addition, `saga_calc::recordnumber`), and so has the web address of the record, which becomes a link of the citation (`saga_usecases::citation_links`).
//!
//! Every one has the tags (`MonitoredTagList`), Private and the Gramps ID. The save rules are those of `saga_usecases::edit`. The note of a source or citation is edited in `crate::records::note_editor`; `Record::Note` stays for the callers that open a note by record, and the workspace opens the note editor for it.

mod cells;
mod citation;
mod fields;
mod place;
mod repository;
mod source;
mod suggest;

use std::collections::{BTreeMap, HashSet};

use gpui::prelude::*;
use gpui::{Context, Entity, EventEmitter, Window, div};
use gpui_component::input::{InputEvent, InputState, Textarea, TextareaState};
use saga_calc::records::Act;
use saga_calc::tool::normalizeplaces as places;
use saga_calc::tool::normalizeplaces::Suggestion;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::SagaType;
use saga_model::address::Address;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::datebase::DateBase;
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
use saga_model::srcattribute::SrcAttribute;
use saga_model::url::Url;

use crate::i18n::{gramps, tr};
use crate::media::record_picture::RecordPicture;
use crate::records::editor::choices::back_references;
use crate::records::editor::frame::{EditorEvent, frame, header};
use crate::records::editor::picker::Picker;
use crate::records::editor::rows::FieldRows;
use crate::records::editor::sections::{RefList, SectionRequest, Sections, TagField};
use crate::records::event_sources::forget_media;
use crate::records::record_editor::cells::{
    address_get, address_set, gid_of, label_of, placename_get, placename_set, placeref_get,
    placeref_set, reporef_get, reporef_set, srcattr_get, srcattr_set, url_get, url_set,
};
use crate::records::record_editor::citation::picture_of;
use crate::records::record_editor::repository::{repository_choices, repository_holdings};
use crate::ui::form::{error_banner, label, text_input, two_columns, value};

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

/// Fetch the image of the citation's record from this link: the workspace does it (`crate::media::record_image`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadImage(pub String);

/// Add these files to the images of the citation, the other pages of its record: the workspace does it (`saga_usecases::media::add_citation_files`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddImages(pub Vec<std::path::PathBuf>);

/// The place editor's name or enclosing places changed: the workspace computes the title again (`EditPlace.update_title`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceChanged;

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

/// Where "Suggest with Wikidata" stands.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Suggest {
    #[default]
    Idle,
    Looking,
    Found(Vec<Suggestion>),
    Failed(String),
}

/// A record editor.
pub struct RecordEditor {
    base: Record,
    /// The text fields, by name: the source's title, author, pubinfo and abbreviation; the citation's page and date; the place's name, language, code, latitude and longitude; the repository's name.
    fields: Vec<(&'static str, String, Entity<InputState>)>,
    /// The images of the citation's record, beside the fields.
    pub picture: Option<Entity<RecordPicture>>,
    /// The web links of the citation's notes.
    links: Vec<String>,
    /// The image is being fetched.
    pub downloading: bool,
    /// The citation's date.
    pub date: Option<Entity<crate::ui::date_input::DateInput>>,
    /// The type chosen among the chips (place, repository, note).
    pub kind: i32,
    /// The text of a custom place type (`kind` is `CUSTOM`), such as "Commune": kept, and offered as a chip.
    pub custom_kind: String,
    /// "Suggest with Wikidata", and what makes its lookup (a test gives its own).
    pub suggest: Suggest,
    pub lookup_maker: crate::tools::lookup::LookupMaker,
    /// The places of the tree that hold a Wikidata link, by item.
    pub by_item: BTreeMap<String, Handle>,
    /// The text of a note, or a new note of a source or citation.
    text: Entity<TextareaState>,
    /// The citation's source.
    pub link: Option<(Handle, String)>,
    link_query: Entity<InputState>,
    choices: Vec<(Handle, String)>,
    pub confidence: i64,
    /// The records the events of the citation are about, each with whether it was that one when the editor opened, and whether it is.
    acts: Vec<(Act, bool, bool)>,
    pub private: bool,
    tags: TagField,
    refs: Vec<RefList>,
    /// A place's enclosing places, with the date each held (`PlaceRef`).
    pub enclosed_by: FieldRows<PlaceRef>,
    places: Picker,
    /// A place's other names.
    pub alt_names: FieldRows<PlaceName>,
    /// A place's or repository's internet links.
    pub urls: FieldRows<Url>,
    /// A source's repositories, with call number and media type.
    pub reporefs: FieldRows<RepoRef>,
    repositories: Picker,
    /// A source's data (`SrcAttribute`).
    pub data: FieldRows<SrcAttribute>,
    /// A repository's addresses.
    pub addresses: FieldRows<Address>,
    /// "Paste coordinates" (`latlon_entry`).
    paste: Entity<InputState>,
    /// The title `display_place` gives the place as edited.
    title_preview: String,
    preview_key: Option<String>,
    /// References given back by a nested editor, made rows at the next render, which has the window.
    pending: Vec<(Handle, String)>,
    backrefs: Vec<(String, Handle, String)>,
    open: HashSet<&'static str>,
    saga_id: Entity<InputState>,
    title: String,
    error: Option<(String, String)>,
}

impl EventEmitter<EditorEvent> for RecordEditor {}
impl EventEmitter<NewRepository> for RecordEditor {}
impl EventEmitter<DownloadImage> for RecordEditor {}
impl EventEmitter<AddImages> for RecordEditor {}
impl EventEmitter<SectionRequest> for RecordEditor {}
impl EventEmitter<PlaceChanged> for RecordEditor {}

impl Sections for RecordEditor {
    fn ref_lists(&mut self) -> &mut Vec<RefList> {
        &mut self.refs
    }
    fn tag_field(&mut self) -> &mut TagField {
        &mut self.tags
    }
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

// The columns of the secondary objects, as their editors show them.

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
        let mut date = None;
        let mut field = |name: &'static str,
                         caption: String,
                         text: &str,
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            fields.push((name, caption.clone(), text_input(window, cx, text, caption)));
        };
        let mut kind = 0;
        let mut custom_kind = String::new();
        let mut link = None;
        let mut choices = Vec::new();
        let mut confidence = Citation::CONF_NORMAL;
        let mut note_text = String::new();
        let mut refs = Vec::new();
        let tag_list: &[Handle];
        let private;
        let empty_place = Place::new();
        let empty_source = Source::new();
        let empty_repo = Repository::new();
        let (mut place, mut source, mut repo) = (&empty_place, &empty_source, &empty_repo);
        let place_list = if matches!(record, Record::Place(_)) {
            place_choices(db)
        } else {
            Vec::new()
        };
        let repo_list = if matches!(record, Record::Source(_)) {
            repository_choices(db)
        } else {
            Vec::new()
        };
        let mut reflist = |key: ObjKey,
                           title: String,
                           handles: &[Handle],
                           note_type: i32,
                           window: &mut Window,
                           cx: &mut Context<Self>| {
            let mut list = RefList::new(db, key, title, handles, window, cx);
            list.note_type = note_type;
            refs.push(list);
        };
        match &record {
            Record::Source(o) => {
                source = o;
                field("title", gramps("Title"), o.get_title(), window, cx);
                field("author", gramps("Author"), o.get_author(), window, cx);
                field(
                    "abbrev",
                    gramps("Abbreviation"),
                    o.get_abbreviation(),
                    window,
                    cx,
                );
                field(
                    "pubinfo",
                    tr("Pub. info."),
                    o.get_publication_info(),
                    window,
                    cx,
                );
                reflist(
                    ObjKey::Note,
                    gramps("Notes"),
                    &o.note_list,
                    NoteType::SOURCE,
                    window,
                    cx,
                );
                let media: Vec<Handle> = o
                    .media_list
                    .iter()
                    .filter_map(|r| r.r#ref.clone())
                    .collect();
                reflist(ObjKey::Media, tr("Gallery"), &media, 0, window, cx);
                tag_list = &o.tag_list;
                private = o.private;
            }
            Record::Citation(o) => {
                let page = saga_calc::recordnumber::split(o.get_page());
                field("page", gramps("Volume/Page"), &page.place, window, cx);
                field(
                    "number",
                    tr("Record number"),
                    &page.number.unwrap_or_default(),
                    window,
                    cx,
                );
                let caption = if saga_usecases::citation_links::of(db, o).is_empty() {
                    tr("Link of the record")
                } else {
                    tr("Other link of the record")
                };
                field("address", caption, "", window, cx);
                let input = cx.new(|cx| {
                    crate::ui::date_input::DateInput::new(
                        o.get_date_object(),
                        "record-date",
                        window,
                        cx,
                    )
                });
                cx.observe(&input, |_, _, cx| cx.notify()).detach();
                date = Some(input);
                confidence = o.get_confidence_level();
                choices = db
                    .iter_sources()
                    .filter_map(Result::ok)
                    .filter_map(|s| Some((s.handle.clone()?, s.get_title().clone())))
                    .collect();
                link = o
                    .get_reference_handle()
                    .and_then(|h| choices.iter().find(|(c, _)| c == h).cloned());
                tag_list = &o.tag_list;
                private = o.private;
            }
            Record::Place(o) => {
                place = o;
                field("name", gramps("Name"), o.get_name().get_value(), window, cx);
                field(
                    "lang",
                    gramps("Language"),
                    o.get_name().get_language(),
                    window,
                    cx,
                );
                field("code", gramps("Code"), &o.code, window, cx);
                field("latitude", gramps("Latitude"), o.get_latitude(), window, cx);
                field(
                    "longitude",
                    gramps("Longitude"),
                    o.get_longitude(),
                    window,
                    cx,
                );
                kind = o.get_type().value();
                if kind == PlaceType::CUSTOM {
                    custom_kind = o.get_type().string();
                }
                reflist(
                    ObjKey::Citation,
                    tr("Source Citations"),
                    &o.citation_list,
                    0,
                    window,
                    cx,
                );
                reflist(
                    ObjKey::Note,
                    gramps("Notes"),
                    &o.note_list,
                    NoteType::PLACE,
                    window,
                    cx,
                );
                let media: Vec<Handle> = o
                    .media_list
                    .iter()
                    .filter_map(|r| r.r#ref.clone())
                    .collect();
                reflist(ObjKey::Media, tr("Gallery"), &media, 0, window, cx);
                tag_list = &o.tag_list;
                private = o.private;
            }
            Record::Repository(o) => {
                repo = o;
                field("name", gramps("Name"), o.get_name(), window, cx);
                kind = o.get_type().value();
                reflist(
                    ObjKey::Note,
                    gramps("Notes"),
                    &o.note_list,
                    NoteType::REPO,
                    window,
                    cx,
                );
                tag_list = &o.tag_list;
                private = o.private;
            }
            Record::Note(o) => {
                kind = o.get_type().value();
                note_text = o.get();
                tag_list = &o.tag_list;
                private = o.private;
            }
        }
        let own = match &record {
            Record::Place(o) => o.handle.clone(),
            _ => None,
        };
        let enclosed_labels = place
            .placeref_list
            .iter()
            .map(|r| label_of(&place_list, r.r#ref.as_ref()))
            .collect();
        let repo_labels = source
            .reporef_list
            .iter()
            .map(|r| label_of(&repo_list, r.r#ref.as_ref()))
            .collect();
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(tr("Add a note"))
                .rows(4)
                .default_value(note_text)
        });
        let paste = text_input(window, cx, "", tr("Paste coordinates"));
        cx.subscribe_in(
            &paste,
            window,
            |this: &mut Self, state, event: &InputEvent, window, cx| {
                if let InputEvent::Change = event {
                    let text = state.read(cx).value().to_string();
                    if let Some((lat, lon)) = saga_usecases::edit::split_latlon(&text) {
                        this.set_field("latitude", &lat, window, cx);
                        this.set_field("longitude", &lon, window, cx);
                    }
                }
            },
        )
        .detach();
        for (name, _, state) in &fields {
            // The text shown under them follows what is typed.
            if matches!(*name, "number" | "page") {
                cx.subscribe(state, |_, _, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        cx.notify();
                    }
                })
                .detach();
            }
        }
        let backrefs = match &record {
            Record::Place(Place {
                handle: Some(h), ..
            })
            | Record::Source(Source {
                handle: Some(h), ..
            }) => back_references(db, h),
            Record::Repository(o) => match &o.handle {
                Some(h) => repository_holdings(db, h),
                None => Vec::new(),
            },
            _ => Vec::new(),
        };
        let by_item = match &record {
            Record::Place(_) => places::places_by_item(db),
            _ => BTreeMap::new(),
        };
        let links = match &record {
            Record::Citation(o) => crate::media::record_image::links(db, o),
            _ => Vec::new(),
        };
        let picture = picture_of(db, &record, cx);
        RecordEditor {
            picture,
            links,
            downloading: false,
            fields,
            date,
            kind,
            custom_kind,
            suggest: Suggest::Idle,
            lookup_maker: crate::tools::lookup::wikidata_maker(),
            by_item,
            text,
            link,
            link_query: text_input(window, cx, "", tr("Search")),
            choices,
            confidence,
            acts: citation::acts_of(db, &record),
            private,
            tags: TagField::new(db, tag_list, window, cx),
            refs,
            enclosed_by: FieldRows::new(
                vec![gramps("Date")],
                &place.placeref_list,
                Some(enclosed_labels),
                placeref_get,
                placeref_set,
                window,
                cx,
            ),
            places: Picker::new(
                place_list
                    .into_iter()
                    .filter(|(h, _)| Some(h) != own.as_ref())
                    .collect(),
                tr("Search a place"),
                window,
                cx,
            ),
            alt_names: FieldRows::new(
                vec![gramps("Name"), gramps("Language"), gramps("Date")],
                &place.alt_names,
                None,
                placename_get,
                placename_set,
                window,
                cx,
            ),
            urls: FieldRows::new(
                vec![gramps("Type"), gramps("Address"), gramps("Description")],
                match &record {
                    Record::Repository(o) => &o.urls,
                    _ => &place.urls,
                },
                None,
                url_get,
                url_set,
                window,
                cx,
            ),
            reporefs: FieldRows::new(
                vec![gramps("Call Number"), gramps("Type")],
                &source.reporef_list,
                Some(repo_labels),
                reporef_get,
                reporef_set,
                window,
                cx,
            ),
            repositories: Picker::new(repo_list, tr("Search a repository"), window, cx),
            data: FieldRows::new(
                vec![tr("Key"), gramps("Value")],
                &source.attribute_list,
                None,
                srcattr_get,
                srcattr_set,
                window,
                cx,
            ),
            addresses: FieldRows::new(
                vec![
                    gramps("Street"),
                    gramps("Locality"),
                    gramps("City"),
                    gramps("County"),
                    gramps("State"),
                    gramps("Postal Code"),
                    gramps("Country"),
                    gramps("Phone"),
                    gramps("Date"),
                ],
                &repo.address_list,
                None,
                address_get,
                address_set,
                window,
                cx,
            ),
            paste,
            title_preview: match &record {
                Record::Place(o) if o.handle.is_some() => saga_calc::display_place::displayer()
                    .display(db, Some(o), None, 0)
                    .unwrap_or_default(),
                _ => String::new(),
            },
            preview_key: None,
            pending: Vec::new(),
            backrefs,
            open: HashSet::new(),
            saga_id: text_input(window, cx, &gid_of(&record), gramps("ID")),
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

    /// Write the paste field, as pasting into it would.
    pub fn paste_coordinates(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.paste
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        if let Some((lat, lon)) = saga_usecases::edit::split_latlon(text) {
            self.set_field("latitude", &lat, window, cx);
            self.set_field("longitude", &lon, window, cx);
        }
    }

    /// Write the note's text.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.text
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
    }

    /// Add a reference: a place's enclosing place, a source's repository; for a citation, choose its source.
    pub fn set_link(
        &mut self,
        link: Option<(Handle, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (&self.base, link) {
            (Record::Place(_), Some((handle, title))) => {
                let mut r = PlaceRef::new();
                r.r#ref = Some(handle);
                self.enclosed_by.push(r, Some(title), window, cx);
            }
            (Record::Source(_), Some((handle, name))) => {
                if !self.repositories.choices.iter().any(|(h, _)| *h == handle) {
                    self.repositories
                        .choices
                        .push((handle.clone(), name.clone()));
                }
                let mut r = RepoRef::new();
                r.r#ref = Some(handle);
                self.reporefs.push(r, Some(name), window, cx);
            }
            (Record::Citation(_), link) => {
                if let Some(choice) = &link
                    && !self.choices.contains(choice)
                {
                    self.choices.push(choice.clone());
                }
                self.link = link;
            }
            _ => {}
        }
        cx.notify();
    }

    /// A reference given back by a nested editor (a new repository of the source): added as `set_link` adds it, at the next render.
    pub fn queue_link(&mut self, link: (Handle, String), cx: &mut Context<Self>) {
        if matches!(self.base, Record::Citation(_)) {
            self.link = Some(link);
        } else {
            self.pending.push(link);
        }
        cx.notify();
    }

    /// The title `display_place` gives the place as edited, set by the workspace.
    pub fn set_title_preview(&mut self, title: String, cx: &mut Context<Self>) {
        if self.title_preview != title {
            self.title_preview = title;
            cx.notify();
        }
    }

    /// The title of the place as edited.
    pub fn title_preview(&self) -> &str {
        &self.title_preview
    }

    /// The objects that use the record: for a repository, the sources it holds.
    pub fn back_references(&self) -> &[(String, Handle, String)] {
        &self.backrefs
    }

    /// The citation this editor changes, once it is in the tree.
    pub fn citation(&self) -> Option<&Handle> {
        match &self.base {
            Record::Citation(o) => o.handle.as_ref(),
            _ => None,
        }
    }

    /// An image was kept in the tree for the citation: it is shown, and saving the editor does not take it away.
    pub fn image_kept(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
        self.downloading = false;
        if let Record::Citation(o) = &mut self.base
            && let Some(stored) = o
                .handle
                .as_deref()
                .and_then(|h| db.get_citation_from_handle(h).ok())
        {
            o.media_list = stored.media_list;
            self.picture = picture_of(db, &self.base, cx);
        }
        cx.notify();
    }

    /// A media object was deleted from the tree: saving must not refer to it again.
    pub(crate) fn forget_media(&mut self, db: &DbGeneric, media: &str, cx: &mut Context<Self>) {
        for list in self.refs.iter_mut().filter(|r| r.key == ObjKey::Media) {
            list.items.retain(|(handle, _)| handle != media);
        }
        match &mut self.base {
            Record::Source(o) => forget_media(&mut o.media_list, media),
            Record::Place(o) => forget_media(&mut o.media_list, media),
            Record::Citation(o) => {
                forget_media(&mut o.media_list, media);
                self.picture = picture_of(db, &self.base, cx);
            }
            Record::Repository(_) | Record::Note(_) => {}
        }
        cx.notify();
    }

    /// The text of the note: the note itself, or the new note of a source or citation.
    pub fn note_text(&self, cx: &gpui::App) -> String {
        self.text.read(cx).value().to_string()
    }

    fn handles_of(&self, key: ObjKey) -> Option<Vec<Handle>> {
        self.refs
            .iter()
            .find(|r| r.key == key)
            .map(RefList::handles)
    }

    /// The record as the editor shows it.
    pub fn result(&self, cx: &gpui::App) -> Record {
        let gid = value(&self.saga_id, cx);
        let gid = (!gid.trim().is_empty()).then(|| gid.trim().to_owned());
        let tags = self.tags.chosen.clone();
        let media_refs = |old: &[saga_model::mediaref::MediaRef]| {
            self.handles_of(ObjKey::Media).map(|handles| {
                handles
                    .into_iter()
                    .map(|h| {
                        old.iter()
                            .find(|r| r.r#ref.as_ref() == Some(&h))
                            .cloned()
                            .unwrap_or_else(|| saga_model::mediaref::MediaRef {
                                r#ref: Some(h),
                                ..Default::default()
                            })
                    })
                    .collect::<Vec<_>>()
            })
        };
        match &self.base {
            Record::Source(o) => {
                let mut o = o.clone();
                o.set_title(self.field("title", cx));
                o.set_author(self.field("author", cx));
                o.set_publication_info(self.field("pubinfo", cx));
                o.set_abbreviation(self.field("abbrev", cx));
                o.reporef_list = self.reporefs.items(cx);
                for (handle, _) in &self.pending {
                    let mut r = RepoRef::new();
                    r.r#ref = Some(handle.clone());
                    o.reporef_list.push(r);
                }
                o.attribute_list = self.data.items(cx);
                if let Some(notes) = self.handles_of(ObjKey::Note) {
                    o.note_list = notes;
                }
                if let Some(media) = media_refs(&o.media_list) {
                    o.media_list = media;
                }
                o.tag_list = tags;
                o.private = self.private;
                o.set_saga_id(gid);
                Record::Source(o)
            }
            Record::Citation(o) => {
                let mut o = o.clone();
                o.set_page(self.record_page(cx));
                if let Some(date) = &self.date {
                    o.set_date_object(date.read(cx).date(cx));
                }
                o.set_confidence_level(self.confidence);
                o.set_reference_handle(self.link.as_ref().map(|(h, _)| h.clone()));
                o.tag_list = tags;
                o.private = self.private;
                o.set_saga_id(gid);
                Record::Citation(o)
            }
            Record::Place(o) => {
                let mut o = o.clone();
                let mut name: PlaceName = o.get_name().clone();
                name.set_value(self.field("name", cx).trim().to_owned());
                name.set_language(self.field("lang", cx).trim().to_owned());
                o.set_name(name);
                o.code = self.field("code", cx).trim().to_owned();
                o.set_latitude(self.field("latitude", cx).trim().to_owned());
                o.set_longitude(self.field("longitude", cx).trim().to_owned());
                o.set_type(
                    if self.kind == PlaceType::CUSTOM && !self.custom_kind.is_empty() {
                        PlaceType::from_string(&self.custom_kind)
                    } else {
                        PlaceType::from_value(self.kind)
                    },
                );
                o.placeref_list = self.enclosed_by.items(cx);
                for (handle, _) in &self.pending {
                    let mut r = PlaceRef::new();
                    r.r#ref = Some(handle.clone());
                    o.placeref_list.push(r);
                }
                o.alt_names = self.alt_names.items(cx);
                o.urls = self.urls.items(cx);
                if let Some(citations) = self.handles_of(ObjKey::Citation) {
                    o.citation_list = citations;
                }
                if let Some(notes) = self.handles_of(ObjKey::Note) {
                    o.note_list = notes;
                }
                if let Some(media) = media_refs(&o.media_list) {
                    o.media_list = media;
                }
                o.tag_list = tags;
                o.private = self.private;
                o.set_saga_id(gid);
                Record::Place(o)
            }
            Record::Repository(o) => {
                let mut o = o.clone();
                o.set_name(self.field("name", cx));
                o.set_type(RepositoryType::from_value(self.kind));
                o.address_list = self.addresses.items(cx);
                o.urls = self.urls.items(cx);
                if let Some(notes) = self.handles_of(ObjKey::Note) {
                    o.note_list = notes;
                }
                o.tag_list = tags;
                o.private = self.private;
                o.set_saga_id(gid);
                Record::Repository(o)
            }
            Record::Note(o) => {
                let mut o = o.clone();
                o.set(&self.note_text(cx));
                o.set_type(NoteType::from_value(self.kind));
                o.tag_list = tags;
                o.private = self.private;
                o.set_saga_id(gid);
                Record::Note(o)
            }
        }
    }
}

impl Render for RecordEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for link in std::mem::take(&mut self.pending) {
            self.set_link(Some(link), window, cx);
        }
        let body = match self.base {
            Record::Place(_) => {
                let (l, r) = self.render_place(cx);
                two_columns(l, r)
            }
            Record::Source(_) => {
                let (l, r) = self.render_source(cx);
                two_columns(l, r)
            }
            Record::Repository(_) => {
                let (l, r) = self.render_repository(cx);
                two_columns(l, r)
            }
            Record::Citation(_) => self.render_citation(cx),
            Record::Note(_) => self
                .render_fields(cx)
                .child(label(gramps("Note")))
                .child(Textarea::new(&self.text))
                .into_any_element(),
        };
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(error_banner(&self.error))
            .child(body)
            .into_any_element();
        let head = header(
            self.private,
            &self.saga_id,
            |this: &mut Self| this.private = !this.private,
            cx,
        );
        frame(self.title.clone(), head, body, false, cx)
    }
}
