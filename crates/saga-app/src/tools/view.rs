//! The Tools section (D23 to D27): the windows of the tools of gramps/plugins/tool/ over `saga_calc::tool`.
//!
//! The rail's Tools entry shows the tools grouped by what one comes to do (`crate::tools::model::grouped`), each with its name and description: Saga's own list, by decision of the user (`port/notes.md`, M9). A tool opens its screen beside the list. The screens port the windows of the tools:
//! - D23 and D24, "Check and Repair Database" (gramps/plugins/tool/check.py, `Check` and `CheckReport`): Saga's own course (`crate::tools::repair`): the list of the verifications, Verify, which changes nothing, the corrections proposed one by one, then, once the user agrees, a backup, the corrections, the three rebuilds (rebuild.py, rebuildrefmap.py, rebuildgenderstat.py), and the list of what was done;
//! - D25, "Verify the Data" (gramps/plugins/tool/verify.py and verify.glade, `Verify` and `VerifyResults`): the options with Gramps' defaults, the warnings grouped by message with their marks, kept between runs (`load_ignored`, `save_ignored`); a double click opens the person or family;
//! - D26, "Find database loop" (gramps/plugins/tool/findloop.py, `FindLoop`), run and shown with "Verify the Data": the rows, Open the family, Show in the tree;
//! - D27, "Remove Unused Objects" (gramps/plugins/tool/removeunused.py, `RemoveUnused`): the seven tables, Find, the marks, a double click opens the object, the marked ones removed in one undoable transaction;
//! - "Find duplicate records", a Saga addition (`saga_calc::tool::duplicaterecords`): the citations that are surely one record, those to check and those of a view without a number, side by side, each with a tick box; Merge merges those ticked in one undoable transaction;
//! - "Compare with another tree", a Saga addition, in `crate::tools::compare_view`;
//! - "Link the browser", a Saga addition, in `crate::tools::browser` and `crate::tools::browser_view`;
//! - "Normalise sources from web links", a Saga addition (`saga_calc::tool::normalizesources`): the preview of what a run creates, changes and removes, repository by repository and register by register, each with a tick box; Apply writes what is ticked in one undoable transaction;
//! - "Correct the names", a Saga addition (`saga_calc::tool::normalizenames`): how to write the surnames and the given names, then each writing that changes with what it becomes, with a tick box; Apply writes what is ticked in one undoable transaction;
//! - "Normalise places", a Saga addition (`saga_calc::tool::normalizeplaces`): the communes looked up on Wikidata on a thread of their own (the tree is read before, on the window's thread), then the preview of the hierarchy, place by place, each place and each merge with a tick box, the doubtful merges unticked; Apply writes what is ticked in one undoable transaction.
//!
//! The work runs in the workspace (`crate::shell`), on the window's thread since `DbGeneric` is not `Send`, one step at a time with a pause between steps so that the progress draws; this view shows the state and says what the user asked ([`ToolsEvent`]). [`run`] does one step on the open tree. Deviations are recorded in `port/notes.md`, M7, batch 12.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    App, ClickEvent, ClipboardItem, Context, Entity, EventEmitter, FontWeight, PathPromptOptions,
    Role, SharedString, UniformListScrollHandle, WeakEntity, Window, div, prelude::*, px, rgb,
    uniform_list,
};
use saga_calc::tool::check::{Checked, Finding, verify};
use saga_calc::tool::duplicaterecords::{self, GroupKind};
use saga_calc::tool::findloop::{FindLoop, LoopRow};
use saga_calc::tool::geneanet::{self, Action, Place, Recording};
use saga_calc::tool::normalizenames::{self as names, Case, Part};
use saga_calc::tool::normalizeplaces::{self as places, Collected, NodeKind, Resolution};
use saga_calc::tool::normalizesources::{NormalizePlan, TRANSACTION, build_plan};
use saga_calc::tool::removeunused::{UnusedRow, collect_unused};
use saga_calc::tool::verify::{Verify, VerifyOptions};
use saga_calc::tool::wikidata::{LookupError, LookupStatus, PlaceLookup};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::sagatype::SagaType;
use saga_net::wikidata::WikidataLookup;

