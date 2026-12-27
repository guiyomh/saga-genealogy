//! The editors of the place (D18), source (D19) and repository (D20), and of the citation.
//!
//! - Place: `EditPlace` (gramps/gui/editors/editplace.py): name, language, "Suggest with Wikidata" (a Saga addition, `saga_calc::tool::normalizeplaces::suggest`: the places Wikidata suggests for the name, one click fills the name, language, type, code, coordinates, other names, the Wikidata link and the enclosing place when the tree has it), type (a custom type such as "Commune" kept), code, latitude and longitude checked as `_validate_coordinate` checks them, "Paste coordinates" (`set_latlongitude`), the title `display_place` gives (`update_title`), enclosed by with dates (`PlaceRefEmbedList`, editplaceref.py), the other names with language and date (`PlaceNameEmbedList`, editplacename.py), and the tabs citations, notes, media, internet links (`WebEmbedList`, editurl.py) and references (`PlaceBackRefList`), the places it encloses shown apart. "Choose on the map" is not built.
//! - Source: `EditSource` (editsource.py): title, author, abbreviation, publication; the repositories with call number and media type (`RepoEmbedList`, editreporef.py); the tabs data (`SrcAttrEmbedList`), notes, media and the citations that use it (`CitedInTab`).
//! - Repository: `EditRepository` (editrepository.py): name, type, addresses (`AddrEmbedList`, editaddress.py), internet links, notes, and the sources it holds (`SourceBackRefList`).
//! - Citation: `EditCitation` (editcitation.py), its main fields and its source. The number of the record, which Gramps' page holds with the rest, has a field of its own (a Saga addition, `saga_calc::recordnumber`).
//!
//! Every one has the tags (`MonitoredTagList`), Private and the Gramps ID. The save rules are those of `saga_usecases::edit`. The note of a source or citation is edited in `crate::note_editor`; `Record::Note` stays for the callers that open a note by record, and the workspace opens the note editor for it.

use std::collections::{BTreeMap, HashSet};
use std::sync::mpsc;
use std::time::Duration;

