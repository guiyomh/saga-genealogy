//! The main window: the left rail, the welcome screen when no tree is open, and, with a tree, the person list beside the person sheet (`crate::sheet_view`).
//!
//! The welcome screen is what Gramps does with its empty database (gramps/gen/db/dummydb.py, `n/a`): the open tree is an `Option`, and without one the window offers New, Open and the recent trees. The family, tree, search and import views come in the next batches (`port/plans/etape-7.md`).
//!
//! Navigation keeps a history of the people shown, with a cursor, as Gramps' navigation views do (gramps/gui/views/navigationview.py, `History` of gramps/gui/navigator… is `n/a`): Go > Back, Forward and Home. The active person is remembered in the tree's metadata (`saga-active-person`) and shown again when the tree is opened; without one, the home person, else the first of the list.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, PathPromptOptions, PromptLevel, Role,
    ScrollStrategy, SharedString, Stateful, UniformListScrollHandle, Window, anchored, deferred,
    div, prelude::*, px, rgb, svg, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::sagatype::SagaType;
use saga_usecases::edit::{self, EventTarget};
use saga_usecases::media::MediaPaths;
use saga_usecases::merge::{self, FamilyMerge, PersonMerge};
use saga_usecases::settings;
use saga_usecases::tags::TagOwner;
use saga_usecases::tree::OpenError;

use crate::app::{self, error_dialog};
use crate::document::{self, Document};
use crate::document_view::{DocumentEvent, DocumentView};
use crate::dupes_view::{DupesEvent, DupesView};
use crate::editor::{EditorEvent, EventEditor, EventOwner, EventRequest, SectionRequest, Sections};
use crate::event_block::{EventPage, OpenEvent, OpenNote};
use crate::exchange_view::{ExchangeEvent, ExchangePanel, Job};
use crate::family::{self, FamilySheet, family_of};
use crate::family_editor::{FamilyEditor, FamilyRequest, Slot, UNION};
use crate::family_view;
use crate::form_page::FormPage;
use crate::i18n::{gramps, tr};
use crate::image_batch::{self, ImageBatch, Problem, Report, Wanted};
use crate::list_view::{ListEvent, ListModel, ListView};
use crate::media_editor::{MediaEditor, MediaRequest};
use crate::merge_view::{
    MergeEvent, MergeModel, MergePicker, MergeView, Merges, PairPos, PickerEvent, PickerKind,
};
use crate::note_editor::NoteEditor;
use crate::pedigree::Pedigree;
use crate::person_editor::PersonEditor;
use crate::reading::ReadingEvent;
use crate::record_editor::{
    AddImages, DownloadImage, NewRepository, PlaceChanged, Record, RecordEditor,
};
use crate::relationship_view::{RelationshipEvent, RelationshipView};
use crate::reorder_editor::ReorderEditor;
use crate::reports_view::ReportsView;
use crate::search::{self, Kind, SearchIndex, SearchRule};
use crate::search_view::{Preview, SearchEvent, SearchPanel};
use crate::session::{self, Tree};
use crate::sheet::{self, PersonSheet, Sourcing};
use crate::sheet_view::{self, MediaNav, Navigate};
use crate::thumbnails::Thumbnails;
use crate::tools_view::{ToolRequest, ToolsEvent, ToolsView};
use crate::tree_settings::WheelColors;
use crate::tree_view::{TreeEdit, TreeEvent, TreeView};
use crate::{build_label, fonts, theme, welcome};
use saga_calc::tool::recordimage::{ImageError, ImageRequest, image_request, read_manifest};
use saga_calc::tool::recordimagebatch::{Batch, Outcome, Pace, Step, batch_site};
use saga_usecases::exchange::{self, ExportChoice, ExportFormat, Progress, ProgressUser};
use saga_usecases::record_image::Kept;
use saga_usecases::transcription;

/// A row of the person list: a surname group's header, or a person (an index into `tree.people`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListItem {
    Group { surname: String, count: usize },
    Person(usize),
}

/// The height of a person list row.
pub const ROW_HEIGHT: f32 = 30.;

/// The widths of the rail and of the people list, unfolded and folded.
pub const RAIL_WIDTH: f32 = 168.;
pub const RAIL_FOLDED: f32 = 56.;
pub const LIST_WIDTH: f32 = 280.;
pub const LIST_FOLDED: f32 = 36.;

/// A small square button with a chevron icon, to fold or unfold the rail or the people list (a Saga addition).
fn fold_button(id: &'static str, label: String, icon: &str) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .aria_label(label.clone())
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(
            svg()
                .path(crate::assets::icon(icon))
                .size(px(14.))
                .text_color(rgb(theme::MUTED)),
        )
}

/// The sections of the left rail, as the mockups' rail: the views of the tree, then Search, Import and export, and Tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Person,
    Family,
    Tree,
    Events,
    Places,
    Sources,
    Media,
    Notes,
    Search,
    Exchange,
    Reports,
    Tools,
}

impl Section {
    pub const ALL: [Section; 12] = [
        Section::Person,
        Section::Family,
        Section::Tree,
        Section::Events,
        Section::Places,
        Section::Sources,
        Section::Media,
        Section::Notes,
        Section::Search,
        Section::Exchange,
        Section::Reports,
        Section::Tools,
    ];

    pub fn label(self) -> String {
        match self {
            Section::Person => gramps("People"),
            Section::Family => gramps("Families"),
            Section::Tree => tr("Tree"),
            Section::Events => gramps("Events"),
            Section::Places => gramps("Places"),
            Section::Sources => gramps("Sources"),
            Section::Media => gramps("Media"),
            Section::Notes => gramps("Notes"),
            Section::Search => tr("Search"),
            Section::Exchange => tr("Import and export"),
            Section::Reports => tr("Reports"),
            Section::Tools => tr("Tools"),
        }
    }

    /// The icon of the section in the folded rail (`crate::assets`).
    pub fn icon(self) -> SharedString {
        crate::assets::icon(match self {
            Section::Person => "person",
            Section::Family => "family",
            Section::Tree => "tree",
            Section::Events => "events",
            Section::Places => "places",
            Section::Sources => "sources",
            Section::Media => "media",
            Section::Notes => "notes",
            Section::Search => "search",
            Section::Exchange => "exchange",
            Section::Reports => "reports",
            Section::Tools => "tools",
        })
    }

    /// The list sections (D12 to D16), drawn by `crate::list_view`.
    pub fn is_list(self) -> bool {
        matches!(
            self,
            Section::Events | Section::Places | Section::Sources | Section::Media | Section::Notes
        )
    }

    /// The model of a list section, `None` while its batch has not built it.
    fn list_model(self) -> Option<Box<dyn ListModel>> {
        match self {
            Section::Events => crate::event_list::model(),
            Section::Places => crate::place_list::model(),
            Section::Sources => crate::source_list::model(),
            Section::Media => crate::media_list::model(),
            Section::Notes => crate::note_list::model(),
            _ => None,
        }
    }

    /// Shown without an open tree: the import, which can create one.
    fn without_tree(self) -> bool {
        self == Section::Exchange
    }

    /// The first entry after the gap of the rail.
    fn after_gap(self) -> bool {
        self == Section::Search
    }
}

/// An editor open over the window, or kept as a draft.
#[derive(Clone)]
pub enum OpenEditor {
    Event(Entity<EventEditor>),
    Person(Entity<PersonEditor>),
    Family(Entity<FamilyEditor>),
    Record(Entity<RecordEditor>),
    Reorder(Entity<ReorderEditor>),
    Media(Entity<MediaEditor>),
    Note(Entity<NoteEditor>),
}

/// An editor with sections, to which a nested editor gives back what it saved.
#[derive(Clone)]
pub enum SectionOwner {
    Record(Entity<RecordEditor>),
    Media(Entity<MediaEditor>),
    Note(Entity<NoteEditor>),
}

impl SectionOwner {
    /// Run `f` on the owner's sections.
    fn update(&self, cx: &mut gpui::App, f: impl FnOnce(&mut dyn SectionsDyn)) {
        match self {
            SectionOwner::Record(e) => e.update(cx, |e, cx| {
                f(e);
                cx.notify();
            }),
            SectionOwner::Media(e) => e.update(cx, |e, cx| {
                f(e);
                cx.notify();
            }),
            SectionOwner::Note(e) => e.update(cx, |e, cx| {
                f(e);
                cx.notify();
            }),
        }
    }
}

/// [`Sections`] without its events, as a trait object.
trait SectionsDyn {
    fn lists(&mut self) -> &mut Vec<crate::editor::RefList>;
    fn tags(&mut self) -> &mut crate::editor::TagField;
}

impl<T: Sections> SectionsDyn for T {
    fn lists(&mut self) -> &mut Vec<crate::editor::RefList> {
        self.ref_lists()
    }
    fn tags(&mut self) -> &mut crate::editor::TagField {
        self.tag_field()
    }
}

/// Where what a nested editor saves goes back.
#[derive(Clone)]
pub enum Return {
    /// Nowhere: the editor is not nested.
    None,
    /// A new person, on a page of their own, into a slot of the page of the union.
    Slot(Entity<FamilyEditor>, Slot),
    /// A saved event: the person editor's events are reloaded.
    PersonEvents(Entity<PersonEditor>),
    /// A saved event: the family editor's events are reloaded.
    FamilyEvents(Entity<FamilyEditor>),
    /// A new place, chosen in the event editor.
    Place(Entity<EventEditor>),
    /// A saved note or citation of an event: the event editor's lists are reloaded.
    EventNotes(Entity<EventEditor>),
    /// A new repository, chosen in the source editor.
    Repository(Entity<RecordEditor>),
    /// A saved note: the person editor's notes are reloaded.
    Notes(Entity<PersonEditor>),
    /// A saved note: the notes of the union's page are reloaded.
    FamilyNotes(Entity<FamilyEditor>),
    /// A saved citation, note or media: added to the section of its kind, or relabelled there.
    Refs(SectionOwner, ObjKey),
}

/// What an editor saved.
enum Saved {
    Person(Handle),
    Event,
    Family,
    /// A record, with its label for the editor under it.
    Record(Handle, String),
}

impl std::fmt::Debug for OpenEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OpenEditor({:?})", self.id())
    }
}

impl OpenEditor {
    pub(crate) fn id(&self) -> gpui::EntityId {
        match self {
            OpenEditor::Event(e) => e.entity_id(),
            OpenEditor::Person(e) => e.entity_id(),
            OpenEditor::Family(e) => e.entity_id(),
            OpenEditor::Record(e) => e.entity_id(),
            OpenEditor::Reorder(e) => e.entity_id(),
            OpenEditor::Media(e) => e.entity_id(),
            OpenEditor::Note(e) => e.entity_id(),
        }
    }

    /// What the editor would save, as text to compare (`self.obj.serialize()`).
    pub(crate) fn state(&self, cx: &gpui::App) -> String {
        match self {
            OpenEditor::Event(e) => e.read(cx).state(cx),
            OpenEditor::Person(e) => e.read(cx).state(cx),
            OpenEditor::Family(e) => e.read(cx).state(cx),
            OpenEditor::Record(e) => {
                let e = e.read(cx);
                format!("{:?} {:?}", e.result(cx), e.note_text(cx))
            }
            OpenEditor::Reorder(e) => format!("{:?}", e.read(cx).reorder.result()),
            OpenEditor::Media(e) => {
                let e = e.read(cx);
                format!("{:?} {:?}", e.media(cx), e.path_text(cx))
            }
            OpenEditor::Note(e) => format!("{:?}", e.read(cx).note(cx)),
        }
    }