use crate::failure::Failure;
use crate::i18n::{gramps, tr};
use crate::records::editor::{button, chip, label};
use crate::session::Tree;
use crate::shell::{Workspace, menu_label};
use crate::tools::browser::BrowserState;
use crate::tools::compare::CompareSource;
use crate::tools::compare_view::CompareState;
use crate::tools::model::{
    self as tools, GeneanetModel, GeneanetRow, NamesModel, NormalizeModel, NormalizeRow,
    NormalizeTab, PlacesModel, PlacesRow, PlacesTab, RecordsModel, RecordsRow, ToolId,
    UNUSED_DEFAULTS, UNUSED_LABELS, UnusedModel, VerifyModel, lookup_progress, normalize_wording,
    places_options, unused_key, verify_key,
};
use crate::tools::repair;
use crate::ui::{fonts, theme};
use saga_usecases::edit::SaveError;
use saga_usecases::exchange::type_name;
use saga_usecases::geneanet::Choice;
use saga_usecases::received::Whom;

mod check_screen;
mod geneanet_screen;
mod history_screen;
mod names_screen;
mod overview;
mod places_screen;
mod records_screen;
mod sources_screen;
mod unused_screen;
mod verify_screen;

/// A step of a tool's run, done by [`run`].
#[derive(Debug, Clone, PartialEq)]
pub enum ToolRequest {
    /// Copy the tree in a `.saga` file next to it.
    Backup,
    /// "Repair the tree": look for the problems, without a change to the tree.
    Check,
    /// Correct them.
    Repair,
    /// "Verify the Data" with these options.
    Verify(VerifyOptions),
    /// "Find database loop".
    FindLoop,
    /// `RemoveUnused.find` over the tables chosen (in the order of `TABLES`).
    FindUnused([bool; 7]),
    /// `RemoveUnused.do_remove` of these rows.
    RemoveUnused(Vec<UnusedRow>),
    /// The three rebuilds of Gramps, after the check: the secondary indexes, the reference maps, the gender statistics.
    Rebuild,
    /// "Find duplicate records": look for them.
    RecordsSearch,
    /// Merge each list of citations into its first one.
    RecordsMerge(Vec<Vec<Handle>>),
    /// "Correct the names": compute the preview.
    NamesPreview(names::Options),
    /// Write the changes, but those left out.
    NamesApply(names::Options, names::Excluded),
    /// "Add the images from Geneanet": read this file and find its people.
    GeneanetRead(PathBuf),
    /// Add these images of the file read.
    GeneanetAdd(Vec<Choice>),
    /// "Link the browser": read the next person sent, and compare them with the tree.
    ReceivedRead,
    /// Compare them again, with whom the user says they are.
    ReceivedPlan(Whom),
    /// Add what is ticked.
    ReceivedAdd,
    /// "Compare with another tree": read it and compare it with the user's.
    CompareRead(CompareSource),
    /// Compare again, after the user's answers or a change of the tree.
    CompareAgain,
    /// Add what is ticked.
    CompareAdd,
    /// "Normalise sources from web links": compute the preview.
    NormalizePreview,
    /// Write this plan.
    NormalizeApply(NormalizePlan),
    /// "Normalise places": read the tree, then look the communes up on a thread of their own.
    PlacesPreview,
    /// Write this plan.
    PlacesApply(places::NormalizePlan),
}

/// Makes the lookup of "Normalise places", offline or not: Wikidata's, or a test's.
pub type LookupMaker = Arc<dyn Fn(bool) -> Box<dyn PlaceLookup + Send> + Send + Sync>;

