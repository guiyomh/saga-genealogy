//! The Tools section (D23 to D27): the windows of the tools of gramps/plugins/tool/ over `saga_calc::tool`.
//!
//! The rail's Tools entry shows eleven tools grouped by what one comes to do (`crate::tools::grouped`), each with its name and description: Saga's own list, by decision of the user (`port/notes.md`, M9). A tool opens its screen beside the list. The screens port the windows of the tools:
//! - D23 and D24, "Check and Repair Database" (gramps/plugins/tool/check.py, `Check` and `CheckReport`): Saga's own course (`crate::repair`): the list of the verifications, Verify, which changes nothing, the corrections proposed one by one, then, once the user agrees, a backup, the corrections, the three rebuilds (rebuild.py, rebuildrefmap.py, rebuildgenderstat.py), and the list of what was done;
//! - D25, "Verify the Data" (gramps/plugins/tool/verify.py and verify.glade, `Verify` and `VerifyResults`): the options with Gramps' defaults, the warnings grouped by message with their marks, kept between runs (`load_ignored`, `save_ignored`); a double click opens the person or family;
//! - D26, "Find database loop" (gramps/plugins/tool/findloop.py, `FindLoop`), run and shown with "Verify the Data": the rows, Open the family, Show in the tree;
//! - D27, "Remove Unused Objects" (gramps/plugins/tool/removeunused.py, `RemoveUnused`): the seven tables, Find, the marks, a double click opens the object, the marked ones removed in one undoable transaction;
//! - "Find duplicate records", a Saga addition (`saga_calc::tool::duplicaterecords`): the citations that are surely one record, those to check and those of a view without a number, side by side, each with a tick box; Merge merges those ticked in one undoable transaction;
//! - "Compare with another tree", a Saga addition, in `crate::compare_view`;
//! - "Normalise sources from web links", a Saga addition (`saga_calc::tool::normalizesources`): the preview of what a run creates, changes and removes, repository by repository and register by register, each with a tick box; Apply writes what is ticked in one undoable transaction;
//! - "Correct the names", a Saga addition (`saga_calc::tool::normalizenames`): how to write the surnames and the given names, then each writing that changes with what it becomes, with a tick box; Apply writes what is ticked in one undoable transaction;
//! - "Normalise places", a Saga addition (`saga_calc::tool::normalizeplaces`): the communes looked up on Wikidata on a thread of their own (the tree is read before, on the window's thread), then the preview of the hierarchy, place by place, each place and each merge with a tick box, the doubtful merges unticked; Apply writes what is ticked in one undoable transaction.
//!
//! The work runs in the workspace (`crate::shell`), on the window's thread since `DbGeneric` is not `Send`, one step at a time with a pause between steps so that the progress draws; this view shows the state and says what the user asked ([`ToolsEvent`]). [`run`] does one step on the open tree. Deviations are recorded in `port/notes.md`, M7, batch 12.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime};

use gpui::{
    App, ClickEvent, ClipboardItem, Context, Entity, EventEmitter, FontWeight, PathPromptOptions,
    Role, SharedString, UniformListScrollHandle, WeakEntity, Window, div, prelude::*, px, rgb,
    uniform_list,
};
use saga_calc::tool::check::{Checked, Finding, verify};
use saga_calc::tool::duplicaterecords::{self, GroupKind};
use saga_calc::tool::findloop::{FindLoop, LoopRow};
use saga_calc::tool::geneanet::{self, Action, Place, ReadError, Recording};
use saga_calc::tool::normalizenames::{self as names, Case, Part};
use saga_calc::tool::normalizeplaces::{self as places, Collected, NodeKind, Resolution};
use saga_calc::tool::normalizesources::{self, NormalizePlan, TRANSACTION, build_plan};
use saga_calc::tool::rebuild::rebuild;
use saga_calc::tool::rebuildgenderstat::rebuild_gender_stat;
use saga_calc::tool::rebuildrefmap::rebuild_ref_map;
use saga_calc::tool::removeunused::{UnusedRow, collect_unused, do_remove};
use saga_calc::tool::verify::{Verify, VerifyOptions};
use saga_calc::tool::wikidata::{LookupError, LookupStatus, PlaceLookup};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::sagatype::SagaType;
use saga_net::wikidata::WikidataLookup;

