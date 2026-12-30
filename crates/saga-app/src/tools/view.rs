//! The Tools section (D23 to D27): the windows of the tools of gramps/plugins/tool/ over `saga_calc::tool`.
//!
//! The rail's Tools entry shows the tools grouped by what one comes to do (`crate::tools::model::grouped`), each with its name and description: Saga's own list, by decision of the user (`port/notes.md`, M9). A tool opens its screen beside the list. The screens port the windows of the tools:
//! - D23 and D24, "Check and Repair Database" (gramps/plugins/tool/check.py, `Check` and `CheckReport`): Saga's own course (`crate::tools::repair`): the list of the verifications, Verify, which changes nothing, the corrections proposed one by one, then, once the user agrees, a backup, the corrections, the three rebuilds (rebuild.py, rebuildrefmap.py, rebuildgenderstat.py), and the list of what was done;
//! - D25, "Verify the Data" (gramps/plugins/tool/verify.py and verify.glade, `Verify` and `VerifyResults`): the options with Gramps' defaults, the warnings grouped by message with their marks, kept between runs (`load_ignored`, `save_ignored`); a double click opens the person or family;
//! - D26, "Find database loop" (gramps/plugins/tool/findloop.py, `FindLoop`), run and shown with "Verify the Data": the rows, Open the family, Show in the tree;
//! - D27, "Remove Unused Objects" (gramps/plugins/tool/removeunused.py, `RemoveUnused`): the seven tables, Find, the marks, a double click opens the object, the marked ones removed in one undoable transaction;
//! - "Find duplicate records", a Saga addition (`saga_calc::tool::duplicaterecords`): the citations that are surely one record, those to check and those of a view without a number, side by side, each with a tick box; Merge merges those ticked in one undoable transaction;
//! - "Duplicate media", a Saga addition, in `crate::tools::view::duplicate_media_screen`;
//! - "Compare with another tree", a Saga addition, in `crate::tools::view::compare_screen`;
//! - "Link the browser", a Saga addition, in `crate::tools::browser` and `crate::tools::view::browser_screen`;
//! - "Normalise sources from web links", a Saga addition (`saga_calc::tool::normalizesources`): the preview of what a run creates, changes and removes, repository by repository and register by register, each with a tick box; Apply writes what is ticked in one undoable transaction;
//! - "Correct the names", a Saga addition (`saga_calc::tool::normalizenames`): how to write the surnames and the given names, then each writing that changes with what it becomes, with a tick box; Apply writes what is ticked in one undoable transaction;
//! - "Normalise places", a Saga addition (`saga_calc::tool::normalizeplaces`): the communes looked up on Wikidata on a thread of their own (the tree is read before, on the window's thread), then the preview of the hierarchy, place by place, each place and each merge with a tick box, the doubtful merges unticked; Apply writes what is ticked in one undoable transaction.
//!
//! The work runs in the workspace (`crate::shell`), on the window's thread since `DbGeneric` is not `Send`, one step at a time with a pause between steps so that the progress draws; this view shows the state and says what the user asked ([`ToolsEvent`]). [`run`] does one step on the open tree. Deviations are recorded in `port/notes.md`, M7, batch 12.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, ClickEvent, ClipboardItem, Context, EventEmitter, FontWeight, PathPromptOptions, Role,
    SharedString, UniformListScrollHandle, Window, div, prelude::*, px, rgb, uniform_list,
};
use saga_calc::tool::check::{Checked, Finding};
use saga_calc::tool::duplicaterecords::{self, GroupKind};
use saga_calc::tool::findloop::LoopRow;
use saga_calc::tool::geneanet::{Action, Place};
use saga_calc::tool::normalizenames::{self as names, Case, Part};
use saga_calc::tool::normalizeplaces::{self as places, Collected, NodeKind, Resolution};
use saga_calc::tool::verify::VerifyOptions;
use saga_calc::tool::wikidata::{LookupError, LookupStatus};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::sagatype::SagaType;
use saga_net::wikidata::WikidataLookup;
use saga_usecases::exchange::type_name;