/// Wikidata, with the cache under Saga's user cache directory.
pub fn wikidata_maker() -> LookupMaker {
    Arc::new(|offline| {
        Box::new(WikidataLookup::new(
            Some(WikidataLookup::default_cache()),
            offline,
        ))
    })
}

impl ToolRequest {
    /// The tool the step belongs to.
    pub fn tool(&self) -> ToolId {
        match self {
            ToolRequest::Backup
            | ToolRequest::Check
            | ToolRequest::Repair
            | ToolRequest::Rebuild => ToolId::Check,
            ToolRequest::Verify(_) | ToolRequest::FindLoop => ToolId::Verify,
            ToolRequest::FindUnused(_) | ToolRequest::RemoveUnused(_) => ToolId::RemoveUnused,
            ToolRequest::RecordsSearch | ToolRequest::RecordsMerge(_) => ToolId::DuplicateRecords,
            ToolRequest::NamesPreview(_) | ToolRequest::NamesApply(..) => ToolId::NormalizeNames,
            ToolRequest::GeneanetRead(_) | ToolRequest::GeneanetAdd(_) => ToolId::Geneanet,
            ToolRequest::ReceivedRead | ToolRequest::ReceivedPlan(_) | ToolRequest::ReceivedAdd => {
                ToolId::Browser
            }
            ToolRequest::CompareRead(_) | ToolRequest::CompareAgain | ToolRequest::CompareAdd => {
                ToolId::CompareTrees
            }
            ToolRequest::NormalizePreview | ToolRequest::NormalizeApply(_) => {
                ToolId::NormalizeSources
            }
            ToolRequest::PlacesPreview | ToolRequest::PlacesApply(_) => ToolId::NormalizePlaces,
        }
    }

    /// What the progress says during the step: the text of Gramps' progress meter or status bar.
    pub fn progress_text(&self) -> String {
        match self {
            ToolRequest::Backup => tr("Making a backup of the tree…"),
            ToolRequest::Check => tr("Verifying the tree…"),
            ToolRequest::Repair => tr("Correcting the tree…"),
            ToolRequest::Verify(_) => tr("Data Verify tool"),
            ToolRequest::FindLoop => tr("Looking for possible loop for each person"),
            ToolRequest::FindUnused(_) => tr("Looking for unused objects"),
            ToolRequest::RemoveUnused(_) => gramps("Remove unused objects"),
            ToolRequest::Rebuild => tr("Rebuilding the indexes of the tree"),
            ToolRequest::RecordsSearch => tr("Looking for duplicate records"),
            ToolRequest::RecordsMerge(_) => tr(tools::RECORDS_TRANSACTION),
            ToolRequest::NamesPreview(_) => tr("Reading the names of the tree"),
            ToolRequest::NamesApply(..) => tr(tools::NAMES_TRANSACTION),
            ToolRequest::GeneanetRead(_) => tr("Looking for the people of the file in the tree"),
            ToolRequest::GeneanetAdd(_) => tr("Adding the images"),
            ToolRequest::ReceivedRead | ToolRequest::ReceivedPlan(_) => {
                tr("Looking for this person in your tree")
            }
            ToolRequest::ReceivedAdd => tr("Adding to your tree"),
            ToolRequest::CompareRead(_) => tr("Reading the other tree"),
            ToolRequest::CompareAgain => tr("Comparing the two trees"),
            ToolRequest::CompareAdd => tr("Adding to your tree"),
            ToolRequest::NormalizePreview => tr("Looking for web links in the sources"),
            ToolRequest::NormalizeApply(_) => tr(TRANSACTION),
            ToolRequest::PlacesPreview => tr("Reading the places of the tree"),
            ToolRequest::PlacesApply(_) => tr(places::TRANSACTION),
        }
    }
}

/// What the screen asks of the workspace.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolsEvent {
    /// Run these steps, one after the other, with [`run`].
    Run(Vec<ToolRequest>),
    /// Open an object (a double click on a row).
    Open(ObjKey, Handle),
    /// See what this citation cites: its images, else its web page, else the citation itself.
    ViewCitation(Handle),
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
    /// Go back to the places, from which "Tidy the places" was opened.
    ShowPlaces,
}

