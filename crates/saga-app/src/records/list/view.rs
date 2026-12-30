//! The list screens of the rail (D12 to D16: events, places, sources with their citations and repositories, media, notes), as Gramps' list views show them (gramps/gui/views/listview.py, `ListView`, and the tree models of gramps/gui/views/treemodels/).
//!
//! What a list shows comes from a [`ListModel`], plain Rust built from the database without GPUI: its columns, its rows with their sort keys, its quick filters, the fields of Gramps' sidebar filter and the detail panel of the selected row. [`ListState`] keeps the sort, the filters, the expanded rows of a hierarchy and the rows shown, also without GPUI, so both are tested with plain `cargo test`. [`ListView`] draws them: a header with the title, the count, the tabs, "Columns" and "+ New", the quick filter chips, the rules and a text filter, the table with its sortable headers (or a grid of thumbnails), virtualised, and the detail panel on the right. It emits [`ListEvent`]s; the workspace, which owns the tree, opens the editors and deletes.
//!
//! Ported from gramps/gui/views/listview.py: the default sort on the first column shown (`ListView.sort_col`), a second click on a header reverses the order (`column_clicked`), and the delete questions and the removal of the references, which are in `saga_usecases::delete`. The column chooser follows gramps/gui/columnorder.py (show, hide and order the columns); the choice is kept for the session.

mod columns;
mod detail;
mod grid;
mod header;
mod map;
mod media_bar;
mod media_panel;
mod places;
mod rules;
mod table;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{Context, Entity, EventEmitter, Role, UniformListScrollHandle, Window, div, px, rgb};
use gpui_component::input::{InputEvent, InputState};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::media::image_batch::BatchLine;
use crate::places::migration_view::MigrationView;
use crate::places::osm_map::TileId;
use crate::places::{osm_map, place_map};
use crate::records::list::model::{Detail, ListModel, NewAction, Row};
use crate::records::list::state::ListState;
use crate::records::list::view::media_bar::MediaControls;
use crate::ui::form::link;
use crate::ui::{empty_state, fonts, theme};

// ---- Detail helpers ------------------------------------------------------

/// What a list asks of the workspace.
#[derive(Debug, Clone, PartialEq)]
pub enum ListEvent {
    /// A row was selected: the workspace builds its detail (`ListView::set_detail`).
    Selected(ObjKey, Handle),
    /// Open the object's editor (double click, or Edit in the detail panel).
    Open(ObjKey, Handle),
    /// Look at a media object in the image viewer (double click, or a click on its image in the detail panel); Edit in the detail panel opens its editor.
    View(Handle),
    /// Add an object of this kind.
    New(ObjKey),
    /// Add an object of this kind in another one: a citation in a source, a source in a repository.
    NewIn(ObjKey, (ObjKey, Handle)),
    /// The empty state's import shortcut.
    Import,
    /// The rules changed: the workspace loads the list again (`ListView::load`), which applies them.
    Reload,
    /// Delete the object, after Gramps' questions (`saga_usecases::delete`).
    Delete(ObjKey, Handle),
    /// Download the image of the record of a link and attach it to the citation `0` (`crate::media::record_image`).
    DownloadImage(Handle, String),
    /// The rows ticked changed: the workspace counts what can be done with them (`ListView::count_checked`).
    Checked,
    /// Download the images of the citations ticked (`crate::media::image_batch`).
    DownloadImages,
    /// Download the images of the media at a URL into the media folder (`crate::media::web_media`).
    DownloadWebImages,
    /// Download the image of this media, as "Download the web images" does.
    DownloadWebImage(Handle),
    /// Show the files of these media in the file manager of the system.
    ShowFiles(Vec<Handle>),
    /// Set the tag of this name on these media, or take it off them (`saga_usecases::tag_media`).
    TagMedia {
        media: Vec<Handle>,
        name: String,
        on: bool,
    },
    /// Delete these media, after one question (`saga_usecases::delete::delete_media_question`).
    DeleteMedia(Vec<Handle>),
    /// Give the tag "Record" to the media of records without it (`saga_usecases::record_image::tag_records`).
    TagRecords,
    /// Stop the batch of images after the one under way.
    StopImages,
    /// Take off the summary of the batch.
    CloseImages,
    /// Read the handwriting of this media object's image (`crate::media::reading`), for the record of this citation.
    ReadImage(Handle, Handle),
    /// Give the citation this record number (`saga_usecases::edit::save_record_number`).
    SetRecordNumber(Handle, String),
    /// Open the tool "Tidy the places" (`crate::places::places_view`).
    TidyPlaces,
    /// Open the page of the places that look alike (`crate::places::alike_view`).
    AlikePlaces,
    /// Merge the places ticked, delete those that nothing uses, or put them in another place, after a dialog (`crate::places::places_view`).
    Places(crate::places::places_view::Action),
    /// "+ Add files" of the media list: choose files, one media object each (`saga_usecases::media::add_files`).
    AddFiles,
}