use crate::failure::Failure;
use crate::i18n::{gramps, menu_label, tr};
use crate::open_tree::OpenTree;
use crate::tools::components::parts::row;
use crate::tools::components::progress::history_progress;
use crate::tools::lookup::{LookupMaker, wikidata_maker};
use crate::tools::model::duplicate_media::{Done as MediaDone, DuplicateMediaModel};
use crate::tools::model::geneanet::{GeneanetModel, GeneanetRow};
use crate::tools::model::names::NamesModel;
use crate::tools::model::places::{
    PlacesModel, PlacesRow, PlacesTab, lookup_progress, places_options,
};
use crate::tools::model::records::{RecordsModel, RecordsRow};
use crate::tools::model::sources::{NormalizeModel, NormalizeRow, NormalizeTab};
use crate::tools::model::transcriptions::TranscriptionsModel;
use crate::tools::model::unused::{UNUSED_DEFAULTS, UNUSED_LABELS, UnusedModel, unused_key};
use crate::tools::model::verify::{VerifyModel, verify_key};
use crate::tools::model::{self as tools, ToolId};
use crate::tools::repair;
use crate::tools::steps::ToolRequest;
use crate::tools::view::browser_state::BrowserState;
use crate::tools::view::compare_screen::CompareState;
use crate::ui::checkbox::checkbox;
use crate::ui::form::{button, chip, label};
use crate::ui::text::muted;
use crate::ui::{fonts, theme};

pub(crate) mod browser_screen;
mod browser_state;
mod check_screen;
pub(crate) mod compare_screen;
mod duplicate_media_screen;
mod files_screen;
mod geneanet_screen;
mod history_screen;
mod names_screen;
mod overview;
mod places_screen;
mod records_screen;
pub(crate) mod runner;
mod sources_screen;
mod transcriptions_screen;
mod unused_screen;
mod verify_screen;

/// What the screen asks of the workspace.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolsEvent {
    /// Run these steps, one after the other, with [`run`].
    Run(Vec<ToolRequest>),
    /// Open an object (a double click on a row).
    Open(ObjKey, Handle),
    /// See what this citation cites: its images, else its web page, else the citation itself.
    ViewCitation(Handle),
    /// See this media object's image.
    ViewMedia(Handle),
    /// Open the backup made before the repair, in place of the tree.
    OpenBackup(PathBuf),
    /// Open the family with this Gramps ID (`FindLoop.rowactivated_cb`).
    OpenFamily(String),
    /// Show the person with this Gramps ID in the tree view.
    ShowInTree(String),
    /// "Find Possible Duplicate People": the duplicates screen (D10).
    FindDuplicates,
    /// The browser sent someone: show them.
    ShowReceived,
    /// Show the person with this handle.
    ShowPerson(Handle),
    /// Undo the last change of the tree.
    Undo,
    /// Go back to the places, from which "Tidy the places" was opened.
    ShowPlaces,
}

/// A run in progress.
#[derive(Debug, Clone)]
pub struct Running {
    pub tool: ToolId,
    pub text: String,
    /// The step running, counted from 1, and the number of steps.
    pub step: usize,
    pub steps: usize,
    pub started: Instant,
}

/// What "Repair the tree" shows once it has run.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckDone {
    /// The corrections proposed, or made.
    pub checked: Checked,
    /// Whether they were made.
    pub repaired: bool,
    /// The tree changed since the verification: the list may be out of date.
    pub stale: bool,
    /// Whether the indexes were rebuilt.
    pub rebuilt: bool,
    pub took: Duration,
}

/// The screen shown beside the list of tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The tools with their descriptions.
    Overview,
    Tool(ToolId),
}

/// The row height of the lists.
const ROW: f32 = 34.;

/// A row of the verify list: a group (with its warnings shown) or a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VerifyItem {
    Group(usize, usize),
    Row(usize),
}

/// Gives the file of the tables of history and the maker of their source; `None` once the main window is closed.
pub type HistoryTables = Rc<dyn Fn(&App) -> Option<(PathBuf, crate::person::history::SourceMaker)>>;