    /// Save, as the editor's own button does.
    pub(crate) fn save(&self, cx: &mut gpui::App) {
        let event = EditorEvent::Save { another: false };
        match self {
            OpenEditor::Event(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Person(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Family(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Record(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Reorder(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Media(e) => e.update(cx, |_, cx| cx.emit(event)),
            OpenEditor::Note(e) => e.update(cx, |_, cx| cx.emit(event)),
        }
    }

    fn view(&self) -> gpui::AnyView {
        match self {
            OpenEditor::Event(e) => e.clone().into(),
            OpenEditor::Person(e) => e.clone().into(),
            OpenEditor::Family(e) => e.clone().into(),
            OpenEditor::Record(e) => e.clone().into(),
            OpenEditor::Reorder(e) => e.clone().into(),
            OpenEditor::Media(e) => e.clone().into(),
            OpenEditor::Note(e) => e.clone().into(),
        }
    }
}

/// The main window's view.
pub struct Workspace {
    pub(crate) tree: Option<Tree>,
    /// The left rail shows only the sections' icons (a Saga addition).
    rail_collapsed: bool,
    /// The people list is folded into a thin strip (a Saga addition).
    list_collapsed: bool,
    /// The menu of the sheet's "Add…" is open.
    sheet_add_open: bool,
    /// Whether the menu "•••" of the sheet is open.
    sheet_more_open: bool,
    /// The menu at the foot of the rail is open.
    rail_menu_open: bool,
    /// Whether the life on the sheet shows the events of the close family.
    sheet_with_family: bool,
    /// Whether it shows the history of the person's places (`crate::history`), what the tables have of it for the sheet shown, and the line whose panel is open.
    sheet_with_history: bool,
    sheet_history: Option<crate::history::SheetHistory>,
    history_open: Option<String>,
    /// A search of history on Wikidata that runs.
    history_job: Option<crate::history::Job>,
    /// Why the last search ended early.
    history_error: Option<String>,
    /// What answers the searches, and where the tables are: Wikidata and Saga's data directory, or a test's.
    pub history_source: crate::history::SourceMaker,
    pub history_path: PathBuf,
    /// Where the sheet is scrolled: back at its top when another person is shown.
    pub sheet_scroll: gpui::ScrollHandle,
    /// Where the associations of the sheet were last drawn, scrolled to when the menu "Add…" opens their form.
    sheet_associations: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    /// The sheet's name form, when open (`crate::name_form`).
    pub(crate) name_form: Option<crate::name_form::NameForm>,
    /// The tag form of the sheet or of the page of a union, when open: whose tags, and the name typed.
    tag_form: Option<(TagOwner, Entity<InputState>)>,
    /// The sheet's association form, when open (`crate::association_form`).
    pub(crate) association_form: Option<crate::association_form::AssociationForm>,
    /// The Preferences window (D9), when open.
    pub(crate) preferences: Option<Entity<crate::preferences::Preferences>>,
    /// "Search on other sites…", when open, and where its sites are kept (`crate::web_search`): Saga's data directory, or a test's.
    pub(crate) web_search: Option<Entity<crate::web_search::WebSearch>>,
    pub web_search_dir: PathBuf,
    /// The window's width at the last render, for the layout of the sheet and the family view.
    viewport_width: f32,
    /// A tree being opened on a background thread.
    opening: Option<PathBuf>,
    /// Indexes into `tree.people` of the rows the filter keeps.
    filtered: Vec<usize>,
    filter: Entity<InputState>,
    /// The list's rows: the filtered people under their surname groups.
    items: Vec<ListItem>,
    list_scroll: UniformListScrollHandle,
    pub(crate) selected: Option<String>,
    /// The sheet of the selected person.
    sheet: Option<PersonSheet>,
    /// The map of the sheet: the places of the person's events.
    pub person_map: Entity<crate::place_map::PlaceMap>,
    /// The same map, larger, over the sheet, when it is open; its focus, for Escape.
    pub person_map_large: Option<Entity<crate::place_map::PlaceMap>>,
    map_overlay_focus: gpui::FocusHandle,
    /// The people shown, oldest first, and the position of the one shown now.
    history: Vec<Handle>,
    history_pos: usize,
    /// The years and sourcing of the list rows drawn so far.
    extras: HashMap<Handle, (String, Sourcing)>,
    section: Section,
    /// The family the family view shows: the one chosen, else the active person's (`family_of`).
    family_handle: Option<Handle>,
    family: Option<FamilySheet>,
    pub(crate) tree_view: Entity<TreeView>,
    /// The generations the tree view shows.
    generations: usize,
    status: SharedString,
    /// The editors open, one over the other, with the key of their draft and where what they save goes back; the last is shown.
    pub(crate) editors: Vec<(String, OpenEditor, Return)>,
    /// The editors closed without Cancel or Save, by key: kept in memory for the session.
    pub(crate) drafts: HashMap<String, OpenEditor>,
    /// The new person's page open over the page of a union kept as a draft, by the key of that draft.
    pub(crate) drafts_over: HashMap<String, (String, OpenEditor, Return)>,
    /// What each editor open or kept as a draft showed when it opened, for `EditPrimary.data_has_changed`.
    opened: HashMap<gpui::EntityId, String>,
    /// The time of the last automatic backup, and the number of transactions of the open tree then (`autobackup_time`, `prev_has_changed`).
    backed_up: (Instant, u64),
    /// The search screen of D2.
    search: Entity<SearchPanel>,
    /// The number of the last index build started: a build that finishes after a newer one started is dropped.
    index_generation: u64,
    /// The full-screen document view (D5), over the window.
    document: Option<Entity<DocumentView>>,
    /// The thumbnail cache.
    thumbs: Thumbnails,
    /// The number of the last thumbnail run started.
    thumb_generation: u64,
    /// The import and export screen of D3.
    exchange: Entity<ExchangePanel>,
    /// The batch of record images running, or the last one until its summary is closed.
    image_batch: Option<ImageBatch>,
    /// The download of the web images (`crate::web_media`), and how many there were.
    pub web_batch: Option<crate::web_media::WebBatch>,
    pub(crate) web_batches: usize,
    /// What downloads its images; a test gives its own answers. Its pace is `image_pace`.
    pub web_request: crate::web_media::FetchWeb,
    image_batches: usize,
    /// What makes its requests, and its pace; a test gives its own.
    pub image_requests: image_batch::Requests,
    pub image_pace: Pace,
    /// The progress of the import or export running on a background thread.
    job: Option<Arc<Progress>>,
    /// The tree an import is writing into: the window closed it for the time of the import, and opens it again after.
    pub(crate) importing: Option<PathBuf>,
    /// The list screens built so far (D12 to D16), by section.
    lists: HashMap<Section, Entity<ListView>>,
    /// The civil status filter of the person list (D1): only the people whose vital events are sourced so.
    sourcing_filter: Option<Sourcing>,
    /// The welcome screen's state and the dialog over the window (D8, D28, D29, D31; `crate::welcome`).
    pub(crate) welcome: Entity<welcome::Welcome>,
    /// The tree shared with other computers, or the one joined on another (`crate::collaboration`).
    pub(crate) collaboration: crate::collaboration::Collaboration,
    /// The Tools section (D23 to D27).
    tools: Entity<ToolsView>,
    /// "Relationship with…" of the person sheet, when open.
    relationship: Option<Entity<RelationshipView>>,
    /// The Reports section (`crate::reports_view`).
    reports: Entity<ReportsView>,
    /// The find duplicates screen (D10), the merge dialog (D11, D11 bis) and the "Merge with…" search.
    pub(crate) merges: Merges,
    /// What is done with the places ticked in their list, asked over the window.
    pub(crate) places_dialog: Option<Entity<crate::places_view::PlacesDialog>>,
    /// The page of the places that look alike, over the list of places.
    pub(crate) alike_places: Option<Entity<crate::alike_view::AlikeView>>,
}

/// Where an import goes.
#[derive(Debug, Clone)]
enum Target {
    /// Into the open tree, at this path, which the window closed for the time of the import.
    Open(PathBuf),
    /// Into a new tree at this path (`import_new_db`).
    New(PathBuf),
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr("Filter by name or ID")));
        cx.subscribe_in(&filter, window, |this, state, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                let text = state.read(cx).value().to_lowercase();
                this.apply_filter(&text);
                cx.notify();
            }
        })
        .detach();
        // The map of the sheet: it only shows, its markers open nothing; its button opens it larger, over the sheet.
        let person_map = cx.new(|_| {
            let mut map = crate::place_map::PlaceMap::new();
            map.compact = true;
            map.inert = true;
            map
        });
        cx.subscribe_in(
            &person_map,
            window,
            |this, map, event: &crate::place_map::MapEvent, window, cx| {
                if let crate::place_map::MapEvent::Expand = event {
                    let (places, cache, download) = {
                        let map = map.read(cx);
                        (map.places().to_vec(), map.cache.clone(), map.download)
                    };
                    let large = cx.new(|cx| {
                        let mut large = crate::place_map::PlaceMap::new();
                        large.inert = true;
                        large.cache = cache;
                        large.download = download;
                        large.set_places(places, None, cx);
                        large
                    });
                    this.person_map_large = Some(large);
                    window.focus(&this.map_overlay_focus, cx);
                    cx.notify();
                }
            },
        )
        .detach();
        // The tree view's settings, from its own configuration file (`crate::tree_settings`).
        let tree_settings = crate::tree_settings::TreeSettings::load();
        let tree_view = cx.new(|cx| {
            let mut view = TreeView::new(window, cx);
            view.use_settings(tree_settings, cx);
            view
        });
        cx.subscribe_in(
            &tree_view,
            window,
            |this, _, event: &TreeEvent, window, cx| {
                this.tree_event(event, window, cx);
            },
        )
        .detach();
        let search = cx.new(|cx| SearchPanel::new(window, cx));
        cx.subscribe_in(
            &search,
            window,
            |this, _, event: &SearchEvent, window, cx| {
                this.search_event(event, window, cx);
            },
        )
        .detach();
        let exchange = cx.new(|cx| ExchangePanel::new(window, cx));
        cx.subscribe_in(
            &exchange,
            window,
            |this, _, event: &ExchangeEvent, window, cx| {
                this.exchange_event(event, window, cx);
            },
        )
        .detach();
        let mut lists = HashMap::new();
        for section in Section::ALL {
            if let Some(model) = section.list_model() {
                let view = cx.new(|cx| ListView::new(model, window, cx));
                cx.subscribe_in(&view, window, |this, _, event: &ListEvent, window, cx| {
                    this.list_event(event, window, cx);
                })
                .detach();
                lists.insert(section, view);
            }
        }
        let welcome = welcome::Welcome::new(window, cx);
        let collaboration = crate::collaboration::Collaboration::new(window, cx);
        let workspace = cx.weak_entity();
        let reports = cx.new(|_| ReportsView::new(workspace.clone()));
        let tools = cx.new(|cx| ToolsView::new(workspace, window, cx));
        cx.subscribe_in(&tools, window, |this, _, event: &ToolsEvent, window, cx| {
            this.tools_event(event, window, cx);
        })
        .detach();
        // `UiState.set_backup_timer`: looked at each minute, so that a change of the setting needs no new timer.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                if this
                    .update(cx, |this: &mut Self, cx| this.backup_tick(cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.on_app_quit(|this, _| {
            this.leave();
            async {}
        })
        .detach();
        // Closing the last window quits too, but the workspace goes with its window, before the application says that it quits.
        cx.on_release(|this, _| this.leave()).detach();
        Workspace {
            rail_collapsed: false,
            list_collapsed: false,
            sheet_add_open: false,
            sheet_more_open: false,
            rail_menu_open: false,
            sheet_with_family: true,
            sheet_with_history: crate::preferences::sheet_with_history(),
            sheet_history: None,
            history_open: None,
            history_job: None,
            history_error: None,
            history_source: crate::history::wikidata_source(),
            history_path: saga_calc::history::store::Store::default_path(),
            sheet_associations: Default::default(),
            sheet_scroll: gpui::ScrollHandle::new(),
            name_form: None,
            tag_form: None,
            association_form: None,
            preferences: None,
            web_search: None,
            web_search_dir: saga_calc::websearch::store::Store::default_dir(),
            viewport_width: 1280.,
            collaboration,
            tree: None,
            opening: None,
            filtered: Vec::new(),
            filter,
            items: Vec::new(),
            list_scroll: UniformListScrollHandle::new(),
            selected: None,
            sheet: None,
            person_map,
            person_map_large: None,
            map_overlay_focus: cx.focus_handle(),
            history: Vec::new(),
            history_pos: 0,
            extras: HashMap::new(),
            section: Section::Person,
            family_handle: None,
            family: None,
            tree_view,
            generations: tree_settings.size.clamp(
                crate::pedigree::MIN_GENERATIONS,
                crate::pedigree::MAX_GENERATIONS,
            ),
            status: SharedString::default(),
            editors: Vec::new(),
            drafts: HashMap::new(),
            drafts_over: HashMap::new(),
            opened: HashMap::new(),
            backed_up: (Instant::now(), 0),
            search,
            index_generation: 0,
            document: None,
            thumbs: Thumbnails::from_config(),
            thumb_generation: 0,
            exchange,
            image_batch: None,
            web_batch: None,
            web_batches: 0,
            web_request: Arc::new(saga_net::remote_media::download),
            image_batches: 0,
            image_requests: image_batch::Requests::default(),
            image_pace: Pace::default(),
            job: None,
            importing: None,
            lists,
            sourcing_filter: None,
            welcome,
            relationship: None,
            tools,
            reports,
            merges: Merges::default(),
            places_dialog: None,
            alike_places: None,
        }
    }

    /// The import and export screen.
    pub fn exchange_panel(&self) -> &Entity<ExchangePanel> {
        &self.exchange
    }

    /// An import or export is running.
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn exchange_event(
        &mut self,
        event: &ExchangeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ExchangeEvent::ChooseImport => self.import_dialog(window, cx),
            ExchangeEvent::Import(file) => self.import_path(file.clone(), window, cx),
            ExchangeEvent::Cancel => {
                if let Some(progress) = &self.job {
                    progress.cancel();
                }
            }
            ExchangeEvent::Export(choice) => self.export_dialog(choice.clone(), window, cx),
            ExchangeEvent::OpenTree(path) => self.open_path(path.clone(), false, window, cx),
            ExchangeEvent::Rename(title) => self.rename_tree(title, window, cx),
        }
    }

    /// Tell the D3 screen about the open tree: its people and the active person.
    fn refresh_exchange(&mut self, cx: &mut Context<Self>) {
        let people = self.tree.as_ref().map(|tree| tree.people.len());
        let active = self.tree.as_ref().and_then(|tree| {
            let handle = self.selected.clone()?;
            let person = tree.db.get_person_from_handle(&handle).ok()?;
            let name = saga_calc::display_name::displayer()
                .display(&person)
                .unwrap_or_default();
            Some((handle, name))
        });
        self.exchange
            .update(cx, |panel, cx| panel.set_tree(people, active, cx));
    }

    /// File > Import…: show D3, then the platform's file dialog, then [`Self::import_path`].
    pub fn import_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.set_section(Section::Exchange, cx);
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Import"))),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.import_path(path, window, cx));
            }
        })
        .detach();
    }

    /// Import `file` where D3 says: into the open tree, or into a new tree, for which the platform's save dialog asks where (named after the file, as `import_new_db` names it).
    pub fn import_path(&mut self, file: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.put_page_aside(cx);
        self.section = Section::Exchange;
        if exchange::Format::of(&file).is_none() {
            let failure = exchange::ImportFailure::UnknownFormat(file);
            self.exchange
                .update(cx, |panel, cx| panel.imported(Err(failure.messages()), cx));
            cx.notify();
            return;
        }
        let into_new = self.tree.is_none() || self.exchange.read(cx).into_new_tree;
        if !into_new {
            self.confirm_import_into_tree(file, window, cx);
            return;
        }
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let directory = dirs_home();
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{stem}.saga")));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.exchange.update(cx, |panel, _| panel.backup = None);
                    this.run_import(file, Some(path), window, cx)
                });
            }
        })
        .detach();
    }

    /// The question before an import into the open tree, which Undo does not take back: on "Import", a copy of the tree is made first, as before a repair, and the import runs only when the copy is there (a Saga addition, `port/notes.md`, M9: Gramps imports at once).
    fn confirm_import_into_tree(
        &mut self,
        file: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(title) = self.tree.as_ref().map(|tree| tree.title.clone()) else {
            return;
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &tr("Import into “%s”?").replace("%s", &title),
            Some(&tr(
                "Everything in the file is added to this tree, and Undo does not take an import back. Saga first makes a copy of the tree as it is now.",
            )),
            &[tr("Import").as_str(), tr("Cancel").as_str()],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(0) = answer.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.import_into_tree_after_backup(file, window, cx)
                });
            }
        })
        .detach();
    }

    /// The copy of the open tree, then the import into it. Without the copy, nothing is imported.
    fn import_into_tree_after_backup(
        &mut self,
        file: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.backup_before_import(window, cx) {
            self.run_import(file, None, window, cx);
        }
    }

    /// Copy the open tree before an import into it, as before a repair (`crate::tools::backup`: a dated `.saga` file that Saga never removes), and tell the import screen where the copy is. `false`, with a message, when the copy could not be made.
    pub fn backup_before_import(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(tree) = self.tree.as_mut() else {
            return false;
        };
        match crate::tools::backup(&mut tree.db, &tree.path, &tree.title) {
            Ok(copy) => {
                self.exchange
                    .update(cx, |panel, _| panel.backup = Some(copy));
                true
            }
            Err(error) => {
                log::error!("backup before an import: {error}");
                drop(window.prompt(
                    PromptLevel::Critical,
                    &tr("The backup could not be made"),
                    Some(&tr("Nothing was imported.")),
                    &[tr("Close").as_str()],
                    cx,
                ));
                false
            }
        }
    }

    /// Start a job's progress on D3.
    fn start_job(
        &mut self,
        title: String,
        file: &std::path::Path,
        cancellable: bool,
        cx: &mut Context<Self>,
    ) -> Arc<Progress> {
        let progress = Arc::new(Progress::default());
        self.job = Some(progress.clone());
        let job = Job {
            title,
            file: file.display().to_string(),
            progress: progress.clone(),
            cancellable,
        };
        self.exchange.update(cx, |panel, cx| panel.start(job, cx));
        self.put_page_aside(cx);
        self.section = Section::Exchange;
        cx.defer(app::set_menus);
        cx.notify();
        progress
    }

    /// The target of an import: a new tree, or the open one, which is closed for the time of the import (its own connection writes it; the window's would keep stale caches, and its reads would meet the import's locks).
    fn import_target(
        &mut self,
        new_path: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Option<Target> {
        match new_path {
            Some(path) => Some(Target::New(saga_usecases::tree::saga_path(&path))),
            None => {
                if self.only_at_host(cx) {
                    return None;
                }
                let tree = self.tree.as_ref()?;
                if tree.readonly {
                    return None;
                }
                let path = tree.path.clone();
                // First, for the sharing of the tree to go on (`close_current`).
                self.importing = Some(path.clone());
                self.close_current();
                self.status = SharedString::default();
                self.refresh_exchange(cx);
                Some(Target::Open(path))
            }
        }
    }

    /// Run an import on a background thread, with D3's progress bar and Cancel; the window stays usable.
    fn run_import(
        &mut self,
        file: PathBuf,
        new_path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy() {
            return;
        }
        let cancellable = exchange::Format::of(&file) != Some(exchange::Format::GeneWeb);
        let Some(target) = self.import_target(new_path, cx) else {
            return;
        };
        let progress = self.start_job(
            tr("Importing %s…").replace("%s", &file_name(&file)),
            &file,
            cancellable,
            cx,
        );
        let (tx, rx) = mpsc::channel();
        let thread_target = target.clone();
        let thread_file = file.clone();
        std::thread::spawn(move || {
            let user = Box::new(ProgressUser::new(progress));
            let result = match thread_target {
                Target::New(path) => exchange::import_new_db(&thread_file, &path, user)
                    .map(|(path, _, report)| (report, Some(path))),
                Target::Open(path) => {
                    exchange::import_into_tree(&path, &thread_file, user).map(|r| (r, None))
                }
            };
            let _ = tx.send(result);
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = loop {
                match rx.try_recv() {
                    Ok(result) => break result,
                    Err(mpsc::TryRecvError::Empty) => {
                        let _ = this.update(cx, |this, cx| {
                            this.exchange.update(cx, |panel, cx| panel.tick(cx));
                        });
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        break Err(exchange::ImportFailure::Failed(Vec::new()));
                    }
                }
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.import_done(target, result, window, cx)
            });
        })
        .detach();
    }

    /// An import ended: the report on D3, and the open tree opened again, with what was imported.
    fn import_done(
        &mut self,
        target: Target,
        result: Result<(exchange::ImportReport, Option<PathBuf>), exchange::ImportFailure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.job = None;
        if let Ok((report, _)) = &result {
            log::info!(
                "imported {} in {} ms",
                report.file.display(),
                report.took.as_millis()
            );
        }
        // D29: a failed import shows its error over the window; a new tree was removed (`import_new_db`).
        if let (Err(failure @ exchange::ImportFailure::Failed(_)), Some(job)) =
            (&result, &self.exchange.read(cx).job)
        {
            let into_new = match &target {
                Target::New(path) => {
                    !path.as_os_str().is_empty()
                        || self.tree.is_none()
                        || self.exchange.read(cx).into_new_tree
                }
                Target::Open(_) => false,
            };
            let failed = exchange::FailedImport::new(&PathBuf::from(&job.file), into_new, failure);
            self.show_dialog(Some(welcome::Dialog::ImportFailed(failed)), cx);
        }
        let status = match &result {
            Ok((report, _)) => {
                tr("Imported %d people").replace("%d", &report.count(ObjKey::Person).to_string())
            }
            Err(exchange::ImportFailure::Cancelled) => tr("Import cancelled"),
            Err(_) => tr("Import failed"),
        };
        self.exchange.update(cx, |panel, cx| {
            panel.imported(result.map_err(|failure| failure.messages()), cx)
        });
        if let Target::Open(path) = target {
            self.importing = None;
            self.open_path(path, false, window, cx);
        }
        self.status = SharedString::from(status);
        cx.defer(app::set_menus);
        cx.notify();
    }

    /// Import now, on this thread; for the tests, where no background thread is awaited. Into the open tree when `new_path` is `None`.
    pub fn import_now(
        &mut self,
        file: PathBuf,
        new_path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.import_target(new_path, cx) else {
            return;
        };
        let progress = self.start_job(
            tr("Importing %s…").replace("%s", &file_name(&file)),
            &file,
            true,
            cx,
        );
        let user = Box::new(ProgressUser::new(progress));
        let result = match &target {
            Target::New(path) => exchange::import_new_db(&file, path, user)
                .map(|(path, _, report)| (report, Some(path))),
            Target::Open(path) => exchange::import_into_tree(path, &file, user).map(|r| (r, None)),
        };
        if let Target::Open(path) = &target {
            self.importing = None;
            match session::open_tree(path, false) {
                Ok(tree) => self.set_tree(tree, window, cx),
                Err(error) => log::error!("reopening {}: {error:?}", path.display()),
            }
        }
        self.import_done(Target::New(PathBuf::new()), result, window, cx);
    }

    /// Export… of D3: the platform's save dialog, named after the tree, then [`Self::run_export`].
    pub fn export_dialog(
        &mut self,
        choice: ExportChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if self.busy() {
            return;
        }
        let ext = match choice.format {
            ExportFormat::GrampsXml => "gramps",
            ExportFormat::Gedcom => "ged",
        };
        let directory = dirs_home();
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{}.{ext}", tree.title)));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.run_export(path, choice, window, cx)
                });
            }
        })
        .detach();
    }

    /// Export on a background thread, through a read-only connection, with D3's progress bar; the window stays usable.
    pub fn run_export(
        &mut self,
        path: PathBuf,
        choice: ExportChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if self.busy() {
            return;
        }
        let tree_path = tree.path.clone();
        let out = exchange::export_path(&path, choice.format);
        let progress = self.start_job(
            tr("Exporting to %s…").replace("%s", &file_name(&out)),
            &out,
            false,
            cx,
        );
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut user = ProgressUser::new(progress);
            let result = match saga_db::DbGeneric::load(&tree_path, true) {
                Ok(db) => exchange::export_tree(&db, &out, &choice, &mut user),
                Err(error) => Err(vec![error.to_string()]),
            };
            let _ = tx.send(result);
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = loop {
                match rx.try_recv() {
                    Ok(result) => break result,
                    Err(mpsc::TryRecvError::Empty) => {
                        let _ = this.update(cx, |this, cx| {
                            this.exchange.update(cx, |panel, cx| panel.tick(cx));
                        });
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => break Err(Vec::new()),
                }
            };
            let _ = this.update(cx, |this, cx| this.export_done(result, cx));
        })
        .detach();
    }

    fn export_done(
        &mut self,
        result: Result<exchange::ExportReport, Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        self.job = None;
        if let Ok(report) = &result {
            log::info!(
                "exported {} people to {} in {} ms",
                report.people,
                report.path.display(),
                report.took.as_millis()
            );
            self.status = SharedString::from(
                tr("Exported %d people").replace("%d", &report.people.to_string()),
            );
        }
        self.exchange
            .update(cx, |panel, cx| panel.exported(result, cx));
        cx.defer(app::set_menus);
        cx.notify();
    }

    /// Export now, on this thread, from the open tree; for the tests.
    pub fn export_now(&mut self, path: PathBuf, choice: ExportChoice, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let mut user = ProgressUser::new(Arc::new(Progress::default()));
        let result = exchange::export_tree(&tree.db, &path, &choice, &mut user);
        self.export_done(result, cx);
    }

    /// File > Rename Family Tree…: show D3 with the cursor in the title field.
    pub fn rename_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tree.is_none() {
            return;
        }
        self.set_section(Section::Exchange, cx);
        self.exchange
            .update(cx, |panel, cx| panel.focus_title(window, cx));
    }

    /// Give the open tree a new title (`rename_database`): its metadata, the recent list, the window's title.
    pub fn rename_tree(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.only_at_host(cx) {
            return;
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        if let Some((_, new)) = exchange::rename_database(&mut tree.db, &tree.path, title) {
            tree.title = new.clone();
            window.set_window_title(&format!("{new} — Saga"));
            self.status = SharedString::from(tr("Family tree renamed to “%s”").replace("%s", &new));
            self.exchange
                .update(cx, |panel, cx| panel.set_title(&new, window, cx));
            cx.defer(app::set_menus);
            cx.notify();
        }
    }

    /// The search screen.
    pub fn search_panel(&self) -> &Entity<SearchPanel> {
        &self.search
    }

    /// ⌘K: show the search screen, with the cursor in its field.
    pub fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tree.is_none() {
            return;
        }
        self.put_page_aside(cx);
        self.section = Section::Search;
        self.search
            .update(cx, |panel, cx| panel.focus_query(window, cx));
        cx.notify();
    }

    /// Build the search index of the open tree on a background thread, through a read-only connection, then hand it to the search screen. The index in use stays until the new one is ready.
    fn index_tree(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        self.index_generation += 1;
        let generation = self.index_generation;
        let path = tree.path.clone();
        self.search
            .update(cx, |panel, cx| panel.set_indexing(true, cx));
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let index = saga_db::DbGeneric::load(&path, true)
                .ok()
                .map(|db| SearchIndex::build(&db));
            let _ = tx.send(index);
        });
        cx.spawn(async move |this, cx| {
            let index = loop {
                match rx.try_recv() {
                    Ok(index) => break index,
                    Err(mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(20))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |this, cx| {
                if this.index_generation == generation && this.tree.is_some() {
                    this.set_index(index, cx);
                }
            });
        })
        .detach();
    }

    fn set_index(&mut self, index: Option<SearchIndex>, cx: &mut Context<Self>) {
        if let Some(index) = &index {
            log::info!(
                "search index of {} objects built in {} ms",
                index.entries.len(),
                index.built_in.as_millis()
            );
        }
        let index = index.map(std::sync::Arc::new);
        let people = index.clone();
        self.tree_view
            .update(cx, |view, cx| view.set_search_index(people, cx));
        self.search.update(cx, |panel, cx| {
            panel.set_index(index, cx);
            panel.set_indexing(false, cx);
        });
    }

    /// Build the search index now, on this thread, from the open tree; for the tests, where no background thread is awaited.
    pub fn index_now(&mut self, cx: &mut Context<Self>) {
        self.index_generation += 1;
        let index = self.tree.as_ref().map(|tree| SearchIndex::build(&tree.db));
        self.set_index(index, cx);
    }

    fn search_event(&mut self, event: &SearchEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            SearchEvent::Preview(kind, handle) => {
                let preview = self.preview(*kind, handle, cx);
                self.search
                    .update(cx, |panel, cx| panel.set_preview(preview, cx));
            }
            SearchEvent::Open(kind, handle) => self.open_result(*kind, handle, window, cx),
            SearchEvent::InTree(handle) => {
                self.select(handle, cx);
                self.set_section(Section::Tree, cx);
            }
            SearchEvent::ApplyRules(rules) => self.apply_rules(rules.clone(), cx),
            SearchEvent::SaveFilter(name, rules) => self.save_filter(name, rules, cx),
        }
    }

    /// Find the people the rule bar keeps, on a background thread through a read-only connection: the person filter rules read every person and their events.
    fn apply_rules(&mut self, rules: Vec<SearchRule>, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let path = tree.path.clone();
        let (tx, rx) = mpsc::channel();
        let thread_rules = rules.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let matches = saga_db::DbGeneric::load(&path, true)
                .ok()
                .and_then(|db| search::apply_rules(&db, &thread_rules).ok());
            let _ = tx.send((matches, started.elapsed()));
        });
        cx.spawn(async move |this, cx| {
            let (matches, took) = loop {
                match rx.try_recv() {
                    Ok(message) => break message,
                    Err(mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(20))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            };
            log::info!("search rules applied in {} ms", took.as_millis());
            let _ = this.update(cx, |this, cx| {
                this.search.update(cx, |panel, cx| {
                    panel.set_rule_matches(&rules, matches.unwrap_or_default(), cx)
                });
            });
        })
        .detach();
    }

    /// Apply the rule bar now, on this thread; for the tests.
    pub fn apply_rules_now(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let rules = self.search.read(cx).rules.clone();
        let matches = search::apply_rules(&tree.db, &rules).unwrap_or_default();
        self.search
            .update(cx, |panel, cx| panel.set_rule_matches(&rules, matches, cx));
    }

    /// "Save as filter": add the rules to the user's custom filters (`custom_filters.xml`), loaded first if they are not yet.
    fn save_filter(&mut self, name: &str, rules: &[SearchRule], cx: &mut Context<Self>) {
        if saga_calc::filters::custom_filters().is_none() {
            let _ = saga_calc::filters::reload_custom_filters();
        }
        let result = match saga_calc::filters::custom_filters() {
            Some(list) => search::save_filter(&list, name, rules),
            None => Err(search::SaveError::Io(std::io::Error::other(
                "no filter list",
            ))),
        };
        let (saved, message) = match result {
            Ok(()) => (true, tr("Filter “%s” saved.").replace("%s", name)),
            Err(search::SaveError::NoName) => (false, tr("Give the filter a name.")),
            Err(search::SaveError::Exists) => (
                false,
                tr("A filter of that name exists; choose another name."),
            ),
            Err(search::SaveError::Io(err)) => (false, err.to_string()),
        };
        self.search
            .update(cx, |panel, cx| panel.set_save_message(saved, message, cx));
    }

    /// The preview of a search result.
    fn preview(&self, kind: Kind, handle: &str, cx: &gpui::App) -> Option<Preview> {
        let tree = self.tree.as_ref()?;
        let db = &tree.db;
        let mut preview = Preview {
            kind: Some(kind),
            handle: handle.to_owned(),
            ..Preview::default()
        };
        match kind {
            Kind::Person => {
                let sheet = PersonSheet::build(db, handle)?;
                preview.caption = sheet.given.clone();
                preview.title = if sheet.surname.is_empty() {
                    sheet.card.name.clone()
                } else {
                    sheet.surname.clone()
                };
                preview.subtitle = sheet.card.years.clone();
                for vital in &sheet.vitals {
                    let line = &vital.event;
                    let value = [line.date.as_str(), line.place.as_str()]
                        .into_iter()
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                    preview.rows.push((vital.kind.clone(), value));
                }
                if let Some(parents) = sheet.parents.first() {
                    for (label, parent) in
                        [("Father", &parents.father), ("Mother", &parents.mother)]
                    {
                        if let Some(parent) = parent {
                            preview.rows.push((gramps(label), parent.name.clone()));
                        }
                    }
                }
                preview.rows.push((gramps("ID"), sheet.saga_id.clone()));
            }
            Kind::Family => {
                let family = FamilySheet::build(db, handle)?;
                preview.caption = Kind::Family.label();
                let name = |s: &Option<family::Spouse>| {
                    s.as_ref().map(|s| s.card.name.clone()).unwrap_or_default()
                };
                preview.title = format!("{} ⚭ {}", name(&family.father), name(&family.mother));
                preview.subtitle = family.relationship.clone();
                if !family.marriage.is_empty() {
                    preview
                        .rows
                        .push((gramps("Marriage"), family.marriage.clone()));
                }
                for child in &family.children {
                    preview.rows.push((tr("Child"), child.card.name.clone()));
                }
            }
            _ => {
                let panel = self.search.read(cx);
                let entry = panel.find(kind, handle)?;
                preview.caption = kind.label();
                preview.title = entry.label.clone();
                preview.subtitle = entry.detail.clone();
                preview.rows.push((gramps("ID"), entry.saga_id.clone()));
            }
        }
        Some(preview)
    }

    /// Open a search result: a person's sheet, the family view, or the editor of an event, place, source or note.
    fn open_result(
        &mut self,
        kind: Kind,
        handle: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let writable = !tree.readonly;
        match kind {
            Kind::Person => {
                self.select(handle, cx);
                self.set_section(Section::Person, cx);
            }
            Kind::Family => self.show_family(handle, cx),
            Kind::Event => {
                let owner = tree
                    .db
                    .find_backlink_handles(handle, Some(&["Person", "Family"]))
                    .into_iter()
                    .next();
                match owner {
                    Some((class, owner)) if writable => {
                        let target = if class == "Family" {
                            EventTarget::Family(owner)
                        } else {
                            EventTarget::Person(owner)
                        };
                        self.edit_event(target, Some(handle.to_owned()), window, cx);
                    }
                    Some((class, owner)) if class == "Person" => {
                        self.select(&owner, cx);
                        self.set_section(Section::Person, cx);
                    }
                    Some((_, owner)) => self.show_family(&owner, cx),
                    None => {}
                }
            }
            Kind::Place | Kind::Source | Kind::Note => {
                if !writable {
                    return;
                }
                let db = &tree.db;
                let record = match kind {
                    Kind::Place => db.get_place_from_handle(handle).ok().map(Record::Place),
                    Kind::Source => db.get_source_from_handle(handle).ok().map(Record::Source),
                    _ => db.get_note_from_handle(handle).ok().map(Record::Note),
                };
                if let Some(record) = record {
                    self.open_record(record, Return::None, window, cx);
                }
            }
        }
    }

    /// The editor shown: the top of the stack.
    pub fn editor(&self) -> Option<&OpenEditor> {
        self.editors.last().map(|(_, e, _)| e)
    }

    /// The editors open, the bottom one first.
    pub fn editors(&self) -> Vec<OpenEditor> {
        self.editors.iter().map(|(_, e, _)| e.clone()).collect()
    }

    /// The number of editors open, one over the other.
    pub fn editor_depth(&self) -> usize {
        self.editors.len()
    }

    /// The number of drafts kept.
    pub fn draft_count(&self) -> usize {
        self.drafts.len()
    }

    /// Show an editor alone: the one open, if any, is kept as a draft, its nested editors forgotten.
    fn show_editor(&mut self, key: String, editor: OpenEditor, cx: &mut Context<Self>) {
        if !self.editors.is_empty() {
            let (old_key, old, _) = self.editors.swap_remove(0);
            self.drafts.insert(old_key, old);
            self.editors.clear();
        }
        self.drafts.remove(&key);
        let over = self
            .drafts_over
            .remove(&key)
            .filter(|(_, _, back)| matches!((back, &editor), (Return::Slot(of, _), OpenEditor::Family(e)) if of == e));
        self.note_opened(&editor, cx);
        self.editors.push((key, editor, Return::None));
        self.editors.extend(over);
        cx.notify();
    }

    /// Open an editor over the one shown; what it saves goes back to it.
    fn push_editor(
        &mut self,
        key: String,
        editor: OpenEditor,
        back: Return,
        cx: &mut Context<Self>,
    ) {
        if matches!(back, Return::None) {
            return self.show_editor(key, editor, cx);
        }
        self.note_opened(&editor, cx);
        self.editors.push((key, editor, back));
        cx.notify();
    }

    /// Keep what an editor shows as it opens; a draft that comes back keeps what it showed the first time.
    fn note_opened(&mut self, editor: &OpenEditor, cx: &gpui::App) {
        let state = editor.state(cx);
        self.opened.entry(editor.id()).or_insert(state);
    }

    /// `EditPrimary.data_has_changed`: whether an editor shows something else than when it opened.
    fn data_has_changed(&self, editor: &OpenEditor, cx: &gpui::App) -> bool {
        self.opened
            .get(&editor.id())
            .is_some_and(|opened| *opened != editor.state(cx))
    }

    /// `EditPrimary.close`: Cancel, or Escape in a nested editor, which keeps no draft, asks before losing changes (`SaveDialog`), unless the preferences say not to. Its "Do not ask again" is in the preferences only.
    fn leave_editor(&mut self, event: EditorEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, editor, back)) = self.editors.last() else {
            return;
        };
        let keep = matches!(event, EditorEvent::Dismiss);
        let draft = keep && matches!(back, Return::None);
        if draft
            || crate::preferences::get_bool("interface.dont-ask")
            || !self.data_has_changed(editor, cx)
        {
            self.close_editor(keep, cx);
            return self.focus_page(window, cx);
        }
        let editor = editor.clone();
        let label = |text: &str| tr(text).replace('_', "");
        let answer = window.prompt(
            PromptLevel::Warning,
            &tr("Save Changes?"),
            Some(&tr(
                "If you close without saving, the changes you have made will be lost",
            )),
            &[
                label("_Save").as_str(),
                label("_Cancel").as_str(),
                label("Close _without saving").as_str(),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let Ok(answer) = answer.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                // The editor may have been closed, or covered, while the question was shown.
                if this.editor().map(OpenEditor::id) != Some(editor.id()) {
                    return;
                }
                match answer {
                    0 => editor.save(cx),
                    2 => {
                        this.close_editor(false, cx);
                        this.focus_page(window, cx);
                    }
                    _ => {}
                }
            });
        })
        .detach();
    }

    /// Close the editor shown: kept as a draft when it is not nested, or forgotten.
    pub fn close_editor(&mut self, keep: bool, cx: &mut Context<Self>) {
        if let Some((key, editor, back)) = self.editors.pop()
            && keep
            && matches!(back, Return::None)
        {
            self.drafts.insert(key, editor);
        }
        self.forget_opened();
        cx.notify();
    }

    /// Forget what the editors closed for good showed.
    fn forget_opened(&mut self) {
        let kept: std::collections::HashSet<gpui::EntityId> = self
            .editors
            .iter()
            .map(|(_, e, _)| e.id())
            .chain(self.drafts.values().map(OpenEditor::id))
            .chain(self.drafts_over.values().map(|(_, e, _)| e.id()))
            .collect();
        self.opened.retain(|id, _| kept.contains(id));
        self.collaboration.holding.keep_only(&kept);
    }

    /// Close the editor shown after a save, and give what it saved back to the editor under it.
    fn editor_saved(
        &mut self,
        saved: Saved,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Return {
        let (key, back) = self
            .editors
            .pop()
            .map_or((String::new(), Return::None), |(key, _, back)| (key, back));
        self.forget_opened();
        self.started_from_saved(&key);
        // What was saved to the tree itself, then reloaded in the editor under, is not a change of that editor.
        let unchanged = self
            .editor()
            .filter(|under| {
                matches!(
                    back,
                    Return::PersonEvents(_)
                        | Return::FamilyEvents(_)
                        | Return::EventNotes(_)
                        | Return::Notes(_)
                        | Return::FamilyNotes(_)
                ) && !self.data_has_changed(under, cx)
            })
            .cloned();
        // D30: the first person of a tree becomes its home person.
        if let (Saved::Person(handle), Some(tree)) = (&saved, &mut self.tree) {
            settings::first_person_saved(&mut tree.db, handle);
        }
        let Some(tree) = &self.tree else {
            return back;
        };
        match (&back, saved) {
            (Return::Slot(family, slot), Saved::Person(handle)) => {
                let label = crate::family_editor::person_label(&tree.db, &handle);
                family.update(cx, |e, cx| e.set_person(*slot, Some((handle, label)), cx));
            }
            (Return::PersonEvents(person), Saved::Event) => {
                let db = &tree.db;
                person.update(cx, |e, cx| e.refresh_events(db, window, cx));
            }
            (Return::FamilyEvents(family), Saved::Event) => {
                let db = &tree.db;
                family.update(cx, |e, cx| e.refresh_events(db, window, cx));
            }
            (Return::Place(event), Saved::Record(handle, label)) => {
                event.update(cx, |e, cx| e.add_place((handle, label), cx));
            }
            (Return::EventNotes(event), Saved::Record(..)) => {
                let db = &tree.db;
                event.update(cx, |e, cx| e.refresh_lists(db, window, cx));
            }
            (Return::Repository(source), Saved::Record(handle, label)) => {
                source.update(cx, |e, cx| e.queue_link((handle, label), cx));
            }
            (Return::Refs(owner, key), Saved::Record(handle, label)) => {
                let key = *key;
                owner.update(cx, |e| {
                    if let Some(list) = e.lists().iter_mut().find(|l| l.key == key) {
                        list.add(handle, label);
                    }
                });
            }
            (Return::Notes(person), Saved::Record(..)) => {
                let db = &tree.db;
                person.update(cx, |e, cx| e.refresh_notes(db, window, cx));
            }
            (Return::FamilyNotes(family), Saved::Record(..)) => {
                let db = &tree.db;
                family.update(cx, |e, cx| e.refresh_notes(db, window, cx));
            }
            _ => {}
        }
        if let Some(under) = unchanged {
            let state = under.state(cx);
            self.opened.insert(under.id(), state);
        }
        self.focus_page(window, cx);
        cx.notify();
        back
    }

    /// Open the Reorder Relationships dialog for a person (`RelationshipView.reorder`).
    pub fn reorder(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let key = format!("reorder:{person}");
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        let Some(reorder) = crate::reorder::Reorder::new(&tree.db, person) else {
            return;
        };
        let title = format!(
            "{} · {}",
            tr("Reorder Relationships"),
            sheet::card(&tree.db, &reorder.person).name
        );
        let entity = cx.new(|_| ReorderEditor::new(reorder, title));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| match event {
                EditorEvent::Cancel | EditorEvent::Dismiss => this.close_editor(false, cx),
                EditorEvent::Save { .. } => {
                    this.start_save(&OpenEditor::Reorder(editor.clone()), cx);
                    let Some(tree) = &mut this.tree else {
                        return;
                    };
                    let mut person = editor.read(cx).reorder.result();
                    let result = edit::save_reorder(&mut tree.db, &mut person);
                    if this.saved(result, window, cx) {
                        this.close_editor(false, cx);
                    }
                }
            },
        )
        .detach();
        self.show_editor(key, OpenEditor::Reorder(entity), cx);
    }

    /// Delete a family, after Gramps' question (`FamilyView.remove`).
    pub fn delete_family(&mut self, handle: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let Ok(family) = tree.db.get_family_from_handle(handle) else {
            return;
        };
        if tree.readonly {
            return;
        }
        let (title, text, button) = edit::delete_family_question(&tree.db, &family);
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&text),
            &[button.as_str(), tr("Cancel").as_str()],
            cx,
        );
        let handle = handle.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, |this, window, cx| {
                    let Some(tree) = &mut this.tree else {
                        return;
                    };
                    let result = edit::delete_family(&mut tree.db, &handle);
                    if result.is_ok() && this.family_handle.as_deref() == Some(handle.as_str()) {
                        this.family_handle = None;
                    }
                    this.saved(result, window, cx);
                });
            }
        })
        .detach();
    }

    /// Delete an event, after the question of `saga_usecases::delete::delete_question`; the event editor showing it closes.
    pub fn delete_event(&mut self, handle: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let Some(saga_usecases::delete::DeleteQuestion::Ask {
            title,
            text,
            button,
        }) = saga_usecases::delete::delete_question(&tree.db, ObjKey::Event, handle)
        else {
            return;
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&text),
            &[button.as_str(), tr("Cancel").as_str()],
            cx,
        );
        let handle = handle.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, |this, window, cx| {
                    let Some(tree) = &mut this.tree else {
                        return;
                    };
                    let result = edit::delete_event(&mut tree.db, &handle);
                    if result.is_ok() {
                        this.editors
                            .retain(|(key, _, _)| !key.starts_with(&format!("event:{handle}:")));
                        this.drafts
                            .retain(|key, _| !key.starts_with(&format!("event:{handle}:")));
                        let db = &tree.db;
                        for (_, editor, _) in &this.editors {
                            match editor {
                                OpenEditor::Person(e) => {
                                    e.update(cx, |e, cx| e.refresh_events(db, window, cx))
                                }
                                OpenEditor::Family(e) => {
                                    e.update(cx, |e, cx| e.refresh_events(db, window, cx))
                                }
                                _ => {}
                            }
                        }
                    }
                    this.saved(result, window, cx);
                });
            }
        })
        .detach();
    }

    /// Open a record editor over the editor shown.
    fn open_record(
        &mut self,
        record: Record,
        back: Return,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Record::Note(note) = record {
            return self.open_note(note, back, window, cx);
        }
        if self.tree.is_none() {
            return;
        }
        let handle = match &record {
            Record::Source(o) => o.handle.clone(),
            Record::Citation(o) => o.handle.clone(),
            Record::Place(o) => o.handle.clone(),
            Record::Repository(o) => o.handle.clone(),
            Record::Note(o) => o.handle.clone(),
        };
        let new = match &record {
            Record::Source(o) => o.handle.is_none(),
            Record::Citation(o) => o.handle.is_none(),
            Record::Place(o) => o.handle.is_none(),
            Record::Repository(o) => o.handle.is_none(),
            Record::Note(o) => o.handle.is_none(),
        };
        let kind = match &record {
            Record::Source(_) => ("Source", tr("New Source"), tr("Edit Source")),
            Record::Citation(_) => ("Citation", tr("New Citation"), tr("Edit Citation")),
            Record::Place(_) => ("Place", tr("New Place"), tr("Edit Place")),
            Record::Repository(_) => ("Repository", tr("New Repository"), tr("Edit Repository")),
            Record::Note(_) => ("Note", tr("New Note"), tr("Edit Note")),
        };
        let title = if new { kind.1 } else { kind.2 };
        let key = format!("record:{}:{}", kind.0, handle.as_deref().unwrap_or("new"));
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if handle.is_some()
            && matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            return self.show_editor(key, draft, cx);
        }
        let db = &tree.db;
        let entity = cx.new(|cx| RecordEditor::new(db, record, title, window, cx));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.record_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &SectionRequest, window, cx| {
                let owner = SectionOwner::Record(editor.clone());
                this.section_request(owner, request.clone(), window, cx)
            },
        )
        .detach();
        cx.subscribe_in(&entity, window, |this, editor, _: &PlaceChanged, _, cx| {
            let Some(tree) = &this.tree else {
                return;
            };
            if let Record::Place(place) = editor.read(cx).result(cx) {
                let title = saga_calc::display_place::displayer()
                    .display(&tree.db, Some(&place), None, 0)
                    .unwrap_or_default();
                editor.update(cx, |e, cx| e.set_title_preview(title, cx));
            }
        })
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &DownloadImage, window, cx| {
                if let Some(citation) = editor.read(cx).citation().cloned() {
                    this.download_record_image(citation, request.0.clone(), window, cx);
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &AddImages, window, cx| {
                if this.only_at_host(cx) {
                    return;
                }
                let citation = editor.read(cx).citation().cloned();
                let (Some(citation), Some(tree)) =
                    (citation, this.tree.as_mut().filter(|t| !t.readonly))
                else {
                    return;
                };
                let result =
                    saga_usecases::media::add_citation_files(&mut tree.db, &citation, &request.0);
                if this.saved(result, window, cx) {
                    this.refresh_citation_editors(&citation, cx);
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, _: &NewRepository, window, cx| {
                let back = Return::Repository(editor.clone());
                this.open_record(
                    Record::Repository(saga_model::repo::Repository::new()),
                    back,
                    window,
                    cx,
                );
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Record(entity), back, cx);
    }

    /// Open the note editor (D22) over the editor shown, or alone.
    fn open_note(
        &mut self,
        note: saga_model::note::Note,
        back: Return,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let key = format!("note:{}", note.handle.as_deref().unwrap_or("new"));
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if note.handle.is_some()
            && matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            return self.show_editor(key, draft, cx);
        }
        let title = match note.saga_id.as_ref() {
            Some(id) if note.handle.is_some() => tr("Note: %s").replace("%s", id),
            _ => tr("New Note"),
        };
        let db = &tree.db;
        let entity = cx.new(|cx| NoteEditor::new(db, note, title, window, cx));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.note_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &SectionRequest, window, cx| {
                let owner = SectionOwner::Note(editor.clone());
                this.section_request(owner, request.clone(), window, cx)
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Note(entity), back, cx);
    }

    fn note_editor_event(
        &mut self,
        editor: &Entity<NoteEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { .. } => {}
        }
        self.start_save(&OpenEditor::Note(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        let mut note = editor.read(cx).note(cx);
        let result = edit::save_note(&mut tree.db, &mut note);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Note(editor.clone()), error, window, cx);
        }
        let Some(handle) = note.handle.clone() else {
            return;
        };
        let label = crate::editor::first_line(&note.get());
        self.editor_saved(Saved::Record(handle, label), window, cx);
        self.saved(result, window, cx);
    }

    /// Open the media editor (D21) over the editor shown, or alone.
    fn open_media(
        &mut self,
        media: saga_model::media::Media,
        back: Return,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let key = format!("media:{}", media.handle.as_deref().unwrap_or("new"));
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if media.handle.is_some()
            && matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            return self.show_editor(key, draft, cx);
        }
        let title = match media.saga_id.as_ref() {
            Some(id) if media.handle.is_some() => tr("Media: %s").replace("%s", id),
            _ => tr("New Media"),
        };
        let db = &tree.db;
        self.want_media(std::iter::once(media.path.as_str()));
        let entity = cx.new(|cx| MediaEditor::new(db, media, title, window, cx));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.media_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &SectionRequest, window, cx| {
                let owner = SectionOwner::Media(editor.clone());
                this.section_request(owner, request.clone(), window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &MediaRequest, window, cx| {
                this.media_request(editor, request, window, cx)
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Media(entity), back, cx);
    }

    /// What the media editor asks: keep the transcriptions, add images to the record, or install the model that reads.
    fn media_request(
        &mut self,
        editor: &Entity<MediaEditor>,
        request: &MediaRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(request, MediaRequest::AddImages(..)) && self.only_at_host(cx) {
            return;
        }
        let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) else {
            return;
        };
        match request {
            MediaRequest::Keep(texts) => {
                let result = transcription::keep_all(&mut tree.db, texts);
                if self.saved(result, window, cx) {
                    editor.update(cx, |e, cx| e.close_reading(cx));
                }
            }
            MediaRequest::AddImages(citation, files) => {
                let result =
                    saga_usecases::media::add_citation_files(&mut tree.db, citation, files);
                if self.saved(result, window, cx) {
                    self.refresh_citation_editors(citation, cx);
                }
            }
            // Over the editor, which stays as it is.
            MediaRequest::Preferences => {
                self.open_preferences(window, cx);
                if let Some(preferences) = &self.preferences {
                    preferences.update(cx, |p, cx| {
                        p.set_panel(crate::preferences::Panel::Reading, cx)
                    });
                }
            }
        }
    }

    /// The media editors, shown or kept as drafts, take what the tree has now of their record and their notes ([`MediaEditor::refresh`]).
    fn refresh_media_editors(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let editors: Vec<OpenEditor> = self
            .editors
            .iter()
            .map(|(_, editor, _)| editor)
            .chain(self.drafts.values())
            .filter(|editor| matches!(editor, OpenEditor::Media(_)))
            .cloned()
            .collect();
        for editor in editors {
            let OpenEditor::Media(media) = &editor else {
                continue;
            };
            let changed = self.data_has_changed(&editor, cx);
            media.update(cx, |e, cx| e.refresh(&tree.db, cx));
            if !changed {
                self.opened.insert(editor.id(), editor.state(cx));
            }
        }
    }

    fn media_editor_event(
        &mut self,
        editor: &Entity<MediaEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let escape = matches!(event, EditorEvent::Dismiss);
        if editor.update(cx, |e, cx| e.step_back(escape, cx)) {
            return;
        }
        match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { .. } => {}
        }
        self.start_save(&OpenEditor::Media(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        let (mut media, path) = {
            let e = editor.read(cx);
            (e.media(cx), e.path_text(cx))
        };
        let paths = MediaPaths::of(&tree.db);
        let result = edit::save_media(&mut tree.db, &mut media, &path, &paths);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Media(editor.clone()), error, window, cx);
        }
        let Some(handle) = media.handle.clone() else {
            return;
        };
        let label = media.get_description().clone();
        self.editor_saved(Saved::Record(handle, label), window, cx);
        self.saved(result, window, cx);
    }

    /// What an editor asks for its sections: open an object of a section in its editor, make a new note or citation, or create a tag.
    fn section_request(
        &mut self,
        owner: SectionOwner,
        request: SectionRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        match request {
            SectionRequest::Open(key, handle) => {
                let back = Return::Refs(owner, key);
                let db = &tree.db;
                match key {
                    ObjKey::Citation => {
                        if let Ok(o) = db.get_citation_from_handle(&handle) {
                            self.open_record(Record::Citation(o), back, window, cx);
                        }
                    }
                    ObjKey::Note => {
                        if let Ok(o) = db.get_note_from_handle(&handle) {
                            self.open_note(o, back, window, cx);
                        }
                    }
                    ObjKey::Media => {
                        if let Ok(o) = db.get_media_from_handle(&handle) {
                            self.open_media(o, back, window, cx);
                        }
                    }
                    _ => {}
                }
            }
            SectionRequest::New(key, note_type) => {
                let back = Return::Refs(owner, key);
                match key {
                    ObjKey::Note => {
                        let mut note = saga_model::note::Note::new("");
                        if note_type != 0 {
                            note.set_type(saga_model::notetype::NoteType::from_value(note_type));
                        }
                        self.open_note(note, back, window, cx);
                    }
                    ObjKey::Citation => self.open_record(
                        Record::Citation(saga_model::citation::Citation::new()),
                        back,
                        window,
                        cx,
                    ),
                    _ => {}
                }
            }
            SectionRequest::NewTag(name) => {
                let mut tag = edit::new_tag(&tree.db, &name);
                let result = edit::save_new_tag(&mut tree.db, &mut tag);
                if let (Ok(_), Some(handle)) = (&result, tag.handle.clone()) {
                    let name = tag.get_name().to_owned();
                    owner.update(cx, |e| e.tags().add(handle, name));
                }
                self.saved(result, window, cx);
            }
        }
    }

    fn record_editor_event(
        &mut self,
        editor: &Entity<RecordEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { .. } => {}
        }
        self.start_save(&OpenEditor::Record(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        let open = OpenEditor::Record(editor.clone());
        let record = editor.read(cx).result(cx);
        let note_text = editor.read(cx).note_text(cx).trim().to_owned();
        // A source's or citation's new note is saved first, as `EditNote` inside their editor.
        let mut new_note = None;
        if matches!(record, Record::Source(_) | Record::Citation(_)) && !note_text.is_empty() {
            let mut note = saga_model::note::Note::new(&note_text);
            if let Err(error) = edit::save_note(&mut tree.db, &mut note) {
                return self.refused(&open, error, window, cx);
            }
            new_note = note.handle.clone();
        }
        use saga_model::notebase::NoteBase;
        let (result, saved) = match record {
            Record::Source(mut o) => {
                if let Some(h) = new_note {
                    o.add_note(h);
                }
                let r = edit::save_source(&mut tree.db, &mut o);
                (r, o.handle.clone().map(|h| (h, o.get_title().clone())))
            }
            Record::Citation(mut o) => {
                if let Some(h) = new_note {
                    o.add_note(h);
                }
                let r = edit::save_citation(&mut tree.db, &mut o);
                (r, o.handle.clone().map(|h| (h, o.get_page().clone())))
            }
            Record::Place(mut o) => {
                let r = edit::save_place(&mut tree.db, &mut o);
                let title = saga_calc::display_place::displayer()
                    .display(&tree.db, Some(&o), None, 0)
                    .unwrap_or_default();
                (r, o.handle.clone().map(|h| (h, title)))
            }
            Record::Repository(mut o) => {
                let r = edit::save_repository(&mut tree.db, &mut o);
                (r, o.handle.clone().map(|h| (h, o.get_name().to_owned())))
            }
            Record::Note(mut o) => {
                let r = edit::save_note(&mut tree.db, &mut o);
                (r, o.handle.clone().map(|h| (h, o.get())))
            }
        };
        if let Err(error) = result {
            return self.refused(&open, error, window, cx);
        }
        let Some((handle, label)) = saved else {
            return;
        };
        self.editor_saved(Saved::Record(handle, label), window, cx);
        self.saved(result, window, cx);
    }

    /// Open the event editor (D7) on an event of `target`, or on a new one.
    pub fn edit_event(
        &mut self,
        target: EventTarget,
        event: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_event(target, event, Return::None, window, cx);
    }

    fn open_event(
        &mut self,
        target: EventTarget,
        event: Option<Handle>,
        back: Return,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let owner = match &target {
            EventTarget::Person(h) | EventTarget::Family(h) => h.clone(),
        };
        let key = format!("event:{}:{owner}", event.as_deref().unwrap_or("new"));
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            self.show_editor(key, draft, cx);
            return;
        }
        let (object, role) = match &event {
            Some(handle) => {
                let Ok(object) = tree.db.get_event_from_handle(handle) else {
                    return;
                };
                let role = owner_role(&tree.db, &target, handle);
                (object, role)
            }
            None => (
                saga_model::event::Event::default(),
                saga_model::eventroletype::EventRoleType::from_value(match target {
                    EventTarget::Person(_) => saga_model::eventroletype::EventRoleType::PRIMARY,
                    EventTarget::Family(_) => saga_model::eventroletype::EventRoleType::FAMILY,
                }),
            ),
        };
        let owner_name = match &target {
            EventTarget::Person(h) => tree
                .db
                .get_person_from_handle(h)
                .ok()
                .map(|p| sheet::card(&tree.db, &p).name)
                .unwrap_or_default(),
            EventTarget::Family(h) => tree
                .db
                .get_family_from_handle(h)
                .ok()
                .map(|f| saga_calc::utils_db::family_name(&f, &tree.db, None).unwrap_or_default())
                .unwrap_or_default(),
        };
        let title = match &event {
            Some(_) => format!("{} · {owner_name}", object.get_type()),
            None => format!("{} · {owner_name}", tr("New event")),
        };
        let people = people_choices(tree);
        let db = &tree.db;
        let owner = EventOwner {
            target,
            role,
            title,
        };
        let entity = cx.new(|cx| EventEditor::new(db, owner, object, people, window, cx));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.event_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &EventRequest, window, cx| match request {
                EventRequest::NewPlace => {
                    let back = Return::Place(editor.clone());
                    this.open_record(
                        Record::Place(saga_model::place::Place::new()),
                        back,
                        window,
                        cx,
                    );
                }
                EventRequest::Delete(handle) => this.delete_event(handle, window, cx),
                EventRequest::Citation(handle) => {
                    let citation = this
                        .tree
                        .as_ref()
                        .and_then(|t| t.db.get_citation_from_handle(handle).ok());
                    if let Some(citation) = citation {
                        let back = Return::EventNotes(editor.clone());
                        this.open_record(Record::Citation(citation), back, window, cx);
                    }
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, note: &OpenNote, window, cx| {
                let object = this
                    .tree
                    .as_ref()
                    .and_then(|t| t.db.get_note_from_handle(&note.0).ok());
                if let Some(object) = object {
                    this.open_record(
                        Record::Note(object),
                        Return::EventNotes(editor.clone()),
                        window,
                        cx,
                    );
                }
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Event(entity), back, cx);
    }

    /// Open the page that edits a person of the tree, or a new one (`EditPerson`).
    pub fn edit_person(
        &mut self,
        person: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let object = match &person {
            Some(handle) => self
                .tree
                .as_ref()
                .and_then(|t| t.db.get_person_from_handle(handle).ok()),
            None => {
                // A new person put aside comes back, as the draft of a person of the tree does.
                let key = "person:new".to_owned();
                if let Some(draft) = self.drafts.get(&key).cloned() {
                    return self.show_editor(key, draft, cx);
                }
                Some(edit::empty_person())
            }
        };
        if let Some(object) = object {
            self.open_person(object, Return::None, window, cx);
        }
    }

    /// Edit an event of a person from their sheet: on the page of the person for one the page shows (birth, baptism, death, burial), in the event editor for the others.
    pub fn edit_event_of(
        &mut self,
        person: &Handle,
        event: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let block = event
            .as_ref()
            .zip(self.tree.as_ref())
            .and_then(|(event, t)| {
                let object = t.db.get_person_from_handle(person).ok()?;
                crate::person_editor::block_of(&t.db, &object, event)
            });
        let Some(block) = block else {
            return self.edit_event(EventTarget::Person(person.clone()), event, window, cx);
        };
        self.edit_person(Some(person.clone()), window, cx);
        if let Some(OpenEditor::Person(editor)) = self.editor().cloned() {
            editor.update(cx, |e, cx| {
                e.go_to(crate::person_editor::section_of(block), cx)
            });
        }
    }

    /// The number of pages among the editors: a person or a union, which takes the place of what is shown, and over a union the new person made for it.
    fn page_count(&self) -> usize {
        let mut editors = self.editors.iter();
        match editors.next() {
            Some((_, OpenEditor::Person(_) | OpenEditor::Family(_), Return::None)) => {}
            _ => return 0,
        }
        match editors.next() {
            Some((_, OpenEditor::Person(_), Return::Slot(..))) => 2,
            _ => 1,
        }
    }

    /// Something else is shown in place of the pages: the first one is kept as a draft, with the new person over it.
    fn put_page_aside(&mut self, cx: &mut Context<Self>) {
        let pages = self.page_count();
        if pages > 0 {
            self.editors.truncate(pages);
            if pages == 2
                && let Some(over) = self.editors.pop()
            {
                self.drafts_over.insert(self.editors[0].0.clone(), over);
            }
            self.close_editor(true, cx);
        }
    }

    /// The keyboard goes to the page shown, for Escape and ⌘↵.
    fn focus_page(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = match self.editor() {
            Some(OpenEditor::Person(e)) => e.read(cx).focus.clone(),
            Some(OpenEditor::Family(e)) => e.read(cx).focus.clone(),
            _ => return,
        };
        window.focus(&focus, cx);
    }

    /// What the link of a page says: where it goes back.
    fn back_label(&self) -> String {
        if self.section == Section::Person {
            tr("‹ Back to the sheet")
        } else {
            tr("‹ Back")
        }
    }

    /// Open the person editor on `person`, new (a guessed father, mother or child) or of the tree.
    fn open_person(
        &mut self,
        person: saga_model::person::Person,
        back: Return,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let key = format!("person:{}", person.handle.as_deref().unwrap_or("new"));
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if person.handle.is_some()
            && matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            self.show_editor(key, draft, cx);
            return self.focus_page(window, cx);
        }
        let title = if person.handle.is_some() {
            tr("Edit %s").replace("%s", &full_name(&person))
        } else {
            tr("New Person")
        };
        let db = &tree.db;
        let people = people_choices(tree);
        let another =
            person.handle.is_none() && matches!(back, Return::None | Return::Slot(_, Slot::Child));
        let back_label = match &back {
            Return::Slot(..) => tr("‹ Back to the union"),
            _ if person.handle.is_some() => self.back_label(),
            _ => tr("‹ Back"),
        };
        let entity = cx.new(|cx| {
            let mut editor = PersonEditor::new(db, person, people, title, window, cx);
            editor.another = another;
            editor.back = back_label;
            // Escape and ⌘↵ reach the page as soon as it opens.
            window.focus(&editor.focus, cx);
            editor
        });
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.person_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &OpenEvent, window, cx| {
                if let Some(handle) = editor.read(cx).handle() {
                    let back = Return::PersonEvents(editor.clone());
                    this.open_event(
                        EventTarget::Person(handle),
                        event.0.clone(),
                        back,
                        window,
                        cx,
                    );
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, note: &OpenNote, window, cx| {
                let object = this
                    .tree
                    .as_ref()
                    .and_then(|t| t.db.get_note_from_handle(&note.0).ok());
                if let Some(object) = object {
                    this.open_record(
                        Record::Note(object),
                        Return::Notes(editor.clone()),
                        window,
                        cx,
                    );
                }
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Person(entity), back, cx);
    }

    fn person_editor_event(
        &mut self,
        editor: &Entity<PersonEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let another = match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { another } => another,
        };
        self.start_save(&OpenEditor::Person(editor.clone()), cx);
        let Some(tree) = &self.tree else {
            return;
        };
        if let Some((block, title, text)) = editor.read(cx).unfinished_block(cx) {
            return editor.update(cx, |e, cx| {
                e.set_error(title, text, cx);
                e.go_to(crate::person_editor::section_of(block), cx);
            });
        }
        let mut person = editor.read(cx).person(cx);
        if let Err(error) = edit::check_person(&tree.db, &mut person) {
            return self.refused(&OpenEditor::Person(editor.clone()), error, window, cx);
        }
        if edit::needs_gender_dialog(&person) {
            let (title, text, buttons) = edit::gender_dialog();
            let labels: Vec<&str> = buttons.iter().map(|(l, _)| l.as_str()).collect();
            let answer = window.prompt(PromptLevel::Info, &title, Some(&text), &labels, cx);
            let genders: Vec<i64> = buttons.iter().map(|(_, g)| *g).collect();
            let editor = editor.clone();
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(index) = answer.await {
                    let _ = this.update_in(cx, |this, window, cx| {
                        editor.update(cx, |e, cx| e.set_gender(genders[index], cx));
                        this.save_person_now(&editor, another, window, cx);
                    });
                }
            })
            .detach();
            return;
        }
        self.save_person_now(editor, another, window, cx);
    }

    /// Save everything the person editor holds, in one transaction.
    pub fn save_person_now(
        &mut self,
        editor: &Entity<PersonEditor>,
        another: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        let form = editor.read(cx).form(cx);
        let (handle, result) = saga_usecases::person_form::save(&mut tree.db, form);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Person(editor.clone()), error, window, cx);
        }
        let Some(handle) = handle else {
            return;
        };
        let back = self.editor_saved(Saved::Person(handle.clone()), window, cx);
        if !self.saved(result, window, cx) {
            return;
        }
        match back {
            Return::None => {
                self.select(&handle, cx);
                if another {
                    self.edit_person(None, window, cx);
                }
            }
            Return::Slot(family, Slot::Child) if another => {
                self.new_family_member(&family, Slot::Child, window, cx);
            }
            _ => {}
        }
    }

    /// The sheet's name form, drawn in place of the name it edits (D1): the type, the given name, the surname, the date; Delete for an alternate name, Cancel, Save.
    fn render_name_form(&self, cx: &mut Context<Self>) -> Option<(Option<usize>, AnyElement)> {
        use crate::editor::{button, chip, label};
        use saga_model::sagatype::SagaType;
        let form = self.name_form.as_ref()?;
        let mut kinds = div().flex().flex_wrap().items_center().gap_2();
        for code in crate::name_form::TYPES {
            kinds = kinds.child(
                chip(
                    format!("name-kind-{code}"),
                    saga_model::nametype::NameType::from_value(code).to_string(),
                    form.kind == Some(code),
                )
                .debug_selector(move || format!("name-kind-{code}"))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.set_name_form_kind(Some(code), cx)),
                ),
            );
        }
        kinds = kinds.child(
            chip("name-kind-custom", tr("Other"), form.kind.is_none())
                .on_click(cx.listener(|this, _, _, cx| this.set_name_form_kind(None, cx))),
        );
        if form.kind.is_none() {
            kinds = kinds.child(div().w(px(200.)).child(Input::new(&form.custom)));
        }
        let field = |title: String, state: &Entity<InputState>| {
            div()
                .flex_1()
                .min_w(px(140.))
                .flex()
                .flex_col()
                .gap_1()
                .child(label(title))
                .child(Input::new(state))
        };
        let removable = form.index.is_some_and(|i| i > 0);
        let element = div()
            .id("name-form")
            .debug_selector(|| "name-form".to_owned())
            .flex()
            .flex_col()
            .gap_3()
            .my_1()
            .p_4()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_md()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(crate::i18n::gramps("Type")))
                    .child(kinds),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(field(tr("Given name"), &form.given))
                    .child(field(tr("Surname"), &form.surname)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(crate::i18n::gramps("Date")))
                    .child(form.date.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(removable, |d| {
                        d.child(
                            button("name-form-delete", tr("Delete"), false)
                                .text_color(rgb(0xb42318))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_name_form(true, window, cx)
                                })),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        button("name-form-cancel", tr("Cancel"), false)
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_name_form(cx))),
                    )
                    .child(button("name-form-save", tr("Save"), true).on_click(
                        cx.listener(|this, _, window, cx| this.save_name_form(false, window, cx)),
                    )),
            )
            .into_any_element();
        Some((form.index, element))
    }

    /// The sheet's association form, drawn in place of the association it edits (D1): the relation, the person chosen by a search; Delete for an association of the tree, Cancel, Save.
    fn render_association_form(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<(Option<usize>, AnyElement)> {
        use crate::editor::{button, label, matches};
        let form = self.association_form.as_ref()?;
        let query = crate::editor::value(&form.query, cx);
        let mut choices = div().flex().flex_col();
        for (i, (handle, name)) in matches(&form.people, &query, 6).into_iter().enumerate() {
            let choice = (handle.clone(), name.clone());
            choices = choices.child(
                div()
                    .id(("association-person", i))
                    .debug_selector(move || format!("association-person-{i}"))
                    .role(Role::ListBoxOption)
                    .aria_label(name.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_association_person(Some(choice.clone()), window, cx)
                    }))
                    .child(name.clone()),
            );
        }
        let element = div()
            .id("association-form")
            .debug_selector(|| "association-form".to_owned())
            .flex()
            .flex_col()
            .gap_3()
            .my_1()
            .p_4()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_md()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(tr("Association")))
                    .child(Input::new(&form.relation)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(crate::i18n::gramps("Person")))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(if form.person.is_some() {
                                theme::INK
                            } else {
                                theme::MUTED
                            }))
                            .child(
                                form.person
                                    .as_ref()
                                    .map_or_else(|| tr("No person selected"), |(_, n)| n.clone()),
                            ),
                    )
                    .child(Input::new(&form.query))
                    .child(choices),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(form.index.is_some(), |d| {
                        d.child(
                            button("association-form-delete", tr("Delete"), false)
                                .text_color(rgb(0xb42318))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_association_form(true, window, cx)
                                })),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        button("association-form-cancel", tr("Cancel"), false).on_click(
                            cx.listener(|this, _, _, cx| this.cancel_association_form(cx)),
                        ),
                    )
                    .child(button("association-form-save", tr("Save"), true).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.save_association_form(false, window, cx)
                        }),
                    )),
            )
            .into_any_element();
        Some((form.index, element))
    }

    /// Open the sheet's association form on an association of the selected person (by index in their list), or on a new one.
    pub fn open_association_form(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held = self.selected.clone().into_iter().collect();
        if !self.hold(held, window, cx) {
            return;
        }
        let Some(person) = self.selected_person() else {
            return;
        };
        let Some(tree) = &self.tree else {
            return;
        };
        let db = &tree.db;
        let form = crate::association_form::AssociationForm::new(db, &person, index, window, cx);
        cx.observe(&form.query, |_, _, cx| cx.notify()).detach();
        self.association_form = Some(form);
        cx.notify();
    }

    pub fn association_form(&self) -> Option<&crate::association_form::AssociationForm> {
        self.association_form.as_ref()
    }

    /// Type in the association form's person search.
    pub fn set_association_query(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = &self.association_form {
            form.query
                .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
        cx.notify();
    }

    /// Choose the person of the association form.
    pub fn set_association_person(
        &mut self,
        person: Option<(Handle, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = &mut self.association_form {
            form.person = person;
            form.query
                .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }
        cx.notify();
    }

    /// Close the association form without saving.
    pub fn cancel_association_form(&mut self, cx: &mut Context<Self>) {
        self.association_form = None;
        cx.notify();
    }

    /// Save the association form into the person, in one undoable transaction ("Edit Person"), or remove its association when `remove` is set.
    pub fn save_association_form(
        &mut self,
        remove: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = &self.association_form else {
            return;
        };
        let Some(mut person) = self.selected_person() else {
            return;
        };
        if remove {
            match form.index {
                Some(index) if crate::association_form::remove(&mut person, index) => {}
                _ => return,
            }
        } else if let Err(error) = form.apply(&mut person, cx) {
            // `EditPersonRef.save`: no person, an error and the form stays open.
            self.saved(Err(error), window, cx);
            return;
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let result = edit::save_person(&mut tree.db, &mut person);
        if self.saved(result, window, cx) {
            self.association_form = None;
            if let Some(handle) = person.handle.clone() {
                self.show(&handle, cx);
            }
        }
    }

    /// "+ Document" of the sheet: the platform's file dialog, then the files in the person's gallery.
    pub fn add_person_media(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.only_at_host(cx) {
            return;
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(SharedString::from(tr("Add"))),
        });
        let person = person.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.add_person_files(&person, &paths, window, cx)
                });
            }
        })
        .detach();
    }

    /// Add files to a person's gallery, in one undoable transaction, then show the person again.
    pub fn add_person_files(
        &mut self,
        person: &str,
        files: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.only_at_host(cx) {
            return;
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let result = saga_usecases::media::add_person_files(&mut tree.db, person, files);
        if self.saved(result, window, cx) {
            self.show(person, cx);
        }
    }

    /// Open the tag form on the person shown, or on the family shown.
    pub fn open_tag_form(&mut self, owner: TagOwner, window: &mut Window, cx: &mut Context<Self>) {
        let query = crate::editor::text_input(window, cx, "", crate::i18n::gramps("Tag"));
        cx.subscribe_in(
            &query,
            window,
            |this, state, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let name = state.read(cx).value().to_string();
                    this.set_tag(&name, window, cx);
                }
            },
        )
        .detach();
        query.update(cx, |s, cx| s.focus(window, cx));
        self.tag_form = Some((owner, query));
        cx.notify();
    }

    /// Whose tags the open tag form sets.
    pub fn tag_form(&self) -> Option<&TagOwner> {
        self.tag_form.as_ref().map(|(owner, _)| owner)
    }

    pub fn close_tag_form(&mut self, cx: &mut Context<Self>) {
        self.tag_form = None;
        cx.notify();
    }

    /// Show again what bears the tags, after a change.
    fn refresh_tag_owner(&mut self, owner: &TagOwner, cx: &mut Context<Self>) {
        match owner {
            TagOwner::Person(handle) => {
                self.show(handle, cx);
            }
            TagOwner::Family(_) => self.refresh_section(cx),
        }
        cx.notify();
    }

    /// Set the tag of that name on what the form is open for, a new tag if the tree has none of that name; the form stays open for another.
    pub fn set_tag(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((owner, query)) = self.tag_form.clone() else {
            return;
        };
        let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) else {
            return;
        };
        let result = saga_usecases::tags::set(&mut tree.db, &owner, name);
        if self.saved(result, window, cx) {
            query.update(cx, |s, cx| s.set_value(String::new(), window, cx));
            self.refresh_tag_owner(&owner, cx);
        }
    }

    /// Take a tag off what the form is open for.
    pub fn take_tag_off(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((owner, _)) = self.tag_form.clone() else {
            return;
        };
        let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) else {
            return;
        };
        let result = saga_usecases::tags::take_off(&mut tree.db, &owner, &tag.to_owned());
        if self.saved(result, window, cx) {
            self.refresh_tag_owner(&owner, cx);
        }
    }

    /// "+ Tag" and the tag form of `owner`, when the tree can be written: the tags it has, each taken off by its cross, the name typed, the tags of the tree that match, "Create the tag" for a new name, and "Close".
    fn tag_marks(&self, owner: TagOwner, cx: &Context<Self>) -> sheet_view::TagMarks {
        use crate::editor::{chip, link, matches};
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return sheet_view::TagMarks::default();
        };
        let Some((_, query)) = self.tag_form.as_ref().filter(|(o, _)| *o == owner) else {
            let add: Navigate = Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                this.close_sheet_menus();
                this.open_tag_form(owner.clone(), window, cx)
            }));
            return sheet_view::TagMarks {
                add: Some(add),
                form: None,
            };
        };
        let mine = saga_usecases::tags::of(&tree.db, &owner);
        let all = saga_usecases::tags::all(&tree.db);
        let typed = query.read(cx).value().trim().to_owned();
        let mut chips = div().flex().flex_wrap().items_center().gap_2();
        for (i, (handle, name)) in mine.iter().enumerate() {
            let handle = handle.clone();
            let id = format!("tag-form-off-{i}");
            chips = chips.child(
                chip(id.clone(), format!("{name} ×"), true)
                    .role(Role::Button)
                    .aria_label(tr("Take off the tag “%s”").replace("%s", name))
                    .debug_selector(move || id.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.take_tag_off(&handle, window, cx)
                    })),
            );
        }
        let mut found = div().flex().flex_wrap().items_center().gap_2();
        for (i, (_, name)) in matches(&all, &typed, 12)
            .into_iter()
            .filter(|(h, _)| !mine.iter().any(|(m, _)| m == h))
            .take(8)
            .enumerate()
        {
            let chosen = name.clone();
            let id = format!("tag-form-match-{i}");
            found = found.child(
                chip(id.clone(), name.clone(), false)
                    .role(Role::Button)
                    .debug_selector(move || id.clone())
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.set_tag(&chosen, window, cx)),
                    ),
            );
        }
        let exists = all
            .iter()
            .any(|(_, n)| n.to_lowercase() == typed.to_lowercase());
        let create = (!typed.is_empty() && !exists).then(|| {
            let name = typed.clone();
            link(
                "tag-form-create",
                tr("Create the tag “%s”").replace("%s", &typed),
            )
            .debug_selector(|| "tag-form-create".to_owned())
            .on_click(cx.listener(move |this, _, window, cx| this.set_tag(&name, window, cx)))
        });
        let form = div()
            .id("tag-form")
            .debug_selector(|| "tag-form".to_owned())
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .my_1()
            .p_3()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_md()
            .when(!mine.is_empty(), |d| d.child(chips))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(240.)).child(Input::new(query)))
                    .children(create)
                    .child(div().flex_1())
                    .child(
                        link("tag-form-close", tr("Close"))
                            .debug_selector(|| "tag-form-close".to_owned())
                            .on_click(cx.listener(|this, _, _, cx| this.close_tag_form(cx))),
                    ),
            )
            .child(found)
            .into_any_element();
        sheet_view::TagMarks {
            add: None,
            form: Some(form),
        }
    }

    /// Open the sheet's name form on a name of the selected person (by index, the primary name first), or on a new one.
    pub fn open_name_form(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held = self.selected.clone().into_iter().collect();
        if !self.hold(held, window, cx) {
            return;
        }
        let Some(person) = self.selected_person() else {
            return;
        };
        self.name_form = Some(crate::name_form::NameForm::new(&person, index, window, cx));
        cx.notify();
    }

    pub fn name_form(&self) -> Option<&crate::name_form::NameForm> {
        self.name_form.as_ref()
    }

    /// Close the name form without saving.
    pub fn cancel_name_form(&mut self, cx: &mut Context<Self>) {
        self.name_form = None;
        cx.notify();
    }

    /// Choose the type of the name form among the offered ones, or the custom one (`None`).
    pub fn set_name_form_kind(&mut self, kind: Option<i32>, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.name_form {
            form.kind = kind;
            cx.notify();
        }
    }

    fn selected_person(&self) -> Option<saga_model::person::Person> {
        let tree = self.tree.as_ref()?;
        tree.db
            .get_person_from_handle(self.selected.as_deref()?)
            .ok()
    }

    /// Save the name form into the person, in one undoable transaction ("Edit Person"), or remove its name when `remove` is set.
    pub fn save_name_form(&mut self, remove: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.name_form else {
            return;
        };
        let Some(mut person) = self.selected_person() else {
            return;
        };
        if remove {
            match form.index {
                Some(index) if crate::name_form::remove(&mut person, index) => {}
                _ => return,
            }
        } else {
            form.apply(&mut person, cx);
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let result = edit::save_person(&mut tree.db, &mut person);
        // A refusal is shown by `saved`, and the form stays open.
        if self.saved(result, window, cx) {
            self.name_form = None;
            if let Some(handle) = person.handle.clone() {
                self.show(&handle, cx);
            }
        }
    }

    /// Show the refusal of a save in its editor.
    fn refused(
        &mut self,
        editor: &OpenEditor,
        error: edit::SaveError,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match error {
            edit::SaveError::Dialog { title, text } => match editor {
                OpenEditor::Event(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Person(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Family(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Record(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Media(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Note(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Reorder(_) => {}
            },
            edit::SaveError::Db(error) => self.db_error(&error, window, cx),
        }
    }

    fn event_editor_event(
        &mut self,
        editor: &Entity<EventEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let another = match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { another } => another,
        };
        self.start_save(&OpenEditor::Event(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        if let Some((_, title, text)) = editor.read(cx).unfinished_block(cx) {
            let error = edit::SaveError::Dialog { title, text };
            return self.refused(&OpenEditor::Event(editor.clone()), error, window, cx);
        }
        let form = editor.read(cx).form(cx);
        let target = editor.read(cx).target.clone();
        let role = editor.read(cx).role.clone();
        let wording = crate::tools::normalize_wording();
        let result =
            saga_usecases::event_form::save_for(&mut tree.db, &target, role, form, &wording);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Event(editor.clone()), error, window, cx);
        }
        let back = self.editor_saved(Saved::Event, window, cx);
        if self.saved(result, window, cx) && another {
            self.open_event(target, None, back, window, cx);
        }
    }

    /// Open the family editor on a family of the tree, or on a new one (`EditFamily`).
    pub fn edit_family(
        &mut self,
        family: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let object = match &family {
            Some(handle) => self
                .tree
                .as_ref()
                .and_then(|t| t.db.get_family_from_handle(handle).ok()),
            None => Some(saga_model::family::Family::default()),
        };
        if let Some(object) = object {
            self.open_family(object, window, cx);
        }
    }

    /// Open the page of a union on one of its events.
    fn edit_family_event(
        &mut self,
        family: &Handle,
        event: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_family(Some(family.clone()), window, cx);
        if let Some(OpenEditor::Family(editor)) = self.editor().cloned() {
            editor.update(cx, |e, cx| {
                // The union is open, at the top of the page.
                if let Some(block) = e.block_of(event).filter(|b| *b != UNION) {
                    e.go_to(block + 1, cx);
                }
            });
        }
    }

    /// `RelationshipView.add_parents`: a new family with the person as its child.
    pub fn add_parents(
        &mut self,
        person: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<FamilyEditor>> {
        let editor = self.new_parents(person, window, cx);
        if editor.is_some() && !crate::preferences::get_bool("preferences.family-warn") {
            self.warn_about_parents(window, cx);
        }
        editor
    }

    fn new_parents(
        &mut self,
        person: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<FamilyEditor>> {
        let mut family = saga_model::family::Family::default();
        let mut child_ref = saga_model::childref::ChildRef::new();
        child_ref.r#ref = Some(person.to_owned());
        family.add_child_ref(child_ref);
        self.open_family(family, window, cx)
    }

    /// `EditFamily.build_interface`'s message on a new family with a child and no parents, with `MessageHideDialog`'s "Do not show this dialog again" as a button. Gramps also greys the other fields until a parent is chosen; Saga does not, and says to choose the parents first.
    fn warn_about_parents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Info,
            &tr("Adding parents to a person"),
            Some(&tr(
                "It is possible to accidentally create multiple families with the same parents. To help avoid this problem, choose the parents before you fill in the other fields.",
            )),
            &[
                tr("Close").as_str(),
                tr("Do not show this dialog again").as_str(),
            ],
            cx,
        );
        cx.spawn(async move |_, _| {
            if let Ok(1) = answer.await {
                crate::preferences::set("preferences.family-warn", true);
            }
        })
        .detach();
    }

    /// `RelationshipView.add_spouse`: a new family with the person as father, or as mother when not a man.
    pub fn add_spouse(
        &mut self,
        person: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<FamilyEditor>> {
        let gender = self
            .tree
            .as_ref()?
            .db
            .get_person_from_handle(person)
            .ok()?
            .gender;
        let mut family = saga_model::family::Family::default();
        if gender == saga_model::person::Person::MALE {
            family.set_father_handle(Some(person.to_owned()));
        } else {
            family.set_mother_handle(Some(person.to_owned()));
        }
        self.open_family(family, window, cx)
    }

    /// Add a father or mother to a person (the tree's menu): the family editor on the person's main parent family, or on a new one, with the person editor over it for the new parent.
    pub fn add_parent(
        &mut self,
        person: &str,
        slot: Slot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let main = self
            .tree
            .as_ref()
            .and_then(|t| t.db.get_person_from_handle(person).ok())
            .and_then(|p| p.get_main_parents_family_handle().cloned());
        let editor = match main {
            Some(family) => {
                self.edit_family(Some(family), window, cx);
                match self.editor() {
                    Some(OpenEditor::Family(e)) => Some(e.clone()),
                    _ => None,
                }
            }
            // The new parent's editor opens at once: no message.
            None => self.new_parents(person, window, cx),
        };
        if let Some(editor) = editor {
            self.new_family_member(&editor, slot, window, cx);
        }
    }

    /// Add a brother or sister to a person (the tree's menu): a new child of the person's main parent family, as the relationship view's "Add a new child to the family" of the parents does (`RelationshipView.add_child_to_fam`).
    pub fn add_sibling(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(family) = self
            .tree
            .as_ref()
            .and_then(|t| t.db.get_person_from_handle(person).ok())
            .and_then(|p| p.get_main_parents_family_handle().cloned())
        else {
            return;
        };
        self.edit_family(Some(family), window, cx);
        if let Some(OpenEditor::Family(editor)) = self.editor().cloned() {
            self.new_family_member(&editor, Slot::Child, window, cx);
        }
    }

    /// Add a child to a person (the tree's menu): the family editor on the person's first family with a spouse, else on the first family, or on a new one with the person as parent, with the person editor over it for the new child.
    pub fn add_child(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The person's first family with a spouse, else the first family (a Saga choice: the menu has no family to name, as the relationship view's per-family buttons do).
        let first = self.tree.as_ref().and_then(|t| {
            let families =
                t.db.get_person_from_handle(person)
                    .ok()?
                    .get_family_handle_list()
                    .clone();
            let with_spouse = families.iter().find(|handle| {
                t.db.get_family_from_handle(handle).is_ok_and(|family| {
                    family.get_father_handle().is_some() && family.get_mother_handle().is_some()
                })
            });
            with_spouse.or(families.first()).cloned()
        });
        let editor = match first {
            Some(family) => {
                self.edit_family(Some(family), window, cx);
                match self.editor() {
                    Some(OpenEditor::Family(e)) => Some(e.clone()),
                    _ => None,
                }
            }
            None => self.add_spouse(person, window, cx),
        };
        if let Some(editor) = editor {
            self.new_family_member(&editor, Slot::Child, window, cx);
        }
    }

    fn open_family(
        &mut self,
        family: saga_model::family::Family,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<FamilyEditor>> {
        let tree = self.tree.as_ref()?;
        if tree.readonly {
            return None;
        }
        // The new family of someone: its draft comes back when it is asked for again.
        let seeds: Vec<&str> = [family.get_father_handle(), family.get_mother_handle()]
            .into_iter()
            .flatten()
            .chain(
                family
                    .get_child_ref_list()
                    .iter()
                    .filter_map(|r| r.r#ref.as_ref()),
            )
            .map(String::as_str)
            .collect();
        let new = family.handle.is_none();
        let key = match &family.handle {
            Some(handle) => format!("family:{handle}"),
            None => format!("family:new:{}", seeds.join(":")),
        };
        if !self.hold_for(&key, window, cx) {
            return None;
        }
        let tree = self.tree.as_ref()?;
        if !(new && seeds.is_empty())
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            self.show_editor(key, draft.clone(), cx);
            self.focus_page(window, cx);
            return match draft {
                OpenEditor::Family(e) => Some(e),
                _ => None,
            };
        }
        let title = family_title(&tree.db, &family);
        let back = if new && seeds.is_empty() {
            tr("‹ Back")
        } else {
            self.back_label()
        };
        let another = new && seeds.is_empty();
        let people = people_choices(tree);
        let db = &tree.db;
        let entity = cx.new(|cx| {
            let mut editor = FamilyEditor::new(db, family, people, title, window, cx);
            editor.back = back;
            editor.another = another;
            window.focus(&editor.focus, cx);
            editor
        });
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.family_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &FamilyRequest, window, cx| {
                this.family_request(editor, request.clone(), window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &OpenEvent, window, cx| {
                if let Some(handle) = editor.read(cx).handle() {
                    let back = Return::FamilyEvents(editor.clone());
                    let target = EventTarget::Family(handle);
                    this.open_event(target, event.0.clone(), back, window, cx);
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, note: &OpenNote, window, cx| {
                let object = this
                    .tree
                    .as_ref()
                    .and_then(|t| t.db.get_note_from_handle(&note.0).ok());
                if let Some(object) = object {
                    let back = Return::FamilyNotes(editor.clone());
                    this.open_record(Record::Note(object), back, window, cx);
                }
            },
        )
        .detach();
        self.show_editor(key, OpenEditor::Family(entity.clone()), cx);
        Some(entity)
    }

    /// Open the page of a new father, mother or child over that of the union, with the name Gramps guesses. One already open there, brought back with a draft, stays.
    pub fn new_family_member(
        &mut self,
        editor: &Entity<FamilyEditor>,
        slot: Slot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if self.page_count() == 2 {
            return;
        }
        let family = editor.read(cx).family(cx);
        let person = match slot {
            Slot::Father => edit::new_father(&tree.db, &family),
            Slot::Mother => edit::new_mother(&tree.db, &family),
            Slot::Child => edit::new_child(&tree.db, &family),
        };
        self.open_person(person, Return::Slot(editor.clone(), slot), window, cx);
    }

    fn family_request(
        &mut self,
        editor: &Entity<FamilyEditor>,
        request: FamilyRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            FamilyRequest::NewPerson(slot) => self.new_family_member(editor, slot, window, cx),
            FamilyRequest::Chosen(slot) => {
                let Some(tree) = &self.tree else {
                    return;
                };
                let db = &tree.db;
                editor.update(cx, |e, cx| {
                    e.refresh_members(db);
                    cx.notify();
                });
                if slot == Slot::Child {
                    return;
                }
                let family = editor.read(cx).family(cx);
                if let Some(warning) = edit::check_for_existing_family(
                    &tree.db,
                    family.get_father_handle(),
                    family.get_mother_handle(),
                    family.handle.as_ref(),
                    family.handle.is_none(),
                ) {
                    drop(window.prompt(
                        PromptLevel::Warning,
                        &warning.title,
                        Some(&warning.text),
                        &[tr("Close").as_str()],
                        cx,
                    ));
                }
            }
        }
    }

    fn family_editor_event(
        &mut self,
        editor: &Entity<FamilyEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let another = match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { another } => another,
        };
        self.start_save(&OpenEditor::Family(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        if let Some((section, title, text)) = editor.read(cx).unfinished(cx) {
            return editor.update(cx, |e, cx| {
                e.set_error(title, text, cx);
                e.go_to(section, cx);
            });
        }
        let form = editor.read(cx).form(cx);
        let result = saga_usecases::family_form::save(&mut tree.db, form);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Family(editor.clone()), error, window, cx);
        }
        self.editor_saved(Saved::Family, window, cx);
        if self.saved(result, window, cx) && another {
            self.edit_family(None, window, cx);
        }
    }

    /// The section shown.
    pub fn section(&self) -> Section {
        self.section
    }

    /// Show a section of the rail: its view is built for the active person.
    pub fn set_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if self.section_enabled(section) && (self.tree.is_some() || section.without_tree()) {
            self.put_page_aside(cx);
            self.merges.dupes_shown = false;
            self.relationship = None;
            self.web_search = None;
            self.alike_places = None;
            self.section = section;
            self.refresh_section(cx);
        }
    }

    /// Whether a rail entry can be chosen: a list once its batch has built it; the others, Tools included (batch 12), always.
    pub fn section_enabled(&self, section: Section) -> bool {
        if section.is_list() {
            self.lists.contains_key(&section)
        } else {
            true
        }
    }

    /// The list screen of a list section, once built.
    pub fn list(&self, section: Section) -> Option<&Entity<ListView>> {
        self.lists.get(&section)
    }

    fn list_event(&mut self, event: &ListEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ListEvent::Selected(_, handle) => {
                let Some(tree) = &self.tree else {
                    return;
                };
                if let Some(view) = self.lists.get(&self.section) {
                    let detail = (!handle.is_empty())
                        .then(|| view.read(cx).model().detail(&tree.db, handle))
                        .flatten();
                    view.update(cx, |view, cx| view.set_detail(detail, cx));
                }
                if !handle.is_empty() {
                    // A tab change sends an empty handle: its rows are loaded now.
                    return;
                }
                self.refresh_section(cx);
            }
            ListEvent::Open(key, handle) => self.open_object(*key, handle, window, cx),
            ListEvent::View(handle) => self.view_media(handle, window, cx),
            ListEvent::New(key) => self.new_object(*key, window, cx),
            ListEvent::NewIn(key, parent) => self.new_object_in(*key, parent, window, cx),
            ListEvent::Import => self.import_dialog(window, cx),
            ListEvent::Reload => self.refresh_section(cx),
            ListEvent::Delete(..) | ListEvent::AddFiles => self.list_request(event, window, cx),
            ListEvent::ReadImage(media) => self.read_image(media, window, cx),
            ListEvent::SetRecordNumber(citation, number) => {
                if let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) {
                    let result = edit::save_record_number(&mut tree.db, citation, number);
                    self.saved(result, window, cx);
                }
            }
            ListEvent::DownloadImage(citation, link) => {
                self.download_record_image(citation.clone(), link.clone(), window, cx)
            }
            ListEvent::Checked => {
                if let (Some(tree), Some(view)) = (&self.tree, self.lists.get(&self.section)) {
                    view.update(cx, |view, _| view.count_checked(&tree.db));
                }
            }
            ListEvent::TidyPlaces => self.tidy_places(cx),
            ListEvent::AlikePlaces => self.open_alike_places(window, cx),
            ListEvent::Places(action) => self.open_places_dialog(*action, window, cx),
            ListEvent::DownloadImages => self.download_images(window, cx),
            ListEvent::DownloadWebImages => self.download_web_images(window, cx),
            ListEvent::TagRecords => {
                if let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) {
                    let result = saga_usecases::record_image::tag_records(&mut tree.db);
                    self.saved(result, window, cx);
                    self.refresh_media_editors(cx);
                }
            }
            ListEvent::StopImages if self.section == Section::Media => {
                if let Some(batch) = &mut self.web_batch {
                    batch.stopping = true;
                }
                self.show_web_batch(cx);
            }
            ListEvent::CloseImages if self.section == Section::Media => {
                self.web_batch.take_if(|batch| batch.ended);
                self.show_web_batch(cx);
            }
            ListEvent::StopImages => {
                if let Some(batch) = &mut self.image_batch {
                    batch.stopping = true;
                }
                self.show_image_batch(cx);
            }
            ListEvent::CloseImages => {
                self.image_batch.take_if(|batch| batch.ended);
                self.show_image_batch(cx);
            }
        }
    }

    /// Delete an object from a list, after Gramps' questions (`saga_usecases::delete::delete_question`; an event through [`Self::delete_event`]), or add media files ("+ Add files", `saga_usecases::media::add_files`); each one transaction.
    fn list_request(&mut self, event: &ListEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(event, ListEvent::AddFiles) && self.only_at_host(cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        match event {
            ListEvent::Delete(ObjKey::Event, handle) => self.delete_event(handle, window, cx),
            ListEvent::Delete(key, handle) => {
                let key = *key;
                let handle = handle.clone();
                match saga_usecases::delete::delete_question(&tree.db, key, &handle) {
                    None => {}
                    Some(saga_usecases::delete::DeleteQuestion::Refused { title, text }) => {
                        drop(window.prompt(
                            PromptLevel::Critical,
                            &title,
                            Some(&text),
                            &[tr("Close").as_str()],
                            cx,
                        ));
                    }
                    Some(saga_usecases::delete::DeleteQuestion::Ask {
                        title,
                        text,
                        button,
                    }) => {
                        let answer = window.prompt(
                            PromptLevel::Warning,
                            &title,
                            Some(&text),
                            &[button.as_str(), tr("Cancel").as_str()],
                            cx,
                        );
                        cx.spawn_in(window, async move |this, cx| {
                            if answer.await == Ok(0) {
                                let _ = this.update_in(cx, |this, window, cx| {
                                    if let Some(tree) = &mut this.tree {
                                        let result = saga_usecases::delete::delete_object(
                                            &mut tree.db,
                                            key,
                                            &handle,
                                        );
                                        this.saved(result, window, cx);
                                    }
                                });
                            }
                        })
                        .detach();
                    }
                }
            }
            ListEvent::AddFiles => {
                let paths = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: true,
                    prompt: Some(SharedString::from(tr("Add"))),
                });
                cx.spawn_in(window, async move |this, cx| {
                    if let Ok(Ok(Some(paths))) = paths.await {
                        let _ = this.update_in(cx, |this, window, cx| {
                            if let Some(tree) = &mut this.tree {
                                let result = saga_usecases::media::add_files(&mut tree.db, &paths);
                                this.saved(result, window, cx);
                            }
                        });
                    }
                })
                .detach();
            }
            _ => {}
        }
    }

    /// Open an object from a list: its editor when the tree can be written, else its view.
    pub fn open_object(
        &mut self,
        key: ObjKey,
        handle: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let writable = !tree.readonly;
        let db = &tree.db;
        let record = match key {
            ObjKey::Person => return self.open_result(Kind::Person, handle, window, cx),
            // `FamilyView.edit`: the family editor (D17), when the tree can be written.
            ObjKey::Family if writable => {
                return self.edit_family(Some(handle.to_owned()), window, cx);
            }
            ObjKey::Family => return self.open_result(Kind::Family, handle, window, cx),
            ObjKey::Event => return self.open_result(Kind::Event, handle, window, cx),
            ObjKey::Place => db.get_place_from_handle(handle).ok().map(Record::Place),
            ObjKey::Source => db.get_source_from_handle(handle).ok().map(Record::Source),
            ObjKey::Citation => db
                .get_citation_from_handle(handle)
                .ok()
                .map(Record::Citation),
            ObjKey::Repository => db
                .get_repository_from_handle(handle)
                .ok()
                .map(Record::Repository),
            ObjKey::Note => db.get_note_from_handle(handle).ok().map(Record::Note),
            ObjKey::Media => {
                if let Some(media) = db.get_media_from_handle(handle).ok().filter(|_| writable) {
                    self.open_media(media, Return::None, window, cx);
                }
                return;
            }
            ObjKey::Tag => None,
        };
        if let Some(record) = record.filter(|_| writable) {
            self.open_record(record, Return::None, window, cx);
        }
    }

    /// Add an object of a list's kind, in its editor.
    pub fn new_object(&mut self, key: ObjKey, window: &mut Window, cx: &mut Context<Self>) {
        if self.tree.as_ref().is_none_or(|t| t.readonly) {
            return;
        }
        let record = match key {
            ObjKey::Person => return self.edit_person(None, window, cx),
            ObjKey::Family => return self.edit_family(None, window, cx),
            ObjKey::Place => Record::Place(saga_model::place::Place::new()),
            ObjKey::Source => Record::Source(saga_model::src::Source::new()),
            ObjKey::Citation => Record::Citation(saga_model::citation::Citation::new()),
            ObjKey::Repository => Record::Repository(saga_model::repo::Repository::new()),
            ObjKey::Note => Record::Note(saga_model::note::Note::new("")),
            ObjKey::Media => {
                if self.only_at_host(cx) {
                    return;
                }
                return self.open_media(saga_model::media::Media::new(), Return::None, window, cx);
            }
            // An event without a person or family comes with batch 10.
            ObjKey::Event | ObjKey::Tag => return,
        };
        self.open_record(record, Return::None, window, cx);
    }

    /// The editors of a citation, shown or kept as drafts, take the media the tree has now: without it, saving them would take a new image away. That is not a change of theirs.
    pub fn refresh_citation_editors(&mut self, citation: &str, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let editors: Vec<OpenEditor> = self
            .editors
            .iter()
            .map(|(_, editor, _)| editor)
            .chain(self.drafts.values())
            .cloned()
            .collect();
        for editor in editors {
            let OpenEditor::Record(record) = &editor else {
                continue;
            };
            if record.read(cx).citation().map(String::as_str) != Some(citation) {
                continue;
            }
            let changed = self.data_has_changed(&editor, cx);
            record.update(cx, |e, cx| e.image_kept(&tree.db, cx));
            if !changed {
                self.opened.insert(editor.id(), editor.state(cx));
            }
        }
    }

    /// "Download the record's image": fetch it on a background thread, then keep it as a media object of the citation (`crate::record_image`).
    pub fn download_record_image(
        &mut self,
        citation: Handle,
        link: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.only_at_host(cx) {
            return;
        }
        if self.tree.as_ref().is_none_or(|t| t.readonly) {
            return;
        }
        let Some(request) = saga_calc::tool::recordimage::image_request(&link) else {
            return;
        };
        let task = cx
            .background_executor()
            .spawn(async move { saga_net::recordimage::fetch(&request) });
        cx.spawn_in(window, async move |this, cx| {
            let fetched = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.keep_record_image(&citation, &link, fetched, window, cx)
            });
        })
        .detach();
    }

    /// The batch of record images running, or the last one.
    pub fn image_batch(&self) -> Option<&ImageBatch> {
        self.image_batch.as_ref()
    }

    /// Show the batch of images, or nothing, in the sources screen.
    fn show_image_batch(&self, cx: &mut Context<Self>) {
        let line = self.image_batch.as_ref().map(ImageBatch::line);
        if let Some(view) = self.lists.get(&Section::Sources) {
            view.update(cx, |view, cx| {
                view.batch = line;
                cx.notify();
            });
        }
    }

    /// Whether the batch `id` goes on: its tree is still open and nobody stopped it.
    fn image_batch_goes_on(&self, id: usize) -> bool {
        self.image_batch
            .as_ref()
            .is_some_and(|b| b.id == id && !b.stopping)
    }

    /// Change the batch `id`, if it is still there, and show it.
    fn update_image_batch(
        &mut self,
        id: usize,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut ImageBatch),
    ) {
        if let Some(batch) = self.image_batch.as_mut().filter(|b| b.id == id) {
            change(batch);
            self.show_image_batch(cx);
        }
    }

    /// "Download the images": those of the citations ticked in the sources screen, one at a time, at the pace of `saga_calc::tool::recordimagebatch`. An image already on the disk is attached without a download.
    pub fn download_images(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.only_at_host(cx) {
            return;
        }
        if self.image_batch.as_ref().is_some_and(ImageBatch::running) {
            return;
        }
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        let Some(view) = self.lists.get(&Section::Sources) else {
            return;
        };
        let selection = image_batch::selection(&tree.db, &view.read(cx).checked_objects());
        if selection.wanted.is_empty() {
            return;
        }
        self.image_batches += 1;
        let id = self.image_batches;
        let wanted = selection.wanted.clone();
        self.image_batch = Some(ImageBatch::new(id, selection));
        self.show_image_batch(cx);
        let (requests, pace) = (self.image_requests.clone(), self.image_pace.clone());
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            let sites = wanted.iter().filter_map(|w| batch_site(&w.link));
            let mut batch = Batch::new(sites, pace.clone(), executor.now());
            // The manifests read: the records of one register ask for it once.
            let mut manifests: HashMap<String, Vec<u8>> = HashMap::new();
            while this
                .read_with(cx, |ws, _| ws.image_batch_goes_on(id))
                .unwrap_or(false)
            {
                let item = match batch.next(executor.now()) {
                    Step::Done => break,
                    Step::Wait(wait, why) => {
                        let _ = this.update(cx, |ws, cx| {
                            ws.update_image_batch(id, cx, |b| b.wait = Some((wait, why)))
                        });
                        executor.timer(wait.min(Duration::from_millis(500))).await;
                        continue;
                    }
                    Step::Fetch(item) => item,
                };
                let _ = this.update(cx, |ws, cx| {
                    ws.update_image_batch(id, cx, |b| b.wait = None)
                });
                let Wanted { citation, link } = &wanted[item];
                // The image's address, from the link or from its register's manifest.
                let mut asked = false;
                let address = match image_request(link) {
                    None => Err(ImageError::NoImage),
                    Some(ImageRequest::Direct(address)) => Ok(address),
                    Some(ImageRequest::Manifest(request)) => {
                        let url = request.manifest.clone();
                        let manifest = match manifests.get(&url) {
                            Some(manifest) => Ok(manifest),
                            None => {
                                asked = true;
                                let fetch = requests.manifest.clone();
                                let address = url.clone();
                                executor
                                    .spawn(async move { fetch(&address) })
                                    .await
                                    .map(|manifest| &*manifests.entry(url).or_insert(manifest))
                            }
                        };
                        manifest.and_then(|manifest| read_manifest(manifest, &request))
                    }
                };
                let on_disk = address.as_ref().is_ok_and(|address| {
                    this.read_with(cx, |ws, _| ws.record_image_exists(link, &address.file_name))
                        .unwrap_or(false)
                });
                let fetched = match address {
                    Ok(address) if on_disk => Ok((address.file_name, None)),
                    Ok(_) if asked => {
                        // The manifest and the image are two requests to the same site: the other sites come first.
                        batch.done(Outcome::Located, executor.now());
                        continue;
                    }
                    Ok(address) => {
                        let fetch = requests.image.clone();
                        executor
                            .spawn(async move { fetch(&address) })
                            .await
                            .map(|image| (image.file_name, Some(image.bytes)))
                    }
                    Err(error) => Err(error),
                };
                let kept = this.update(cx, |ws, cx| {
                    ws.keep_batch_image(id, citation, link, fetched, asked, cx)
                });
                let Ok((outcome, report)) = kept else {
                    return;
                };
                if batch.done(outcome, executor.now()) {
                    let _ =
                        this.update(cx, |ws, cx| ws.report_batch_image(id, citation, report, cx));
                }
            }
            let _ = this.update(cx, |ws, cx| {
                ws.update_image_batch(id, cx, |b| {
                    let left = batch.left().iter().map(|&(_, why)| Report::Left(why));
                    b.reports.extend(left);
                    b.ended = true;
                    b.stopping = false;
                })
            });
        })
        .detach();
    }

    /// Whether the image of this name, of the record of `link`, is on the disk.
    fn record_image_exists(&self, link: &str, file_name: &str) -> bool {
        self.tree.as_ref().is_some_and(|tree| {
            saga_usecases::record_image::image_path(&MediaPaths::of(&tree.db), link, file_name)
                .is_file()
        })
    }

    /// Keep an image of the batch `id`, given by its name and its bytes (`None` when it is on the disk; `asked` when its manifest was asked for to know it): what the batch does next, and what its summary says.
    fn keep_batch_image(
        &mut self,
        id: usize,
        citation: &str,
        link: &str,
        fetched: Result<(String, Option<Vec<u8>>), ImageError>,
        asked: bool,
        cx: &mut Context<Self>,
    ) -> (Outcome, Report) {
        let (name, bytes) = match fetched {
            Ok(image) => image,
            Err(error) => {
                log::warn!("record image of {link}: {error:?}");
                let outcome = match error {
                    ImageError::Refused(_) => Outcome::Refused,
                    ImageError::SlowDown(after) => {
                        Outcome::SlowDown(after.map(Duration::from_secs))
                    }
                    _ => Outcome::Failed,
                };
                return (
                    outcome,
                    Report::Failed(crate::record_image::error_text(&error)),
                );
            }
        };
        let (outcome, report) = match bytes {
            Some(_) => (Outcome::Downloaded, Report::Added),
            None => (Outcome::Present { asked }, Report::OnDisk),
        };
        // The tree was closed, or another opened, while the image came.
        let same = self.image_batch.as_ref().is_some_and(|b| b.id == id);
        let Some(tree) = self.tree.as_mut().filter(|_| same) else {
            return (outcome, report);
        };
        let kept = saga_usecases::record_image::keep(
            &mut tree.db,
            citation,
            link,
            &name,
            bytes.as_deref(),
        );
        match kept {
            Ok(Kept::Added(message)) => {
                self.changed(Some(message), cx);
                self.refresh_citation_editors(citation, cx);
                (outcome, report)
            }
            Ok(Kept::Already) => (outcome, report),
            Ok(Kept::Gone) => (
                outcome,
                Report::Failed(tr("The citation is not in the tree any more.")),
            ),
            Err(edit::SaveError::Dialog { text, .. }) => (Outcome::Failed, Report::Failed(text)),
            Err(edit::SaveError::Db(error)) => (Outcome::Failed, Report::Failed(error.to_string())),
        }
    }

    /// Add what came of a citation to the batch `id`.
    fn report_batch_image(
        &mut self,
        id: usize,
        citation: &str,
        report: Report,
        cx: &mut Context<Self>,
    ) {
        let label = match (&report, &self.tree) {
            (Report::Failed(_), Some(tree)) => image_batch::label(&tree.db, citation),
            _ => String::new(),
        };
        self.update_image_batch(id, cx, |batch| {
            if let Report::Failed(reason) = &report {
                batch.problems.push(Problem {
                    object: citation.to_owned(),
                    label,
                    reason: reason.clone(),
                });
            }
            batch.reports.push(report);
        });
    }

    /// Keep the image fetched for a citation, or tell why there is none.
    pub fn keep_record_image(
        &mut self,
        citation: &str,
        link: &str,
        fetched: Result<
            saga_calc::tool::recordimage::RecordImage,
            saga_calc::tool::recordimage::ImageError,
        >,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        let result = match fetched {
            Ok(image) => saga_usecases::record_image::attach(&mut tree.db, citation, link, &image),
            Err(error) => {
                log::warn!("record image of {link}: {error:?}");
                Err(crate::record_image::error_dialog(&error))
            }
        };
        let kept = self.saved(result, window, cx);
        self.refresh_citation_editors(citation, cx);
        if !kept {
            // The detail stays: its button comes back.
            if let Some(view) = self.lists.get(&self.section) {
                view.update(cx, |view, cx| {
                    view.downloading = false;
                    cx.notify();
                });
            }
        }
    }

    /// Add an object in another one, in its editor: a citation in its source (`CitationTreeView.share`), a source with a reference to its repository (a Saga addition, the sources' hierarchy).
    pub fn new_object_in(
        &mut self,
        key: ObjKey,
        parent: &(ObjKey, Handle),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.as_ref().is_none_or(|t| t.readonly) {
            return;
        }
        let record = match (key, parent.0) {
            (ObjKey::Citation, ObjKey::Source) => {
                let mut citation = saga_model::citation::Citation::new();
                citation.source_handle = Some(parent.1.clone());
                Record::Citation(citation)
            }
            (ObjKey::Source, ObjKey::Repository) => {
                let mut source = saga_model::src::Source::new();
                let mut reporef = saga_model::reporef::RepoRef::new();
                reporef.r#ref = Some(parent.1.clone());
                source.reporef_list.push(reporef);
                Record::Source(source)
            }
            _ => return self.new_object(key, window, cx),
        };
        self.open_record(record, Return::None, window, cx);
    }

    /// Show the find duplicates screen (D10), from the Tools section. The screen keeps its pairs while the tree stays open.
    pub fn open_duplicates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let path = tree.path.clone();
        if self.merges.dupes.as_ref().is_none_or(|(p, _)| *p != path) {
            let view = cx.new(|_| DupesView::new());
            cx.subscribe_in(&view, window, |this, _, event: &DupesEvent, window, cx| {
                this.dupes_event(event, window, cx);
            })
            .detach();
            self.merges.dupes = Some((path, view));
        }
        self.put_page_aside(cx);
        self.section = Section::Tools;
        self.merges.dupes_shown = true;
        cx.notify();
    }

    /// The find duplicates screen, once opened.
    pub fn duplicates(&self) -> Option<&Entity<DupesView>> {
        self.merges.dupes.as_ref().map(|(_, view)| view)
    }

    /// Whether the find duplicates screen is the one shown.
    pub fn duplicates_shown(&self) -> bool {
        self.merges.dupes_shown && self.merges.dupes.is_some()
    }

    /// The merge dialog open over the window.
    pub fn merge_dialog(&self) -> Option<&Entity<MergeView>> {
        self.merges.dialog.as_ref()
    }

    /// The "Merge with…" search open over the window.
    pub fn merge_picker(&self) -> Option<&Entity<MergePicker>> {
        self.merges.picker.as_ref()
    }

    fn dupes_event(&mut self, event: &DupesEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            DupesEvent::Run {
                threshold,
                use_soundex,
            } => self.find_duplicates(*threshold, *use_soundex, window, cx),
            DupesEvent::Compare(index) => self.open_pair(*index, window, cx),
            DupesEvent::Back => {
                self.merges.dupes_shown = false;
                cx.notify();
            }
        }
    }

    /// `DuplicatePeopleTool.on_merge_ok_clicked`: the pairs of the tree, into D10.
    pub fn find_duplicates(
        &mut self,
        threshold: f64,
        use_soundex: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(tree), Some(view)) = (&self.tree, self.duplicates().cloned()) else {
            return;
        };
        let started = Instant::now();
        match merge::find_duplicates(&tree.db, threshold, use_soundex, &Default::default()) {
            Ok(pairs) => {
                let status = tr("Search done · {n} people compared in {s} s")
                    .replace("{n}", &tree.people.len().to_string())
                    .replace("{s}", &format!("{:.1}", started.elapsed().as_secs_f64()));
                view.update(cx, |view, cx| view.set_pairs(pairs, status, cx));
            }
            Err(error) => self.db_error(&error, window, cx),
        }
    }

    /// Open the merge of the pair at `index` of D10's list (D11).
    pub fn open_pair(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(tree), Some(view)) = (&self.tree, self.duplicates()) else {
            return;
        };
        let Some(pairs) = view.read(cx).pairs.clone() else {
            return;
        };
        let Some(pair) = pairs.get(index) else {
            return;
        };
        let Ok(model) = PersonMerge::new(&tree.db, &pair.first.handle, &pair.second.handle) else {
            return;
        };
        let pos = PairPos {
            index,
            total: pairs.len(),
            rating: pair.rating(),
        };
        self.show_merge(MergeModel::Person(Box::new(model)), Some(pos), window, cx);
    }

    /// Open the merge dialog on two people (D11).
    pub fn merge_people(
        &mut self,
        first: &str,
        second: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        if let Ok(model) = PersonMerge::new(&tree.db, first, second) {
            self.show_merge(MergeModel::Person(Box::new(model)), None, window, cx);
        }
    }

    /// Open the merge dialog on two families (D11 bis).
    pub fn merge_families(
        &mut self,
        first: &str,
        second: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        if let Ok(model) = FamilyMerge::new(&tree.db, first, second) {
            self.show_merge(MergeModel::Family(Box::new(model)), None, window, cx);
        }
    }

    fn show_merge(
        &mut self,
        model: MergeModel,
        pair: Option<PairPos>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.hold_merged(&model, window, cx) {
            return;
        }
        let view = cx.new(|_| MergeView::new(model, pair));
        cx.subscribe_in(&view, window, |this, _, event: &MergeEvent, window, cx| {
            this.merge_event(*event, window, cx);
        })
        .detach();
        self.merges.dialog = Some(view);
        cx.notify();
    }

    fn merge_event(&mut self, event: MergeEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            MergeEvent::Cancel => {
                self.merges.dialog = None;
                cx.notify();
            }
            MergeEvent::Pair(index) => self.open_pair(index, window, cx),
            MergeEvent::Merge => self.merge_now(window, cx),
        }
    }

    /// Merge as the dialog shows: one undoable transaction, then the person or family kept is shown.
    pub fn merge_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(tree), Some(dialog)) = (&mut self.tree, self.merges.dialog.clone()) else {
            return;
        };
        if tree.readonly {
            return;
        }
        let model = dialog.read(cx).model.clone();
        let result = match &model {
            MergeModel::Person(m) => m.execute(&mut tree.db),
            MergeModel::Family(m) => m.execute(&mut tree.db),
        };
        match result {
            Ok(merged) => {
                self.merges.dialog = None;
                match &model {
                    MergeModel::Person(m) => {
                        let gone = m.person(m.base.other()).handle.clone().unwrap_or_default();
                        if let Some(view) = self.duplicates() {
                            view.update(cx, |view, cx| view.remove_person(&gone, cx));
                        }
                        self.merges.dupes_shown = false;
                        self.section = Section::Person;
                        self.changed(Some(merged.message), cx);
                        self.select(&merged.kept, cx);
                    }
                    MergeModel::Family(_) => {
                        self.changed(Some(merged.message), cx);
                        self.show_family(&merged.kept, cx);
                    }
                }
                if let Some(warning) = merged.warning {
                    drop(window.prompt(
                        PromptLevel::Warning,
                        &warning.title,
                        Some(&warning.text),
                        &[tr("Close").as_str()],
                        cx,
                    ));
                }
            }
            Err(edit::SaveError::Dialog { title, text }) => {
                dialog.update(cx, |view, cx| view.set_error(title, text, cx));
            }
            Err(edit::SaveError::Db(error)) => self.db_error(&error, window, cx),
        }
    }

    /// "Merge with…" from the person sheet or the family view: the search for the other person or family.
    pub fn merge_with(
        &mut self,
        kind: PickerKind,
        from: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        let choices = match kind {
            PickerKind::Person => merge::people_choices(&tree.db, from),
            PickerKind::Family => merge::family_choices(&tree.db, from),
        };
        let from = from.to_owned();
        let picker = cx.new(|cx| MergePicker::new(kind, from, choices, window, cx));
        cx.subscribe_in(
            &picker,
            window,
            |this, picker, event: &PickerEvent, window, cx| {
                let (kind, from) = {
                    let picker = picker.read(cx);
                    (picker.kind, picker.from.clone())
                };
                this.merges.picker = None;
                if let PickerEvent::Chosen(other) = event {
                    match kind {
                        PickerKind::Person => this.merge_people(&from, other, window, cx),
                        PickerKind::Family => this.merge_families(&from, other, window, cx),
                    }
                }
                cx.notify();
            },
        )
        .detach();
        let query = picker.read(cx).query.clone();
        query.update(cx, |state, cx| state.focus(window, cx));
        self.merges.picker = Some(picker);
        cx.notify();
    }

    /// The generations the Tree view shows.
    pub fn generations(&self) -> usize {
        self.generations
    }

    /// The Reports section.
    pub fn reports_view(&self) -> &Entity<ReportsView> {
        &self.reports
    }

    /// The Tools section (D23 to D27).
    pub fn tools_view(&self) -> &Entity<ToolsView> {
        &self.tools
    }

    /// What the Tools section asks: a run, one step at a time on the window's thread (`DbGeneric` is not `Send`) with a pause before each step so that its progress draws; an object to open; a person to show in the tree; the duplicates screen.
    fn tools_event(&mut self, event: &ToolsEvent, window: &mut Window, cx: &mut Context<Self>) {
        let saga_id = |this: &Self, key: ObjKey, id: &str| {
            let db = &this.tree.as_ref()?.db;
            match key {
                ObjKey::Family => {
                    db.get_from_saga_id::<saga_model::family::Family>(id)
                        .ok()??
                        .handle
                }
                _ => {
                    db.get_from_saga_id::<saga_model::person::Person>(id)
                        .ok()??
                        .handle
                }
            }
        };
        match event {
            ToolsEvent::Run(steps) => {
                // They work on the whole tree or on its files.
                let at_host = steps.iter().any(|step| {
                    matches!(
                        step,
                        ToolRequest::Backup
                            | ToolRequest::Repair
                            | ToolRequest::Rebuild
                            | ToolRequest::GeneanetAdd(_)
                            | ToolRequest::CompareAdd
                    )
                });
                if at_host && self.only_at_host(cx) {
                    return;
                }
                let steps = steps.clone();
                cx.spawn_in(window, async move |this, cx| {
                    for step in steps {
                        let started = this.update(cx, |this, cx| {
                            this.tools
                                .update(cx, |view, cx| view.step_started(&step, cx))
                        });
                        if started.is_err() {
                            return;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(30))
                            .await;
                        if !matches!(
                            this.update(cx, |this, cx| this.run_tool_step(step, cx)),
                            Ok(true)
                        ) {
                            break;
                        }
                    }
                    let _ = this.update(cx, |this, cx| {
                        this.tools.update(cx, |view, cx| view.finished(cx))
                    });
                })
                .detach();
            }
            ToolsEvent::Open(key, handle) => self.open_object(*key, handle, window, cx),
            ToolsEvent::ViewCitation(handle) => self.view_citation(handle, window, cx),
            ToolsEvent::OpenBackup(path) => self.open_path(path.clone(), false, window, cx),
            ToolsEvent::OpenFamily(id) => {
                if let Some(handle) = saga_id(self, ObjKey::Family, id) {
                    self.open_object(ObjKey::Family, &handle, window, cx);
                }
            }
            ToolsEvent::ShowInTree(id) => {
                if let Some(handle) = saga_id(self, ObjKey::Person, id) {
                    self.select(&handle, cx);
                    self.set_section(Section::Tree, cx);
                }
            }
            ToolsEvent::FindDuplicates => self.open_duplicates(window, cx),
            ToolsEvent::ShowPlaces => self.set_section(Section::Places, cx),
        }
    }

    /// "Relationship with…" from the person sheet: the Relationship Calculator about this person, in place of the sheet.
    pub fn open_relationship(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .tree
            .as_ref()
            .and_then(|tree| tree.db.get_person_from_handle(person).ok())
            .map(|p| {
                saga_calc::display_name::displayer()
                    .display(&p)
                    .unwrap_or_default()
            })
        else {
            return;
        };
        let workspace = cx.entity().downgrade();
        let person = person.to_owned();
        let view = cx.new(|cx| RelationshipView::new(workspace, person, name, window, cx));
        cx.subscribe(&view, |this, _, event: &RelationshipEvent, cx| {
            this.relationship = None;
            if let RelationshipEvent::Show(handle) = event {
                this.select(handle, cx);
            }
            cx.notify();
        })
        .detach();
        let filter = view.read(cx).filter.clone();
        filter.update(cx, |state, cx| state.focus(window, cx));
        self.relationship = Some(view);
        cx.notify();
    }

    /// The "Relationship with…" screen, when open.
    pub fn relationship_view(&self) -> Option<&Entity<RelationshipView>> {
        self.relationship.as_ref()
    }

    /// Run one step of a tool on the open tree, at once (the tests run tools so): whether the next step may run.
    pub fn run_tool_step(&mut self, step: ToolRequest, cx: &mut Context<Self>) -> bool {
        let Some(tree) = &mut self.tree else {
            return false;
        };
        let outcome = crate::tools_view::run(&self.tools, tree, step, cx);
        if let Some(message) = outcome.changed {
            self.changed(Some(message), cx);
        }
        outcome.go_on
    }

    /// The family view's family.
    pub fn family(&self) -> Option<&FamilySheet> {
        self.family.as_ref()
    }

    /// The tree view.
    pub fn tree_view(&self) -> &Entity<TreeView> {
        &self.tree_view
    }

    /// Show a family in the family view.
    pub fn show_family(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.put_page_aside(cx);
        self.family_handle = Some(handle.to_owned());
        self.section = Section::Family;
        self.refresh_section(cx);
    }

    /// Build the view of the section shown, for the active person.
    pub(crate) fn refresh_section(&mut self, cx: &mut Context<Self>) {
        if self.section == Section::Exchange {
            self.refresh_exchange(cx);
        }
        let Some(tree) = &self.tree else {
            self.family = None;
            for view in self.lists.values() {
                view.update(cx, |view, cx| view.clear(cx));
            }
            self.tree_view.update(cx, |view, cx| {
                view.set_pedigree(None, cx);
                view.set_preview(None, cx);
            });
            cx.notify();
            return;
        };
        let started = Instant::now();
        match self.section {
            Section::Family => {
                if self.family_handle.is_none() {
                    self.family_handle = self
                        .selected
                        .as_ref()
                        .and_then(|h| tree.db.get_person_from_handle(h).ok())
                        .and_then(|p| family_of(&p));
                }
                self.family = self
                    .family_handle
                    .as_ref()
                    .and_then(|h| FamilySheet::build(&tree.db, h));
                log::debug!("family view built in {} ms", started.elapsed().as_millis());
            }
            Section::Tree => {
                let pedigree = self
                    .selected
                    .as_ref()
                    .and_then(|h| Pedigree::build(&tree.db, h, self.generations));
                log::debug!(
                    "tree of {} generations built in {} ms",
                    self.generations,
                    started.elapsed().as_millis()
                );
                self.tree_view
                    .update(cx, |view, cx| view.set_pedigree(pedigree, cx));
            }
            section if section.is_list() => {
                if let Some(view) = self.lists.get(&section) {
                    let writable = !tree.readonly;
                    view.update(cx, |view, cx| view.load(&tree.db, writable, cx));
                }
                self.refresh_alike_places(cx);
            }
            _ => {}
        }
        self.make_thumbnails(cx);
        cx.notify();
    }

    /// The thumbnail cache in use.
    pub fn thumbnails(&self) -> &Thumbnails {
        &self.thumbs
    }

    /// Use another thumbnail cache; for the tests.
    pub fn set_thumbnail_dir(&mut self, dir: PathBuf) {
        self.thumbs = Thumbnails::new(dir);
    }

    /// Make the missing thumbnails of the sheet's and the family's media on a background thread, then draw them.
    fn make_thumbnails(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let mut lines: Vec<sheet::MediaLine> = Vec::new();
        lines.extend(self.sheet.iter().flat_map(|s| s.all_media()));
        lines.extend(self.family.iter().flat_map(|f| f.media.iter().cloned()));
        // The pictures of the tree's boxes, with "Show images".
        if self.section == Section::Tree {
            let view = self.tree_view.read(cx);
            if view.settings().show_images
                && let Some(pedigree) = view.pedigree()
            {
                lines.extend(
                    pedigree
                        .boxes
                        .iter()
                        .flatten()
                        .filter_map(|b| b.photo.clone()),
                );
            }
        }
        let paths = MediaPaths::of(&tree.db);
        let thumbs = self.thumbs.clone();
        // The sheet's pictures again, at the size it draws them.
        let mut large: Vec<_> = self.sheet.iter().flat_map(|s| s.all_media()).collect();
        for (lines, size) in [
            (&mut lines, crate::thumbnails::SIZE_NORMAL),
            (&mut large, crate::thumbnails::SIZE_SHEET),
        ] {
            lines.retain(|line| {
                document::thumb_of_size(&paths, &thumbs, line, size).is_none()
                    && crate::document::is_image(line)
            });
        }
        self.want_media(large.iter().chain(&lines).map(|line| line.path.as_str()));
        if lines.is_empty() && large.is_empty() {
            return;
        }
        self.thumb_generation += 1;
        let generation = self.thumb_generation;
        let task = cx.background_executor().spawn(async move {
            document::make_thumbs(&paths, &thumbs, &lines, crate::thumbnails::SIZE_NORMAL)
                + document::make_thumbs(&paths, &thumbs, &large, crate::thumbnails::SIZE_SHEET)
        });
        cx.spawn(async move |this, cx| {
            let made = task.await;
            if made > 0 {
                let _ = this.update(cx, |this, cx| {
                    if this.thumb_generation == generation {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Media files of the tree visited have come: draw them where they are shown, and read the `lists` again.
    pub(crate) fn media_came(&mut self, came: &[String], lists: bool, cx: &mut Context<Self>) {
        let shown = self.document.as_ref().and_then(|view| {
            let view = view.read(cx);
            came.contains(&view.document.path).then_some(view.index)
        });
        if let Some(index) = shown {
            self.show_document(index, cx);
        }
        if let Some(OpenEditor::Media(editor)) = self.editor().cloned() {
            editor.update(cx, |editor, cx| editor.show_pages(cx));
        }
        if lists {
            for view in self.lists.values() {
                view.update(cx, |view, _| view.invalidate());
            }
            self.refresh_section(cx);
        } else if !came.is_empty() {
            self.make_thumbnails(cx);
        }
    }

    /// The document view, when it is open.
    pub fn document(&self) -> Option<&Entity<DocumentView>> {
        self.document.as_ref()
    }

    /// Open the document view (D5) on the media at `index` of `lines`, the media of a person (`person`) or a family.
    pub fn open_document(
        &mut self,
        lines: Vec<sheet::MediaLine>,
        index: usize,
        person: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let paths = MediaPaths::of(&tree.db);
        let first = lines.get(index).into_iter();
        self.want_media(first.chain(&lines).map(|line| line.path.as_str()));
        let Some(document) = lines
            .get(index)
            .and_then(|line| Document::build(&tree.db, &paths, &line.handle))
        else {
            return;
        };
        let thumbs: Vec<_> = lines
            .iter()
            .map(|line| document::thumb(&paths, &self.thumbs, line))
            .collect();
        let context = person.and_then(|h| {
            let p = tree.db.get_person_from_handle(&h).ok()?;
            Some((h, sheet::card(&tree.db, &p).name))
        });
        let writable = !tree.readonly;
        let view =
            cx.new(|cx| DocumentView::new(document, lines, index, thumbs, context, writable, cx));
        let known = transcription::known(&tree.db, &view.read(cx).document.handle);
        view.update(cx, |view, _| view.known = known);
        cx.subscribe_in(
            &view,
            window,
            |this, _, event: &DocumentEvent, window, cx| this.document_event(event, window, cx),
        )
        .detach();
        cx.subscribe_in(
            &view,
            window,
            |this, _, event: &ReadingEvent, window, cx| this.reading_event(event, window, cx),
        )
        .detach();
        let focus = gpui::Focusable::focus_handle(view.read(cx), cx);
        window.focus(&focus, cx);
        self.document = Some(view);
        cx.notify();
    }

    /// What a citation cites: the images of its record in the viewer, on its own; without an image, its first web address in the browser; without either, its editor.
    fn view_citation(&mut self, handle: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let Ok(citation) = tree.db.get_citation_from_handle(handle) else {
            return;
        };
        let (pages, at) = crate::record_image::pages(&tree.db, &citation);
        let lines: Vec<_> = pages
            .into_iter()
            .filter_map(|(_, media)| {
                let mut media_ref = saga_model::mediaref::MediaRef::new();
                media_ref.r#ref = Some(media);
                document::media_line(&tree.db, &media_ref)
            })
            .collect();
        if !lines.is_empty() {
            return self.open_document(lines, at, None, window, cx);
        }
        let links = saga_calc::tool::duplicaterecords::addresses(&tree.db, &citation);
        match links.first() {
            Some(link) => cx.open_url(link),
            None => self.open_object(ObjKey::Citation, handle, window, cx),
        }
    }

    /// Close the document view.
    pub fn close_document(&mut self, cx: &mut Context<Self>) {
        self.document = None;
        cx.notify();
    }

    fn document_event(
        &mut self,
        event: &DocumentEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            DocumentEvent::Close => self.close_document(cx),
            DocumentEvent::Show(index) => self.show_document(*index, cx),
            DocumentEvent::OpenPerson(handle) => {
                self.close_document(cx);
                self.section = Section::Person;
                self.select(handle, cx);
            }
            DocumentEvent::Open(key, handle) => {
                // An editor opens over the document; a sheet takes its place.
                if *key == ObjKey::Person || self.tree.as_ref().is_some_and(|t| t.readonly) {
                    self.close_document(cx);
                }
                self.open_object(*key, handle, window, cx);
            }
            DocumentEvent::SaveRegion {
                person,
                ref_index,
                rect,
            } => {
                let Some(tree) = &mut self.tree else {
                    return;
                };
                if tree.readonly {
                    return;
                }
                let media = match &self.document {
                    Some(view) => view.read(cx).document.handle.clone(),
                    None => return,
                };
                let result = saga_usecases::media::save_region(
                    &mut tree.db,
                    person,
                    &media,
                    *ref_index,
                    Some(*rect),
                );
                self.saved(result, window, cx);
            }
            DocumentEvent::EditNote(handle) => {
                let Some(tree) = &self.tree else {
                    return;
                };
                if let Ok(note) = tree.db.get_note_from_handle(handle) {
                    self.open_record(Record::Note(note), Return::None, window, cx);
                }
            }
        }
    }

    /// Open the document view on a media object, to read its handwriting: from a citation's panel.
    pub fn read_image(&mut self, media: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let mut media_ref = saga_model::mediaref::MediaRef::new();
        media_ref.r#ref = Some(media.to_owned());
        let Some(line) = document::media_line(&tree.db, &media_ref) else {
            return;
        };
        self.open_document(vec![line], 0, None, window, cx);
        if let Some(view) = self.document.clone() {
            view.update(cx, |view, cx| view.open_reading(window, cx));
        }
    }

    /// Open the image viewer on a media object of a list: the same view as from a sheet or a citation, which "Close" leaves.
    pub fn view_media(&mut self, media: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let mut media_ref = saga_model::mediaref::MediaRef::new();
        media_ref.r#ref = Some(media.to_owned());
        let Some(line) = document::media_line(&tree.db, &media_ref) else {
            return;
        };
        self.open_document(vec![line], 0, None, window, cx);
        if let Some(view) = self.document.clone() {
            view.update(cx, |view, cx| {
                view.back_label = tr("Close");
                cx.notify();
            });
        }
    }

    /// What the reading of the handwriting asks: keep the text as the transcription, or open the Preferences to install the model.
    fn reading_event(&mut self, event: &ReadingEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ReadingEvent::Keep(texts) => {
                let (Some(tree), Some(view)) = (&mut self.tree, &self.document) else {
                    return;
                };
                if tree.readonly {
                    return;
                }
                let media = view.read(cx).document.handle.clone();
                let result = transcription::keep(&mut tree.db, &media, &texts.concat());
                self.saved(result, window, cx);
            }
            ReadingEvent::Preferences => {
                self.close_document(cx);
                self.open_preferences(window, cx);
                if let Some(preferences) = &self.preferences {
                    preferences.update(cx, |p, cx| {
                        p.set_panel(crate::preferences::Panel::Reading, cx)
                    });
                }
            }
            // The document view's own.
            ReadingEvent::Frame(_) | ReadingEvent::Close => {}
        }
    }

    /// Show the document at `index` of the view's strip, read again from the tree.
    fn show_document(&mut self, index: usize, cx: &mut Context<Self>) {
        let (Some(tree), Some(view)) = (&self.tree, &self.document) else {
            return;
        };
        let paths = MediaPaths::of(&tree.db);
        let Some(line) = view.read(cx).strip.get(index).cloned() else {
            return;
        };
        self.want_media(std::iter::once(line.path.as_str()));
        let handle = line.handle;
        match Document::build(&tree.db, &paths, &handle) {
            Some(document) => {
                let known = transcription::known(&tree.db, &handle);
                view.update(cx, |v, cx| {
                    v.known = known;
                    v.set_document(document, index, cx);
                });
            }
            None => self.document = None,
        }
        cx.notify();
    }

    /// What a click on the media at an index of the sheet or the family does: open the document view on what `viewer` gives, the media it goes through and the place of the one clicked.
    fn media_open<'a>(
        viewer: impl Fn(usize) -> (Vec<sheet::MediaLine>, usize) + 'a,
        person: Option<Handle>,
        cx: &Context<Self>,
    ) -> Box<dyn Fn(usize) -> Navigate + 'a> {
        let entity = cx.entity().downgrade();
        Box::new(move |index: usize| -> Navigate {
            let (lines, index) = viewer(index);
            let person = person.clone();
            let entity = entity.clone();
            Box::new(move |_, window, cx| {
                let _ = entity.update(cx, |this, cx| {
                    this.open_document(lines.clone(), index, person.clone(), window, cx)
                });
            })
        })
    }

    /// What the tree view asks.
    fn tree_event(&mut self, event: &TreeEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            TreeEvent::Preview(handle) => {
                let preview = handle.as_ref().and_then(|h| {
                    self.tree
                        .as_ref()
                        .and_then(|tree| PersonSheet::build(&tree.db, h))
                });
                self.tree_view
                    .update(cx, |view, cx| view.set_preview(preview, cx));
            }
            TreeEvent::Activate(handle) => self.select(handle, cx),
            TreeEvent::Print(generations) => {
                // The ancestor chart or the fan chart of the tree's centre person, the active one, over the tree's generations, with the shape and the colours of the wheel.
                self.set_section(Section::Reports, cx);
                let generations = *generations as i64;
                let settings = self.tree_view.read(cx).settings();
                let reports = self.reports.clone();
                // After this update: the report reads the workspace's tree and active person.
                window.defer(cx, move |window, cx| {
                    reports.update(cx, |view, cx| {
                        if settings.wheel {
                            view.open("fan_chart", window, cx);
                            view.set_option(
                                "circle",
                                saga_calc::pyvalue::PyValue::Int(if settings.full_circle {
                                    saga_reports::drawreport::fanchart::FULL_CIRCLE
                                } else {
                                    saga_reports::drawreport::fanchart::HALF_CIRCLE
                                }),
                                cx,
                            );
                            // The report has no tints of men and women: its style with names in their colours is the nearest.
                            let theme = match settings.colors {
                                WheelColors::Lines => "lignees",
                                WheelColors::Generations => "degrade",
                                WheelColors::Genders => "epure",
                            };
                            view.set_option(
                                "theme",
                                saga_calc::pyvalue::PyValue::Str(theme.to_owned()),
                                cx,
                            );
                        } else {
                            view.open("ancestor_chart", window, cx);
                        }
                        view.set_option(
                            "maxgen",
                            saga_calc::pyvalue::PyValue::Int(generations),
                            cx,
                        );
                    })
                });
            }
            TreeEvent::SetHome(handle) => self.set_home_person(handle, cx),
            TreeEvent::OpenSheet(handle) => {
                self.section = Section::Person;
                self.select(handle, cx);
            }
            TreeEvent::Generations(generations) => {
                self.generations = *generations;
                // Gramps' "Tree size", kept in the view's file.
                let settings = crate::tree_settings::TreeSettings {
                    size: *generations,
                    ..self.tree_view.read(cx).settings()
                };
                settings.save();
                self.tree_view
                    .update(cx, |view, cx| view.use_settings(settings, cx));
                self.refresh_section(cx);
            }
            TreeEvent::Settings(settings) => {
                settings.save();
                self.make_thumbnails(cx);
            }
            TreeEvent::Edit(handle, edit) => match edit {
                TreeEdit::Person => self.edit_person(Some(handle.clone()), window, cx),
                TreeEdit::Father => self.add_parent(handle, Slot::Father, window, cx),
                TreeEdit::Mother => self.add_parent(handle, Slot::Mother, window, cx),
                TreeEdit::Sibling => self.add_sibling(handle, window, cx),
                TreeEdit::Spouse => {
                    self.add_spouse(handle, window, cx);
                }
                TreeEdit::Child => self.add_child(handle, window, cx),
            },
        }
    }

    /// The open tree.
    pub fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The rows the list shows, in order.
    pub fn visible_rows(&self) -> Vec<&session::ListRow> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        self.filtered.iter().map(|&i| &tree.people[i]).collect()
    }

    /// The selected person's handle.
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// The selected person's sheet.
    pub fn sheet(&self) -> Option<&PersonSheet> {
        self.sheet.as_ref()
    }

    /// The list's rows, group headers included.
    pub fn items(&self) -> &[ListItem] {
        &self.items
    }

    /// Show a person's sheet, from the list or a link: it joins the history, after the current position.
    pub fn select(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.put_page_aside(cx);
        if self.show(handle, cx) {
            self.history.truncate(self.history_pos + 1);
            if self.history.last().map(String::as_str) != Some(handle) {
                self.history.push(handle.to_owned());
            }
            self.history_pos = self.history.len() - 1;
        }
    }

    /// Show a person's sheet without touching the history; false when the tree has no such person.
    fn show(&mut self, handle: &str, cx: &mut Context<Self>) -> bool {
        let Some(tree) = &self.tree else {
            return false;
        };
        let started = Instant::now();
        let Some(sheet) = PersonSheet::build(&tree.db, handle) else {
            return false;
        };
        log::debug!(
            "sheet of {handle} built in {} ms",
            started.elapsed().as_millis()
        );
        let family = tree
            .db
            .get_person_from_handle(handle)
            .ok()
            .and_then(|p| family_of(&p));
        if self.selected.as_deref() != Some(handle) {
            self.name_form = None;
            self.association_form = None;
            self.relationship = None;
            self.web_search = None;
            self.sheet_scroll.set_offset(gpui::Point::default());
        }
        if self.selected.as_deref() != Some(handle) {
            self.history_open = None;
            self.history_error = None;
        }
        self.selected = Some(handle.to_owned());
        self.sheet = Some(sheet);
        self.family_handle = family;
        if let Some(ix) = self.items.iter().position(
            |item| matches!(item, ListItem::Person(i) if tree.people[*i].row.handle == handle),
        ) {
            self.list_scroll.scroll_to_item(ix, ScrollStrategy::Center);
        }
        self.refresh_history();
        self.refresh_section(cx);
        true
    }

    /// Read from the tables the history of the person shown, when the sheet shows history. No request is made.
    fn refresh_history(&mut self) {
        self.sheet_history = None;
        if !self.sheet_with_history {
            return;
        }
        let (Some(tree), Some(handle)) = (&self.tree, &self.selected) else {
            return;
        };
        let Ok(person) = tree.db.get_person_from_handle(handle) else {
            return;
        };
        match saga_calc::history::store::Store::open(&self.history_path) {
            Ok(store) => {
                self.sheet_history = Some(crate::history::build(&tree.db, &person, &store));
            }
            Err(error) => log::warn!("history tables: {error}"),
        }
    }

    /// The box "With history" of the sheet: show or hide the history, and remember it.
    pub fn set_sheet_with_history(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.sheet_with_history = shown;
        crate::preferences::set_sheet_with_history(shown);
        self.refresh_history();
        cx.notify();
    }

    /// The history of the sheet shown, when it shows history.
    pub fn sheet_history(&self) -> Option<&crate::history::SheetHistory> {
        self.sheet_history.as_ref()
    }

    /// Hide an event of history on every sheet.
    fn hide_history(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Ok(mut store) = saga_calc::history::store::Store::open(&self.history_path) {
            let _ = store.set_hidden(id, true);
        }
        self.history_open = None;
        self.refresh_history();
        cx.notify();
    }

    /// Ask Wikidata for the history of the places of the person shown, on a thread of its own: what is missing, or everything `again`.
    fn search_history(&mut self, again: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(history) = &self.sheet_history else {
            return;
        };
        if self.history_job.is_some() {
            return;
        }
        let areas = if again {
            history.areas.clone()
        } else {
            history.missing.clone()
        };
        if areas.is_empty() {
            return;
        }
        let job = crate::history::Job::default();
        self.history_job = Some(job.clone());
        self.history_error = None;
        let path = self.history_path.clone();
        let maker = self.history_source.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::history::search(&path, &maker, &areas, again, &job));
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = loop {
                match rx.try_recv() {
                    Ok(result) => break result,
                    Err(mpsc::TryRecvError::Empty) => {
                        let _ = this.update(cx, |_, cx| cx.notify());
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => break Err(String::new()),
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.history_job = None;
                this.history_error = match result {
                    Ok(outcome) => outcome.stopped.or_else(|| {
                        outcome
                            .failed
                            .first()
                            .map(|(name, error)| format!("{name}: {error}"))
                    }),
                    Err(error) => Some(error),
                };
                this.refresh_history();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Whether a search of history runs from the sheet.
    pub fn history_running(&self) -> bool {
        self.history_job.is_some()
    }

    /// Stop the search of history after the place it is at: what was found is kept.
    fn stop_history(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = &self.history_job {
            job.stop();
        }
        cx.notify();
    }

    /// Whether Go > Back and Go > Forward have somewhere to go.
    pub fn can_go(&self) -> (bool, bool) {
        (
            self.history_pos > 0,
            self.history_pos + 1 < self.history.len(),
        )
    }

    /// Go > Back.
    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        self.put_page_aside(cx);
        if self.history_pos > 0 {
            self.history_pos -= 1;
            let handle = self.history[self.history_pos].clone();
            self.show(&handle, cx);
        }
    }

    /// Go > Forward.
    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        self.put_page_aside(cx);
        if self.history_pos + 1 < self.history.len() {
            self.history_pos += 1;
            let handle = self.history[self.history_pos].clone();
            self.show(&handle, cx);
        }
    }

    /// Saga > Preferences… (D9): the window, over the workspace.
    pub fn open_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preferences.is_some() {
            return;
        }
        let info = self.preferences_tree();
        let sites = self.web_search_dir.clone();
        let view = cx.new(|cx| crate::preferences::Preferences::new(info, &sites, window, cx));
        cx.subscribe_in(&view, window, |this, _, event, window, cx| {
            this.preferences_event(event.clone(), window, cx)
        })
        .detach();
        self.preferences = Some(view);
        cx.notify();
    }

    /// The Preferences window, when open.
    pub fn preferences(&self) -> Option<&Entity<crate::preferences::Preferences>> {
        self.preferences.as_ref()
    }

    /// What the Family Tree panel shows of the open tree.
    fn preferences_tree(&self) -> Option<crate::preferences::TreeInfo> {
        let tree = self.tree.as_ref()?;
        let label = |handle: &str| {
            use saga_model::primaryobj::BasicPrimaryObject;
            let person = tree.db.get_person_from_handle(handle).ok()?;
            let card = crate::sheet::card(&tree.db, &person);
            Some(match person.get_saga_id() {
                Some(id) => format!("{} ({id})", card.name),
                None => card.name,
            })
        };
        Some(crate::preferences::TreeInfo {
            title: tree.title.clone(),
            path: tree.path.display().to_string(),
            size: std::fs::metadata(&tree.path).map(|m| m.len()).unwrap_or(0),
            home: tree
                .db
                .get_default_handle()
                .filter(|h| !h.is_empty())
                .and_then(|h| Some((h.clone(), label(&h)?))),
            mediapath: tree.db.own_mediapath().filter(|p| !p.is_empty()),
            people: tree
                .people
                .iter()
                .filter_map(|row| Some((row.row.handle.clone(), label(&row.row.handle)?)))
                .collect(),
            readonly: tree.readonly,
            example: tree
                .db
                .get_default_handle()
                .and_then(|h| tree.db.get_person_from_handle(&h).ok())
                .map(|p| p.get_primary_name().clone()),
        })
    }

    /// The system's folder panel, then `then` with the folder chosen.
    fn choose_folder(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(SharedString::from(tr("Choose…"))),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let path = path.display().to_string();
                let _ = this.update_in(cx, |this, window, cx| then(this, path, window, cx));
            }
        })
        .detach();
    }

    fn preferences_event(
        &mut self,
        event: crate::preferences::PreferencesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::preferences::PreferencesEvent;
        match event {
            PreferencesEvent::Close => {
                self.preferences = None;
                cx.notify();
                return;
            }
            PreferencesEvent::Changed => self.changed(None, cx),
            PreferencesEvent::Prefixes => {
                if let Some(tree) = &mut self.tree {
                    saga_usecases::tree::apply_prefixes(&mut tree.db);
                }
            }
            PreferencesEvent::SetHome(handle) => self.set_home_person(&handle, cx),
            PreferencesEvent::NameFormats(formats) => {
                if self.only_at_host(cx) {
                    return;
                }
                if let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) {
                    settings::set_name_formats(&mut tree.db, &formats);
                }
                return;
            }
            PreferencesEvent::MediaPath(path) => {
                if self.only_at_host(cx) {
                    return;
                }
                if let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) {
                    settings::set_media_path(&mut tree.db, path.as_deref());
                    let photos = MediaPaths::of(&tree.db);
                    let thumbs = self.thumbs.clone();
                    self.tree_view
                        .update(cx, |view, _| view.set_photo_source(photos, thumbs));
                    self.changed(None, cx);
                }
            }
            PreferencesEvent::ChooseMediaPath => {
                return self.choose_folder(window, cx, |this, path, window, cx| {
                    this.preferences_event(PreferencesEvent::MediaPath(Some(path)), window, cx)
                });
            }
            PreferencesEvent::ChooseBackupPath => {
                return self.choose_folder(window, cx, |this, path, window, cx| {
                    if let Some(view) = &this.preferences {
                        view.update(cx, |view, cx| view.set_backup_path(&path, window, cx));
                    }
                });
            }
        }
        let info = self.preferences_tree();
        if let Some(view) = &self.preferences {
            view.update(cx, |view, cx| view.set_tree(info, window, cx));
        }
    }

    /// "Set Home Person" (`settings::set_home_person`), then go to them. Only on a writable tree.
    pub fn set_home_person(&mut self, handle: &str, cx: &mut Context<Self>) {
        if self.only_at_host(cx) {
            return;
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.readonly || !settings::set_home_person(&mut tree.db, handle) {
            return;
        }
        self.extras.clear();
        self.select(handle, cx);
        self.refresh_section(cx);
        cx.notify();
    }

    /// Go > Home: the home person's sheet.
    pub fn go_home(&mut self, cx: &mut Context<Self>) {
        let home = self
            .tree
            .as_ref()
            .and_then(|tree| tree.db.get_default_handle());
        if let Some(home) = home {
            self.select(&home, cx);
        }
    }

    /// After a transaction, an undo or a redo: read the person list again, drop the people that are gone from the history, show the active person again (or the home person, or the first of the list) and rebuild the menus, whose Undo and Redo labels follow the last transaction. `message` goes to the status bar.
    pub fn changed(&mut self, message: Option<String>, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        let combined = tree.db.take_combined();
        tree.reload_people();
        self.tools
            .update(cx, |view, cx| view.refresh_records(&tree.db, cx));
        self.extras.clear();
        for view in self.lists.values() {
            view.update(cx, |view, _| view.invalidate());
        }
        let exists = |h: &str| tree.db.has_handle(saga_db::dbconst::ObjKey::Person, h);
        let current = self.history.get(self.history_pos).cloned();
        self.history.retain(|h| exists(h));
        self.history_pos = current
            .as_ref()
            .and_then(|c| self.history.iter().position(|h| h == c))
            .unwrap_or(self.history.len().saturating_sub(1));
        let family_gone = self
            .family_handle
            .as_ref()
            .is_some_and(|h| !tree.db.has_handle(saga_db::dbconst::ObjKey::Family, h));
        let show = self
            .selected
            .clone()
            .filter(|h| exists(h))
            .or_else(|| self.history.get(self.history_pos).cloned())
            .or_else(|| {
                tree.db
                    .get_default_handle()
                    .filter(|h| !h.is_empty() && exists(h))
            })
            .or_else(|| tree.people.first().map(|row| row.row.handle.clone()));
        let text = self.filter.read(cx).value().to_lowercase();
        self.apply_filter(&text);
        let family = self.family_handle.clone();
        match show {
            Some(handle) => {
                if self.history.is_empty() {
                    self.select(&handle, cx);
                } else {
                    self.show(&handle, cx);
                }
            }
            None => {
                self.selected = None;
                self.sheet = None;
            }
        }
        // The family view stays on its family while it exists.
        if !family_gone && family.is_some() && self.section == Section::Family {
            self.family_handle = family;
        }
        self.refresh_section(cx);
        self.refresh_media_editors(cx);
        if let Some(view) = &self.document {
            let index = view.read(cx).index;
            self.show_document(index, cx);
        }
        self.index_tree(cx);
        if combined {
            self.toast(
                tr("Saved, with what someone else had changed on this record."),
                cx,
            );
        }
        if !self.search.read(cx).rules.is_empty() {
            self.search.update(cx, |panel, cx| panel.rules_changed(cx));
        }
        if let Some(message) = message {
            self.status = SharedString::from(message);
        }
        cx.defer(app::set_menus);
        cx.notify();
    }

    /// The labels of Undo and Edit > Redo, `None` when there is nothing to undo or redo.
    pub fn undo_labels(&self) -> (Option<String>, Option<String>) {
        match &self.tree {
            Some(tree) if !tree.readonly => {
                (edit::undo_label(&tree.db), edit::redo_label(&tree.db))
            }
            _ => (None, None),
        }
    }

    /// Undo.
    pub fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.tree.as_mut().filter(|tree| !tree.readonly) else {
            return;
        };
        let label = edit::undo_label(&tree.db);
        match tree.db.undo() {
            Ok(true) => self.changed(label, cx),
            Ok(false) => {}
            Err(error) => self.db_error(&error, window, cx),
        }
    }

    /// Edit > Redo.
    pub fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.tree.as_mut().filter(|tree| !tree.readonly) else {
            return;
        };
        let label = edit::redo_label(&tree.db);
        match tree.db.redo() {
            Ok(true) => self.changed(label, cx),
            Ok(false) => {}
            Err(error) => self.db_error(&error, window, cx),
        }
    }

    /// The result of a save or a deletion: the change shown, or the dialog of its refusal.
    pub fn saved(
        &mut self,
        result: edit::Saved,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match result {
            Ok(message) => {
                self.changed(message, cx);
                true
            }
            Err(edit::SaveError::Dialog { title, text }) => {
                drop(window.prompt(
                    PromptLevel::Critical,
                    &title,
                    Some(&text),
                    &[tr("Close").as_str()],
                    cx,
                ));
                false
            }
            Err(edit::SaveError::Db(error)) => {
                self.db_error(&error, window, cx);
                false
            }
        }
    }

    fn db_error(&mut self, error: &saga_db::DbError, window: &mut Window, cx: &mut Context<Self>) {
        if let saga_db::DbError::Conflict(conflicts) = error {
            return self.ask_to_choose(conflicts, cx);
        }
        log::error!("database error: {error}");
        let text = match error {
            saga_db::DbError::Changed => tr(
                "Someone else has changed or deleted this since: it cannot be done here any more.",
            ),
            error => error.to_string(),
        };
        drop(window.prompt(
            PromptLevel::Critical,
            &tr("The change could not be saved"),
            Some(&text),
            &[tr("Close").as_str()],
            cx,
        ));
        // What cannot be undone any more is forgotten.
        cx.defer(app::set_menus);
    }

    /// Delete the active person, after Gramps' question (`ListView.remove_selected_objects`).
    pub fn delete_person(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(handle) = self.selected.clone() {
            self.ask_delete_person(handle, window, cx);
        }
    }

    /// Gramps' question before deleting a person (`delete_person_question`), answered Yes or No, then the deletion on Yes.
    pub fn ask_delete_person(
        &mut self,
        handle: Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let Ok(person) = tree.db.get_person_from_handle(&handle) else {
            return;
        };
        let (title, text, _) = edit::delete_person_question(&person);
        // Yes or No, at the user's request, where Gramps offers "Delete" and "Cancel" (`port/notes.md`, M7).
        let (yes, no) = (tr("_Yes").replace('_', ""), tr("_No").replace('_', ""));
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&text),
            &[yes.as_str(), no.as_str()],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.delete_person_now(&handle, window, cx)
                });
            }
        })
        .detach();
    }

    /// Delete a person without asking.
    pub fn delete_person_now(&mut self, handle: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        let result = edit::delete_person(&mut tree.db, handle);
        if result.is_ok() && self.selected.as_deref() == Some(handle) {
            self.selected = None;
        }
        self.saved(result, window, cx);
    }

    /// Keep the rows whose name or ID contains `text` (lower case), under their surname groups.
    pub fn apply_filter(&mut self, text: &str) {
        self.filter_rows(text);
        self.items.clear();
        let Some(tree) = &self.tree else {
            return;
        };
        let mut start = 0;
        while start < self.filtered.len() {
            let surname = &tree.people[self.filtered[start]].row.surname;
            let end = self.filtered[start..]
                .iter()
                .position(|&i| &tree.people[i].row.surname != surname)
                .map_or(self.filtered.len(), |n| start + n);
            self.items.push(ListItem::Group {
                surname: surname.clone(),
                count: end - start,
            });
            self.items.extend(
                self.filtered[start..end]
                    .iter()
                    .map(|&i| ListItem::Person(i)),
            );
            start = end;
        }
    }

    fn filter_rows(&mut self, text: &str) {
        let Some(tree) = &self.tree else {
            self.filtered.clear();
            return;
        };
        let extras = &mut self.extras;
        let sourcing = self.sourcing_filter;
        self.filtered = tree
            .people
            .iter()
            .enumerate()
            .filter(|(_, row)| row.matches(text))
            .filter(|(_, row)| {
                sourcing.is_none_or(|wanted| {
                    extras
                        .entry(row.row.handle.clone())
                        .or_insert_with(|| sheet::list_extras(&tree.db, &row.row.handle))
                        .1
                        == wanted
                })
            })
            .map(|(i, _)| i)
            .collect();
    }

    /// The civil status filter of the person list.
    pub fn sourcing_filter(&self) -> Option<Sourcing> {
        self.sourcing_filter
    }

    /// Keep only the people whose civil status is sourced so, or everyone with `None`. Choosing the filter shown clears it.
    pub fn set_sourcing_filter(&mut self, sourcing: Option<Sourcing>, cx: &mut Context<Self>) {
        let started = Instant::now();
        self.sourcing_filter = sourcing;
        let text = self.filter.read(cx).value().to_lowercase();
        self.apply_filter(&text);
        log::debug!(
            "civil status filter applied in {} ms",
            started.elapsed().as_millis()
        );
        cx.notify();
    }

    /// Show a tree that has been opened, or the error that kept it closed. A locked tree asks whether to break the lock, as gramps/gui/dbman.py does, in the D28 dialog.
    pub fn loaded(
        &mut self,
        path: PathBuf,
        result: Result<Tree, OpenError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opening = None;
        match result {
            Ok(tree) => self.set_tree(tree, window, cx),
            Err(OpenError::Locked(locked)) => {
                let question = crate::lock_dialog::LockQuestion::new(&locked);
                self.show_dialog(Some(welcome::Dialog::Lock(question)), cx);
            }
            Err(error) => {
                if matches!(error, OpenError::Missing(_)) {
                    saga_db::recentfiles::remove_filename(&path.to_string_lossy());
                    cx.defer(app::set_menus);
                }
                error_dialog(window, &error, cx);
            }
        }
        cx.notify();
    }

    /// Replace the open tree.
    pub fn set_tree(&mut self, tree: Tree, window: &mut Window, cx: &mut Context<Self>) {
        self.close_current();
        self.keep_sharing_only(&tree.path);
        self.show_image_batch(cx);
        self.show_web_batch(cx);
        // The lists hold the rows, the selection and the rules of the tree just closed.
        self.refresh_section(cx);
        window.set_window_title(&format!("{} — Saga", tree.title));
        self.status =
            SharedString::from(tr("People: %d").replace("%d", &tree.people.len().to_string()));
        let start = settings::active_person(&tree.db)
            .filter(|h| tree.db.has_handle(saga_db::dbconst::ObjKey::Person, h))
            .or_else(|| tree.db.get_default_handle().filter(|h| !h.is_empty()))
            .or_else(|| tree.people.first().map(|row| row.row.handle.clone()));
        let writable = !tree.readonly;
        let photos = MediaPaths::of(&tree.db);
        let thumbs = self.thumbs.clone();
        self.tree_view.update(cx, |view, _| {
            view.set_writable(writable);
            view.set_photo_source(photos, thumbs);
        });
        self.editors.clear();
        self.drafts.clear();
        self.drafts_over.clear();
        self.opened.clear();
        self.backed_up = (Instant::now(), tree.db.has_changed);
        self.tree = Some(tree);
        self.share_again();
        let text = self.filter.read(cx).value().to_lowercase();
        self.apply_filter(&text);
        if let Some(start) = start {
            self.select(&start, cx);
        }
        self.refresh_section(cx);
        self.tree_view
            .update(cx, |view, cx| view.set_search_index(None, cx));
        self.search.update(cx, |panel, cx| {
            panel.set_index(None, cx);
            if !panel.rules.is_empty() {
                panel.rules_changed(cx);
            }
        });
        self.index_tree(cx);
        let title = self
            .tree
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_default();
        self.exchange
            .update(cx, |panel, cx| panel.set_title(&title, window, cx));
        self.refresh_exchange(cx);
        cx.defer(app::set_menus);
        cx.notify();
    }

    /// Leave Saga: the backup on exit, then the tree closes and its lock goes. Nothing is left to do the second time.
    fn leave(&mut self) {
        if crate::preferences::get_bool("database.backup-on-exit") {
            self.autobackup();
        }
        self.close_current();
        self.end_collaboration();
    }

    /// An automatic backup when its time has come (`preferences`, "Autobackup").
    fn backup_tick(&mut self, cx: &mut Context<Self>) {
        if crate::preferences::autobackup_interval()
            .is_some_and(|interval| self.backed_up.0.elapsed() >= interval)
        {
            self.autobackup();
            cx.notify();
        }
    }

    /// `ViewManager.autobackup`: a backup of the open tree, only when it changed since the last one. The time asleep does not count, so Gramps' delay after a wake-up is not needed.
    pub fn autobackup(&mut self) -> Option<PathBuf> {
        self.backed_up.0 = Instant::now();
        // The tree visited has its backups on its own computer.
        if self.collaboration.visiting().is_some() {
            return None;
        }
        let tree = self.tree.as_mut()?;
        if tree.db.has_changed <= self.backed_up.1 {
            return None;
        }
        self.backed_up.1 = tree.db.has_changed;
        match crate::tools::autobackup(&mut tree.db, &tree.path, &tree.title) {
            Ok(path) => {
                self.status = SharedString::from(
                    tr("Backup saved: %s").replace("%s", &path.display().to_string()),
                );
                Some(path)
            }
            Err(error) => {
                log::error!("automatic backup: {error}");
                self.status = SharedString::from(tr("Error saving backup data"));
                None
            }
        }
    }

    /// `UiState.modify_statusbar`: the active object's ID and name and, for a person, the relationship to the home person when the preferences ask for it.
    pub fn active_label(&self, cx: &gpui::App) -> Option<String> {
        let tree = self.tree.as_ref()?;
        let (kind, handle) = match self.section {
            Section::Person | Section::Tree => (ObjKey::Person, self.selected.clone()?),
            Section::Family => (ObjKey::Family, self.family_handle.clone()?),
            section => {
                let view = self.lists.get(&section)?.read(cx);
                let handle = view.selected()?;
                (view.row_key(handle), handle.to_owned())
            }
        };
        let label = saga_calc::utils_db::navigation_label(&tree.db, kind.class_name(), &handle)
            .ok()
            .flatten()?;
        let wanted =
            kind == ObjKey::Person && crate::preferences::get_int("interface.statusbar") > 1;
        let relation = self
            .sheet
            .as_ref()
            .filter(|sheet| wanted && sheet.card.handle == handle)
            .and_then(|sheet| sheet.relationship());
        Some(match relation {
            Some((text, _)) => format!("{label} ({})", text.trim()),
            None => label,
        })
    }

    /// Remember the active person in the tree's metadata, then close the tree.
    fn close_current(&mut self) {
        let leaves = self.tree.is_some() && self.importing.is_none();
        if let Some(mut tree) = self.tree.take() {
            if let Some(active) = &self.selected
                && !tree.readonly
            {
                settings::set_active_person(&mut tree.db, active);
            }
            tree.close();
        }
        if leaves {
            self.tree_left();
        }
        // A batch of images stops with its tree.
        self.image_batch = None;
        self.web_batch = None;
        self.editors.clear();
        self.drafts.clear();
        self.drafts_over.clear();
        self.opened.clear();
        self.items.clear();
        self.filtered.clear();
        self.selected = None;
        self.sheet = None;
        self.history.clear();
        self.history_pos = 0;
        self.extras.clear();
        self.family_handle = None;
        self.family = None;
        self.document = None;
        self.index_generation += 1;
    }

    /// File > Close.
    pub fn close_tree(&mut self, cx: &mut Context<Self>) {
        self.places_dialog = None;
        self.alike_places = None;
        self.close_current();
        self.show_image_batch(cx);
        self.show_web_batch(cx);
        crate::preferences::clear_name_formats();
        self.search
            .update(cx, |panel, cx| panel.set_index(None, cx));
        self.section = Section::Person;
        self.refresh_section(cx);
        self.status = SharedString::default();
        cx.notify();
    }

    /// Open the tree at `path` in place of the open one, after a question when that would lose unsaved input.
    pub fn open_path(
        &mut self,
        path: PathBuf,
        force_unlock: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.as_ref().is_some_and(|tree| tree.path == path) || self.importing.is_some() {
            return;
        }
        // A forced lock follows a question about the same tree, which came after this one.
        if !force_unlock && self.has_unsaved_input(cx) {
            return self.ask_before_replacing(path, window, cx);
        }
        self.read_path(path, force_unlock, window, cx)
    }

    /// Whether an editor, shown or kept as a draft, holds something that opening another tree would lose; never when the preferences say not to ask.
    pub(crate) fn has_unsaved_input(&self, cx: &gpui::App) -> bool {
        !crate::preferences::get_bool("interface.dont-ask")
            && self
                .editors
                .iter()
                .map(|(_, editor, _)| editor)
                .chain(self.drafts.values())
                .chain(self.drafts_over.values().map(|(_, editor, _)| editor))
                .any(|editor| self.data_has_changed(editor, cx))
    }

    /// Ask before the tree at `path` takes the place of one with unsaved input.
    fn ask_before_replacing(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let answer = window.prompt(
            PromptLevel::Warning,
            &tr("Open %s without saving?").replace("%s", &name),
            Some(&tr(
                "What you typed in the open tree and did not save will be lost.",
            )),
            &[tr("Open without saving").as_str(), tr("Cancel").as_str()],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(0) = answer.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.read_path(path, false, window, cx)
                });
            }
        })
        .detach();
    }

    /// Read the tree at `path` on a background thread, then show it.
    fn read_path(
        &mut self,
        path: PathBuf,
        force_unlock: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opening = Some(path.clone());
        self.status =
            SharedString::from(tr("Opening %s…").replace("%s", &path.display().to_string()));
        cx.notify();
        let (tx, rx) = mpsc::channel();
        let thread_path = path.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let result = session::read_tree(&thread_path, force_unlock);
            let _ = tx.send((result, started.elapsed()));
        });
        cx.spawn_in(window, async move |this, cx| {
            let (result, took) = loop {
                match rx.try_recv() {
                    Ok(message) => break message,
                    Err(mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(10))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            };
            log::info!("opened {} in {} ms", path.display(), took.as_millis());
            let _ = this.update_in(cx, |this, window, cx| {
                let result = result.and_then(session::open_prepared);
                this.loaded(path, result, window, cx)
            });
        })
        .detach();
    }

    /// File > Open…: the platform's file dialog, then [`Self::open_path`].
    pub fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Open"))),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.open_path(path, false, window, cx)
                });
            }
        })
        .detach();
    }

    /// File > New Family Tree…: the platform's save dialog, then a new `.saga` file.
    pub fn new_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let directory = dirs_home();
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{}.saga", tr("Family Tree"))));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update_in(cx, |this, window, cx| match session::create_tree(&path) {
                    Ok(tree) => this.set_tree(tree, window, cx),
                    Err(error) => error_dialog(window, &error, cx),
                });
            }
        })
        .detach();
    }

    /// The width of the rail, folded or not.
    pub fn rail_width(&self) -> f32 {
        if self.rail_collapsed {
            RAIL_FOLDED
        } else {
            RAIL_WIDTH
        }
    }

    /// The width left to the view at the right of the rail and of the people list: what the sheet and the family view lay themselves out in.
    pub fn content_width(&self) -> f32 {
        let list = if self.section == Section::Person {
            if self.list_collapsed {
                LIST_FOLDED
            } else {
                LIST_WIDTH
            }
        } else {
            0.
        };
        self.viewport_width - self.rail_width() - list
    }

    /// Fold the rail to its icons, or unfold it.
    pub fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        self.rail_collapsed = !self.rail_collapsed;
        cx.notify();
    }

    pub fn rail_collapsed(&self) -> bool {
        self.rail_collapsed
    }

    /// Fold the people list into a strip, or unfold it.
    pub fn toggle_list(&mut self, cx: &mut Context<Self>) {
        self.list_collapsed = !self.list_collapsed;
        cx.notify();
    }

    pub fn list_collapsed(&self) -> bool {
        self.list_collapsed
    }

    fn render_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let folded = self.rail_collapsed;
        let toggle_label = if folded {
            tr("Show the menu")
        } else {
            tr("Fold the menu")
        };
        let mut rail = div()
            .id("rail")
            .role(Role::Navigation)
            .aria_label(tr("Views"))
            .w(px(self.rail_width()))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .when(folded, |d| d.px_2().items_center())
            .bg(rgb(theme::PANEL))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .when(!folded, |d| d.justify_between().pl_2())
                    .when(folded, |d| d.flex_col().gap_2().pb_4())
                    // The logo of the splash screen (D0), with the name when the rail is open.
                    .child(
                        div()
                            .id("rail-logo")
                            .debug_selector(|| "rail-logo".to_owned())
                            .when(folded, |d| {
                                d.tooltip(|window, cx| {
                                    let checkout = build_label::checkout();
                                    Tooltip::new(build_label::full(&checkout)).build(window, cx)
                                })
                            })
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                gpui::img(crate::splash::logo())
                                    .size(px(30.))
                                    .flex_none()
                                    .aria_label("Saga"),
                            )
                            .when(!folded, |d| {
                                d.child(
                                    div()
                                        .font_family(fonts::TITLE)
                                        .text_xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme::ACCENT))
                                        .child("Saga"),
                                )
                            }),
                    )
                    .child(
                        fold_button(
                            "rail-toggle",
                            toggle_label,
                            if folded { "expand" } else { "collapse" },
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx))),
                    ),
            )
            // Which Saga is open: the version, or the branch and the worktree of a development build. The end of a long branch name is what tells it from another, so the middle is cut.
            .when(!folded, |d| {
                let checkout = build_label::checkout();
                let full = SharedString::from(build_label::full(&checkout));
                let tip = full.clone();
                d.child(
                    div()
                        .id("rail-build")
                        .debug_selector(|| "rail-build".to_owned())
                        .aria_label(full)
                        .w_full()
                        .pl_2()
                        .pb_4()
                        .text_size(px(11.))
                        .text_color(rgb(theme::MUTED))
                        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                        .children(build_label::lines(&checkout).into_iter().map(|line| {
                            div()
                                .w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis_middle()
                                .child(line)
                        })),
                )
            });
        for section in Section::ALL {
            if section.after_gap() {
                rail = rail.child(div().h(px(18.)));
            }
            let shown = self.tree.is_some() || section.without_tree();
            let active = self.section == section && shown;
            let enabled = self.section_enabled(section)
                && shown
                && (!self.busy() || section == Section::Exchange);
            let color = if active {
                theme::ACCENT
            } else if enabled {
                theme::INK
            } else {
                theme::LINE
            };
            rail = rail.child(
                div()
                    .id(SharedString::from(format!("rail-{section:?}")))
                    .debug_selector(move || format!("rail-{section:?}"))
                    .role(Role::Button)
                    .aria_label(section.label())
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .when(folded, |d| {
                        d.py_1p5().tooltip(move |window, cx| {
                            Tooltip::new(section.label()).build(window, cx)
                        })
                    })
                    .rounded_md()
                    .text_sm()
                    .when(active, |d| {
                        d.bg(rgb(theme::ACCENT_TINT)).text_color(rgb(theme::ACCENT))
                    })
                    .when(!active && enabled, |d| {
                        d.text_color(rgb(theme::INK))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                    })
                    .when(!enabled, |d| d.text_color(rgb(theme::LINE)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if enabled {
                            this.set_section(section, cx);
                        }
                    }))
                    .child(
                        svg()
                            .path(section.icon())
                            .size(px(if folded { 20. } else { 16. }))
                            .flex_none()
                            .text_color(rgb(color)),
                    )
                    .when(!folded, |d| d.child(section.label())),
            );
        }
        rail.child(div().flex_1().min_h(px(18.)))
            .child(self.render_collaboration_box(folded, cx))
            .child(self.render_rail_foot(cx))
    }

    /// The foot of the rail: Undo, Redo and a menu with the Preferences, the tree's name, Close and About. On Linux and Windows Saga has no menu bar, so these were reachable by their shortcuts only (a Saga addition, `port/notes.md`, M9).
    fn render_rail_foot(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let folded = self.rail_collapsed;
        let (undo, redo) = self.undo_labels();
        let step = |id: &'static str, icon: &str, label: Option<String>, fallback: String| {
            let enabled = label.is_some();
            let label = label.unwrap_or(fallback).replace('_', "");
            let tip = label.clone();
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(label)
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(
                    svg()
                        .path(crate::assets::icon(icon))
                        .size(px(16.))
                        .text_color(rgb(if enabled { theme::INK } else { theme::LINE })),
                )
        };
        let item = |id: &'static str, text: String, enabled: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::MenuItem)
                .aria_label(text.clone())
                .px_3()
                .py_1p5()
                .rounded(px(8.))
                .text_size(px(14.))
                .text_color(rgb(if enabled { theme::INK } else { theme::LINE }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(text)
        };
        let can_rename = self.tree.as_ref().is_some_and(|t| !t.readonly) && !self.busy();
        let has_tree = self.tree.is_some();
        let menu =
            self.rail_menu_open.then(|| {
                let menu =
                    div()
                        .id("rail-menu")
                        .debug_selector(|| "rail-menu".to_owned())
                        .occlude()
                        .role(Role::Menu)
                        .w(px(240.))
                        .p_1p5()
                        .flex()
                        .flex_col()
                        .rounded(px(12.))
                        .bg(rgb(theme::PANEL))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .shadow_lg()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.rail_menu_open = false;
                            cx.notify();
                        }))
                        .child(
                            item("rail-menu-preferences", tr("Preferences…"), true).on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.rail_menu_open = false;
                                    this.open_preferences(window, cx);
                                }),
                            ),
                        )
                        .child(
                            item("rail-menu-rename", tr("Rename Family Tree…"), can_rename)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if can_rename {
                                        this.rail_menu_open = false;
                                        this.rename_dialog(window, cx);
                                    }
                                })),
                        )
                        .child(
                            item("rail-menu-close", tr("Close the tree"), has_tree).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if has_tree {
                                        this.rail_menu_open = false;
                                        this.close_tree(cx);
                                    }
                                }),
                            ),
                        )
                        .child(div().my_1().h(px(1.)).bg(rgb(theme::LINE)))
                        .child(item("rail-menu-about", tr("About Saga"), true).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.rail_menu_open = false;
                                this.show_about(cx);
                            }),
                        ));
                div().absolute().bottom_full().left_0().child(
                    deferred(
                        anchored()
                            .anchor(gpui::Anchor::BottomLeft)
                            .snap_to_window()
                            .child(div().mb_1().child(menu)),
                    )
                    .with_priority(1),
                )
            });
        div()
            .id("rail-foot")
            .w_full()
            .flex()
            .when(folded, |d| d.flex_col())
            .items_center()
            .gap_1()
            .child(
                step("rail-undo", "undo", undo, tr("Undo"))
                    .on_click(cx.listener(|this, _, window, cx| this.undo(window, cx))),
            )
            .child(
                step("rail-redo", "redo", redo, tr("Redo"))
                    .on_click(cx.listener(|this, _, window, cx| this.redo(window, cx))),
            )
            .when(!folded, |d| d.child(div().flex_1()))
            .child(
                div()
                    .relative()
                    .child(
                        step(
                            "rail-more",
                            "more",
                            Some(tr("Preferences, tree, About")),
                            String::new(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.rail_menu_open = !this.rail_menu_open;
                            cx.notify();
                        })),
                    )
                    .children(menu),
            )
    }

    /// The tree being opened on a background thread, if any.
    pub fn opening(&self) -> Option<&PathBuf> {
        self.opening.as_ref()
    }

    /// The status line's text.
    pub fn status(&self) -> &SharedString {
        &self.status
    }

    fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.list_collapsed {
            return div()
                .id("people")
                .role(Role::List)
                .aria_label(gramps("People"))
                .w(px(LIST_FOLDED))
                .flex_none()
                .h_full()
                .pt_4()
                .flex()
                .flex_col()
                .items_center()
                .bg(rgb(0xfbfbf9))
                .border_r_1()
                .border_color(rgb(theme::LINE))
                .child(
                    fold_button("list-toggle", tr("Show the list"), "expand")
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_list(cx))),
                )
                .into_any_element();
        }
        div()
            .id("people")
            .role(Role::List)
            .aria_label(gramps("People"))
            .w(px(LIST_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(0xfbfbf9))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_baseline()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::INK))
                                    .child(gramps("People")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .text_color(rgb(theme::MUTED))
                                            .child(self.filtered.len().to_string()),
                                    )
                                    .child(
                                        fold_button("list-toggle", tr("Fold the list"), "collapse")
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.toggle_list(cx)),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        Input::new(&self.filter)
                            .prefix(div().text_color(rgb(theme::MUTED)).child("⌕")),
                    )
                    .child(self.render_sourcing_filter(cx)),
            )
            .when(self.items.is_empty() && self.tree.is_some(), |d| {
                d.child(
                    div()
                        .id("people-no-result")
                        .debug_selector(|| "people-no-result".to_owned())
                        .px_4()
                        .pt_6()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No result")),
                )
            })
            .child(
                uniform_list(
                    "people-list",
                    self.items.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_rows(range, cx)
                    }),
                )
                .track_scroll(&self.list_scroll)
                .px_2()
                .flex_1(),
            )
            .into_any_element()
    }

    /// The caption "Civil status" over the one-line segmented filter of D1: Complete, Partial, Without source, each with its light. It is also the legend of the list's lights.
    fn render_sourcing_filter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.sourcing_filter;
        let segment = |sourcing: Sourcing, label: String, first: bool| {
            let on = current == Some(sourcing);
            div()
                .id(SharedString::from(format!("sourcing-{sourcing:?}")))
                .debug_selector(move || format!("sourcing-{sourcing:?}"))
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap_1()
                .py_1()
                .cursor_pointer()
                .when(!first, |d| d.border_l_1().border_color(rgb(theme::LINE)))
                .when(on, |d| {
                    d.bg(rgb(theme::ACCENT_TINT))
                        .text_color(rgb(theme::ACCENT))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let next = (this.sourcing_filter != Some(sourcing)).then_some(sourcing);
                    this.set_sourcing_filter(next, cx);
                }))
                .child(
                    div()
                        .size(px(8.))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(sheet_view::sourcing_color(sourcing))),
                )
                .child(label)
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::MUTED))
                    .child(tr("Civil status").to_uppercase()),
            )
            .child(
                div()
                    .id("sourcing-filter")
                    .role(Role::RadioGroup)
                    .aria_label(tr("Civil status"))
                    .flex()
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(theme::PANEL))
                    .overflow_hidden()
                    .text_size(px(12.))
                    .text_color(rgb(theme::INK))
                    .child(segment(Sourcing::Complete, tr("Complete"), true))
                    .child(segment(Sourcing::Partial, tr("Partial"), false))
                    .child(segment(Sourcing::None, tr("Without source"), false)),
            )
    }

    /// The list rows in `range`; the years and sourcing of the people drawn are computed then, and kept.
    fn render_rows(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let locks = self.others_locks();
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let mut rows = Vec::with_capacity(range.len());
        for ix in range {
            let row = match &self.items[ix] {
                ListItem::Group { surname, count } => {
                    let surname = if surname.is_empty() {
                        crate::preferences::get_text("preferences.no-surname-text")
                    } else {
                        surname.clone()
                    };
                    div()
                        .id(ix)
                        .role(Role::Heading)
                        .aria_label(format!("{surname}, {count}"))
                        .h(px(ROW_HEIGHT))
                        .px_2p5()
                        .flex()
                        .items_end()
                        .pb_1()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::MUTED))
                        .child(format!("{} · {count}", surname.to_uppercase()))
                        .into_any_element()
                }
                ListItem::Person(i) => {
                    let row = &tree.people[*i];
                    let handle = row.row.handle.clone();
                    let (years, sourcing) = self
                        .extras
                        .entry(handle.clone())
                        .or_insert_with(|| sheet::list_extras(&tree.db, &handle))
                        .clone();
                    let is_selected = self.selected.as_deref() == Some(handle.as_str());
                    let lock = locks.iter().find(|lock| lock.handles.contains(&handle));
                    let mark = lock.map(|lock| self.lock_mark(lock, 18.));
                    let given = if row.row.given_name.is_empty() {
                        row.label.clone()
                    } else {
                        row.row.given_name.clone()
                    };
                    div()
                        .id(ix)
                        .role(Role::ListItem)
                        .aria_label(format!(
                            "{}, {years}, {}, {}",
                            row.label,
                            row.row.saga_id,
                            sheet_view::sourcing_label(sourcing)
                        ))
                        .h(px(ROW_HEIGHT))
                        .px_2p5()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(9.))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .when(is_selected, |d| {
                            d.bg(rgb(theme::ACCENT_TINT))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0b4f49))
                        })
                        .when(!is_selected, |d| {
                            d.text_color(rgb(theme::INK))
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| this.select(&handle, cx)))
                        .child(
                            div()
                                .size(px(8.))
                                .flex_none()
                                .rounded_full()
                                .bg(rgb(sheet_view::sourcing_color(sourcing))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(given),
                        )
                        .children(mark)
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(rgb(theme::MUTED))
                                .child(years),
                        )
                        .into_any_element()
                }
            };
            rows.push(row);
        }
        rows
    }

    /// Close the large map.
    pub fn close_map_overlay(&mut self, cx: &mut Context<Self>) {
        if self.person_map_large.take().is_some() {
            cx.notify();
        }
    }

    /// The sheet's map, larger, over the window: closed by its cross or Escape.
    fn render_map_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let map = self.person_map_large.clone()?;
        let title = self
            .sheet
            .as_ref()
            .map(|s| tr("Map of %s").replace("%s", &s.card.name))
            .unwrap_or_default();
        Some(
            div()
                .id("map-overlay-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x1d252166))
                .child(
                    div()
                        .id("map-overlay")
                        .debug_selector(|| "map-overlay".to_owned())
                        .track_focus(&self.map_overlay_focus)
                        .role(Role::Dialog)
                        .aria_label(title.clone())
                        .w(gpui::relative(0.9))
                        .h(gpui::relative(0.88))
                        .flex()
                        .flex_col()
                        .rounded(px(14.))
                        .bg(rgb(theme::PANEL))
                        .shadow_lg()
                        .overflow_hidden()
                        .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                            if event.keystroke.key == "escape" {
                                this.close_map_overlay(cx);
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .px_6()
                                .py_3()
                                .border_b_1()
                                .border_color(rgb(theme::LINE))
                                .child(
                                    div()
                                        .flex_1()
                                        .font_family(crate::fonts::TITLE)
                                        .text_xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme::INK))
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .id("map-overlay-close")
                                        .debug_selector(|| "map-overlay-close".to_owned())
                                        .role(Role::Button)
                                        .aria_label(tr("Close"))
                                        .px_2()
                                        .rounded_md()
                                        .text_size(px(20.))
                                        .text_color(rgb(theme::MUTED))
                                        .cursor_pointer()
                                        .hover(|d| {
                                            d.bg(rgb(theme::HOVER)).text_color(rgb(theme::INK))
                                        })
                                        .child("×")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.close_map_overlay(cx)
                                            }),
                                        ),
                                ),
                        )
                        .child(div().flex_1().min_h_0().flex().child(map)),
                )
                .into_any_element(),
        )
    }

    /// Close the two menus of the sheet's header.
    fn close_sheet_menus(&mut self) {
        self.sheet_add_open = false;
        self.sheet_more_open = false;
    }

    fn render_person(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let locked = match (self.section, &self.family, &self.sheet) {
            (Section::Family, Some(family), _) => self.edited_by(ObjKey::Family, &family.handle),
            (Section::Family | Section::Tree, ..) => None,
            (_, _, Some(sheet)) => self.edited_by(ObjKey::Person, &sheet.card.handle),
            _ => None,
        };
        if let Some(sheet) = &self.sheet {
            let places = sheet.places.clone();
            self.person_map.update(cx, |map, cx| {
                if map.places() != places.as_slice() {
                    map.set_places(places, None, cx);
                }
            });
        }
        let (back, forward) = self.can_go();
        let name_form = self.render_name_form(cx);
        let association_form = self.render_association_form(cx);
        let nav_button = |id: &'static str, label: String, glyph: &'static str, enabled: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .px_3()
                .py_1()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(0xd5dadf))
                .bg(rgb(theme::PANEL))
                .text_color(rgb(if enabled { theme::INK } else { theme::LINE }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(glyph)
        };
        let title = self
            .tree
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_default();
        let navigate = |handle: Handle| -> Navigate {
            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                this.section = Section::Person;
                this.select(&handle, cx);
            }))
        };
        let family_navigate = |handle: Handle| -> Navigate {
            Box::new(cx.listener(move |this: &mut Self, _, _, cx| this.show_family(&handle, cx)))
        };
        let paths = self.tree.as_ref().map(|t| MediaPaths::of(&t.db));
        let thumbs = self.thumbs.clone();
        let thumb = move |line: &sheet::MediaLine| {
            paths
                .as_ref()
                .and_then(|p| document::thumb(p, &thumbs, line))
        };
        let toolbar = div()
            .h(px(56.))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_7()
            .child(
                nav_button("go-back", menu_label("_Back"), "‹", back)
                    .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
            )
            .child(
                nav_button("go-forward", menu_label("_Forward"), "›", forward)
                    .on_click(cx.listener(|this, _, _, cx| this.go_forward(cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(title),
            );
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(toolbar)
            .children(
                locked
                    .as_ref()
                    .map(|lock| self.render_locked(lock).into_any_element()),
            )
            .child(match self.section {
                Section::Family => match &self.family {
                    Some(family) => {
                        let handle = family.handle.clone();
                        let writable =
                            self.tree.as_ref().is_some_and(|t| !t.readonly) && locked.is_none();
                        let edit: Option<(Navigate, Navigate, Navigate)> = writable.then(|| {
                            let other = handle.clone();
                            let merging = handle.clone();
                            let edit: Navigate =
                                Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                    this.edit_family(Some(handle.clone()), window, cx)
                                }));
                            let delete: Navigate =
                                Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                    this.delete_family(&other, window, cx)
                                }));
                            let merge: Navigate =
                                Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                    this.merge_with(PickerKind::Family, &merging, window, cx)
                                }));
                            (edit, delete, merge)
                        });
                        let open = Self::media_open(|i| (family.media.clone(), i), None, cx);
                        let media = MediaNav {
                            thumb: &thumb,
                            open: &open,
                        };
                        let tags = self.tag_marks(TagOwner::Family(family.handle.clone()), cx);
                        family_view::render(
                            family,
                            &navigate,
                            &family_navigate,
                            edit,
                            Some(&media),
                            tags,
                            self.content_width(),
                        )
                    }
                    None => div()
                        .flex_1()
                        .p_8()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No family."))
                        .into_any_element(),
                },
                Section::Tree => self.tree_view.clone().into_any_element(),
                _ => match &self.sheet {
                    Some(sheet) => {
                        let person = sheet.card.handle.clone();
                        let edit_event = |event: Option<Handle>| -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.edit_event_of(&person, event.clone(), window, cx)
                            }))
                        };
                        let edit_person = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.edit_person(Some(person.clone()), window, cx)
                            }))
                        };
                        let edit_family = |what: sheet_view::FamilyEdit| -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                match &what {
                                    sheet_view::FamilyEdit::Family(h) => {
                                        this.edit_family(Some(h.clone()), window, cx)
                                    }
                                    sheet_view::FamilyEdit::Event(h, event) => {
                                        this.edit_family_event(h, event, window, cx)
                                    }
                                    sheet_view::FamilyEdit::Parents => {
                                        this.add_parents(&person, window, cx);
                                    }
                                    sheet_view::FamilyEdit::Spouse => {
                                        this.add_spouse(&person, window, cx);
                                    }
                                    sheet_view::FamilyEdit::Reorder => {
                                        this.reorder(&person, window, cx)
                                    }
                                }
                            }))
                        };
                        let merge_person = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.merge_with(PickerKind::Person, &person, window, cx)
                            }))
                        };
                        let add_media = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.add_person_media(&person, window, cx)
                            }))
                        };
                        let association = |index: Option<usize>| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                if this.sheet_add_open {
                                    let mut offset = this.sheet_scroll.offset();
                                    offset.y += this.sheet_scroll.bounds().top()
                                        - this.sheet_associations.get().top();
                                    this.sheet_scroll.set_offset(offset);
                                }
                                this.close_sheet_menus();
                                this.open_association_form(index, window, cx)
                            }))
                        };
                        let delete = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.ask_delete_person(person.clone(), window, cx)
                            }))
                        };
                        let set_home = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.close_sheet_menus();
                                this.set_home_person(&person, cx)
                            }))
                        };
                        let name = |index: Option<usize>| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.open_name_form(index, window, cx)
                            }))
                        };
                        let toggle_add = || -> Navigate {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                let open = !this.sheet_add_open;
                                this.close_sheet_menus();
                                this.sheet_add_open = open;
                                cx.notify();
                            }))
                        };
                        let close_add = || -> sheet_view::MouseDownOut {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.sheet_add_open = false;
                                cx.notify();
                            }))
                        };
                        let edit = sheet_view::SheetEdit {
                            event: &edit_event,
                            person: &edit_person,
                            family: &edit_family,
                            merge: &merge_person,
                            set_home: &set_home,
                            delete: &delete,
                            add_media: &add_media,
                            association: &association,
                            name: &name,
                            add_open: self.sheet_add_open,
                            toggle_add: &toggle_add,
                            close_add: &close_add,
                        };
                        let in_tree = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.close_sheet_menus();
                                this.select(&person, cx);
                                this.set_section(Section::Tree, cx);
                            }))
                        };
                        let reports = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.close_sheet_menus();
                                this.select(&person, cx);
                                this.set_section(Section::Reports, cx);
                                this.reports.update(cx, |view, cx| view.show_overview(cx));
                            }))
                        };
                        let relationship = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.open_relationship(&person, window, cx)
                            }))
                        };
                        let search = |event: Option<Handle>| -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.open_web_search(&person, event.as_deref(), window, cx)
                            }))
                        };
                        let toggle_more = || -> Navigate {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                let open = !this.sheet_more_open;
                                this.close_sheet_menus();
                                this.sheet_more_open = open;
                                cx.notify();
                            }))
                        };
                        let more = self.sheet_more_open.then(|| -> sheet_view::MouseDownOut {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.sheet_more_open = false;
                                cx.notify();
                            }))
                        });
                        let toggle_family: Navigate =
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.sheet_with_family = !this.sheet_with_family;
                                cx.notify();
                            }));
                        let toggle_history: Navigate =
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.set_sheet_with_history(!this.sheet_with_history, cx);
                            }));
                        let open_history = |id: String| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.history_open =
                                    (this.history_open.as_deref() != Some(&id)).then(|| id.clone());
                                cx.notify();
                            }))
                        };
                        let hide_history = |id: String| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.hide_history(&id, cx);
                            }))
                        };
                        let search_history = |again: bool| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.search_history(again, window, cx);
                            }))
                        };
                        let stop_history = || -> Navigate {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.stop_history(cx);
                            }))
                        };
                        let history_searching = self
                            .history_job
                            .as_ref()
                            .map(|job| (job.progress(), job.stopping()));
                        let paths = self.tree.as_ref().map(|t| MediaPaths::of(&t.db));
                        let thumb = |line: &sheet::MediaLine| {
                            document::sheet_thumb(paths.as_ref()?, &self.thumbs, line)
                        };
                        let writable =
                            self.tree.as_ref().is_some_and(|t| !t.readonly) && locked.is_none();
                        let open = Self::media_open(|i| sheet.viewer(i), Some(person.clone()), cx);
                        let media = MediaNav {
                            thumb: &thumb,
                            open: &open,
                        };
                        let tags = self.tag_marks(TagOwner::Person(sheet.card.handle.clone()), cx);
                        sheet_view::render(
                            sheet,
                            &navigate,
                            &family_navigate,
                            writable.then_some(&edit),
                            Some(&media),
                            sheet_view::SheetFrame {
                                in_tree: &in_tree,
                                reports: &reports,
                                relationship: &relationship,
                                search: sheet.searchable.then_some(&search),
                                toggle_more: &toggle_more,
                                more,
                                locked: locked.is_some(),
                                with_family: self.sheet_with_family,
                                toggle_family,
                                history: sheet_view::HistoryFrame {
                                    shown: self.sheet_with_history,
                                    toggle: toggle_history,
                                    data: self.sheet_history.as_ref(),
                                    open: self.history_open.as_deref(),
                                    open_line: &open_history,
                                    hide: &hide_history,
                                    search: &search_history,
                                    searching: history_searching,
                                    stop: &stop_history,
                                    error: self.history_error.clone(),
                                },
                                scroll: &self.sheet_scroll,
                                associations: &self.sheet_associations,
                                name_form,
                                tags,
                                association_form,
                                width: self.content_width(),
                                map: Some(self.person_map.clone().into_any_element()),
                            },
                        )
                    }
                    None if crate::empty_state::is_empty_tree(self) => {
                        crate::empty_state::render_empty_tree(self, cx)
                    }
                    None => div()
                        .flex_1()
                        .p_8()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No person is selected."))
                        .into_any_element(),
                },
            })
    }
}