/// A list screen.
pub struct ListView {
    model: Box<dyn ListModel>,
    pub state: ListState,
    filter: Entity<InputState>,
    rule_input: Entity<InputState>,
    scroll: UniformListScrollHandle,
    selected: Option<Handle>,
    /// A record image being downloaded for the selected citation.
    pub downloading: bool,
    /// The images a batch would download for the rows ticked.
    pub images_ready: usize,
    /// What can be done with the places ticked.
    pub places_choice: saga_usecases::places::Choice,
    /// The batch of images running, or its summary.
    pub batch: Option<BatchLine>,
    detail: Option<Detail>,
    /// The record number being typed in a citation's panel, and whether its field is shown.
    pub number_input: Entity<InputState>,
    pub number_open: bool,
    /// "Details" of a citation's panel is open; it stays so from one citation to the next.
    pub details_open: bool,
    /// What the media screen has open: its menus, its tags.
    media: MediaControls,
    /// The tree can be written: "+ New", Edit and Delete are shown.
    writable: bool,
    /// The rows were loaded since the tree last changed.
    loaded: bool,
    /// The columns of each tab, in order, each shown or not; a tab not here has the model's.
    layouts: HashMap<usize, Vec<(usize, bool)>>,
    /// The column chooser is open.
    chooser: bool,
    /// The "+ Rule" form is open, on this field.
    rule_form: Option<usize>,
    /// The rules of the tab shown: `(field, text)`, one per field.
    rules: Vec<(usize, String)>,
    /// The rules changed since they were applied.
    rules_dirty: bool,
    /// The cards per row of the grid, from the last drawing.
    grid_columns: usize,
    /// Counts the loads, so that a late thumbnail job does not touch newer rows.
    generation: usize,
    /// The zoom of the place's map.
    pub map_zoom: u8,
    /// The map tiles at hand, and those asked for.
    map_tiles: HashMap<TileId, PathBuf>,
    map_asked: HashSet<TileId>,
    /// Where the map tiles are kept: `osm_map::default_cache()`; a test puts its own.
    pub map_cache: PathBuf,
    /// Map tiles are downloaded; a test takes only those of its cache.
    pub map_download: bool,
    /// The map of the tab, when it is one, and the places it may show.
    map: Option<Entity<place_map::PlaceMap>>,
    map_places: Option<HashMap<Handle, place_map::MapPlace>>,
    /// The tab of the migrations, once shown, and the person chosen there; the home person otherwise.
    migrations: Option<Entity<MigrationView>>,
    migrations_of: Option<Handle>,
}

impl EventEmitter<ListEvent> for ListView {}

