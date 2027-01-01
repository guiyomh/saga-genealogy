//! The main window: the left rail, the welcome screen when no tree is open, and, with a tree, the person list beside the person sheet (`crate::person::sheet::view`).
//!
//! The welcome screen is what Gramps does with its empty database (gramps/gen/db/dummydb.py, `n/a`): the open tree is an `Option`, and without one the window offers New, Open and the recent trees. The family, tree, search and import views come in the next batches (`port/plans/etape-7.md`).
//!
//! Navigation keeps a history of the people shown, with a cursor, as Gramps' navigation views do (gramps/gui/views/navigationview.py, `History` of gramps/gui/navigator… is `n/a`): Go > Back, Forward and Home. The active person is remembered in the tree's metadata (`saga-active-person`) and shown again when the tree is opened; without one, the home person, else the first of the list.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, PathPromptOptions, PromptLevel, Role,
    ScrollStrategy, SharedString, Stateful, UniformListScrollHandle, Window, anchored, deferred,
    div, prelude::*, px, rgb, svg, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use saga_calc::tool::recordimage::{ImageError, ImageRequest, image_request, read_manifest};
use saga_calc::tool::recordimagebatch::{Batch, Outcome, Pace, Step, batch_site};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::person::Gender;
use saga_model::sagatype::SagaType;
use saga_usecases::edit::{self, EventTarget};
use saga_usecases::exchange::{self, ExportChoice, ExportFormat, Progress, ProgressUser};
use saga_usecases::media::{MediaPaths, RecordFile, known_files};
use saga_usecases::merge::{self, FamilyMerge, PersonMerge};
use saga_usecases::record_image::Kept;
use saga_usecases::tags::TagOwner;
use saga_usecases::transcription::Holder;
use saga_usecases::tree::OpenError;
use saga_usecases::{settings, transcription};

use crate::family::family_editor::{FamilyEditor, FamilyRequest, Slot, UNION};
use crate::family::model::{self as family, FamilySheet, family_of};
use crate::family::reorder_editor::ReorderEditor;
use crate::family::view as family_view;
use crate::i18n::{gramps, menu_label, tr};
use crate::media::add_record::view::AddRecord;
use crate::media::document::{self, Document};
use crate::media::document_view::{DocumentEvent, DocumentView, DrawTarget};
use crate::media::image_batch::{self, ImageBatch, Problem, Report, Wanted};
use crate::media::media_editor::{MediaEditor, MediaRequest};
use crate::media::reading::ReadingEvent;
use crate::media::thumbnails::Thumbnails;
use crate::open_tree::{OpenTree, Opened};
use crate::person::person_editor::PersonEditor;
use crate::person::relationship_view::{RelationshipEvent, RelationshipView};
use crate::person::sheet::components::actions::{
    FamilyEdit, HistoryFrame, NamesFrame, SheetEdit, SheetFrame,
};
use crate::person::sheet::components::media::MediaNav;
use crate::person::sheet::components::sources::{sourcing_color, sourcing_label};
use crate::person::sheet::components::todo::TodoFrame;
use crate::person::sheet::model::{self as sheet, PersonSheet, Sourcing};
use crate::person::sheet::view as sheet_view;
use crate::records::editor::event_editor::{EventEditor, EventOwner, EventRequest};
use crate::records::editor::frame::EditorEvent;
use crate::records::editor::sections::SectionRequest;
use crate::records::event_block::{EventPage, OpenEvent, OpenNote};
use crate::records::form_page::FormPage;
use crate::records::list::view::{ListEvent, ListView};
use crate::records::note_editor::NoteEditor;
use crate::records::record_editor::{
    AddImages, DownloadImage, NewRepository, PlaceChanged, Record, RecordEditor,
};
use crate::reports::view::ReportsView;
use crate::search::model::{self as search, Kind, SearchIndex, SearchRule};
use crate::search::view::{Preview, SearchEvent, SearchPanel};
use crate::session::{self, Tree};
use crate::shell::alert::error_dialog;
use crate::shell::editor_key::EditorKey;
use crate::shell::open_editor::{OpenEditor, Return};
use crate::shell::section::Section;
use crate::shell::welcome::dialogs::render_dialog;
use crate::start::build_label;
use crate::start::exchange_view::{ExchangeEvent, ExchangePanel, Job};
use crate::todo::components::item::Do;
use crate::todo::model::Item;
use crate::todo::view::TodoView;
use crate::tools::dupes_view::{DupesEvent, DupesView};
use crate::tools::merge_view::{
    MergeEvent, MergeModel, MergePicker, MergeView, Merges, PairPos, PickerEvent, PickerKind,
};
use crate::tools::model::ToolId;
use crate::tools::steps::ToolRequest;
use crate::tools::view::{HistoryTables, ToolsEvent, ToolsView};
use crate::tree::pedigree::Pedigree;
use crate::tree::tree_settings::WheelColors;
use crate::tree::tree_view::{TreeEdit, TreeEvent, TreeView};
use crate::ui::click::{MouseDownOut, Navigate};
use crate::ui::tags::TagMarks;
use crate::ui::{fonts, theme};