use gpui::{
    Context, Entity, EventEmitter, FontWeight, Role, SharedString, Window, div, prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use saga_calc::tool::normalizeplaces::{self as places, Suggestion};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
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
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcattrtype::SrcAttributeType;
use saga_model::srcmediatype::SourceMediaType;
use saga_model::url::Url;
use saga_model::urltype::UrlType;

use crate::editor::{
    EditorEvent, FieldRows, Picker, RefList, SectionRequest, Sections, TagField, back_references,
    backref_section, button, chip, confidence_labels, date_text, error_banner, frame, header,
    label, link, matches, parse_date, ref_section, section_card, text_input, two_columns, value,
};
use crate::i18n::{gramps, tr};
use crate::record_picture::RecordPicture;
use crate::theme;

/// A record of one of the kinds.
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

/// Fetch the image of the citation's record from this link: the workspace does it (`crate::record_image`).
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
    pub date: Option<Entity<crate::date_input::DateInput>>,
    /// The type chosen among the chips (place, repository, note).
    pub kind: i32,
    /// The text of a custom place type (`kind` is `CUSTOM`), such as "Commune": kept, and offered as a chip.
    pub custom_kind: String,
    /// "Suggest with Wikidata", and what makes its lookup (a test gives its own).
    pub suggest: Suggest,
    pub lookup_maker: crate::tools_view::LookupMaker,
    /// The places of the tree that hold a Wikidata link, by item.
    pub by_item: BTreeMap<String, Handle>,
    /// The text of a note, or a new note of a source or citation.
    text: Entity<TextareaState>,
    /// The citation's source.
    pub link: Option<(Handle, String)>,
    link_query: Entity<InputState>,
    choices: Vec<(Handle, String)>,
    pub confidence: i64,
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

fn gid_of(record: &Record) -> String {
    match record {
        Record::Source(o) => o.get_saga_id(),
        Record::Citation(o) => o.get_saga_id(),
        Record::Place(o) => o.get_saga_id(),
        Record::Repository(o) => o.get_saga_id(),
        Record::Note(o) => o.get_saga_id(),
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

/// The tree's repositories with their names.
fn repository_choices(db: &DbGeneric) -> Vec<(Handle, String)> {
    db.iter_repositories()
        .filter_map(Result::ok)
        .filter_map(|r| Some((r.handle.clone()?, r.get_name().to_owned())))
        .collect()
}

fn label_of(choices: &[(Handle, String)], handle: Option<&Handle>) -> String {
    handle
        .and_then(|h| choices.iter().find(|(c, _)| c == h))
        .map(|(_, l)| l.clone())
        .unwrap_or_default()
}

// The columns of the secondary objects, as their editors show them.

fn placeref_get(r: &PlaceRef) -> Vec<String> {
    vec![date_text(r.get_date_object())]
}
fn placeref_set(r: &mut PlaceRef, v: &[String]) {
    r.set_date_object(parse_date(&v[0]));
}
fn placename_get(n: &PlaceName) -> Vec<String> {
    vec![
        n.get_value().to_owned(),
        n.get_language().to_owned(),
        date_text(n.get_date_object()),
    ]
}
fn placename_set(n: &mut PlaceName, v: &[String]) {
    n.set_value(v[0].trim().to_owned());
    n.set_language(v[1].trim().to_owned());
    n.set_date_object(parse_date(&v[2]));
}
fn url_get(u: &Url) -> Vec<String> {
    vec![
        u.get_type().to_string(),
        u.get_path().to_owned(),
        u.get_description().to_owned(),
    ]
}
fn url_set(u: &mut Url, v: &[String]) {
    u.set_type(UrlType::from_string(v[0].trim()));
    u.set_path(v[1].trim().to_owned());
    u.set_description(v[2].clone());
}
fn reporef_get(r: &RepoRef) -> Vec<String> {
    vec![r.get_call_number().clone(), r.get_media_type().to_string()]
}
fn reporef_set(r: &mut RepoRef, v: &[String]) {
    r.set_call_number(v[0].clone());
    r.set_media_type(SourceMediaType::from_string(v[1].trim()));
}
fn srcattr_get(a: &SrcAttribute) -> Vec<String> {
    vec![a.r#type.to_string(), a.value.clone()]
}
fn srcattr_set(a: &mut SrcAttribute, v: &[String]) {
    a.r#type = SrcAttributeType::from_string(v[0].trim());
    a.value = v[1].clone();
}
fn address_get(a: &Address) -> Vec<String> {
    vec![
        a.street.clone(),
        a.locality.clone(),
        a.city.clone(),
        a.county.clone(),
        a.state.clone(),
        a.postal.clone(),
        a.country.clone(),
        a.phone.clone(),
        date_text(&a.date),
    ]
}
fn address_set(a: &mut Address, v: &[String]) {
    a.street = v[0].clone();
    a.locality = v[1].clone();
    a.city = v[2].clone();
    a.county = v[3].clone();
    a.state = v[4].clone();
    a.postal = v[5].clone();
    a.country = v[6].clone();
    a.phone = v[7].clone();
    a.date = parse_date(&v[8]);
}

fn add_alt_name(this: &mut RecordEditor, window: &mut Window, cx: &mut Context<RecordEditor>) {
    this.alt_names.push(PlaceName::new(), None, window, cx);
}
fn add_url(this: &mut RecordEditor, window: &mut Window, cx: &mut Context<RecordEditor>) {
    this.urls.push(Url::new(), None, window, cx);
}
fn add_data(this: &mut RecordEditor, window: &mut Window, cx: &mut Context<RecordEditor>) {
    this.data.push(SrcAttribute::new(), None, window, cx);
}
fn add_address(this: &mut RecordEditor, window: &mut Window, cx: &mut Context<RecordEditor>) {
    this.addresses.push(Address::new(), None, window, cx);
}

/// The images of a citation's record, on the citation's own, when it has some.
fn picture_of(
    db: &DbGeneric,
    record: &Record,
    cx: &mut Context<RecordEditor>,
) -> Option<Entity<RecordPicture>> {
    let Record::Citation(citation) = record else {
        return None;
    };
    let (pages, at) = crate::record_image::pages(db, citation);
    let files: Vec<_> = pages.into_iter().map(|(file, _)| file).collect();
    (!files.is_empty()).then(|| {
        cx.new(|cx| {
            let mut picture = RecordPicture::new(files, cx);
            picture.show(at, cx);
            picture
        })
    })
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
                let input = cx.new(|cx| {
                    crate::date_input::DateInput::new(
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
            Record::Citation(o) => crate::record_image::links(db, o),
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
            lookup_maker: crate::tools_view::wikidata_maker(),
            by_item,
            text,
            link,
            link_query: text_input(window, cx, "", tr("Search")),
            choices,
            confidence,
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

    /// "See at the archives", and "Download the record's image" when the archive allows it: what the editor offers when the citation has no image.
    fn render_links(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let url = self.links.first()?.clone();
        let mut row = div().flex().flex_wrap().gap_2().child(
            button(
                "record-open",
                format!("{} ↗", tr("See at the archives")),
                false,
            )
            .on_click(move |_, _, cx| cx.open_url(&url)),
        );
        if self.picture.is_none()
            && self.citation().is_some()
            && let Some(link) = crate::record_image::download_link(&self.links)
        {
            let busy = self.downloading;
            let text = if busy {
                tr("Downloading…")
            } else {
                tr("Download the record's image")
            };
            row = row.child(button("record-download", text, false).when(!busy, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| {
                    this.downloading = true;
                    cx.emit(DownloadImage(link.clone()));
                    cx.notify();
                }))
            }));
        }
        Some(row)
    }

    /// "+ Add an image": the files of the other pages of the record, or of its first one. A citation is added to the tree before its images.
    fn render_add_image(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.citation()?;
        Some(
            button(
                "record-add-image",
                format!("+ {}", tr("Add an image")),
                false,
            )
            .debug_selector(|| "record-add-image".to_owned())
            .on_click(cx.listener(|_, _, _, cx| {
                let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: true,
                    prompt: Some(tr("Add").into()),
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(files))) = paths.await {
                        let _ = this.update(cx, |_, cx| cx.emit(AddImages(files)));
                    }
                })
                .detach();
            })),
        )
    }

    /// The page of the citation, from the place and the number typed.
    pub fn record_page(&self, cx: &gpui::App) -> String {
        let Record::Citation(citation) = &self.base else {
            return String::new();
        };
        saga_usecases::labels::record_page(
            citation.get_page(),
            &self.field("page", cx),
            &self.field("number", cx),
        )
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

    /// Ask Wikidata for the places that fit the name, on a thread of its own.
    pub fn start_suggest(&mut self, cx: &mut Context<Self>) {
        let text = self.field("name", cx);
        if text.trim().is_empty() || self.suggest == Suggest::Looking {
            return;
        }
        self.suggest = Suggest::Looking;
        let maker = self.lookup_maker.clone();
        let options = crate::tools::places_options();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut lookup = maker(false);
            let _ = tx.send(places::suggest(&text, lookup.as_mut(), &options));
        });
        cx.spawn(async move |this, cx| {
            let result = loop {
                match rx.try_recv() {
                    Ok(result) => break result,
                    Err(mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        break Err(saga_calc::tool::wikidata::LookupError::Other(tr(
                            "The lookup stopped.",
                        )));
                    }
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.suggest = match result {
                    Ok(found) => Suggest::Found(found),
                    Err(error) => Suggest::Failed(crate::tools::lookup_error_text(&error)),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Fill the editor with a suggestion: name and language, type, code and coordinates when Wikidata has them, the names in other languages, the Wikidata link, and the nearest enclosing place the tree has (by its Wikidata link) when the place has none.
    pub fn apply_suggestion(
        &mut self,
        suggestion: &Suggestion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let options = crate::tools::places_options();
        self.set_field("name", &suggestion.name, window, cx);
        self.set_field("lang", &suggestion.lang, window, cx);
        if !suggestion.code.is_empty() {
            self.set_field("code", &suggestion.code, window, cx);
        }
        if !suggestion.lat.is_empty() {
            self.set_field("latitude", &suggestion.lat, window, cx);
            self.set_field("longitude", &suggestion.long, window, cx);
        }
        let kind = places::suggestion_type(suggestion, &options);
        self.kind = kind.value();
        if self.kind == PlaceType::CUSTOM {
            self.custom_kind = kind.string();
        }
        let names = self.alt_names.items(cx);
        for (name, lang) in &suggestion.alt_names {
            if !names.iter().any(|n| n.get_value() == name) {
                let mut alt = PlaceName::new();
                alt.set_value(name.clone());
                alt.set_language(lang.clone());
                self.alt_names.push(alt, None, window, cx);
            }
        }
        let path = format!("{}{}", places::WIKIDATA_URL, suggestion.id);
        if !self.urls.items(cx).iter().any(|u| *u.get_path() == path) {
            let mut url = Url::new();
            url.set_type(UrlType::from_value(UrlType::WEB_HOME));
            url.set_path(path);
            url.set_description("Wikidata".to_owned());
            self.urls.push(url, None, window, cx);
        }
        if self.enclosed_by.items(cx).is_empty()
            && let Some(handle) = suggestion
                .enclosing
                .iter()
                .find_map(|(item, _)| self.by_item.get(item).cloned())
        {
            let title = label_of(&self.places.choices, Some(&handle));
            self.set_link(Some((handle, title)), window, cx);
        }
        self.suggest = Suggest::Idle;
        cx.notify();
    }

    /// The button, then what Wikidata suggests.
    fn render_suggest(&self, cx: &mut Context<Self>) -> gpui::Div {
        let looking = self.suggest == Suggest::Looking;
        let mut column = div().flex().flex_col().gap_2().child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    link("place-suggest", tr("Suggest with Wikidata"))
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| this.start_suggest(cx))),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(theme::MUTED))
                        .child(match &self.suggest {
                            Suggest::Looking => tr("Looking on Wikidata…"),
                            Suggest::Found(found) if found.is_empty() => {
                                tr("Wikidata suggests no place for this name.")
                            }
                            Suggest::Failed(error) => error.clone(),
                            _ => tr("Only the name is sent to Wikidata."),
                        }),
                ),
        );
        if looking {
            return column;
        }
        if let Suggest::Found(found) = &self.suggest {
            let options = crate::tools::places_options();
            for (index, suggestion) in found.iter().enumerate() {
                let chosen = suggestion.clone();
                let kind = places::suggestion_type(suggestion, &options).to_string();
                column = column.child(
                    div()
                        .id(SharedString::from(format!("place-suggestion-{index}")))
                        .role(Role::Button)
                        .aria_label(format!(
                            "{} · {kind} · {}",
                            suggestion.name,
                            suggestion.context()
                        ))
                        .flex()
                        .flex_col()
                        .px_3()
                        .py_2()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.apply_suggestion(&chosen, window, cx)
                        }))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .text_size(px(14.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(suggestion.name.clone()),
                                )
                                .child(div().text_color(rgb(theme::MUTED)).child(kind)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme::MUTED))
                                .truncate()
                                .child(match suggestion.former_until {
                                    Some(year) => format!(
                                        "{} · {}",
                                        suggestion.context(),
                                        tr("former place, until %s")
                                            .replace("%s", &year.to_string())
                                    ),
                                    None => suggestion.context(),
                                }),
                        ),
                );
            }
        }
        column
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

    fn toggle(&mut self, key: &'static str) {
        if !self.open.remove(key) {
            self.open.insert(key);
        }
    }

    fn render_fields(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut body = div().flex().flex_col().gap_3();
        for (index, (name, caption, state)) in self.fields.iter().enumerate() {
            // The page of a citation and the number of its record are on one line.
            if *name == "number" {
                continue;
            }
            if *name == "page"
                && let Some((_, number_caption, number)) = self.fields.get(index + 1)
            {
                body = body.child(
                    div()
                        .flex()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .flex_1()
                                .min_w_0()
                                .child(label(caption.clone()))
                                .child(Input::new(state)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .w(px(180.))
                                .flex_none()
                                .child(label(number_caption.clone()))
                                .child(Input::new(number)),
                        ),
                );
                // With a number, what Gramps shows as the page is not what is typed in the first field.
                if !value(number, cx).trim().is_empty() {
                    body = body.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("Saved as: %s").replace("%s", &self.record_page(cx))),
                    );
                }
                continue;
            }
            body = body.child(label(caption.clone())).child(Input::new(state));
            if *name == "name" && matches!(self.base, Record::Place(_)) {
                body = body.child(self.render_suggest(cx));
            }
            let shown = value(state, cx);
            let note = match *name {
                "latitude" => saga_usecases::edit::latitude_error(shown.trim()),
                "longitude" => saga_usecases::edit::longitude_error(shown.trim()),
                _ => None,
            };
            body = body.when_some(note, |d, line| {
                d.child(
                    div()
                        .id(gpui::ElementId::Name(format!("record-{name}-note").into()))
                        .role(Role::Status)
                        .aria_label(line.clone())
                        .text_size(px(13.))
                        .text_color(rgb(0x8a1f1f))
                        .child(line),
                )
            });
        }
        if let Some(date) = &self.date {
            body = body.child(label(gramps("Date"))).child(date.clone());
        }
        let types = self.types();
        if !types.is_empty() {
            let mut row = div().flex().flex_wrap().gap_2();
            if matches!(self.base, Record::Place(_)) && !self.custom_kind.is_empty() {
                row = row.child(
                    chip(
                        "record-type-custom",
                        self.custom_kind.clone(),
                        self.kind == PlaceType::CUSTOM,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.kind = PlaceType::CUSTOM;
                        cx.notify();
                    })),
                );
            }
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
        body
    }

    fn render_place(&mut self, cx: &mut Context<Self>) -> (gpui::AnyElement, gpui::AnyElement) {
        // `update_title`: the workspace computes the title when the name or the enclosing places change.
        let key = format!(
            "{}|{}",
            self.field("name", cx),
            self.enclosed_by
                .items(cx)
                .iter()
                .map(|r| format!("{:?}{}", r.r#ref, date_text(&r.date)))
                .collect::<Vec<_>>()
                .join(";")
        );
        if self.preview_key.as_ref() != Some(&key) {
            self.preview_key = Some(key);
            cx.emit(PlaceChanged);
        }
        let skip: Vec<Handle> = self
            .enclosed_by
            .items(cx)
            .into_iter()
            .filter_map(|r| r.r#ref)
            .collect();
        let left = self
            .render_fields(cx)
            .child(label(tr("Paste coordinates")))
            .child(Input::new(&self.paste))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("Paste “latitude, longitude” copied from a map site.")),
            )
            .child(label(tr("Enclosed By")))
            .child(self.enclosed_by.render(
                "enclosed-by",
                |this: &mut Self| &mut this.enclosed_by,
                None,
                cx,
            ))
            .child(self.places.render(
                "enclosing",
                &skip,
                |this: &mut Self, choice, window, cx| this.set_link(Some(choice), window, cx),
                cx,
            ))
            .child(label(tr("Displayed title")))
            .child(
                div()
                    .id("place-title")
                    .role(Role::Status)
                    .aria_label(self.title_preview.clone())
                    .text_sm()
                    .child(self.title_preview.clone()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("computed, by the place format")),
            )
            .child(label(tr("Alternative Names")))
            .child(self.alt_names.render(
                "alt-names",
                |this: &mut Self| &mut this.alt_names,
                Some(add_alt_name),
                cx,
            ))
            .child(self.tags.render(cx))
            .into_any_element();
        let enclosed: Vec<(String, Handle, String)> = self
            .backrefs
            .iter()
            .filter(|(c, _, _)| c == "Place")
            .cloned()
            .collect();
        let used: Vec<(String, Handle, String)> = self
            .backrefs
            .iter()
            .filter(|(c, _, _)| c != "Place")
            .cloned()
            .collect();
        let mut right = div().flex().flex_col().gap_3().child(backref_section(
            "enclosed",
            tr("Places enclosed"),
            &enclosed,
            self.open.contains("enclosed"),
            |this: &mut Self| this.toggle("enclosed"),
            cx,
        ));
        for (i, list) in self.refs.iter().enumerate() {
            right = right.child(ref_section(list, i, cx));
        }
        let urls = self
            .urls
            .render("urls", |this: &mut Self| &mut this.urls, Some(add_url), cx);
        right = right
            .child(section_card(
                "urls",
                gramps("Internet"),
                self.urls.summary(cx),
                self.urls.len(),
                self.open.contains("urls"),
                |this: &mut Self| this.toggle("urls"),
                Some(urls),
                cx,
            ))
            .child(backref_section(
                "used-by",
                tr("Used by"),
                &used,
                self.open.contains("used-by"),
                |this: &mut Self| this.toggle("used-by"),
                cx,
            ));
        (left, right.into_any_element())
    }

    fn render_source(&mut self, cx: &mut Context<Self>) -> (gpui::AnyElement, gpui::AnyElement) {
        let skip: Vec<Handle> = self
            .reporefs
            .items(cx)
            .into_iter()
            .filter_map(|r| r.r#ref)
            .collect();
        let left = self
            .render_fields(cx)
            .child(label(tr("Repositories where to find it")))
            .child(
                self.reporefs
                    .render("reporefs", |this: &mut Self| &mut this.reporefs, None, cx),
            )
            .child(self.repositories.render(
                "repository",
                &skip,
                |this: &mut Self, choice, window, cx| this.set_link(Some(choice), window, cx),
                cx,
            ))
            .child(
                link("record-new-repository", tr("New repository…"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(NewRepository))),
            )
            .child(self.tags.render(cx))
            .into_any_element();
        let data = self
            .data
            .render("data", |this: &mut Self| &mut this.data, Some(add_data), cx);
        let mut right = div().flex().flex_col().gap_3().child(section_card(
            "data",
            tr("Data"),
            self.data.summary(cx),
            self.data.len(),
            self.open.contains("data"),
            |this: &mut Self| this.toggle("data"),
            Some(data),
            cx,
        ));
        for (i, list) in self.refs.iter().enumerate() {
            right = right.child(ref_section(list, i, cx));
        }
        right = right.child(backref_section(
            "used-by",
            tr("Used by"),
            &self.backrefs,
            self.open.contains("used-by"),
            |this: &mut Self| this.toggle("used-by"),
            cx,
        ));
        (left, right.into_any_element())
    }

    fn render_repository(
        &mut self,
        cx: &mut Context<Self>,
    ) -> (gpui::AnyElement, gpui::AnyElement) {
        let left = self
            .render_fields(cx)
            .child(label(gramps("Addresses")))
            .child(self.addresses.render(
                "addresses",
                |this: &mut Self| &mut this.addresses,
                Some(add_address),
                cx,
            ))
            .child(label(gramps("Internet")))
            .child(
                self.urls
                    .render("urls", |this: &mut Self| &mut this.urls, Some(add_url), cx),
            )
            .child(self.tags.render(cx))
            .into_any_element();
        let mut right = div().flex().flex_col().gap_3();
        for (i, list) in self.refs.iter().enumerate() {
            right = right.child(ref_section(list, i, cx));
        }
        right = right.child(backref_section(
            "held",
            tr("Sources held"),
            &self.backrefs,
            self.open.contains("held"),
            |this: &mut Self| this.toggle("held"),
            cx,
        ));
        (left, right.into_any_element())
    }

    fn render_citation(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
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
                        this.set_link(Some(choice.clone()), window, cx);
                        query.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                    }))
                    .child(text.clone()),
            );
        }
        let fields = self
            .render_fields(cx)
            .children(self.render_links(cx))
            .when(self.picture.is_none(), |d| {
                d.child(div().flex().children(self.render_add_image(cx)))
            })
            .child(label(gramps("Confidence")))
            .child(row)
            .child(label(gramps("Source")))
            .child(
                div().text_sm().child(
                    self.link
                        .as_ref()
                        .map_or_else(|| tr("No source"), |(_, t)| t.clone()),
                ),
            )
            .child(Input::new(&self.link_query))
            .child(list)
            .child(label(tr("Add a note")))
            .child(Textarea::new(&self.text));
        let Some(picture) = &self.picture else {
            return fields.into_any_element();
        };
        div()
            .flex()
            .gap_6()
            .items_start()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(picture.clone())
                    .child(div().flex().children(self.render_add_image(cx))),
            )
            .child(div().w(px(420.)).flex_none().child(fields))
            .into_any_element()
    }
}

/// `SourceBackRefList` of a repository: the sources that hold a reference to it, "Title · call number".
fn repository_holdings(db: &DbGeneric, handle: &str) -> Vec<(String, Handle, String)> {
    back_references(db, handle)
        .into_iter()
        .map(|(class, h, label)| {
            let number = db
                .get_source_from_handle(&h)
                .ok()
                .and_then(|s| {
                    s.reporef_list
                        .iter()
                        .find(|r| r.r#ref.as_deref() == Some(handle))
                        .map(|r| r.get_call_number().clone())
                })
                .filter(|n| !n.is_empty());
            let label = match number {
                Some(n) => format!("{label} · {n}"),
                None => label,
            };
            (class, h, label)
        })
        .collect()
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