impl ListView {
    pub fn new(model: Box<dyn ListModel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(model.placeholder()));
        cx.subscribe_in(&filter, window, |this, state, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                let text = state.read(cx).value().to_string();
                this.state.set_text(&text);
                cx.notify();
            }
        })
        .detach();
        let rule_input = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(
            &rule_input,
            window,
            |this, state, event: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let text = state.read(cx).value().to_string();
                    if let Some(field) = this.rule_form {
                        this.add_rule(field, &text, cx);
                    }
                }
            },
        )
        .detach();
        let number_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr("Record number")));
        cx.subscribe_in(
            &number_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.save_number(cx);
                }
            },
        )
        .detach();
        ListView {
            media: MediaControls::new(window, cx),
            model,
            number_input,
            number_open: false,
            details_open: false,
            state: ListState::default(),
            filter,
            rule_input,
            scroll: UniformListScrollHandle::new(),
            selected: None,
            downloading: false,
            images_ready: 0,
            places_choice: Default::default(),
            batch: None,
            detail: None,
            writable: false,
            loaded: false,
            layouts: HashMap::new(),
            chooser: false,
            rule_form: None,
            rules: Vec::new(),
            rules_dirty: false,
            grid_columns: 4,
            generation: 0,
            map_zoom: osm_map::ZOOM,
            map_tiles: HashMap::new(),
            map_asked: HashSet::new(),
            map_cache: osm_map::default_cache(),
            map_download: true,
            map: None,
            map_places: None,
            migrations: None,
            migrations_of: None,
        }
    }

    pub fn model(&self) -> &dyn ListModel {
        self.model.as_ref()
    }

    /// The tree changed, or another was opened: the rows are loaded again when the list is shown.
    pub fn invalidate(&mut self) {
        self.loaded = false;
    }

    /// Load the rows from `db` if the tree changed since the last load, apply the rules if they changed, and build the detail of the selected row. The first load sorts on the first column shown, as Gramps' views open (`ListView.sort_col`).
    pub fn load(&mut self, db: &DbGeneric, writable: bool, cx: &mut Context<Self>) {
        self.writable = writable;
        let reloaded = !self.loaded;
        if reloaded {
            let started = std::time::Instant::now();
            let rows = self.model.load(db);
            log::info!(
                "{} rows of {} loaded in {} ms",
                rows.len(),
                self.model.title(),
                started.elapsed().as_millis()
            );
            if self.state.sort.is_none() {
                self.state.sort = self.shown_columns().first().map(|&c| (c, false));
            }
            self.state.rows = rows;
            self.state.hierarchy = self.model.hierarchy();
            self.state.checks_alone = self.model.checks_alone();
            self.sync_media();
            self.map_places = self.model.map_places(db);
            self.load_migrations(db, cx);
            self.loaded = true;
            self.generation += 1;
            self.make_thumbnails(cx);
        }
        if reloaded || self.rules_dirty {
            self.rules_dirty = false;
            self.state.keep = self.apply_rules(db);
            self.state.update();
        }
        if reloaded && self.model.checkable() {
            self.state.sync_checks();
            self.count_checked(db);
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|h| !self.state.rows.iter().any(|r| &r.handle == h))
        {
            self.selected = None;
        }
        self.detail = self
            .selected
            .as_ref()
            .and_then(|h| self.model.detail(db, h));
        if reloaded {
            // A download ends with a change of the tree: its button comes back.
            self.downloading = false;
        }
        cx.notify();
    }

    /// The objects of the rows ticked.
    pub fn checked_objects(&self) -> Vec<(ObjKey, Handle)> {
        let key = self.model.key();
        self.state
            .rows
            .iter()
            .filter(|r| self.state.checked.contains(&r.handle))
            .map(|r| (r.kind.unwrap_or(key), r.handle.clone()))
            .collect()
    }

    /// The rows ticked, in the order of the list.
    pub fn checked_handles(&self) -> Vec<Handle> {
        self.checked_objects().into_iter().map(|(_, h)| h).collect()
    }

    /// Untick every row.
    pub fn clear_checks(&mut self, cx: &mut Context<Self>) {
        self.state.checked.clear();
        self.state.sync_checks();
        cx.emit(ListEvent::Checked);
        cx.notify();
    }

    /// Count what can be done with the rows ticked: the images a batch would download, or the places to merge or delete.
    pub fn count_checked(&mut self, db: &DbGeneric) {
        if self.model.key() == ObjKey::Media {
            return;
        }
        if self.model.key() == ObjKey::Place {
            let handles = self.checked_handles();
            self.places_choice = saga_usecases::places::Choice::of(db, &handles);
            return;
        }
        self.images_ready = if self.state.checked.is_empty() {
            0
        } else {
            crate::media::image_batch::selection(db, &self.checked_objects())
                .wanted
                .len()
        };
    }

    /// Forget the rows: the tree was closed.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.state.set_rows(Vec::new(), self.model.hierarchy());
        self.state.sync_checks();
        self.images_ready = 0;
        self.selected = None;
        self.detail = None;
        self.migrations = None;
        self.migrations_of = None;
        self.loaded = false;
        self.rules.clear();
        self.state.keep = None;
        cx.notify();
    }

    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn detail(&self) -> Option<&Detail> {
        self.detail.as_ref()
    }

    /// Select a row; the workspace answers with its detail.
    pub fn select(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.selected = Some(handle.to_owned());
        self.number_open = false;
        self.media.tagging = false;
        cx.emit(ListEvent::Selected(self.row_key(handle), handle.to_owned()));
        cx.notify();
    }

    /// Show the field of the record's number, with the number it has.
    pub fn edit_number(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let number = self
            .detail
            .as_ref()
            .and_then(|d| d.record.as_ref())
            .and_then(|r| r.number.clone())
            .unwrap_or_default();
        self.number_input.update(cx, |state, cx| {
            state.set_value(number, window, cx);
            state.focus(window, cx);
        });
        self.number_open = true;
        cx.notify();
    }

    /// Ask to save the number typed.
    pub fn save_number(&mut self, cx: &mut Context<Self>) {
        if !self.number_open {
            return;
        }
        self.number_open = false;
        if let Some(handle) = self.selected.clone() {
            let number = self.number_input.read(cx).value().trim().to_owned();
            cx.emit(ListEvent::SetRecordNumber(handle, number));
        }
        cx.notify();
    }

    pub fn set_detail(&mut self, detail: Option<Detail>, cx: &mut Context<Self>) {
        self.detail = detail;
        self.downloading = false;
        cx.notify();
    }

    /// Show every row again.
    fn remove_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.state.text.clear();
        self.state.tags.clear();
        self.state.set_filter(0);
        if !self.rules.is_empty() {
            self.rules.clear();
            self.rules_dirty = true;
            cx.emit(ListEvent::Reload);
        }
        cx.notify();
    }

    /// Show another tab: its rows are loaded by the next `load`; the rules, which are the fields of another sidebar filter, are dropped.
    pub fn set_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.model.set_tab(tab);
        let before = std::mem::take(&mut self.state);
        if self.model.key() == ObjKey::Media {
            // The same media, drawn otherwise: what is chosen stays.
            self.state.filter = before.filter;
            self.state.text = before.text;
            self.state.tags = before.tags;
            self.state.checked = before.checked;
        }
        self.images_ready = 0;
        self.selected = None;
        self.detail = None;
        self.loaded = false;
        self.rules.clear();
        self.rule_form = None;
        self.chooser = false;
        cx.emit(ListEvent::Selected(self.model.key(), String::new()));
        cx.notify();
    }

    // ---- Columns (gramps/gui/columnorder.py) ----

    // ---- Rules (Gramps' sidebar filters) ----

    fn new_event(&self) -> ListEvent {
        if self.model.adds_files() {
            ListEvent::AddFiles
        } else {
            ListEvent::New(self.model.key())
        }
    }

    /// The row selected, if it is loaded.
    fn selected_row(&self) -> Option<&Row> {
        let handle = self.selected.as_deref()?;
        self.state.rows.iter().find(|r| r.handle == handle)
    }

    /// The kind of object of the row `handle`: its own, else the model's.
    pub fn row_key(&self, handle: &str) -> ObjKey {
        self.state
            .rows
            .iter()
            .find(|r| r.handle == handle)
            .and_then(|r| r.kind)
            .unwrap_or_else(|| self.model.key())
    }

    /// The event of a "+ New" button.
    fn action_event(&self, action: &NewAction) -> ListEvent {
        match &action.parent {
            _ if self.model.adds_files() => ListEvent::AddFiles,
            Some(parent) => ListEvent::NewIn(action.key, parent.clone()),
            None => ListEvent::New(action.key),
        }
    }
}