mod add_record;
mod alert;
mod assistant;
pub(crate) mod editor_key;
mod editors;
pub mod empty_tree;
mod events;
mod import_export;
mod lists;
mod media;
mod media_folder;
pub mod menus;
mod merging;
pub mod open_editor;
mod people_list;
mod person;
mod places;
mod portrait;
mod preferences;
mod rail;
mod read_fault;
mod record_images;
mod records;
mod render;
mod searching;
pub mod section;
mod sections;
pub(crate) mod sharing;
mod shown_person;
mod todo;
mod tree_file;
mod unions;
pub mod updates;
mod web_images;
mod web_search;
pub mod welcome;

pub use todo::TodoDialog;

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
                .path(crate::ui::assets::icon(icon))
                .size(px(14.))
                .text_color(rgb(theme::MUTED)),
        )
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
    /// Whether the sheet shows all the other names of someone who has many.
    pub(super) sheet_names_open: bool,
    /// Whether its panel "To do" is unfolded.
    sheet_todo_open: bool,
    /// Whether that panel shows the tasks that are done.
    sheet_tasks_done: bool,
    /// Whether it shows the history of the person's places (`crate::person::history`), what the tables have of it for the sheet shown, and the line whose panel is open.
    sheet_with_history: bool,
    sheet_history: Option<crate::person::history::SheetHistory>,
    history_open: Option<String>,
    /// A search of history on Wikidata that runs.
    history_job: Option<crate::person::history::Job>,
    /// Why the last search ended early.
    history_error: Option<String>,
    /// What answers the searches, and where the tables are: Wikidata and Saga's data directory, or a test's.
    pub history_source: crate::person::history::SourceMaker,
    pub history_path: PathBuf,
    /// Where the sheet is scrolled: back at its top when another person is shown.
    pub sheet_scroll: gpui::ScrollHandle,
    /// Where the associations of the sheet were last drawn, scrolled to when the menu "Add…" opens their form.
    sheet_associations: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    /// The bar that keeps the name of the sheet in sight.
    sheet_pinned: std::rc::Rc<crate::person::sheet::components::actions::Pinned>,
    /// The sheet's name form, when open (`crate::person::name_form`).
    pub(crate) name_form: Option<crate::person::name_form::NameForm>,
    /// The tag form of the sheet or of the page of a union, when open: whose tags, and the name typed.
    tag_form: Option<(TagOwner, Entity<InputState>)>,
    /// The sheet's association form, when open (`crate::person::association_form`).
    pub(crate) association_form: Option<crate::person::association_form::AssociationForm>,
    /// The Preferences window (D9), when open.
    pub(crate) preferences: Option<Entity<crate::preferences::view::Preferences>>,
    /// "Search on other sites…", when open, and where its sites are kept (`crate::search::web_search`): Saga's data directory, or a test's.
    pub(crate) web_search: Option<Entity<crate::search::web_search::WebSearch>>,
    pub web_search_dir: PathBuf,
    /// The window's width at the last render, for the layout of the sheet and the family view.
    viewport_width: f32,
    /// Its height, for the rail and the news of a new version.
    viewport_height: f32,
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
    pub person_map: Entity<crate::places::place_map::PlaceMap>,
    /// The same map, larger, over the sheet, when it is open; its focus, for Escape.
    pub person_map_large: Option<Entity<crate::places::place_map::PlaceMap>>,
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
    /// The tree that could not be read, the error of its storage, and whether the band that says so is shown.
    read_fault: Option<(PathBuf, SharedString, bool)>,
    /// The editors open, one over the other, with the key of their draft and where what they save goes back; the last is shown.
    pub(crate) editors: Vec<(EditorKey, OpenEditor, Return)>,
    /// The editors closed without Cancel or Save, by key: kept in memory for the session.
    pub(crate) drafts: HashMap<EditorKey, OpenEditor>,
    /// The new person's page open over the page of a union kept as a draft, by the key of that draft.
    pub(crate) drafts_over: HashMap<EditorKey, (EditorKey, OpenEditor, Return)>,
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
    /// The download of the web images (`crate::media::web_media`), and how many there were.
    pub web_batch: Option<crate::media::web_media::WebBatch>,
    pub(crate) media_move: Option<media_folder::MediaMove>,
    pub(crate) web_batches: usize,
    /// What downloads its images; a test gives its own answers. Its pace is `image_pace`.
    pub web_request: crate::media::web_media::FetchWeb,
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
    /// The welcome screen's state and the dialog over the window (D8, D28, D29, D31; `crate::shell::welcome`).
    pub(crate) welcome: Entity<welcome::Welcome>,
    /// The tree shared with other computers, or the one joined on another (`crate::sharing::collaboration`).
    pub(crate) collaboration: crate::shell::sharing::Collaboration,
    /// Where the AI assistants of this computer bring the changes of the open tree (`crate::shell::assistant`).
    assistant_door: Option<saga_net::assistant::Door>,
    /// The Tools section (D23 to D27).
    tools: Entity<ToolsView>,
    /// "Relationship with…" of the person sheet, when open.
    relationship: Option<Entity<RelationshipView>>,
    /// The Reports section (`crate::reports::view`).
    reports: Entity<ReportsView>,
    /// The find duplicates screen (D10), the merge dialog (D11, D11 bis) and the "Merge with…" search.
    pub(crate) merges: Merges,
    /// What is done with the places ticked in their list, asked over the window.
    pub(crate) places_dialog: Option<Entity<crate::places::places_view::PlacesDialog>>,
    /// The page of the places that look alike, over the list of places.
    pub(crate) alike_places: Option<Entity<crate::places::alike_view::AlikeView>>,
    /// The "To do" screen, and the dialog of one of its records or of one of the sheet's.
    todo: Entity<TodoView>,
    todo_dialog: Option<TodoDialog>,
    /// "Add a record", over the window, and what is said once one is added.
    add_record: Option<Entity<AddRecord>>,
    record_toast: Option<add_record::RecordToast>,
    record_toasts: usize,
    /// The new versions of Saga (`crate::shell::updates`).
    pub updates: updates::Updates,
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
    /// What the screens read of the open tree.
    fn open_tree(cx: &Context<Self>) -> OpenTree {
        let workspace = cx.weak_entity();
        OpenTree::new(move |cx| {
            let workspace = workspace.upgrade()?.read(cx);
            Some(Opened {
                tree: workspace.tree()?,
                person: workspace.selected(),
                family: workspace.family().map(|family| family.handle.as_str()),
            })
        })
    }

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
            let mut map = crate::places::place_map::PlaceMap::new();
            map.compact = true;
            map.inert = true;
            map
        });
        cx.subscribe_in(
            &person_map,
            window,
            |this, map, event: &crate::places::place_map::MapEvent, window, cx| {
                if let crate::places::place_map::MapEvent::Expand = event {
                    let (places, cache, download) = {
                        let map = map.read(cx);
                        (map.places().to_vec(), map.cache.clone(), map.download)
                    };
                    let large = cx.new(|cx| {
                        let mut large = crate::places::place_map::PlaceMap::new();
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
        // The tree view's settings, from its own configuration file (`crate::tree::tree_settings`).
        let tree_settings = crate::tree::tree_settings::TreeSettings::load();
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
        let collaboration = crate::shell::sharing::Collaboration::new(window, cx);
        let tree = Self::open_tree(cx);
        let reports = cx.new(|_| ReportsView::new(tree.clone()));
        let workspace = cx.weak_entity();
        let history: HistoryTables = Rc::new(move |cx| {
            let workspace = workspace.upgrade()?;
            let workspace = workspace.read(cx);
            Some((
                workspace.history_path.clone(),
                workspace.history_source.clone(),
            ))
        });
        let tools = cx.new(|cx| ToolsView::new(tree, history, window, cx));
        cx.subscribe_in(&tools, window, |this, _, event: &ToolsEvent, window, cx| {
            this.tools_event(event, window, cx);
        })
        .detach();
        let todo = cx.new(|_| TodoView::default());
        cx.subscribe_in(&todo, window, |this, _, event, window, cx| {
            this.todo_event(event, window, cx);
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
            sheet_names_open: false,
            sheet_todo_open: crate::settings::sheet_todo_open(),
            sheet_tasks_done: false,
            sheet_with_history: crate::settings::sheet_with_history(),
            sheet_history: None,
            history_open: None,
            history_job: None,
            history_error: None,
            history_source: crate::person::history::wikidata_source(),
            history_path: saga_calc::history::store::Store::default_path(),
            sheet_associations: Default::default(),
            sheet_pinned: Default::default(),
            sheet_scroll: gpui::ScrollHandle::new(),
            name_form: None,
            tag_form: None,
            association_form: None,
            preferences: None,
            web_search: None,
            web_search_dir: saga_calc::websearch::store::Store::default_dir(),
            viewport_width: 1280.,
            viewport_height: 820.,
            collaboration,
            assistant_door: None,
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
                crate::tree::pedigree::MIN_GENERATIONS,
                crate::tree::pedigree::MAX_GENERATIONS,
            ),
            status: SharedString::default(),
            read_fault: None,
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
            media_move: None,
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
            todo,
            todo_dialog: None,
            add_record: None,
            record_toast: None,
            record_toasts: 0,
            updates: updates::Updates::default(),
        }
    }
}

/// The file name of a path, for the progress title.
fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport_width = f32::from(window.viewport_size().width);
        self.viewport_height = f32::from(window.viewport_size().height);
        self.note_read_fault();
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
                .when(self.section == Section::Todo, |d| {
                    d.child(self.todo.clone())
                })
                .when(self.section == Section::Tools, |d| {
                    d.child(self.tools.clone())
                })
                .when(self.section == Section::Reports, |d| {
                    d.child(self.reports.clone())
                })
                .when(
                    self.section != Section::Search
                        && self.section != Section::Todo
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
            welcome::screen::render(self, cx).into_any_element()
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
            .children(self.render_read_fault(cx))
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
            .children(render_dialog(self, cx))
            .children(self.merges.dialog.clone())
            .children(self.merges.picker.clone())
            .children(self.places_dialog.clone())
            .children(self.todo_dialog.as_ref().map(|dialog| dialog.view()))
            .children(self.add_record.clone())
            .children(self.render_record_toast(cx))
            .children(self.web_search.clone())
            .children(self.preferences.clone())
            .children(self.render_media_move(cx))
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