/// A menu label from a Gramps msgid with a mnemonic: the translation without its underscore.
pub fn menu_label(msgid: &str) -> String {
    tr(msgid).replace('_', "")
}

/// The file name of a path, for the progress title.
fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The user's home directory, where New… proposes to save.
pub(crate) fn dirs_home() -> PathBuf {
    saga_db::file::process_home().map_or_else(|| PathBuf::from("."), PathBuf::from)
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport_width = f32::from(window.viewport_size().width);
        let dupes = self
            .duplicates()
            .filter(|_| self.merges.dupes_shown && self.tree.is_some())
            .cloned();
        let pages = self.page_count();
        let page = pages.checked_sub(1).map(|top| self.editors[top].1.view());
        let body = if let Some(page) = page {
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(page)
                .into_any_element()
        } else if self.section == Section::Exchange {
            self.exchange.clone().into_any_element()
        } else if let Some(dupes) = dupes {
            dupes.into_any_element()
        } else if self.tree.is_some() {
            div()
                .flex()
                .flex_1()
                .overflow_hidden()
                .when(self.section == Section::Person, |d| {
                    d.child(self.render_list(cx))
                })
                .when(self.section == Section::Search, |d| {
                    d.child(self.search.clone())
                })
                .map(
                    |d| match (self.alike_places(), self.lists.get(&self.section)) {
                        (Some(alike), _) => d.child(alike.clone()),
                        (None, Some(list)) => d.child(list.clone()),
                        (None, None) => d,
                    },
                )
                .when(self.section == Section::Tools, |d| {
                    d.child(self.tools.clone())
                })
                .when(self.section == Section::Reports, |d| {
                    d.child(self.reports.clone())
                })
                .when(
                    self.section != Section::Search
                        && self.section != Section::Tools
                        && self.section != Section::Reports
                        && !self.section.is_list(),
                    |d| match self
                        .relationship
                        .clone()
                        .filter(|_| self.section == Section::Person)
                    {
                        Some(view) => d.child(view),
                        None => d.child(self.render_person(cx)),
                    },
                )
                .into_any_element()
        } else {
            welcome::render(self, cx).into_any_element()
        };
        // A page is the body itself; what it opens is drawn over it.
        let editor = self
            .editors
            .get(pages..)
            .and_then(|editors| editors.last())
            .map(|(_, editor, _)| editor.view());
        let document = self.document.clone();
        div()
            .id("workspace")
            .relative()
            .role(Role::Application)
            .aria_label("Saga")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::BG))
            .font_family(fonts::TEXT)
            .children(self.render_collaboration_band(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(self.render_rail(cx))
                    .child(body),
            )
            .child(
                div()
                    .id("status")
                    .role(Role::Status)
                    .h(px(26.))
                    .px_4()
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(theme::PANEL))
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(self.status.clone()),
                    )
                    .children(self.active_label(cx).map(|text| {
                        div()
                            .min_w_0()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(text)
                    })),
            )
            .children(document)
            .children(editor)
            .children(self.render_map_overlay(cx))
            .children(welcome::render_dialog(self, cx))
            .children(self.merges.dialog.clone())
            .children(self.merges.picker.clone())
            .children(self.places_dialog.clone())
            .children(self.web_search.clone())
            .children(self.preferences.clone())
            .children(self.render_collaboration_overlay(cx))
    }
}