impl Render for ListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_tiles(cx);
        let empty = self.loaded && self.state.rows.is_empty();
        let migrations = self
            .migrations
            .clone()
            .filter(|_| self.model.shows_migrations());
        let detail = !empty && migrations.is_none();
        let body = if empty {
            let state = self.model.empty();
            let writable = self.writable;
            let new_event = self.new_event();
            empty_state::render(
                &state,
                writable.then(|| {
                    Box::new(cx.listener(move |_, _, _, cx| cx.emit(new_event.clone())))
                        as empty_state::Action
                }),
                writable.then(|| {
                    Box::new(cx.listener(|_, _, _, cx| cx.emit(ListEvent::Import)))
                        as empty_state::Action
                }),
            )
            .into_any_element()
        } else {
            let grid = self.model.grid();
            let map = self.sync_map(cx);
            let content = if let Some(view) = migrations {
                view.into_any_element()
            } else if let Some(map) = map {
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .mx_6()
                    .mb_4()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .overflow_hidden()
                    .child(map)
                    .into_any_element()
            } else if self.state.visible.is_empty() {
                // The filter, the quick filter or the rules leave nothing: say so, where an empty table read as a list still loading.
                div()
                    .id("list-no-result")
                    .debug_selector(|| "list-no-result".to_owned())
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .pt_16()
                    .gap_2()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(20.))
                            .child(tr("No result")),
                    )
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(tr("Nothing in this list matches the filter.")),
                    )
                    .child(link("list-show-all", tr("Remove the filters")).on_click(
                        cx.listener(|this, _, window, cx| this.remove_filters(window, cx)),
                    ))
                    .into_any_element()
            } else if grid {
                self.render_grid(window, cx).into_any_element()
            } else {
                self.render_table(cx).into_any_element()
            };
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(self.render_header(cx))
                .children(self.batch.as_ref().map(|b| self.render_batch(b, cx)))
                .children(self.render_alike_line(cx))
                .children(self.render_web_band(cx))
                .child(content)
                // Under the rows: over them, it would move them away from the pointer at the first tick.
                .children(self.render_places_bar(cx))
                .when(self.chooser && !grid, |d| d.child(self.render_chooser(cx)))
                .when_some(self.rule_form, |d, field| {
                    d.child(self.render_rule_form(field, cx))
                })
                .into_any_element()
        };
        div()
            .id("list-view")
            .role(Role::Main)
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(body)
            .when(detail, |d| d.child(self.render_detail(cx)))
    }
}