/// The Tools section.
pub struct ToolsView {
    pub(crate) tree: OpenTree,
    /// Where the tables of the history of the places are, and what makes their source.
    history_tables: HistoryTables,
    pub screen: Screen,
    /// "Tidy the places" was opened from the places: a link goes back to them.
    pub from_places: bool,
    pub running: Option<Running>,
    /// The backup made before the last repair: its file and the time, or why it failed.
    pub backup_result: Option<Result<(PathBuf, String), Failure>>,
    pub check: Option<CheckDone>,
    /// Whether the verifications without a problem are listed too.
    check_others: bool,
    pub verify_options: VerifyOptions,
    pub verify: Option<VerifyModel>,
    /// The file of the marks of the tree verified.
    pub verify_marks: Option<PathBuf>,
    /// The verify groups shown open.
    expanded: HashSet<usize>,
    verify_scroll: UniformListScrollHandle,
    pub loops: Option<Vec<LoopRow>>,
    pub loop_selected: Option<usize>,
    pub unused_options: [bool; 7],
    pub unused: Option<UnusedModel>,
    unused_scroll: UniformListScrollHandle,
    /// The preview of "Normalise sources from web links".
    pub normalize: Option<NormalizeModel>,
    /// The groups of "Find duplicate records", and the kind shown.
    pub records: Option<RecordsModel>,
    pub records_kind: GroupKind,
    records_scroll: UniformListScrollHandle,
    /// The groups of "Duplicate media", what the last run did, and the number of the search, so that the answer of a former one is left out.
    pub duplicate_media: Option<DuplicateMediaModel>,
    pub media_done: Option<MediaDone>,
    media_search: usize,
    /// The file of "Add the images from Geneanet".
    pub geneanet: Option<GeneanetModel>,
    geneanet_scroll: UniformListScrollHandle,
    /// "Link the browser".
    pub browser: BrowserState,
    /// "Compare with another tree".
    pub compare: CompareState,
    /// What the preview's panel lists.
    pub normalize_tab: NormalizeTab,
    normalize_scroll: UniformListScrollHandle,
    /// How "Correct the names" writes them, its preview, and the part shown.
    pub names_options: names::Options,
    pub names: Option<NamesModel>,
    pub names_part: Part,
    names_scroll: UniformListScrollHandle,
    /// The preview of "Tidy the transcriptions".
    pub transcriptions: Option<TranscriptionsModel>,
    /// The list of "Tidy the files".
    pub files: Option<saga_usecases::tidy_media_files::Plan>,
    files_scroll: UniformListScrollHandle,
    /// The preview of "Normalise places".
    pub places: Option<PlacesModel>,
    pub places_tab: PlacesTab,
    places_scroll: UniformListScrollHandle,
    /// The lookup running on its thread: the readings done and to do.
    pub places_lookup: Option<LookupStatus>,
    /// Look up in the cache only.
    pub places_offline: bool,
    /// Makes the lookup.
    pub places_maker: LookupMaker,
    /// "Preload the history of the places": the areas of the tree with what the tables have, the search that runs and what the last one did.
    pub history: Option<Vec<crate::person::history::AreaRow>>,
    history_job: Option<crate::person::history::Job>,
    pub history_outcome: Option<Result<saga_calc::history::fetch::Outcome, Failure>>,
    /// The text Gramps shows at the end of the simple tools: title and message, by tool.
    pub messages: HashMap<ToolId, (String, String)>,
    /// The error that stopped the last run, by tool.
    pub errors: HashMap<ToolId, String>,
    /// The tree the results belong to: another tree forgets them.
    for_tree: Option<PathBuf>,
}

impl EventEmitter<ToolsEvent> for ToolsView {}