/// The names of a person in reading order, the surname in capitals: "Henri Auguste MOREAU".
fn full_name(person: &saga_model::person::Person) -> String {
    let name = &person.primary_name;
    let surname = saga_model::surnamebase::SurnameBase::get_surname(name).to_uppercase();
    let parts = [name.get_first_name().trim(), surname.trim()];
    let text = parts
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() { tr("Unknown") } else { text }
}

/// The title of the page of a union: that of a couple, of the parents to add to someone, or of someone's new union.
fn family_title(db: &saga_db::DbGeneric, family: &saga_model::family::Family) -> String {
    let name = |handle: Option<&Handle>| {
        let person = db.get_person_from_handle(handle?).ok()?;
        Some(full_name(&person))
    };
    let couple = (
        name(family.get_father_handle()),
        name(family.get_mother_handle()),
    );
    let child = family.get_child_ref_list().first();
    match (family.handle.is_some(), couple) {
        (true, (Some(one), Some(two))) => tr("Edit the union of %(one)s and %(two)s")
            .replace("%(one)s", &one)
            .replace("%(two)s", &two),
        (true, (Some(one), None) | (None, Some(one))) => {
            tr("Edit the union of %s").replace("%s", &one)
        }
        (true, _) => tr("Edit Family"),
        (false, (Some(one), _) | (_, Some(one))) => tr("Add a union to %s").replace("%s", &one),
        (false, _) => match child.and_then(|r| name(r.r#ref.as_ref())) {
            Some(child) => tr("Add the parents of %s").replace("%s", &child),
            None => tr("New Family"),
        },
    }
}

/// The people of the tree, as the fields that search one name them.
fn people_choices(tree: &Tree) -> Vec<(Handle, String)> {
    tree.people
        .iter()
        .map(|p| {
            (
                p.row.handle.clone(),
                format!("{} ({})", p.label, p.row.saga_id),
            )
        })
        .collect()
}

/// The role of the reference of `target` to the event.
fn owner_role(
    db: &saga_db::DbGeneric,
    target: &EventTarget,
    event: &str,
) -> saga_model::eventroletype::EventRoleType {
    use saga_model::eventbase::EventBase;
    let refs = match target {
        EventTarget::Person(h) => db
            .get_person_from_handle(h)
            .map(|p| p.get_event_ref_list().clone()),
        EventTarget::Family(h) => db
            .get_family_from_handle(h)
            .map(|f| f.get_event_ref_list().clone()),
    };
    refs.ok()
        .and_then(|refs| refs.into_iter().find(|r| r.r#ref.as_deref() == Some(event)))
        .map(|r| r.get_role().clone())
        .unwrap_or_default()
}