use crate::compare::CompareSource;
use crate::compare_view::CompareState;
use crate::editor::{button, chip, label};
use crate::i18n::{gramps, tr};
use crate::session::Tree;
use crate::shell::{Workspace, menu_label};
use crate::tools::{
    self, GeneanetModel, GeneanetRow, NamesModel, NormalizeModel, NormalizeRow, NormalizeTab,
    PlacesModel, PlacesRow, PlacesTab, RecordsModel, RecordsRow, ToolId, UNUSED_DEFAULTS,
    UNUSED_LABELS, UnusedModel, VerifyModel, lookup_progress, normalize_wording, places_options,
    unused_key, verify_key,
};
use crate::{fonts, repair, theme};
use saga_usecases::edit::SaveError;
use saga_usecases::exchange::type_name;
use saga_usecases::geneanet::Choice;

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
    pub backup_result: Option<Result<(PathBuf, String), String>>,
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
    pub history: Option<Vec<crate::history::AreaRow>>,
    history_job: Option<crate::history::Job>,
    pub history_outcome: Option<Result<saga_calc::history::fetch::Outcome, String>>,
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
        cx.notify();
    }

    /// Read the areas of the tree and what the tables have of them. No request is made.
    pub fn refresh_history(&mut self, cx: &mut Context<Self>) {
        self.history = self.workspace.upgrade().and_then(|workspace| {
            let workspace = workspace.read(cx);
            let tree = workspace.tree()?;
            let mut store = saga_calc::history::store::Store::open(&workspace.history_path).ok()?;
            Some(crate::history::tree_rows(&tree.db, &mut store))
        });
    }

    /// Whether a search of history runs.
    pub fn history_running(&self) -> bool {
        self.history_job.is_some()
    }

    /// Stop the search after the area it is at.
    pub fn stop_history(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = &self.history_job {
            job.stop();
        }
        cx.notify();
    }

    /// Ask Wikidata for the areas the tables do not have, on a thread of its own, one after the other.
    pub fn search_history(&mut self, cx: &mut Context<Self>) {
        let (Some(rows), None) = (&self.history, &self.history_job) else {
            return;
        };
        let areas: Vec<_> = rows
            .iter()
            .filter(|row| row.to_search())
            .map(|row| row.area.clone())
            .collect();
        let Some((path, maker)) = self.workspace.upgrade().map(|workspace| {
            let workspace = workspace.read(cx);
            (
                workspace.history_path.clone(),
                workspace.history_source.clone(),
            )
        }) else {
            return;
        };
        if areas.is_empty() {
            return;
        }
        let job = crate::history::Job::default();
        self.history_job = Some(job.clone());
        self.history_outcome = None;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::history::search(&path, &maker, &areas, false, &job));
        });
        cx.spawn(async move |this, cx| {
            let mut seen = 0;
            let result = loop {
                match rx.try_recv() {
                    Ok(result) => break result,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        // The table follows the search: an area done shows its events.
                        let _ = this.update(cx, |this, cx| {
                            let at = this
                                .history_job
                                .as_ref()
                                .map(|job| job.status.lock().done)
                                .unwrap_or_default();
                            if at != seen {
                                seen = at;
                                this.refresh_history(cx);
                            }
                            cx.notify();
                        });
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break Err(String::new()),
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.history_job = None;
                this.history_outcome = Some(result);
                this.refresh_history(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// "Preload the history of the places": what it does, the number of areas to search with the button, the progress with "Stop", then the areas of the tree with what the tables have of each.
    fn render_history(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        use crate::history::AreaState;
        let tool = ToolId::History;
        let rows = self.history.as_deref().unwrap_or_default();
        let to_search = rows.iter().filter(|row| row.to_search()).count();
        let mut intro = card("history-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(muted(tr(
                "Saga sends Wikidata the code or the name of these places, never the names nor the dates of the people. The answers are kept on this computer, for all your trees.",
            )));
        let flat = |row: &crate::history::AreaRow| {
            matches!(row.area, saga_calc::history::places::AreaRef::Name { .. })
        };
        if rows.iter().any(flat) {
            intro = intro.child(
                muted(tr(
                    "Some of these names come from places written on one line: the tool “Tidy the places” puts them in order.",
                ))
                .debug_selector(|| "history-flat".to_owned()),
            );
        }
        let name = |area: &saga_calc::history::places::AreaRef| {
            if area.name().is_empty() {
                tr("World")
            } else {
                area.name().to_owned()
            }
        };
        if let Some(job) = &self.history_job {
            intro = intro.child(history_progress(
                "history",
                &job.progress(),
                job.stopping(),
                Box::new(cx.listener(|this, _, _, cx| this.stop_history(cx))),
            ));
        } else {
            let text = match to_search {
                0 => tr("Every place of this tree has been searched."),
                1 => tr("1 place to search on Wikidata"),
                n => tr("%d places to search on Wikidata").replace("%d", &n.to_string()),
            };
            let mut line = div().flex().items_center().gap_3().child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text),
            );
            if to_search > 0 {
                let label = match to_search {
                    1 => tr("Search this place"),
                    n => tr("Search the %d places").replace("%d", &n.to_string()),
                };
                line = line.child(
                    button("history-search", label, true)
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| this.search_history(cx))),
                );
            }
            intro = intro.child(line);
        }
        let mut column = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_heading(tool, None))
            .child(intro);
        match &self.history_outcome {
            Some(Ok(outcome)) => {
                if let Some(error) = &outcome.stopped {
                    column = column.child(banner(
                        true,
                        Some(tr("The search stopped before the end")),
                        crate::history::stopped_text(error, SystemTime::now()),
                    ));
                } else {
                    column = column.child(banner(
                        false,
                        None,
                        tr("%(places)d places searched, %(events)d events kept.")
                            .replace("%(places)d", &outcome.asked.to_string())
                            .replace("%(events)d", &outcome.events.to_string()),
                    ));
                }
                if !outcome.failed.is_empty() {
                    let names: Vec<&str> = outcome.failed.iter().map(|(n, _)| n.as_str()).collect();
                    column = column.child(banner(
                        true,
                        None,
                        tr("Wikidata could not answer in time for: %s. Its history is too large for one question.")
                            .replace("%s", &names.join(", ")),
                    ));
                }
            }
            Some(Err(error)) if !error.is_empty() => {
                column = column.child(banner(
                    true,
                    Some(tr("The tool stopped on an error")),
                    error.clone(),
                ));
            }
            _ => {}
        }
        /// The most lines drawn: a tree of flat places can name thousands of areas.
        const SHOWN: usize = 400;
        let columns = [
            (tr("Place"), 0.5),
            (tr("People"), 0.15),
            (tr("History"), 0.35),
        ];
        let searching = self
            .history_job
            .as_ref()
            .map(|job| job.status.lock().current.clone());
        let mut table = card("history-table").p_0().gap_0().child(header(&columns));
        for (index, row) in rows.iter().take(SHOWN).enumerate() {
            let kind = match row.area.kind() {
                saga_calc::history::AreaKind::World => String::new(),
                saga_calc::history::AreaKind::Country => tr("Country"),
                saga_calc::history::AreaKind::Region => tr("Region"),
            };
            let now = searching.as_deref() == Some(row.area.name()) && row.to_search();
            let (text, color) = match &row.state {
                _ if now => (tr("Searching…"), theme::ACCENT),
                AreaState::Found(1) => (tr("✓ 1 event"), theme::ACCENT),
                AreaState::Found(n) => (
                    tr("✓ %d events").replace("%d", &n.to_string()),
                    theme::ACCENT,
                ),
                AreaState::ToSearch => (tr("To search"), theme::INK),
                AreaState::Failed(_) => (tr("No answer in time"), theme::DANGER),
                AreaState::Unknown => (tr("Not found on Wikidata"), theme::MUTED),
            };
            let selector = format!("history-row-{index}");
            table = table.child(
                div()
                    .debug_selector(move || selector.clone())
                    .flex()
                    .items_center()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .child(
                        div()
                            .w(gpui::relative(0.5))
                            .flex()
                            .items_baseline()
                            .gap_2()
                            .child(name(&row.area))
                            .child(id_text(kind)),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.15))
                            .child(row.people.map(|n| n.to_string()).unwrap_or_default()),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.35))
                            .text_color(rgb(color))
                            .child(text),
                    ),
            );
        }
        if rows.len() > SHOWN {
            table = table.child(div().px_3().py_2().child(muted(
                tr("… and %d more").replace("%d", &(rows.len() - SHOWN).to_string()),
            )));
        }
        column.child(table).into_any_element()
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
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut lookup = maker(offline);
            let result = places::resolve(&candidates, lookup.as_mut(), &status);
            let _ = tx.send(result);
        });
        cx.spawn(async move |this, cx| {
            let result = loop {
                match rx.try_recv() {
                    Ok(result) => break result,
                    Err(mpsc::TryRecvError::Empty) => {
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            return;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(200))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        break Err(LookupError::Other(tr("The lookup stopped.")));
                    }
                }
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
                .map_err(|e| e.to_string());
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
            match do_remove(&mut tree.db, &rows) {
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
            // The gender statistics last: the rebuild of the secondary indexes reads them back from the file.
            let result = rebuild(&mut tree.db)
                .and_then(|_| rebuild_ref_map(&mut tree.db))
                .and_then(|_| rebuild_gender_stat(&mut tree.db));
            match result {
                Ok(_) => {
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
            match duplicaterecords::merge(&mut tree.db, &lists, &name) {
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
            match names::apply(&mut tree.db, options, &excluded, &title) {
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
            match read.and_then(|bytes| Recording::read(bytes).map_err(unreadable)) {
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
                    let text = crate::compare_view::failure(&failure);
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
            match normalizesources::apply(&mut tree.db, &plan, &tr(TRANSACTION)) {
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
            match places::apply(&mut tree.db, &plan, &tr(places::TRANSACTION)) {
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
    progress: &crate::tools::LookupProgress,
    stopping: bool,
    on_stop: crate::sheet_view::Navigate,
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

/// Why a file of "Add the images from Geneanet" cannot be read, for the user.
fn unreadable(error: ReadError) -> String {
    tr(match error {
        ReadError::NotARecording => "This is not a file of Saga's Firefox extension.",
        ReadError::Damaged => {
            "The file is damaged or incomplete: save it again from the extension."
        }
        ReadError::TooRecent => "A more recent extension saved this file: update Saga to read it.",
    })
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

impl ToolsView {
    fn tree_info(&self, cx: &App) -> Option<TreeInfo> {
        let workspace = self.workspace.upgrade()?;
        let workspace = workspace.read(cx);
        let tree = workspace.tree()?;
        Some(TreeInfo {
            readonly: tree.readonly,
            path: tree.path.clone(),
        })
    }

    fn render_list(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("tools-list")
            .role(Role::Navigation)
            .aria_label(tr("Tools"))
            .w(px(270.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_5()
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(0xfbfbf9))
            .overflow_y_scroll()
            .child(
                div()
                    .id("tools-title")
                    .px_2()
                    .pb_3()
                    .font_family(fonts::TITLE)
                    .text_size(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.screen = Screen::Overview;
                        cx.notify();
                    }))
                    .child(tr("Tools")),
            );
        for (category, tools) in tools::grouped() {
            list = list.child(
                div()
                    .px_2()
                    .pt_3()
                    .pb_1()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::MUTED))
                    .child(category.label().to_uppercase()),
            );
            for tool in tools {
                let active = self.screen == Screen::Tool(tool);
                list = list.child(
                    div()
                        .id(SharedString::from(format!("tool-{tool:?}")))
                        .debug_selector(move || format!("tool-{tool:?}"))
                        .role(Role::Button)
                        .aria_label(tool.name())
                        .px_2()
                        .py_1()
                        .rounded(px(8.))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .when(active, |d| {
                            d.bg(rgb(theme::ACCENT_TINT))
                                .text_color(rgb(theme::ACCENT))
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(!active, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                        .on_click(cx.listener(move |this, _, _, cx| this.open(tool, cx)))
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            gpui::svg()
                                .path(crate::assets::icon(tool.icon()))
                                .size(px(16.))
                                .flex_none()
                                .text_color(rgb(if active { theme::ACCENT } else { theme::MUTED })),
                        )
                        .child(div().min_w_0().child(tool.name())),
                );
            }
        }
        list
    }

    fn render_overview(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut body = div().flex().flex_col().gap_4().max_w(px(820.));
        for (category, tools) in tools::grouped() {
            let mut group = card(format!("overview-{category:?}"))
                .gap_2()
                .child(label(category.label()));
            for tool in tools {
                group = group.child(
                    div()
                        .id(SharedString::from(format!("overview-{tool:?}")))
                        .role(Role::Button)
                        .aria_label(tool.name())
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .p_2()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| this.open(tool, cx)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    gpui::svg()
                                        .path(crate::assets::icon(tool.icon()))
                                        .size(px(18.))
                                        .flex_none()
                                        .text_color(rgb(theme::ACCENT)),
                                )
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(tool.name()),
                                ),
                        )
                        .child(div().pl(px(26.)).child(muted(tool.description()))),
                );
            }
            body = body.child(group);
        }
        body.into_any_element()
    }

    pub(crate) fn render_heading(&self, tool: ToolId, aside: Option<String>) -> gpui::Div {
        div()
            .flex()
            .items_end()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(muted(format!(
                        "{} › {}",
                        tr("Tools"),
                        tool.category().label()
                    )))
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tool.name()),
                    ),
            )
            .when_some(aside, |d, aside| d.child(muted(aside)))
    }

    pub(crate) fn render_progress(&self) -> Option<gpui::Div> {
        let running = self.running.as_ref()?;
        let steps = (running.steps > 1).then(|| {
            tr("step %(step)d of %(steps)d")
                .replace("%(step)d", &running.step.max(1).to_string())
                .replace("%(steps)d", &running.steps.to_string())
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .rounded(px(12.))
                .bg(rgb(0xfbfbf9))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(14.))
                        .child(
                            div()
                                .id("tool-progress")
                                .role(Role::Status)
                                .child(running.text.clone()),
                        )
                        .children(steps.map(muted)),
                )
                .child(
                    div()
                        .id("tool-progress-bar")
                        .role(Role::ProgressIndicator)
                        .h(px(4.))
                        .w_full()
                        .rounded_full()
                        .bg(rgb(0xdfe6e3))
                        .child(div().h_full().rounded_full().bg(rgb(theme::ACCENT)).w(
                            gpui::relative(if running.steps > 1 {
                                running.step.max(1) as f32 / running.steps as f32
                            } else {
                                0.6
                            }),
                        )),
                ),
        )
    }

    /// The tree changed: the duplicate records shown are looked for again, with the ticks kept, and the corrections proposed are out of date; the comparison with another tree is made again when it is shown.
    pub fn refresh_records(&mut self, db: &saga_db::generic::DbGeneric, cx: &mut Context<Self>) {
        // The corrections proposed may no longer be those to make.
        let repairing = self
            .running
            .as_ref()
            .is_some_and(|r| r.tool == ToolId::Check);
        if let Some(done) = &mut self.check
            && !done.repaired
            && !repairing
        {
            done.stale = true;
            cx.notify();
        }
        if let Some(model) = &self.records {
            self.records = Some(model.refreshed(duplicaterecords::find(db)));
            cx.notify();
        }
        if self.compare.tree_changed() {
            cx.notify();
        }
    }

    pub(crate) fn error_banner(&self, tool: ToolId) -> Option<gpui::Div> {
        self.errors.get(&tool).map(|error| {
            banner(
                true,
                Some(tr("The tool stopped on an error")),
                error.clone(),
            )
        })
    }

    /// "Repair the tree": the verifications before a run, then what they found, then what was corrected.
    fn render_check(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::Check;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let mut column = div()
            .flex()
            .flex_col()
            .gap_4()
            .max_w(px(960.))
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool));
        if let Some(Err(error)) = &self.backup_result {
            column = column.child(banner(
                true,
                Some(tr("The backup could not be made")),
                format!("{error} {}", tr("Nothing was corrected.")),
            ));
        }
        if running {
            return column
                .child(card("check-running").children(self.render_progress()))
                .into_any_element();
        }
        match &self.check {
            None => column
                .child(self.render_check_intro(cx))
                .child(render_verifications(None)),
            Some(done) => {
                let column = column.child(self.render_check_result(done, info, cx));
                if done.checked.findings.is_empty() && !done.repaired {
                    column
                        .child(render_verifications(Some(&done.checked)))
                        .child(self.render_maintenance(done, info, cx))
                } else {
                    // The corrections proposed are followed by the upkeep: nothing to choose there yet.
                    let upkeep = done.repaired || repair::corrections(&done.checked) == 0;
                    column
                        .children(self.render_findings(done, true, cx))
                        .children(self.render_findings(done, false, cx))
                        .when(upkeep, |d| d.child(self.render_maintenance(done, info, cx)))
                        .children(self.render_others(done, cx))
                }
            }
        }
        .into_any_element()
    }

    fn render_check_intro(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        card("check-card")
            .child(card_title(tr("Verify first, correct afterwards")))
            .child(sentence(tr("Saga goes through your tree and shows you what it found. Nothing is changed until you have accepted the corrections.")))
            .child(div().flex().child(verify_button("Verify the tree", true, cx)))
    }

    /// The head of the result: how many corrections, and what can be done.
    fn render_check_result(
        &self,
        done: &CheckDone,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let corrections = repair::corrections(&done.checked);
        let mut text = Vec::new();
        let mut buttons = Vec::new();
        if done.repaired {
            if let Some(Ok((path, time))) = &self.backup_result {
                text.push(
                    tr("Your tree as it was is kept in a copy, made at %s.").replace("%s", time),
                );
                let path = path.clone();
                buttons.push(
                    button("check-open-backup", tr("Open the copy"), false).on_click(cx.listener(
                        move |_, _, _, cx| cx.emit(ToolsEvent::OpenBackup(path.clone())),
                    )),
                );
            }
            let account = repair::account(&done.checked);
            buttons.push(
                button("check-copy", tr("Copy the account"), false).on_click(cx.listener(
                    move |_, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(account.clone()));
                    },
                )),
            );
            buttons.push(verify_button("Verify again", false, cx));
        } else if corrections == 0 {
            text.push(
                tr("%(count)d verifications made in %(seconds)d s.")
                    .replace("%(count)d", &repair::count().to_string())
                    .replace("%(seconds)d", &done.took.as_secs_f64().ceil().to_string()),
            );
            text.push(if done.checked.findings.is_empty() {
                tr("No problem found, nothing was changed.")
            } else {
                tr("Nothing was changed.")
            });
            buttons.push(verify_button("Verify again", false, cx));
        } else {
            text.push(tr(
                "Nothing has been changed yet. Look at the list, then decide.",
            ));
            buttons.push(
                button("check-leave", tr("Change nothing"), false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.check = None;
                        this.backup_result = None;
                        cx.notify();
                    },
                )),
            );
            if done.stale {
                buttons.push(verify_button("Verify again", true, cx));
            } else if !info.readonly {
                let label = if corrections == 1 {
                    tr("Make the correction")
                } else {
                    tr("Make the %d corrections").replace("%d", &corrections.to_string())
                };
                buttons.push(button("check-repair", label, true).on_click(cx.listener(
                    |this, _, _, cx| {
                        let steps = this.repair_steps();
                        this.request(steps, cx);
                    },
                )));
            }
        }
        let note = if done.repaired || corrections == 0 {
            None
        } else if done.stale {
            Some(tr(
                "The tree has changed since: verify it again before you correct.",
            ))
        } else if info.readonly {
            Some(tr(
                "This tree is open for reading only: Saga cannot correct it.",
            ))
        } else {
            Some(tr(
                "A copy of the tree is made just before. The undo history of this session is erased.",
            ))
        };
        card("check-result")
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(280.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(card_title(repair::headline(&done.checked, done.repaired)))
                            .when(!text.is_empty(), |d| d.child(sentence(text.join(" ")))),
                    )
                    .child(div().flex().flex_wrap().gap_3().children(buttons)),
            )
            .children(note.map(muted))
    }

    /// The problems corrected, or those only shown, by verification.
    fn render_findings(
        &self,
        done: &CheckDone,
        corrected: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        /// The problems listed for a verification; thousands would stop the window.
        const LISTED: usize = 100;
        let found: Vec<_> = repair::found(&done.checked)
            .into_iter()
            .filter(|(_, findings)| repair::is_corrected(findings[0]) == corrected)
            .collect();
        if found.is_empty() {
            return None;
        }
        let mut list = card(if corrected {
            "check-corrections"
        } else {
            "check-to-see"
        });
        for (line, findings) in found {
            let title = if corrected {
                line.name
            } else {
                repair::to_see(findings.len())
            };
            let mut group = div()
                .flex()
                .flex_col()
                .child(div().pb_2().child(group_title(title)));
            for (index, finding) in findings.iter().take(LISTED).enumerate() {
                let id = format!("check-open-{:?}-{index}", line.verification);
                group = group.child(self.render_finding(id, finding, done.repaired, cx));
            }
            if findings.len() > LISTED {
                group = group.child(muted(
                    tr("and %d more").replace("%d", &(findings.len() - LISTED).to_string()),
                ));
            }
            list = list.child(group);
        }
        Some(list)
    }

    fn render_finding(
        &self,
        id: String,
        finding: &Finding,
        done: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let (colour, tint) = if !repair::is_corrected(finding) {
            (0x1d5b8f, 0xe4eef6)
        } else if done {
            (theme::ACCENT, theme::ACCENT_TINT)
        } else {
            (0xa4440f, 0xfbefdf)
        };
        let mark = match (repair::is_corrected(finding), done) {
            (false, _) => "!",
            (true, true) => "✓",
            (true, false) => "→",
        };
        let open = finding
            .record
            .clone()
            .filter(|_| repair::can_open(finding, done))
            .map(|(key, handle)| {
                small(id, tr("Open the record"))
                    .flex_none()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(ToolsEvent::Open(key, handle.clone()));
                    }))
            });
        row()
            .items_start()
            .child(
                div()
                    .size(px(22.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(tint))
                    .text_color(rgb(colour))
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .child(mark),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .text_size(px(14.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(repair::title(finding)),
                    )
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(repair::state(finding, done)),
                    )
                    .child(
                        div()
                            .text_color(rgb(colour))
                            .child(repair::remedy(finding, done)),
                    ),
            )
            .children(open)
    }

    /// The indexes of the file: made again after the corrections, or on request.
    fn render_maintenance(
        &self,
        done: &CheckDone,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let text = if done.rebuilt {
            tr(
                "Made again: the search index, the table of the references, the statistics of the given names. Your records do not depend on them.",
            )
        } else if done.checked.bad_reference_map {
            tr(
                "The table of the references no longer matches your records. Saga can make it again without a change to your records.",
            )
        } else {
            tr(
                "Saga can make the search index, the table of the references and the statistics of the given names again, without a change to your records.",
            )
        };
        card("check-maintenance")
            .child(group_title(tr("Upkeep of the file")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(div().flex_1().min_w_0().child(sentence(text)))
                    .when(!done.rebuilt && !info.readonly, |d| {
                        d.child(
                            small("check-rebuild", tr("Make them again"))
                                .flex_none()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.request(vec![ToolRequest::Rebuild], cx);
                                })),
                        )
                    }),
            )
    }

    /// The verifications that found nothing, folded.
    fn render_others(
        &self,
        done: &CheckDone,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let with: Vec<_> = repair::found(&done.checked)
            .into_iter()
            .map(|(line, _)| line.verification)
            .collect();
        let without: Vec<_> = repair::groups()
            .into_iter()
            .flat_map(|(_, lines)| lines)
            .filter(|line| !with.contains(&line.verification))
            .collect();
        if without.is_empty() {
            return None;
        }
        let open = self.check_others;
        let head = div()
            .flex()
            .items_center()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .text_size(px(14.))
                    .child(repair::others(without.len())),
            )
            .child(
                small(
                    "check-others",
                    tr(if open {
                        "Hide the list"
                    } else {
                        "See the list"
                    }),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.check_others = !this.check_others;
                    cx.notify();
                })),
            );
        Some(card("check-others-card").child(head).when(open, |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .children(without.into_iter().map(|line| verification_row(line, true))),
            )
        }))
    }

    fn render_verify(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::Verify;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        // verify.glade: the spin buttons of each page, in order.
        let pages: [(&str, &[(&str, &str)]); 4] = [
            (
                "General",
                &[
                    ("oldage", "Maximum _age"),
                    ("yngmar", "Mi_nimum age to marry"),
                    ("oldmar", "Ma_ximum age to marry"),
                    ("wedder", "Maximum number of _spouses for a person"),
                    (
                        "lngwdw",
                        "Maximum number of consecutive years of _widowhood before next marriage",
                    ),
                    ("oldunm", "Maximum age for an _unmarried person"),
                ],
            ),
            (
                "Women",
                &[
                    ("yngmom", "Mi_nimum age to bear a child"),
                    ("oldmom", "Ma_ximum age to bear a child"),
                    ("mxchildmom", "Maximum number of chil_dren"),
                ],
            ),
            (
                "Men",
                &[
                    ("yngdad", "Mi_nimum age to father a child"),
                    ("olddad", "Ma_ximum age to father a child"),
                    ("mxchilddad", "Maximum number of chil_dren"),
                ],
            ),
            (
                "Families",
                &[
                    ("hwdif", "Maximum husband-wife age _difference"),
                    ("cspace", "Maximum number of years _between children"),
                    ("cbspan", "Maximum _span of years for all children"),
                ],
            ),
        ];
        let mut options = card("verify-options")
            .w(px(400.))
            .flex_none()
            .gap_1()
            .overflow_y_scroll();
        for (page, fields) in pages {
            options = options.child(div().pt_2().child(label(tr(page))));
            for &(key, msgid) in fields.iter() {
                let value = self.verify_options.get(key).unwrap_or_default();
                let step = |delta: i64| {
                    cx.listener(move |this: &mut ToolsView, _: &ClickEvent, _, cx| {
                        let value = this.verify_options.get(key).unwrap_or_default();
                        this.verify_options.set(key, (value + delta).max(0));
                        cx.notify();
                    })
                };
                options = options.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .py_1()
                        .border_b_1()
                        .border_color(rgb(0xeef0ed))
                        .text_size(px(13.))
                        // The label wraps; the stepper keeps its width.
                        .child(div().flex_1().min_w_0().child(menu_label(msgid)))
                        .child(div().flex_none().child(
                            small(format!("verify-{key}-minus"), "−".into()).on_click(step(-1)),
                        ))
                        .child(
                            div()
                                .id(SharedString::from(format!("verify-{key}")))
                                .flex_none()
                                .w(px(30.))
                                .text_right()
                                .child(value.to_string()),
                        )
                        .child(div().flex_none().child(
                            small(format!("verify-{key}-plus"), "+".into()).on_click(step(1)),
                        )),
                );
            }
        }
        options = options
            .child(
                checkbox(
                    "verify-estimate",
                    menu_label("_Estimate missing or inexact dates"),
                    self.verify_options.estimate_age,
                )
                .pt_2()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.verify_options.estimate_age = !this.verify_options.estimate_age;
                    cx.notify();
                })),
            )
            .child(
                checkbox(
                    "verify-invdate",
                    menu_label("_Identify invalid dates"),
                    self.verify_options.invdate,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.verify_options.invdate = !this.verify_options.invdate;
                    cx.notify();
                })),
            );
        let run_label = if self.verify.is_some() {
            tr("Run again")
        } else {
            menu_label("_Run")
        };
        let run = button("verify-run", run_label, true).on_click(cx.listener(|this, _, _, cx| {
            let steps = this.verify_steps();
            this.request(steps, cx);
        }));
        let results = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_4()
            .when(!running, |d| d.children(self.render_loops(cx)))
            .child(self.render_verify_results(running, cx));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            // The button stands in the heading, as the other tools': under the limits, it was below the fold of the window.
            .child(self.render_heading(tool, None).child(run))
            .children(self.error_banner(tool))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_4()
                    .child(options)
                    .child(results),
            )
            .into_any_element()
    }

    fn render_verify_results(
        &self,
        running: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut panel = card("verify-results")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_0()
            .gap_0();
        if running {
            return panel.p_5().children(self.render_progress());
        }
        let Some(model) = &self.verify else {
            return panel.p_5().child(muted(tr(
                "Set the limits, then Run: the warnings will be listed here.",
            )));
        };
        let caption = tr("%(warnings)d warnings · %(marked)d marked")
            .replace("%(warnings)d", &model.rows.len().to_string())
            .replace("%(marked)d", &model.marked().to_string());
        let hide = model.hide_marked;
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .px_3()
                .py_3()
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::MUTED))
                        .child(caption.to_uppercase()),
                )
                .child(
                    small("verify-mark-all", menu_label("_Mark all")).on_click(
                        cx.listener(|this, _, _, cx| this.verify_marks_all(Some(true), cx)),
                    ),
                )
                .child(
                    small("verify-unmark-all", menu_label("_Unmark all")).on_click(
                        cx.listener(|this, _, _, cx| this.verify_marks_all(Some(false), cx)),
                    ),
                )
                .child(
                    small("verify-invert", menu_label("In_vert marks"))
                        .on_click(cx.listener(|this, _, _, cx| this.verify_marks_all(None, cx))),
                )
                .child(
                    checkbox("verify-hide", menu_label("_Hide marked"), hide).on_click(
                        cx.listener(move |this, _, _, cx| this.set_hide_marked(!hide, cx)),
                    ),
                ),
        );
        if model.rows.is_empty() {
            return panel.child(div().p_5().child(muted(tr("No warning was found."))));
        }
        let items = self.verify_items();
        panel
            .child(header(&[
                (gramps("Mark"), 0.08),
                (gramps("Warning"), 0.46),
                (tr("ID"), 0.12),
                (gramps("Name"), 0.34),
            ]))
            .child(
                uniform_list(
                    "verify-rows",
                    items.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_verify_rows(&items, range, cx)
                    }),
                )
                .track_scroll(&self.verify_scroll)
                .flex_1(),
            )
            .child(
                div()
                    .px_3()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(0xeef0ed))
                    .child(muted(format!(
                        "{} {}",
                        tr("Double-click on a row to view/edit data"),
                        tr("A marked warning stays marked at the next verification.")
                    ))),
            )
    }

    fn render_verify_rows(
        &self,
        items: &[VerifyItem],
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.verify else {
            return Vec::new();
        };
        range
            .filter_map(|index| items.get(index).copied())
            .map(|item| match item {
                VerifyItem::Group(group, shown) => {
                    let open = self.expanded.contains(&group);
                    let error = model.groups[group].error;
                    div()
                        .id(SharedString::from(format!("verify-group-{group}")))
                        .w_full()
                        .h(px(ROW))
                        .flex()
                        .items_center()
                        .px_3()
                        .border_b_1()
                        .border_color(rgb(0xeef0ed))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.expanded.remove(&group) {
                                this.expanded.insert(group);
                            }
                            cx.notify();
                        }))
                        .child(
                            div().w(gpui::relative(0.08)).child(
                                checkbox(
                                    format!("verify-group-mark-{group}"),
                                    String::new(),
                                    model.group_marked(group),
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_verify_group(group, cx);
                                    },
                                )),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::MEDIUM)
                                .when(error, |d| d.text_color(rgb(0xa3302a)))
                                .child(format!(
                                    "{} {}",
                                    if open { "▾" } else { "▸" },
                                    model.group_text(group, shown)
                                )),
                        )
                        .into_any_element()
                }
                VerifyItem::Row(row) => {
                    let (result, marked) = &model.rows[row];
                    let key = verify_key(result.the_type);
                    let handle = result.handle.clone();
                    div()
                        .id(SharedString::from(format!("verify-row-{row}")))
                        .w_full()
                        .h(px(ROW))
                        .flex()
                        .items_center()
                        .px_3()
                        .border_b_1()
                        .border_color(rgb(0xeef0ed))
                        .text_size(px(14.))
                        .when(*marked, |d| d.text_color(rgb(0x8a939b)))
                        .when(
                            result.severity == saga_calc::tool::verify::ERROR && !marked,
                            |d| d.text_color(rgb(0xa3302a)),
                        )
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                            if event.click_count() > 1 {
                                cx.emit(ToolsEvent::Open(key, handle.clone()));
                            }
                        }))
                        .child(
                            div().w(gpui::relative(0.08)).pl_4().child(
                                checkbox(format!("verify-mark-{row}"), String::new(), *marked)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_verify(row, cx);
                                    })),
                            ),
                        )
                        .child(div().w(gpui::relative(0.46)).child(result.msg.clone()))
                        .child(
                            div()
                                .w(gpui::relative(0.12))
                                .child(id_text(result.saga_id.clone())),
                        )
                        .child(div().w(gpui::relative(0.34)).child(result.name.clone()))
                        .into_any_element()
                }
            })
            .collect()
    }

    /// The loops found with the inconsistencies: a line when there is none, else a warning, the rows of Gramps' list, and what to do with the one chosen.
    fn render_loops(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let rows = self.loops.as_ref()?;
        let block = div().flex().flex_col().flex_none().gap_3();
        if rows.is_empty() {
            return Some(
                block.child(
                    div()
                        .debug_selector(|| "loop-none".to_owned())
                        .child(banner(
                            false,
                            None,
                            tr("No loop was found: no one is their own ancestor."),
                        )),
                ),
            );
        }
        let loops = rows
            .iter()
            .map(|r| r.loop_number.as_str())
            .collect::<HashSet<_>>()
            .len();
        let block = block.child(banner(
            true,
            Some(tr("Loops found: %d").replace("%d", &loops.to_string())),
            tr("A loop makes a person their own ancestor. It is almost always a wrong link, often after a merge or an import."),
        ));
        let columns = [
            (String::new(), 0.05),
            (saga_i18n::own("Gramps ID"), 0.15),
            (gramps("Parent"), 0.24),
            (saga_i18n::own("Gramps ID"), 0.15),
            (gramps("Child"), 0.24),
            (tr("Family ID"), 0.17),
        ];
        let mut table = card("loop-table")
            .p_0()
            .gap_0()
            .max_h(px(240.))
            .overflow_y_scroll()
            .child(header(&columns));
        for (index, row) in rows.iter().enumerate() {
            let selected = self.loop_selected == Some(index);
            let family = row.family_id.clone();
            table = table.child(
                div()
                    .id(SharedString::from(format!("loop-row-{index}")))
                    .debug_selector(move || format!("loop-row-{index}"))
                    .flex()
                    .items_center()
                    .px_3()
                    .h(px(ROW))
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(rgb(theme::ACCENT_TINT)))
                    .when(!selected, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        this.loop_selected = Some(index);
                        if event.click_count() > 1 {
                            cx.emit(ToolsEvent::OpenFamily(family.clone()));
                        }
                        cx.notify();
                    }))
                    .child(div().w(gpui::relative(0.05)).child(row.loop_number.clone()))
                    .child(
                        div()
                            .w(gpui::relative(0.15))
                            .child(id_text(row.parent_id.clone())),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.24))
                            .font_weight(FontWeight::MEDIUM)
                            .child(row.parent_name.clone()),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.15))
                            .child(id_text(row.child_id.clone())),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.24))
                            .font_weight(FontWeight::MEDIUM)
                            .child(row.child_name.clone()),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.17))
                            .child(id_text(row.family_id.clone())),
                    ),
            );
        }
        let selected = self.loop_selected.and_then(|i| rows.get(i)).cloned();
        Some(block.child(table).when_some(selected, |d, row| {
            let family = row.family_id.clone();
            let child = row.child_id.clone();
            d.child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        button(
                            "loop-open-family",
                            tr("Open the family %s").replace("%s", &row.family_id),
                            true,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ToolsEvent::OpenFamily(family.clone()))
                        })),
                    )
                    .child(
                        button("loop-show-tree", tr("Show in the tree"), false).on_click(
                            cx.listener(move |_, _, _, cx| {
                                cx.emit(ToolsEvent::ShowInTree(child.clone()))
                            }),
                        ),
                    ),
            )
        }))
    }

    fn render_unused(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::RemoveUnused;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let mut search = div().flex().flex_wrap().items_center().gap_4().child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(tr("Search among")),
        );
        for (index, msgid) in UNUSED_LABELS.iter().enumerate() {
            search = search.child(
                checkbox(
                    format!("unused-option-{index}"),
                    tr(msgid),
                    self.unused_options[index],
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.unused_options[index] = !this.unused_options[index];
                    cx.notify();
                })),
            );
        }
        search = search.child(div().flex_1()).child(
            button("unused-find", menu_label("_Find"), self.unused.is_none()).on_click(
                cx.listener(|this, _, _, cx| {
                    let options = this.unused_options;
                    this.request(vec![ToolRequest::FindUnused(options)], cx)
                }),
            ),
        );
        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .child(card("unused-search").py_3().child(search));
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some(model) = &self.unused {
            let marked = model.marked().len();
            let caption = tr("%(objects)d objects referenced by nothing · %(marked)d marked")
                .replace("%(objects)d", &model.rows.len().to_string())
                .replace("%(marked)d", &marked.to_string());
            let mut panel = card("unused-results")
                .flex_1()
                .min_h_0()
                .p_0()
                .gap_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_3()
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::MUTED))
                                .child(caption.to_uppercase()),
                        )
                        .child(small("unused-mark-all", menu_label("_Mark all")).on_click(
                            cx.listener(|this, _, _, cx| this.unused_marks(None, Some(true), cx)),
                        ))
                        .child(
                            small("unused-unmark-all", menu_label("_Unmark all")).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.unused_marks(None, Some(false), cx)
                                }),
                            ),
                        )
                        .child(
                            small("unused-invert", menu_label("In_vert marks")).on_click(
                                cx.listener(|this, _, _, cx| this.unused_marks(None, None, cx)),
                            ),
                        ),
                );
            if model.rows.is_empty() {
                panel = panel.child(div().p_5().child(muted(tr("No unused object was found."))));
            } else {
                let count = model.rows.len();
                panel = panel
                    .child(header(&[
                        (gramps("Mark"), 0.08),
                        (gramps("Type"), 0.16),
                        (tr("ID"), 0.12),
                        (gramps("Name"), 0.64),
                    ]))
                    .child(
                        uniform_list(
                            "unused-rows",
                            count,
                            cx.processor(|this, range: Range<usize>, _window, cx| {
                                this.render_unused_rows(range, cx)
                            }),
                        )
                        .track_scroll(&self.unused_scroll)
                        .flex_1(),
                    );
            }
            let enabled = marked > 0 && !info.readonly;
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(0xeef0ed))
                    .child(div().flex_1().child(muted(format!(
                        "{} {}",
                        tr("Double-click on a row to view/edit data"),
                        tr("The removal is one change, which Undo takes back.")
                    ))))
                    .child(
                        div()
                            .id("unused-remove")
                            .debug_selector(|| "unused-remove".to_owned())
                            .role(Role::Button)
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .text_sm()
                            .bg(rgb(0xa3302a))
                            .text_color(rgb(theme::PANEL))
                            .when(!enabled, |d| d.opacity(0.5))
                            .when(enabled, |d| d.cursor_pointer())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !enabled {
                                    return;
                                }
                                let rows = this
                                    .unused
                                    .as_ref()
                                    .map(UnusedModel::marked)
                                    .unwrap_or_default();
                                this.request(vec![ToolRequest::RemoveUnused(rows)], cx);
                            }))
                            .child(
                                tr("Remove the %d marked objects")
                                    .replace("%d", &marked.to_string()),
                            ),
                    ),
            );
            column = column.child(panel);
        }
        column
            .child(banner(
                false,
                None,
                tr("An object is unused when no person, family, event or other object refers to it. Nothing is marked when the results open: mark what to remove. For a media object, only its record is removed, never the file on the disk."),
            ))
            .into_any_element()
    }

    fn render_unused_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.unused else {
            return Vec::new();
        };
        range
            .filter_map(|index| model.rows.get(index).map(|row| (index, row)))
            .map(|(index, (row, marked))| {
                let key = unused_key(row);
                let handle = row.handle.clone();
                div()
                    .id(SharedString::from(format!("unused-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                        if event.click_count() > 1 {
                            cx.emit(ToolsEvent::Open(key, handle.clone()));
                        }
                    }))
                    .child(div().w(gpui::relative(0.08)).child(
                        checkbox(format!("unused-mark-{index}"), String::new(), *marked).on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.unused_marks(Some(index), None, cx);
                            }),
                        ),
                    ))
                    .child(div().w(gpui::relative(0.16)).child(type_name(key)))
                    .child(
                        div()
                            .w(gpui::relative(0.12))
                            .child(id_text(row.saga_id.clone())),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.64))
                            .truncate()
                            .child(row.text.clone()),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// "Normalise sources from web links": Preview, the numbers of what Apply writes, the repositories, registers and citations with their tick boxes, the sources removed or kept, the links not recognised, Apply and Copy the preview.
    fn render_normalize(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::NormalizeSources;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let intro = card("normalize-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Nothing is written until you apply: the preview shows every repository, source and citation the run creates, changes or removes.",
                    ))))
                    .child(
                        button("normalize-preview", tr("Preview"), self.normalize.is_none())
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request(vec![ToolRequest::NormalizePreview], cx)
                            })),
                    ),
            );
        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .child(intro);
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some((title, text)) = self.messages.get(&tool) {
            column = column.child(banner(false, Some(title.clone()), text.clone()));
        }
        let Some(model) = &self.normalize else {
            return column.into_any_element();
        };
        let s = model.summary();
        let numbers = [
            (
                tr("Repositories"),
                tr("%(new)d new, %(reused)d reused")
                    .replace("%(new)d", &s.repositories_new.to_string())
                    .replace("%(reused)d", &s.repositories_reused.to_string()),
            ),
            (
                tr("Register sources"),
                tr("%(new)d new, %(reused)d reused")
                    .replace("%(new)d", &s.sources_new.to_string())
                    .replace("%(reused)d", &s.sources_reused.to_string()),
            ),
            (
                tr("Citations"),
                tr("%(moved)d moved, %(new)d new")
                    .replace("%(moved)d", &s.citations_moved.to_string())
                    .replace("%(new)d", &s.citations_new.to_string()),
            ),
            (
                tr("Original sources"),
                tr("%(removed)d removed, %(kept)d kept")
                    .replace("%(removed)d", &s.sources_removed.to_string())
                    .replace("%(kept)d", &s.sources_kept.to_string()),
            ),
            (tr("Links not recognised"), s.unrecognised.to_string()),
        ];
        let mut summary = div().flex().flex_wrap().gap_3();
        for (index, (title, value)) in numbers.into_iter().enumerate() {
            summary = summary.child(
                div()
                    .id(SharedString::from(format!("normalize-number-{index}")))
                    .flex()
                    .flex_col()
                    .px_4()
                    .py_2()
                    .rounded(px(10.))
                    .bg(rgb(theme::PANEL))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .child(muted(title))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(value),
                    ),
            );
        }
        column = column.child(summary);
        let tab = self.normalize_tab;
        let count = match tab {
            NormalizeTab::Preview => model.rows().len(),
            _ => model.lines(tab).len(),
        };
        let mut tabs = div().flex().flex_wrap().gap_2();
        for (index, (which, title)) in [
            (NormalizeTab::Preview, tr("Preview")),
            (NormalizeTab::Removed, tr("Sources removed")),
            (
                NormalizeTab::Kept,
                tr("Sources kept: they hold more than their links"),
            ),
            (
                NormalizeTab::Unrecognised,
                tr("Links not recognised, left as they are"),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let text = match which {
                NormalizeTab::Preview => title,
                _ => format!("{title} · {}", model.lines(which).len()),
            };
            tabs = tabs.child(
                chip(format!("normalize-tab-{index}"), text, tab == which).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.normalize_tab = which;
                        cx.notify();
                    },
                )),
            );
        }
        column = column.child(tabs);
        let enabled = !model.current().moves.is_empty() && !info.readonly;
        let mut panel = card("normalize-results")
            .flex_1()
            .min_h(px(320.))
            .p_0()
            .gap_0();
        if count == 0 && tab == NormalizeTab::Preview {
            panel = panel.child(
                div()
                    .p_5()
                    .child(muted(tr("No source has a web link the tool recognises."))),
            );
        } else if count == 0 {
            panel = panel.child(div().p_5().child(muted(tr("None."))));
        } else {
            panel = panel.child(
                uniform_list(
                    "normalize-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        this.render_normalize_rows(range, cx)
                    }),
                )
                .track_scroll(&self.normalize_scroll)
                .flex_1(),
            );
        }
        let report = model.current().report().join("\n");
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_3()
                .border_t_1()
                .border_color(rgb(0xeef0ed))
                .child(div().flex_1().min_w_0().child(muted(format!(
                    "{} {}",
                    tr("Untick a repository or a register to leave it out: the sources with a link to it are left as they are."),
                    tr("Applying is one change, which Undo takes back.")
                ))))
                .child(small("normalize-copy", tr("Copy the preview")).flex_none().on_click(
                    move |_, _, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(report.clone()))
                    },
                ))
                .child(
                    button("normalize-apply", tr("Apply"), enabled).flex_none().on_click(cx.listener(
                        move |this, _, _, cx| {
                            if !enabled {
                                return;
                            }
                            if let Some(model) = &this.normalize {
                                let plan = model.current().clone();
                                this.request(vec![ToolRequest::NormalizeApply(plan)], cx);
                            }
                        },
                    )),
                ),
        );
        column = column.child(panel);
        column.into_any_element()
    }

    /// "Find duplicate records": Search, the groups by kind with their tick boxes, and Merge.
    fn render_records(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::DuplicateRecords;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let intro = card("records-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Nothing is written until you merge. The notes, images and links of the citations ticked in a group go to the first one ticked, and the others are removed.",
                    ))))
                    .child(
                        button("records-search", tr("Search"), self.records.is_none())
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request(vec![ToolRequest::RecordsSearch], cx)
                            })),
                    ),
            );
        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .child(intro);
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some((title, text)) = self.messages.get(&tool) {
            column = column.child(banner(false, Some(title.clone()), text.clone()));
        }
        let Some(model) = &self.records else {
            return column.into_any_element();
        };
        let kind = self.records_kind;
        let mut tabs = div().flex().flex_wrap().gap_2();
        for (index, (which, title)) in [
            (GroupKind::Same, tr("Same record")),
            (GroupKind::SameLink, tr("Same link")),
            (GroupKind::Pages, tr("Record over several views")),
            (GroupKind::Doubtful, tr("To check")),
            (GroupKind::NoNumber, tr("Number missing")),
        ]
        .into_iter()
        .enumerate()
        {
            tabs = tabs.child(
                chip(
                    format!("records-tab-{index}"),
                    format!("{title} · {}", model.count(which)),
                    kind == which,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.records_kind = which;
                    cx.notify();
                })),
            );
        }
        let help = match kind {
            GroupKind::Same => tr("The same source, view, number, year and kind of record."),
            GroupKind::SameLink => {
                tr("The same page of a web site, by its link: citing it once is enough.")
            }
            GroupKind::Pages => tr(
                "The same source and the same events, on views that follow each other. The citation kept names all the views, with their images and links.",
            ),
            GroupKind::Doubtful => tr(
                "The same number, but the view, the year, the date or the kind of record differs or is not known.",
            ),
            GroupKind::NoNumber => tr(
                "The same view, which can hold several records: give each its number, or tick those that are the same record.",
            ),
        };
        column = column.child(tabs).child(muted(help));
        let count = model.rows(kind).len();
        let mut panel = card("records-results")
            .flex_1()
            .min_h(px(320.))
            .p_0()
            .gap_0();
        panel = if count == 0 {
            panel.child(div().flex_1().p_5().child(muted(tr("None."))))
        } else {
            panel.child(
                uniform_list(
                    "records-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        this.render_records_rows(range, cx)
                    }),
                )
                .track_scroll(&self.records_scroll)
                .flex_1(),
            )
        };
        let lists = model.lists();
        let merged: usize = lists.iter().map(|l| l.len() - 1).sum();
        let enabled = merged > 0 && !info.readonly;
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_3()
                .border_t_1()
                .border_color(rgb(0xeef0ed))
                .child(div().flex_1().min_w_0().child(muted(format!(
                    "{} {}",
                    tr("%d citations will be merged into another.")
                        .replace("%d", &merged.to_string()),
                    tr("Merging is one change, which Undo takes back.")
                ))))
                .child(
                    button("records-merge", tr("Merge"), enabled)
                        .flex_none()
                        .when(!enabled, |d| d.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if enabled {
                                this.request(vec![ToolRequest::RecordsMerge(lists.clone())], cx);
                            }
                        })),
                ),
        );
        column.child(panel).into_any_element()
    }

    fn render_records_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.records else {
            return Vec::new();
        };
        let rows = model.rows(self.records_kind);
        range
            .filter_map(|index| rows.get(index).map(|row| (index, *row)))
            .map(|(index, row)| {
                let (g, ticked) = match row {
                    RecordsRow::Group(g) => (g, model.group_ticked(g)),
                    RecordsRow::Citation(g, c) => {
                        (g, model.ticked(g, &model.groups[g].citations[c].handle))
                    }
                };
                let group = &model.groups[g];
                let line = div()
                    .id(SharedString::from(format!("records-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .child(
                        checkbox(format!("records-tick-{index}"), String::new(), ticked).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if let Some(model) = &mut this.records {
                                    model.toggle(row);
                                    cx.notify();
                                }
                            }),
                        ),
                    );
                let RecordsRow::Citation(_, c) = row else {
                    return line
                        .bg(rgb(0xfbfbf9))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(group.source_title.clone()),
                        )
                        .child(muted(
                            tr("%d citations").replace("%d", &group.citations.len().to_string()),
                        ))
                        .into_any_element();
                };
                let citation = &group.citations[c];
                let mut text = Vec::new();
                if let Some(number) = &citation.page.number {
                    text.push(saga_usecases::labels::record_number(number));
                }
                text.push(citation.page.place.clone());
                text.push(
                    saga_usecases::labels::record_title(&citation.subjects)
                        .unwrap_or_else(|| tr("No person")),
                );
                let year = citation
                    .subjects
                    .iter()
                    .filter_map(|s| s.event.as_ref())
                    .map(|e| e.2)
                    .find(|y| *y != 0);
                text.extend(year.map(|y| y.to_string()));
                text.retain(|t| !t.is_empty());
                let date = saga_date::datehandler::display(&citation.date);
                let mut held = vec![citation.saga_id.clone()];
                if !date.is_empty() {
                    held.push(date);
                }
                if citation.notes > 0 {
                    held.push(tr("%d notes").replace("%d", &citation.notes.to_string()));
                }
                if citation.media > 0 {
                    held.push(tr("%d images").replace("%d", &citation.media.to_string()));
                }
                let open = citation.handle.clone();
                let view = citation.handle.clone();
                line.pl(px(32.))
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .child(
                        div()
                            .id(SharedString::from(format!("records-view-{index}")))
                            .debug_selector(move || format!("records-view-{index}"))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .hover(|d| d.underline().text_color(rgb(theme::ACCENT)))
                            .child(text.join(" · "))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(ToolsEvent::ViewCitation(view.clone()))
                            })),
                    )
                    .child(muted(held.join(" · ")).flex_none())
                    .child(
                        small(
                            format!("records-open-{index}"),
                            if citation.page.number.is_none() && group.kind != GroupKind::SameLink {
                                tr("+ record no.")
                            } else {
                                tr("Edit")
                            },
                        )
                        .flex_none()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ToolsEvent::Open(ObjKey::Citation, open.clone()))
                        })),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// Ask for the preview of "Correct the names" with the options shown.
    fn preview_names(&mut self, cx: &mut Context<Self>) {
        self.request(vec![ToolRequest::NamesPreview(self.names_options)], cx);
    }

    /// How to write a part of the names: the preview, when there is one, is made again.
    pub fn choose_case(&mut self, part: Part, case: Case, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        match part {
            Part::Surname => self.names_options.surname = case,
            Part::Given => self.names_options.given = case,
        }
        if self.names.is_some() {
            self.preview_names(cx);
        }
        cx.notify();
    }

    /// "Correct the names": how to write each part, Preview, the writings that change with their tick boxes, Apply. A choice changed after the preview makes it again.
    fn render_names(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::NormalizeNames;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let mut intro = card("names-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()));
        for (part, title) in [
            (Part::Surname, tr("Surnames")),
            (Part::Given, tr("Given names")),
        ] {
            let chosen = match part {
                Part::Surname => self.names_options.surname,
                Part::Given => self.names_options.given,
            };
            let mut choices = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(div().w(px(90.)).flex_none().text_size(px(14.)).child(title));
            for (case, text) in [
                (Case::Capital, tr("Capital + lowercase")),
                (Case::Upper, tr("UPPERCASE")),
                (Case::Lower, tr("lowercase")),
                (Case::Keep, tr("Do not change")),
            ] {
                choices = choices.child(
                    chip(format!("names-{part:?}-{case:?}"), text, chosen == case).on_click(
                        cx.listener(move |this, _, _, cx| this.choose_case(part, case, cx)),
                    ),
                );
            }
            intro = intro.child(choices);
        }
        intro = intro.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().flex_1().min_w_0().child(muted(tr(
                    "Nothing is written before you apply. Small words keep their lowercase: “de La Tour”, “d'Artagnan”.",
                ))))
                .child(
                    button("names-preview", tr("Preview"), self.names.is_none())
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| this.preview_names(cx))),
                ),
        );
        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .child(intro);
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some((title, text)) = self.messages.get(&tool) {
            column = column.child(banner(false, Some(title.clone()), text.clone()));
        }
        let Some(model) = &self.names else {
            return column.into_any_element();
        };
        let shown = self.names_part;
        let mut tabs = div().flex().flex_wrap().items_center().gap_2();
        for (part, title) in [
            (Part::Surname, tr("Surnames")),
            (Part::Given, tr("Given names")),
        ] {
            tabs = tabs.child(
                chip(
                    format!("names-tab-{part:?}"),
                    format!("{title} · {}", model.rows(part).len()),
                    shown == part,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.names_part = part;
                    cx.notify();
                })),
            );
        }
        let all = |on: bool| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                if let Some(model) = &mut this.names {
                    model.tick_all(this.names_part, on);
                    cx.notify();
                }
            })
        };
        tabs = tabs
            .child(div().flex_1())
            .child(small("names-all", tr("Tick all")).on_click(all(true)))
            .child(small("names-none", tr("Untick all")).on_click(all(false)));
        let rows = model.rows(shown);
        let mut panel = card("names-results").flex_1().min_h(px(320.)).p_0().gap_0();
        panel = if rows.is_empty() {
            panel.child(
                div()
                    .flex_1()
                    .p_5()
                    .child(muted(tr("They are all written this way already."))),
            )
        } else {
            panel.child(
                uniform_list(
                    "names-rows",
                    rows.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_names_rows(&rows[range], cx)
                    }),
                )
                .track_scroll(&self.names_scroll)
                .flex_1(),
            )
        };
        let count = model.count();
        let enabled = count > 0 && !info.readonly;
        let apply = ToolRequest::NamesApply(model.options, model.excluded.clone());
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_3()
                .border_t_1()
                .border_color(rgb(0xeef0ed))
                .child(div().flex_1().min_w_0().child(muted(format!(
                    "{} {}",
                    tr("Names to rewrite: %d.").replace("%d", &count.to_string()),
                    tr("Applying is one change, which Undo takes back.")
                ))))
                .child(
                    button("names-apply", tr("Apply"), enabled)
                        .flex_none()
                        .when(!enabled, |d| d.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if enabled {
                                this.request(vec![apply.clone()], cx);
                            }
                        })),
                ),
        );
        column.child(tabs).child(panel).into_any_element()
    }

    fn render_names_rows(&self, rows: &[usize], cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.names else {
            return Vec::new();
        };
        rows.iter()
            .filter_map(|&index| Some((index, model.changes.get(index)?)))
            .map(|(index, change)| {
                let ticked = model.ticked(index);
                div()
                    .id(SharedString::from(format!("names-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(model) = &mut this.names {
                            model.toggle(index);
                            cx.notify();
                        }
                    }))
                    .child(checkbox(
                        format!("names-tick-{index}"),
                        String::new(),
                        ticked,
                    ))
                    .child(
                        div()
                            .w(gpui::relative(0.38))
                            .truncate()
                            .text_color(rgb(theme::MUTED))
                            .child(change.before.clone()),
                    )
                    .child(div().flex_none().text_color(rgb(theme::MUTED)).child("→"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(ticked, |d| d.font_weight(FontWeight::MEDIUM))
                            .when(!ticked, |d| d.text_color(rgb(theme::MUTED)))
                            .child(change.after.clone()),
                    )
                    .child(
                        muted(if change.people == 1 {
                            tr("1 person")
                        } else {
                            tr("%d people").replace("%d", &change.people.to_string())
                        })
                        .flex_none(),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// "Choose the file…": the platform's file dialog, then the file read.
    fn choose_geneanet_file(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Open"))),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    this.request(vec![ToolRequest::GeneanetRead(path)], cx)
                });
            }
        })
        .detach();
    }

    /// "Add the images from Geneanet": Choose the file, the people with who they are in the tree and their images with their tick boxes, and Add.
    fn render_geneanet(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::Geneanet;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let intro = card("geneanet-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Nothing is written until you add the images, and this tool asks nothing of Geneanet. A record goes to the source of its event, a photo to the person.",
                    ))))
                    .child(
                        button(
                            "geneanet-choose",
                            tr("Choose the file…"),
                            self.geneanet.is_none(),
                        )
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| this.choose_geneanet_file(cx))),
                    ),
            );
        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .child(intro);
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some((title, text)) = self.messages.get(&tool) {
            column = column.child(banner(false, Some(title.clone()), text.clone()));
        }
        let Some(model) = &self.geneanet else {
            return column.into_any_element();
        };
        let (found, to_choose, missing) = model.counts();
        column = column.child(muted(
            tr("People found: %(found)d. To choose: %(choose)d. Not in the tree: %(missing)d.")
                .replace("%(found)d", &found.to_string())
                .replace("%(choose)d", &to_choose.to_string())
                .replace("%(missing)d", &missing.to_string()),
        ));
        let count = model.rows().len();
        let mut panel = card("geneanet-results")
            .flex_1()
            .min_h(px(320.))
            .p_0()
            .gap_0();
        panel = if count == 0 {
            panel.child(div().flex_1().p_5().child(muted(tr("None."))))
        } else {
            panel.child(
                uniform_list(
                    "geneanet-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        this.render_geneanet_rows(range, cx)
                    }),
                )
                .track_scroll(&self.geneanet_scroll)
                .flex_1(),
            )
        };
        let choices = model.choices();
        let enabled = !choices.is_empty() && !info.readonly;
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_3()
                .border_t_1()
                .border_color(rgb(0xeef0ed))
                .child(div().flex_1().min_w_0().child(muted(format!(
                    "{} {}",
                    tr("Images ticked: %d.").replace("%d", &choices.len().to_string()),
                    tr("Adding them is one change, which Undo takes back.")
                ))))
                .child(
                    button("geneanet-add", tr("Add"), enabled)
                        .flex_none()
                        .when(!enabled, |d| d.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if enabled {
                                this.request(vec![ToolRequest::GeneanetAdd(choices.clone())], cx);
                            }
                        })),
                ),
        );
        column.child(panel).into_any_element()
    }

    fn render_geneanet_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.geneanet else {
            return Vec::new();
        };
        let rows = model.rows();
        range
            .filter_map(|index| rows.get(index).map(|row| (index, *row)))
            .map(|(index, row)| {
                let (GeneanetRow::Person(p)
                | GeneanetRow::Candidate(p, _)
                | GeneanetRow::Image(p, _)) = row;
                let person = &model.people[p];
                let seen = &model.recording.people[person.seen];
                let candidate = model.candidate(p);
                let line = div()
                    .id(SharedString::from(format!("geneanet-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.));
                let tick = |on: bool| {
                    checkbox(format!("geneanet-tick-{index}"), String::new(), on).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if let Some(model) = &mut this.geneanet {
                                model.toggle(row);
                                cx.notify();
                            }
                        }),
                    )
                };
                // Where there is nothing to tick, the texts stay in line.
                let blank = || div().size(px(16.)).flex_none();
                match row {
                    GeneanetRow::Person(_) => {
                        let years = (
                            seen.birth.map_or(0, |(year, ..)| year),
                            seen.death.map_or(0, |(year, ..)| year),
                        );
                        let who = match candidate {
                            Some(c) if person.sure => format!("{} · {}", c.name, c.saga_id),
                            Some(_) => String::new(),
                            None if person.candidates.is_empty() => tr("Not in the tree"),
                            None => tr("Choose who it is"),
                        };
                        let open = candidate.is_some_and(|c| c.images.iter().any(|i| i.is_open()));
                        line.bg(rgb(0xfbfbf9))
                            .child(if open {
                                tick(model.person_ticked(p)).into_any_element()
                            } else {
                                blank().into_any_element()
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(with_years(seen.name(), years)),
                            )
                            .child(muted(who).flex_none())
                            .when_some(candidate, |line, c| {
                                let handle = c.person.clone();
                                line.child(
                                    small(format!("geneanet-open-{index}"), tr("Open"))
                                        .flex_none()
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.emit(ToolsEvent::Open(
                                                ObjKey::Person,
                                                handle.clone(),
                                            ))
                                        })),
                                )
                            })
                    }
                    GeneanetRow::Candidate(_, c) => {
                        let candidate = &person.candidates[c];
                        let handle = candidate.person.clone();
                        line.pl(px(32.))
                            .child(tick(model.is_chosen(p, c)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(with_years(candidate.name.clone(), candidate.years)),
                            )
                            .child(muted(candidate.saga_id.clone()).flex_none())
                            .child(
                                small(format!("geneanet-open-{index}"), tr("Open"))
                                    .flex_none()
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(ToolsEvent::Open(ObjKey::Person, handle.clone()))
                                    })),
                            )
                    }
                    GeneanetRow::Image(_, i) => {
                        let Some(planned) = candidate.and_then(|c| c.images.get(i)) else {
                            return line.into_any_element();
                        };
                        let image = &seen.images[planned.image];
                        let title = match image.title.as_str() {
                            "" => tr("Image"),
                            title => title.to_owned(),
                        };
                        let place = match &planned.place {
                            Place::Person => tr("On the person"),
                            Place::Event { kind, .. } => tr("On the event: %s").replace("%s", kind),
                        };
                        let note = match planned.action {
                            Action::Nothing => tr("already there"),
                            Action::NoFile => tr("not downloaded by the extension"),
                            _ if planned.other_date => tr("another year on Geneanet: %s")
                                .replace("%s", &image.date.map_or(0, |(y, ..)| y).to_string()),
                            _ if planned.other_image => tr("has another image already"),
                            Action::Replace(_) => tr("replaces the image of the web"),
                            Action::Link(_) => tr("already in the tree, linked here"),
                            Action::Add => String::new(),
                        };
                        let mut held = vec![place, note];
                        held.retain(|text| !text.is_empty());
                        line.pl(px(32.))
                            .child(if planned.is_open() {
                                tick(model.ticked(p, i)).into_any_element()
                            } else {
                                blank().into_any_element()
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .when(!planned.is_open(), |d| d.opacity(0.6))
                                    .child(title),
                            )
                            .child(muted(held.join(" · ")).flex_none())
                    }
                }
                .into_any_element()
            })
            .collect()
    }

    /// "Normalise places": what is sent to Wikidata, Use only the answers kept, Preview, the lookup's progress, the numbers of what Apply writes, the hierarchy with its tick boxes, the places left alone, Copy the preview and Apply.
    fn render_places(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::NormalizePlaces;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let looking = self.places_lookup.is_some();
        let offline = self.places_offline;
        let intro = card("places-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(muted(tr(
                "The names and codes of the places are sent to Wikidata, never the people; its answers are kept on this computer, so that a second run needs no network.",
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        checkbox(
                            "places-offline",
                            tr("Use only the answers kept from earlier runs"),
                            offline,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.places_offline = !this.places_offline;
                            cx.notify();
                        })),
                    )
                    .child(div().flex_1())
                    .child(
                        small("places-forget", tr("Forget Wikidata's answers"))
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let lookup = WikidataLookup::new(Some(WikidataLookup::default_cache()), true);
                                if let Err(error) = lookup.clear_cache() {
                                    this.errors.insert(ToolId::NormalizePlaces, error.to_string());
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        button("places-preview", tr("Preview"), !looking)
                            .flex_none()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !looking {
                                    this.request(vec![ToolRequest::PlacesPreview], cx)
                                }
                            })),
                    ),
            );
        let mut column = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .child(intro);
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some(status) = &self.places_lookup {
            let progress = lookup_progress(&status.lock(), Instant::now());
            return column
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_4()
                        .rounded(px(12.))
                        .bg(rgb(0xfbfbf9))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .gap_3()
                                .text_size(px(14.))
                                .child(
                                    div()
                                        .id("places-progress")
                                        .role(Role::Status)
                                        .min_w_0()
                                        .truncate()
                                        .child(progress.title),
                                )
                                .child(muted(progress.counts).flex_none()),
                        )
                        .child(
                            div()
                                .id("places-progress-bar")
                                .role(Role::ProgressIndicator)
                                .h(px(4.))
                                .w_full()
                                .rounded_full()
                                .bg(rgb(0xdfe6e3))
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .bg(rgb(if progress.pause.is_some() {
                                            0xc9a227
                                        } else {
                                            theme::ACCENT
                                        }))
                                        .w(gpui::relative(progress.share)),
                                ),
                        )
                        .children(progress.pause.map(|text| {
                            div()
                                .id("places-pause")
                                .role(Role::Status)
                                .text_size(px(13.))
                                .text_color(rgb(0x8a6d00))
                                .child(text)
                        })),
                )
                .into_any_element();
        }
        if let Some((title, text)) = self.messages.get(&tool) {
            column = column.child(banner(false, Some(title.clone()), text.clone()));
        }
        let Some(model) = &self.places else {
            return column.into_any_element();
        };
        let s = model.current().summary();
        let numbers = [
            (tr("Places created"), s.created.to_string()),
            (tr("Places changed"), (s.changed + s.reused).to_string()),
            (tr("Places merged"), s.merged.to_string()),
            (
                tr("Doubtful merges, unticked"),
                model.plan.doubtful().len().to_string(),
            ),
            (
                tr("Places left alone"),
                model.plan.left_alone.len().to_string(),
            ),
        ];
        let mut summary = div().flex().flex_wrap().gap_3();
        for (index, (title, value)) in numbers.into_iter().enumerate() {
            summary = summary.child(
                div()
                    .id(SharedString::from(format!("places-number-{index}")))
                    .flex()
                    .flex_col()
                    .px_4()
                    .py_2()
                    .rounded(px(10.))
                    .bg(rgb(theme::PANEL))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .child(muted(title))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(value),
                    ),
            );
        }
        column = column.child(summary);
        let tab = self.places_tab;
        let count = match tab {
            PlacesTab::Preview => model.rows().len(),
            PlacesTab::LeftAlone => model.left_alone().len(),
        };
        let mut tabs = div().flex().flex_wrap().gap_2();
        for (index, (which, text)) in [
            (PlacesTab::Preview, tr("Preview")),
            (
                PlacesTab::LeftAlone,
                format!(
                    "{} · {}",
                    tr("Places left as they are"),
                    model.plan.left_alone.len()
                ),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            tabs = tabs.child(
                chip(format!("places-tab-{index}"), text, tab == which).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.places_tab = which;
                        cx.notify();
                    },
                )),
            );
        }
        let enabled = !model.current().nodes.is_empty() && !info.readonly;
        let report = model.current().report().join("\n");
        let actions = card("places-actions").py_3().child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(div().flex_1().min_w_0().child(muted(format!(
                    "{} {}",
                    tr("Untick a place to leave it out with what it encloses, or a merge to leave that place as it is. The doubtful merges start unticked."),
                    tr("Applying is one change, which Undo takes back.")
                ))))
                .child(small("places-copy", tr("Copy the preview")).flex_none().on_click(
                    move |_, _, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(report.clone()))
                    },
                ))
                .child(
                    button("places-apply", tr("Apply"), enabled).flex_none().on_click(cx.listener(
                        move |this, _, _, cx| {
                            if !enabled {
                                return;
                            }
                            if let Some(model) = &this.places {
                                let plan = model.current().clone();
                                this.request(vec![ToolRequest::PlacesApply(plan)], cx);
                            }
                        },
                    )),
                ),
        );
        column = column.child(actions).child(tabs);
        let mut panel = card("places-results").h(px(560.)).flex_none().p_0().gap_0();
        if count == 0 && tab == PlacesTab::Preview {
            panel = panel.child(div().p_5().child(muted(tr("No place needs normalising."))));
        } else if count == 0 {
            panel = panel.child(div().p_5().child(muted(tr("None."))));
        } else {
            panel = panel.child(
                uniform_list(
                    "places-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        this.render_places_rows(range, cx)
                    }),
                )
                .track_scroll(&self.places_scroll)
                .flex_1(),
            );
        }
        column = column.child(panel);
        column.into_any_element()
    }

    fn render_places_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.places else {
            return Vec::new();
        };
        if self.places_tab == PlacesTab::LeftAlone {
            let lines = model.left_alone();
            return range
                .filter_map(|index| lines.get(index).map(|line| (index, line.clone())))
                .map(|(index, (handle, text))| {
                    div()
                        .id(SharedString::from(format!("places-line-{index}")))
                        .w_full()
                        .h(px(ROW))
                        .flex()
                        .items_center()
                        .px_3()
                        .border_b_1()
                        .border_color(rgb(0xeef0ed))
                        .text_size(px(13.))
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                            if event.click_count() > 1 {
                                cx.emit(ToolsEvent::Open(ObjKey::Place, handle.clone()));
                            }
                        }))
                        .child(div().min_w_0().truncate().child(text))
                        .into_any_element()
                })
                .collect();
        }
        let rows = model.rows();
        let plan = &model.plan;
        range
            .filter_map(|index| rows.get(index).map(|row| (index, *row)))
            .map(|(index, row)| {
                let applied = model.applied(row);
                let depth = match row {
                    PlacesRow::Node(_, depth) | PlacesRow::Original(_, _, depth) => depth,
                };
                let line = div()
                    .id(SharedString::from(format!("places-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl(px(12. + 22. * depth as f32))
                    .pr_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .when(!applied, |d| d.opacity(0.45));
                let tick = checkbox(
                    format!("places-tick-{index}"),
                    String::new(),
                    model.ticked(row),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_places(row, cx)));
                match row {
                    PlacesRow::Node(n, _) => {
                        let node = &plan.nodes[n];
                        let kind = places::place_type(node.kind, &plan.options).string();
                        let state = match (&node.reuse, node.kept()) {
                            (Some(e), _) => format!("{} {}", tr("reused"), e.saga_id),
                            (None, Some(e)) => tr("keeps %s").replace("%s", &e.saga_id),
                            (None, None) => tr("new"),
                        };
                        let mut details = Vec::new();
                        if !node.code.is_empty() {
                            details.push(node.code.clone());
                        }
                        if let Some(id) = &node.wikidata {
                            details.push(id.clone());
                        } else if node.kind != NodeKind::Locality {
                            details.push(tr("not found on Wikidata"));
                        }
                        let dated: Vec<String> = node
                            .parents
                            .iter()
                            .filter(|p| p.start.is_some() || p.end.is_some())
                            .filter_map(|p| {
                                plan.nodes.iter().find(|n| n.key == p.key).map(|parent| {
                                    format!("{} {}", parent.name, tools::link_span(p))
                                })
                            })
                            .collect();
                        if !dated.is_empty() {
                            details.push(dated.join("; "));
                        }
                        line.when(depth == 0, |d| d.bg(rgb(0xfbfbf9)))
                            .child(tick)
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .flex_none()
                                    .child(node.name.clone()),
                            )
                            .child(muted(kind))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(13.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(details.join(" · ")),
                            )
                            .child(chip(format!("places-state-{index}"), state, false))
                            .into_any_element()
                    }
                    PlacesRow::Original(n, o, _) => {
                        let merged = &plan.nodes[n].originals[o];
                        let handle = merged.original.place.handle.clone();
                        line.text_size(px(13.))
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                                if event.click_count() > 1 {
                                    cx.emit(ToolsEvent::Open(ObjKey::Place, handle.clone()));
                                }
                            }))
                            .child(tick)
                            .child(
                                div()
                                    .w(px(70.))
                                    .flex_none()
                                    .child(merged.original.place.saga_id.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(rgb(theme::MUTED))
                                    .child(merged.original.text.clone()),
                            )
                            .child(muted(if merged.original.refs == 1 {
                                tr("1 reference")
                            } else {
                                tr("%d references").replace("%d", &merged.original.refs.to_string())
                            }))
                            .when(merged.doubtful, |d| {
                                d.child(chip(
                                    format!("places-doubt-{index}"),
                                    tr("doubtful"),
                                    false,
                                ))
                            })
                            .into_any_element()
                    }
                }
            })
            .collect()
    }

    fn render_normalize_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.normalize else {
            return Vec::new();
        };
        if self.normalize_tab != NormalizeTab::Preview {
            let lines = model.lines(self.normalize_tab);
            return range
                .filter_map(|index| lines.get(index).map(|line| (index, line.clone())))
                .map(|(index, (handle, text))| {
                    div()
                        .id(SharedString::from(format!("normalize-line-{index}")))
                        .w_full()
                        .h(px(ROW))
                        .flex()
                        .items_center()
                        .px_3()
                        .border_b_1()
                        .border_color(rgb(0xeef0ed))
                        .text_size(px(13.))
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                            if event.click_count() > 1 {
                                cx.emit(ToolsEvent::Open(ObjKey::Source, handle.clone()));
                            }
                        }))
                        .child(div().min_w_0().truncate().child(text))
                        .into_any_element()
                })
                .collect();
        }
        let rows = model.rows();
        let state = |existing: bool| if existing { tr("reused") } else { tr("new") };
        range
            .filter_map(|index| rows.get(index).map(|row| (index, *row)))
            .map(|(index, row)| {
                let applied = model.applied(row);
                let line = div()
                    .id(SharedString::from(format!("normalize-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .when(!applied, |d| d.opacity(0.45));
                match row {
                    NormalizeRow::Repository(r) => {
                        let repo = &model.tree[r];
                        line.bg(rgb(0xfbfbf9))
                            .child(
                                checkbox(
                                    format!("normalize-tick-{index}"),
                                    String::new(),
                                    model.ticked(row),
                                )
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.toggle_normalize(row, cx)
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(repo.site.name),
                            )
                            .child(muted(repo.site.home.to_owned()))
                            .child(div().flex_1())
                            .child(chip(
                                format!("normalize-state-{index}"),
                                match &repo.existing {
                                    Some(e) => format!("{} {}", state(true), e.saga_id),
                                    None => state(false),
                                },
                                false,
                            ))
                            .into_any_element()
                    }
                    NormalizeRow::Register(r, g) => {
                        let register = &model.tree[r].registers[g];
                        line.pl(px(32.))
                            .child(
                                checkbox(
                                    format!("normalize-tick-{index}"),
                                    String::new(),
                                    model.ticked(row),
                                )
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.toggle_normalize(row, cx)
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(register.title.clone()),
                            )
                            .child(muted(
                                tr("%d citations")
                                    .replace("%d", &register.citations.len().to_string()),
                            ))
                            .child(chip(
                                format!("normalize-state-{index}"),
                                match &register.existing {
                                    Some(e) => format!("{} {}", state(true), e.saga_id),
                                    None => state(false),
                                },
                                false,
                            ))
                            .into_any_element()
                    }
                    NormalizeRow::Citation(r, g, c) => {
                        let citation = &model.tree[r].registers[g].citations[c];
                        let handle = citation.citation.handle.clone();
                        let what = if citation.copy {
                            tr("new, copy of %s").replace("%s", &citation.citation.saga_id)
                        } else {
                            citation.citation.saga_id.clone()
                        };
                        let by = citation
                            .cited_by
                            .iter()
                            .map(|(class, id)| format!("{} {id}", gramps(class)))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let url = citation
                            .note_text
                            .lines()
                            .last()
                            .unwrap_or_default()
                            .to_owned();
                        line.pl(px(64.))
                            .text_size(px(13.))
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                                if event.click_count() > 1 {
                                    cx.emit(ToolsEvent::Open(ObjKey::Citation, handle.clone()));
                                }
                            }))
                            .child(div().w(px(150.)).flex_none().truncate().child(what))
                            .child(
                                div()
                                    .w(px(130.))
                                    .flex_none()
                                    .truncate()
                                    .child(citation.page.clone()),
                            )
                            .child(
                                div()
                                    .w(px(170.))
                                    .flex_none()
                                    .truncate()
                                    .text_color(rgb(theme::MUTED))
                                    .child(tr("from %s").replace("%s", &citation.from.saga_id)),
                            )
                            .child(
                                div()
                                    .w(px(220.))
                                    .flex_none()
                                    .truncate()
                                    .text_color(rgb(theme::MUTED))
                                    .child(by),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(rgb(theme::ACCENT))
                                    .child(url),
                            )
                            .into_any_element()
                    }
                }
            })
            .collect()
    }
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
                ToolId::NormalizePlaces => self.render_places(info, cx),
                ToolId::DuplicateRecords => self.render_records(info, cx),
                ToolId::CompareTrees => self.render_compare(info, window, cx),
                ToolId::FindDuplicates => self.render_overview(cx),
            },
        };
        let back =
            (self.from_places && self.screen == Screen::Tool(ToolId::NormalizePlaces)).then(|| {
                // In a row, so that only its text answers to a click.
                div().flex().mb_3().child(
                    crate::editor::link("tools-back-to-places", format!("‹ {}", gramps("Places")))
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