impl ToolsView {
    pub fn new(
        tree: OpenTree,
        history_tables: HistoryTables,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        ToolsView {
            tree,
            history_tables,
            screen: Screen::Overview,
            from_places: false,
            running: None,
            backup_result: None,
            check: None,
            check_others: false,
            verify_options: VerifyOptions::default(),
            verify: None,
            verify_marks: None,
            expanded: HashSet::new(),
            verify_scroll: UniformListScrollHandle::new(),
            loops: None,
            loop_selected: None,
            unused_options: UNUSED_DEFAULTS,
            unused: None,
            unused_scroll: UniformListScrollHandle::new(),
            records: None,
            records_kind: GroupKind::Same,
            records_scroll: UniformListScrollHandle::new(),
            duplicate_media: None,
            media_done: None,
            media_search: 0,
            geneanet: None,
            geneanet_scroll: UniformListScrollHandle::new(),
            browser: BrowserState::new(window, cx),
            compare: CompareState::new(window, cx),
            normalize: None,
            normalize_tab: NormalizeTab::Preview,
            normalize_scroll: UniformListScrollHandle::new(),
            names_options: names::Options::default(),
            names: None,
            names_part: Part::Surname,
            names_scroll: UniformListScrollHandle::new(),
            transcriptions: None,
            files: None,
            files_scroll: UniformListScrollHandle::new(),
            places: None,
            places_tab: PlacesTab::Preview,
            places_scroll: UniformListScrollHandle::new(),
            places_lookup: None,
            places_offline: false,
            places_maker: wikidata_maker(),
            history: None,
            history_job: None,
            history_outcome: None,
            messages: HashMap::new(),
            errors: HashMap::new(),
            for_tree: None,
        }
    }

    /// Another tree is open: the results of the last runs are forgotten.
    fn reset(&mut self) {
        self.screen = Screen::Overview;
        self.running = None;
        self.backup_result = None;
        self.check = None;
        self.verify = None;
        self.verify_marks = None;
        self.expanded.clear();
        self.loops = None;
        self.loop_selected = None;
        self.unused = None;
        self.records = None;
        self.duplicate_media = None;
        self.media_done = None;
        self.media_search += 1;
        self.geneanet = None;
        self.browser.reset();
        self.compare.reset();
        self.normalize = None;
        self.names = None;
        self.transcriptions = None;
        self.files = None;
        self.places = None;
        self.history = None;
        self.history_outcome = None;
        self.places_lookup = None;
        self.messages.clear();
        self.errors.clear();
    }

    /// Open a tool's screen. "Find Possible Duplicate People" opens D10 instead.
    pub fn open(&mut self, tool: ToolId, cx: &mut Context<Self>) {
        if tool == ToolId::FindDuplicates {
            cx.emit(ToolsEvent::FindDuplicates);
            return;
        }
        self.screen = Screen::Tool(tool);
        self.from_places = false;
        if tool == ToolId::History {
            self.refresh_history(cx);
        }
        self.show_browser_code(tool == ToolId::Browser, cx);
        cx.notify();
    }

    /// Ask the workspace to run steps.
    pub fn request(&mut self, steps: Vec<ToolRequest>, cx: &mut Context<Self>) {
        if self.running.is_some() || steps.is_empty() {
            return;
        }
        let tool = steps[0].tool();
        self.errors.remove(&tool);
        self.running = Some(Running {
            tool,
            text: steps[0].progress_text(),
            step: 0,
            steps: steps.len(),
            started: Instant::now(),
        });
        cx.emit(ToolsEvent::Run(steps));
        cx.notify();
    }

    /// The steps of "Make the corrections": the backup first, the corrections, then the rebuilds.
    pub fn repair_steps(&self) -> Vec<ToolRequest> {
        vec![
            ToolRequest::Backup,
            ToolRequest::Repair,
            ToolRequest::Rebuild,
        ]
    }

    /// The steps of Run for "Find inconsistencies": the loops, then the rules of "Verify the Data".
    pub fn verify_steps(&self) -> Vec<ToolRequest> {
        vec![
            ToolRequest::FindLoop,
            ToolRequest::Verify(self.verify_options.clone()),
        ]
    }

    /// A step starts: the progress says so.
    pub fn step_started(&mut self, request: &ToolRequest, cx: &mut Context<Self>) {
        match &mut self.running {
            Some(running) => {
                running.step += 1;
                running.text = request.progress_text();
            }
            None => {
                self.running = Some(Running {
                    tool: request.tool(),
                    text: request.progress_text(),
                    step: 1,
                    steps: 1,
                    started: Instant::now(),
                })
            }
        }
        if *request == ToolRequest::Backup {
            self.backup_result = None;
        }
        cx.notify();
    }