/// What a step did to the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepOutcome {
    /// Whether the next step may run.
    pub go_on: bool,
    /// The tree changed: the message for the status bar.
    pub changed: Option<String>,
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

/// The Tools section.
pub struct ToolsView {
    pub(crate) workspace: WeakEntity<Workspace>,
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
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        ToolsView {
            workspace,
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
        self.geneanet = None;
        self.browser.reset();
        self.compare.reset();
        self.normalize = None;
        self.names = None;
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
            && !tools::save_ignored(path, &model.ignores())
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
                        tools::lookup_error_text(&error),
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

/// Run one step on the open tree and show its result in the view.
pub fn run(
    view: &Entity<ToolsView>,
    tree: &mut Tree,
    request: ToolRequest,
    cx: &mut App,
) -> StepOutcome {
    let tool = request.tool();
    let mut outcome = StepOutcome {
        go_on: true,
        changed: None,
    };
    let fail = |view: &Entity<ToolsView>, error: String, cx: &mut App| {
        log::error!("{}: {error}", tool.name());
        view.update(cx, |v, cx| {
            v.errors.insert(tool, error);
            cx.notify();
        });
    };
    match request {
        ToolRequest::Backup => {
            let result = tools::backup(&mut tree.db, &tree.path, &tree.title)
                .map(|path| (path, saga_db::clock::strftime("%H:%M")))
                .map_err(|e| Failure(e.to_string()));
            outcome.go_on = result.is_ok();
            view.update(cx, |v, cx| {
                v.backup_result = Some(result);
                cx.notify();
            });
        }
        ToolRequest::Check | ToolRequest::Repair => {
            let repaired = request == ToolRequest::Repair;
            let result = if repaired {
                tools::repair(&mut tree.db, tools::file_env())
            } else {
                verify(&mut tree.db, tools::file_env()).map(Some)
            };
            outcome.go_on = matches!(result, Ok(Some(_)));
            match result {
                Ok(Some(checked)) => {
                    if repaired {
                        outcome.changed = Some(tool.name());
                    }
                    view.update(cx, |v, cx| {
                        v.check = Some(CheckDone {
                            checked,
                            repaired,
                            stale: false,
                            rebuilt: false,
                            took: v.took(),
                        });
                        v.check_others = false;
                        cx.notify();
                    });
                }
                // A read-only tree: the button is not enabled.
                Ok(None) => {}
                Err(error) => fail(view, tools::error_text(&error), cx),
            }
        }
        ToolRequest::Verify(options) => match Verify::run_the_tool(&tree.db, options.clone()) {
            Ok(results) => {
                let path = tools::ignores_path(&tree.path);
                let model = VerifyModel::new(results, &tools::load_ignored(&path));
                view.update(cx, |v, cx| {
                    v.verify_options = options;
                    v.verify = Some(model);
                    v.verify_marks = Some(path);
                    v.expanded.clear();
                    v.save_marks();
                    cx.notify();
                });
            }
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::FindLoop => match FindLoop::run(&tree.db) {
            Ok(rows) => view.update(cx, |v, cx| {
                v.loop_selected = (!rows.is_empty()).then_some(0);
                v.loops = Some(rows);
                cx.notify();
            }),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::FindUnused(options) => match collect_unused(&tree.db, options) {
            Ok(rows) => view.update(cx, |v, cx| {
                v.unused_options = options;
                v.unused = Some(UnusedModel::new(rows));
                cx.notify();
            }),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::RemoveUnused(rows) => {
            if tree.readonly || rows.is_empty() {
                return outcome;
            }
            match saga_usecases::tools::remove_unused(&mut tree.db, &rows) {
                Ok(()) => {
                    outcome.changed = Some(gramps("Remove unused objects"));
                    view.update(cx, |v, cx| {
                        if let Some(model) = &mut v.unused {
                            model.drop_marked();
                        }
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::Rebuild => {
            if tree.readonly {
                return outcome;
            }
            match saga_usecases::tools::rebuild_all(&mut tree.db) {
                Ok(()) => {
                    outcome.changed = Some(tool.name());
                    view.update(cx, |v, cx| {
                        if let Some(done) = &mut v.check {
                            done.rebuilt = true;
                        }
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::RecordsSearch => {
            let model = RecordsModel::new(duplicaterecords::find(&tree.db));
            view.update(cx, |v, cx| {
                // The first kind that has something to show.
                v.records_kind = [
                    GroupKind::Same,
                    GroupKind::SameLink,
                    GroupKind::Pages,
                    GroupKind::Doubtful,
                    GroupKind::NoNumber,
                ]
                .into_iter()
                .find(|kind| model.count(*kind) > 0)
                .unwrap_or(GroupKind::Same);
                v.records = Some(model);
                v.messages.remove(&tool);
                cx.notify();
            });
        }
        ToolRequest::RecordsMerge(lists) => {
            if tree.readonly || lists.is_empty() {
                return outcome;
            }
            let name = tr(tools::RECORDS_TRANSACTION);
            match saga_usecases::tools::merge_duplicates(&mut tree.db, &lists, &name) {
                Ok(count) => {
                    outcome.changed = Some(name);
                    view.update(cx, |v, cx| {
                        v.messages.insert(
                            tool,
                            (
                                tr("Duplicate records merged"),
                                tr("%d citations merged into another. Undo takes it all back.")
                                    .replace("%d", &count.to_string()),
                            ),
                        );
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::NamesPreview(options) => match names::find(&tree.db, options) {
            Ok(changes) => view.update(cx, |v, cx| {
                let model = NamesModel::new(options, changes);
                // The part shown has something to show, when the other has.
                if model.rows(v.names_part).is_empty()
                    && let Some(change) = model.changes.first()
                {
                    v.names_part = change.part;
                }
                v.names = Some(model);
                v.messages.remove(&tool);
                cx.notify();
            }),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::NamesApply(options, excluded) => {
            if tree.readonly {
                return outcome;
            }
            let title = tr(tools::NAMES_TRANSACTION);
            match saga_usecases::tools::correct_names(&mut tree.db, options, &excluded, &title) {
                Ok(count) => {
                    outcome.changed = Some(title);
                    view.update(cx, |v, cx| {
                        v.names = None;
                        v.messages.insert(
                            tool,
                            (
                                tr("Names written"),
                                tr("%d people changed. Undo takes it all back.")
                                    .replace("%d", &count.to_string()),
                            ),
                        );
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::GeneanetRead(file) => {
            let read = std::fs::read(&file).map_err(|error| error.to_string());
            match read.and_then(|bytes| {
                Recording::read(bytes).map_err(saga_usecases::geneanet::unreadable)
            }) {
                Ok(recording) => {
                    let people = geneanet::plan(&tree.db, &recording);
                    view.update(cx, |v, cx| {
                        v.geneanet = Some(GeneanetModel::new(Arc::new(recording), people));
                        v.messages.remove(&tool);
                        v.errors.remove(&tool);
                        cx.notify();
                    });
                }
                Err(error) => fail(view, format!("{}: {error}", file.display()), cx),
            }
        }
        ToolRequest::GeneanetAdd(choices) => {
            let model = view.read(cx).geneanet.clone();
            let Some(model) = model.filter(|_| !tree.readonly && !choices.is_empty()) else {
                return outcome;
            };
            match saga_usecases::geneanet::add(&mut tree.db, &model.recording, &choices) {
                Ok(None) => {}
                Ok(Some((count, name))) => {
                    outcome.changed = Some(name);
                    let people = geneanet::plan(&tree.db, &model.recording);
                    view.update(cx, |v, cx| {
                        v.geneanet = Some(model.refreshed(people));
                        v.messages.insert(
                            tool,
                            (
                                tr("Images added"),
                                tr("%d images added to the tree. Undo takes it all back.")
                                    .replace("%d", &count.to_string()),
                            ),
                        );
                        cx.notify();
                    });
                }
                Err(SaveError::Dialog { title, text }) => {
                    fail(view, format!("{title}: {text}"), cx)
                }
                Err(error) => fail(view, format!("{error:?}"), cx),
            }
        }
        ToolRequest::ReceivedRead | ToolRequest::ReceivedPlan(_) | ToolRequest::ReceivedAdd => {
            match view.update(cx, |v, cx| v.run_received(tree, &request, cx)) {
                Ok(changed) => outcome.changed = changed,
                Err(Failure(error)) => fail(view, error, cx),
            }
        }
        ToolRequest::CompareRead(source) => {
            match saga_usecases::comparetrees::read(
                &source.file,
                source.folder.as_deref(),
                Box::new(saga_db::user::NoUser),
            ) {
                Ok(theirs) => {
                    let found = theirs.compare(&tree.db, &Default::default());
                    view.update(cx, |v, cx| {
                        v.compare.read(theirs, source.owner, found);
                        v.errors.remove(&tool);
                        cx.notify();
                    });
                }
                Err(failure) => {
                    let text = crate::tools::compare_view::failure(&failure);
                    fail(view, format!("{}: {text}", source.file.display()), cx)
                }
            }
        }
        ToolRequest::CompareAgain => view.update(cx, |v, cx| {
            if let Some(model) = &mut v.compare.model {
                let found = model.theirs.compare(&tree.db, &model.answers);
                model.compared(found);
                cx.notify();
            }
        }),
        ToolRequest::CompareAdd => {
            let done = view.update(cx, |v, _| {
                let model = v.compare.model.as_mut()?;
                if tree.readonly || model.stale {
                    return None;
                }
                let (choice, _) = model.choice();
                let (theirs, owner) = (model.theirs.clone(), model.owner.clone());
                let found = &model.found;
                let done =
                    saga_usecases::comparetrees::add(&mut tree.db, &theirs, found, &choice, &owner);
                if let Ok(Some((added, _))) = &done {
                    model.taken(&choice);
                    v.compare.done = Some(*added);
                    v.compare.just_added = true;
                }
                Some(done)
            });
            match done {
                None | Some(Ok(None)) => {}
                Some(Ok(Some((_, name)))) => outcome.changed = Some(name),
                Some(Err(SaveError::Dialog { title, text })) => {
                    fail(view, format!("{title}: {text}"), cx)
                }
                Some(Err(error)) => fail(view, format!("{error:?}"), cx),
            }
        }
        ToolRequest::NormalizePreview => match build_plan(&tree.db, normalize_wording()) {
            Ok(plan) => view.update(cx, |v, cx| {
                v.normalize = Some(NormalizeModel::new(plan));
                v.normalize_tab = NormalizeTab::Preview;
                v.messages.remove(&tool);
                cx.notify();
            }),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::NormalizeApply(plan) => {
            if tree.readonly || plan.moves.is_empty() {
                return outcome;
            }
            match saga_usecases::tools::normalize_sources(&mut tree.db, &plan, &tr(TRANSACTION)) {
                Ok(done) => {
                    outcome.changed = Some(tr(TRANSACTION));
                    let text = tr("%(repositories)d repositories and %(sources)d sources created, %(moved)d citations moved, %(copies)d citations created, %(removed)d sources removed. Undo takes it all back.")
                        .replace("%(repositories)d", &done.repositories.to_string())
                        .replace("%(sources)d", &done.sources.to_string())
                        .replace("%(moved)d", &done.citations_moved.to_string())
                        .replace("%(copies)d", &done.citations_new.to_string())
                        .replace("%(removed)d", &done.sources_removed.to_string());
                    view.update(cx, |v, cx| {
                        v.normalize = None;
                        v.messages.insert(tool, (tr("Sources normalised"), text));
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::PlacesPreview => match places::collect(&tree.db) {
            Ok(collected) => view.update(cx, |v, cx| v.start_places_lookup(collected, cx)),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::PlacesApply(plan) => {
            if tree.readonly || plan.nodes.is_empty() {
                return outcome;
            }
            match saga_usecases::tools::normalize_places(
                &mut tree.db,
                &plan,
                &tr(places::TRANSACTION),
            ) {
                Ok(done) => {
                    outcome.changed = Some(tr(places::TRANSACTION));
                    let text = tr("%(created)d places created, %(changed)d changed, %(merged)d merged. Undo takes it all back.")
                        .replace("%(created)d", &done.created.to_string())
                        .replace("%(changed)d", &done.changed.to_string())
                        .replace("%(merged)d", &done.merged.to_string());
                    view.update(cx, |v, cx| {
                        v.places = None;
                        v.messages.insert(tool, (tr("Places normalised"), text));
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
    }
    if !view.read(cx).errors.is_empty() {
        outcome.go_on = false;
    }
    outcome
}

// ---- Drawing --------------------------------------------------------------

/// What the screens show of the open tree.
pub(crate) struct TreeInfo {
    pub(crate) readonly: bool,
    pub(crate) path: PathBuf,
}

pub(crate) fn card(id: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(gpui::ElementId::Name(id))
        .debug_selector(move || selector.clone())
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
}

pub(crate) fn muted(text: String) -> gpui::Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// A search of history that runs, on the sheet and in the preloading tool, as "Normalise places" shows its lookup: where it stands, the bar, why it waits, and "Stop".
pub(crate) fn history_progress(
    id: &str,
    progress: &crate::tools::model::LookupProgress,
    stopping: bool,
    on_stop: crate::person::sheet::view::Navigate,
) -> gpui::Div {
    let selector = format!("{id}-progress");
    let waits = progress.pause.is_some();
    div()
        .debug_selector(move || selector.clone())
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap_3()
                        .text_size(px(14.))
                        .child(
                            div()
                                .id(SharedString::from(format!("{id}-progress-title")))
                                .role(Role::Status)
                                .min_w_0()
                                .truncate()
                                .child(progress.title.clone()),
                        )
                        .child(muted(progress.counts.clone()).flex_none()),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-progress-bar")))
                        .role(Role::ProgressIndicator)
                        .h(px(6.))
                        .w_full()
                        .rounded_full()
                        .bg(rgb(theme::LINE))
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(rgb(if waits { 0xc9a227 } else { theme::ACCENT }))
                                .w(gpui::relative(progress.share)),
                        ),
                )
                .children(
                    progress
                        .pause
                        .clone()
                        .or_else(|| progress.working.clone())
                        .map(|text| muted(text).when(waits, |d| d.text_color(rgb(0x8a6d00)))),
                ),
        )
        .child(
            button(
                SharedString::from(format!("{id}-stop")),
                if stopping {
                    tr("Stopping…")
                } else {
                    tr("Stop")
                },
                false,
            )
            .flex_none()
            .when(stopping, |d| d.opacity(0.5))
            .on_click(on_stop),
        )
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

/// A banner: orange for a warning, green for a note.
pub(crate) fn banner(warning: bool, title: Option<String>, text: String) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .rounded(px(12.))
        .text_size(px(14.))
        .bg(rgb(if warning { 0xfbefdf } else { 0xeef6f4 }))
        .when_some(title, |d, t| {
            d.child(div().font_weight(FontWeight::SEMIBOLD).child(t))
        })
        .child(text)
}

/// A check box with its label.
pub(crate) fn checkbox(
    id: impl Into<SharedString>,
    text: String,
    on: bool,
) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(gpui::ElementId::Name(id))
        .debug_selector(move || selector.clone())
        .role(Role::CheckBox)
        .aria_label(text.clone())
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(14.))
        .cursor_pointer()
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(if on { theme::ACCENT } else { 0xb9c2bd }))
                .when(on, |d| {
                    d.bg(rgb(theme::ACCENT))
                        .text_color(rgb(theme::PANEL))
                        .text_size(px(11.))
                        .child("✓")
                }),
        )
        .when(!text.is_empty(), |d| d.child(text))
}

/// A small button of a list's header.
pub(crate) fn small(id: impl Into<SharedString>, text: String) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(gpui::ElementId::Name(id))
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(text.clone())
        .px_3()
        .py_1()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .text_size(px(13.))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(text)
}

/// The title of a card.
fn card_title(text: String) -> gpui::Div {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// The title of a part of a card.
fn group_title(text: String) -> gpui::Div {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn sentence(text: String) -> gpui::Div {
    div()
        .text_size(px(14.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// A row of a list in a card.
fn row() -> gpui::Div {
    div()
        .flex()
        .gap_3()
        .items_center()
        .py_2()
        .border_t_1()
        .border_color(rgb(0xeef0ed))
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

/// The verifications in their groups: what is done about a problem, or that there was none.
fn render_verifications(checked: Option<&Checked>) -> gpui::Stateful<gpui::Div> {
    let mut list = card("check-list");
    if checked.is_none() {
        list = list.child(
            div()
                .flex()
                .gap_3()
                .child(div().flex_1().child(muted(
                    tr("%d verifications").replace("%d", &repair::count().to_string()),
                )))
                .child(div().w(px(360.)).child(muted(tr("If a problem is found")))),
        );
    }
    for (group, lines) in repair::groups() {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .child(div().pb_1().child(group_title(group)))
                .children(
                    lines
                        .into_iter()
                        .map(|line| verification_row(line, checked.is_some())),
                ),
        );
    }
    list
}

fn verification_row(line: repair::Line, verified: bool) -> gpui::Div {
    row()
        .child(
            div()
                .w(px(16.))
                .flex_none()
                .text_size(px(13.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(if verified {
                    theme::ACCENT
                } else {
                    theme::MUTED
                }))
                .child(if verified { "✓" } else { "·" }),
        )
        .child(div().flex_1().min_w_0().text_size(px(14.)).child(line.name))
        .child(
            div()
                .w(px(if verified { 160. } else { 360. }))
                .child(muted(if verified {
                    tr("Nothing to correct")
                } else {
                    line.remedy
                })),
        )
}

/// The header cells of a table, with their widths as fractions.
pub(crate) fn header(columns: &[(String, f32)]) -> gpui::Div {
    let mut row = div()
        .flex()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(0xfbfbf9))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::MUTED));
    for (text, width) in columns {
        row = row.child(div().w(gpui::relative(*width)).child(text.to_uppercase()));
    }
    row
}

fn id_text(text: String) -> gpui::Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

impl ToolsView {}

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
                ToolId::NormalizePlaces => self.render_places(info, cx),
                ToolId::DuplicateRecords => self.render_records(info, cx),
                ToolId::Browser => self.render_browser(info, window, cx),
                ToolId::CompareTrees => self.render_compare(info, window, cx),
                ToolId::FindDuplicates => self.render_overview(cx),
            },
        };
        let back =
            (self.from_places && self.screen == Screen::Tool(ToolId::NormalizePlaces)).then(|| {
                // In a row, so that only its text answers to a click.
                div().flex().mb_3().child(
                    crate::records::editor::link(
                        "tools-back-to-places",
                        format!("‹ {}", gramps("Places")),
                    )
                    .debug_selector(|| "tools-back-to-places".to_owned())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ToolsEvent::ShowPlaces))),
                )
            });
        div()
            .id("tools")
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
    }
}