    /// The run ended (all its steps, or one that stopped it).
    pub fn finished(&mut self, cx: &mut Context<Self>) {
        self.running = None;
        cx.notify();
    }

    fn took(&self) -> Duration {
        self.running
            .as_ref()
            .map(|r| r.started.elapsed())
            .unwrap_or_default()
    }

    /// Save the marks of "Verify the Data" (`VerifyResults.close` saves them; Saga at each change).
    fn save_marks(&self) {
        if let (Some(model), Some(path)) = (&self.verify, &self.verify_marks)
            && !crate::tools::model::verify::save_ignored(path, &model.ignores())
        {
            log::warn!("cannot write the marks file {}", path.display());
        }
    }

    // ---- Changes of the lists, for the view and the tests --------------

    /// Toggle a warning's mark (`selection_toggled`).
    pub fn toggle_verify(&mut self, row: usize, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.verify {
            model.toggle(row);
        }
        self.save_marks();
        cx.notify();
    }

    /// Toggle a group's mark: all its warnings.
    pub fn toggle_verify_group(&mut self, group: usize, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.verify {
            model.toggle_group(group);
        }
        self.save_marks();
        cx.notify();
    }

    /// Mark all, Unmark all, Invert marks of the verify list.
    pub fn verify_marks_all(&mut self, mark: Option<bool>, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.verify {
            match mark {
                Some(mark) => model.mark_all(mark),
                None => model.invert(),
            }
        }
        self.save_marks();
        cx.notify();
    }

    /// "Hide marked", "Show all".
    pub fn set_hide_marked(&mut self, hide: bool, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.verify {
            model.hide_marked = hide;
        }
        cx.notify();
    }

    /// Mark all, Unmark all, Invert marks, or toggle one row, of the unused list.
    pub fn unused_marks(&mut self, row: Option<usize>, mark: Option<bool>, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.unused {
            match (row, mark) {
                (Some(row), _) => model.toggle(row),
                (None, Some(mark)) => model.mark_all(mark),
                (None, None) => model.invert(),
            }
        }
        cx.notify();
    }

    /// Tick or untick a repository or a register of the preview.
    pub fn toggle_normalize(&mut self, row: NormalizeRow, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.normalize {
            model.toggle(row);
        }
        cx.notify();
    }

    /// Tick or untick a place or a merge of the preview.
    pub fn toggle_places(&mut self, row: PlacesRow, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.places {
            model.toggle(row);
        }
        cx.notify();
    }

    /// Look the communes of the flat places up, on a thread of their own; the preview follows.
    pub fn start_places_lookup(&mut self, collected: Collected, cx: &mut Context<Self>) {
        let status = LookupStatus::default();
        self.places_lookup = Some(status.clone());
        self.places = None;
        let maker = self.places_maker.clone();
        let offline = self.places_offline;
        let candidates = collected.candidates.clone();
        let rx = crate::background::thread(move || {
            let mut lookup = maker(offline);

            places::resolve(&candidates, lookup.as_mut(), &status)
        });
        cx.spawn(async move |this, cx| {
            let result =
                match crate::background::answer(&rx, Duration::from_millis(200), cx, |cx| {
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .await
                {
                    Some(answer) => answer,
                    None => Err(LookupError::Other(tr("The lookup stopped."))),
                };
            let _ = this.update(cx, |v, cx| v.finish_places_lookup(&collected, result, cx));
        })
        .detach();
        cx.notify();
    }

    /// The lookup ended: the preview, or the error.
    pub fn finish_places_lookup(
        &mut self,
        collected: &Collected,
        result: Result<Resolution, LookupError>,
        cx: &mut Context<Self>,
    ) {
        let tool = ToolId::NormalizePlaces;
        self.places_lookup = None;
        match result {
            Ok(resolution) => {
                let plan = places::build_plan(collected, &resolution, &places_options());
                self.places = Some(PlacesModel::new(plan));
                self.places_tab = PlacesTab::Preview;
                self.messages.remove(&tool);
            }
            Err(error) => {
                self.errors.insert(
                    tool,
                    format!(
                        "{}\n{}",
                        crate::tools::model::places::lookup_error_text(&error),
                        tr("Tick “Use only the answers kept from earlier runs” to work without Wikidata.")
                    ),
                );
            }
        }
        cx.notify();
    }

    fn verify_items(&self) -> Vec<VerifyItem> {
        let Some(model) = &self.verify else {
            return Vec::new();
        };
        let mut items = Vec::new();
        for (group, rows) in model.visible() {
            items.push(VerifyItem::Group(group, rows.len()));
            if self.expanded.contains(&group) {
                items.extend(rows.into_iter().map(VerifyItem::Row));
            }
        }
        items
    }
}

// ---- Drawing --------------------------------------------------------------

/// What the screens show of the open tree.
pub(crate) struct TreeInfo {
    pub(crate) readonly: bool,
    pub(crate) path: PathBuf,
}

/// "Jean Durand (1872–1939)", with the years that are known.
fn with_years(name: String, (birth, death): (i64, i64)) -> String {
    let year = |year: i64| match year {
        0 => String::new(),
        year => year.to_string(),
    };
    match (birth, death) {
        (0, 0) => name,
        _ => format!("{name} ({}–{})", year(birth), year(death)),
    }
}

/// The button that looks for the problems, and changes nothing.
fn verify_button(
    msgid: &str,
    primary: bool,
    cx: &mut Context<ToolsView>,
) -> gpui::Stateful<gpui::Div> {
    button("check-run", tr(msgid), primary).on_click(cx.listener(|this, _, _, cx| {
        this.backup_result = None;
        this.request(vec![ToolRequest::Check], cx);
    }))
}

impl Render for ToolsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let info = self.tree_info(cx);
        let tree = info.as_ref().map(|info| info.path.clone());
        if tree != self.for_tree {
            if self.for_tree.is_some() {
                self.reset();
            }
            self.for_tree = tree;
        }
        let main = match (self.screen, &info) {
            (_, None) => div().into_any_element(),
            (Screen::Overview, Some(_)) => self.render_overview(cx),
            (Screen::Tool(tool), Some(info)) => match tool {
                ToolId::Check => self.render_check(info, cx),
                ToolId::Verify => self.render_verify(cx),
                ToolId::RemoveUnused => self.render_unused(info, cx),
                ToolId::NormalizeNames => self.render_names(info, cx),
                ToolId::NormalizeSources => self.render_normalize(info, cx),
                ToolId::Geneanet => self.render_geneanet(info, cx),
                ToolId::History => self.render_history(cx),
                ToolId::Transcriptions => self.render_transcriptions(info, cx),
                ToolId::Files => self.render_files(info, cx),
                ToolId::NormalizePlaces => self.render_places(info, cx),
                ToolId::DuplicateRecords => self.render_records(info, cx),
                ToolId::DuplicateMedia => self.render_duplicate_media(info, cx),
                ToolId::Browser => self.render_browser(info, window, cx),
                ToolId::CompareTrees => self.render_compare(info, window, cx),
                ToolId::FindDuplicates => self.render_overview(cx),
            },
        };
        let back =
            (self.from_places && self.screen == Screen::Tool(ToolId::NormalizePlaces)).then(|| {
                // In a row, so that only its text answers to a click.
                div().flex().mb_3().child(
                    crate::ui::form::link(
                        "tools-back-to-places",
                        format!("‹ {}", gramps("Places")),
                    )
                    .debug_selector(|| "tools-back-to-places".to_owned())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ToolsEvent::ShowPlaces))),
                )
            });
        let compared = self.render_media_compared(window, cx);
        div()
            .id("tools")
            .relative()
            .role(Role::Main)
            .aria_label(tr("Tools"))
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .child(self.render_list(cx))
            .child(
                div()
                    .id("tools-main")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .px_8()
                    .py_6()
                    .overflow_y_scroll()
                    .children(back)
                    .child(main),
            )
            .children(compared)
    }
}
