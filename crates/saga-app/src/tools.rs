//! The model of the Tools section (D23 to D27), without GPUI: the tools Saga ports and their categories, the repair and the backup made before it, the marks of "Verify the Data" and "Remove Unused Objects", and the file where the marks of "Verify the Data" are kept.
//!
//! What each tool computes or repairs is `saga_calc::tool`'s; this module ports what Gramps' windows add around it:
//! - the list of the tools, Saga's own since M9 (Gramps has the Tools dialog of gramps/gui/plug/_dialogs.py and the registrations of gramps/plugins/tool/tools.gpr.py);
//! - `ViewManager.__backup` of gramps/gui/viewmanager.py, the backup, which Saga writes as a copy of the tree ([`backup`]);
//! - `VerifyResults` of gramps/plugins/tool/verify.py: the warnings grouped by message, the marks, Mark all, Unmark all, Invert, Hide marked, and `load_ignored` and `save_ignored` ([`VerifyModel`], [`load_ignored`], [`save_ignored`]);
//! - the marks of `RemoveUnused` of gramps/plugins/tool/removeunused.py ([`UnusedModel`]);
//! - the groups of "Find duplicate records", a Saga addition ([`RecordsModel`] over `saga_calc::tool::duplicaterecords`);
//! - the people and the images of "Add the images from Geneanet", a Saga addition ([`GeneanetModel`] over `saga_calc::tool::geneanet`);
//! - the preview of "Normalise sources from web links", a Saga addition ([`NormalizeModel`] over `saga_calc::tool::normalizesources`);
//! - the preview of "Correct the names", a Saga addition ([`NamesModel`] over `saga_calc::tool::normalizenames`);
//! - the preview of "Normalise places", a Saga addition ([`PlacesModel`] over `saga_calc::tool::normalizeplaces`).
//!
//! Deviations are recorded in `port/notes.md`, M7, batch 12, and M9.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use saga_calc::tool::ToolError;
use saga_calc::tool::check::{self, Checked};
use saga_calc::tool::duplicaterecords::{GroupKind, RecordGroup};
use saga_calc::tool::geneanet::{Candidate, PlannedImage, PlannedPerson, Recording};
use saga_calc::tool::normalizenames::{self, NameChange, Part};
use saga_calc::tool::normalizeplaces::{self, Options as PlacesOptions};
use saga_calc::tool::normalizesources::{NormalizePlan, RepositoryView, Summary, Wording};
use saga_calc::tool::removeunused::{TABLES, UnusedRow};
use saga_calc::tool::verify::{ERROR, VerifyResult};
use saga_calc::tool::wikidata::{LookupError, LookupState, PauseReason, Stage};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::file::FileEnv;
use saga_db::generic::DbError;
use saga_model::baseobj::Handle;
use saga_usecases::geneanet::Choice;
use serde_json::{Value, json};

use crate::i18n::tr;

// ---- The tools and their categories ------------------------------------

/// The groups of the Tools section, by what one comes to do: Saga's own, in place of the categories of `tool_categories` (gramps/gui/plug/tool.py), by decision of the user (`port/notes.md`, M9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Duplicates,
    Tidy,
    Control,
}

impl Category {
    /// The category's name.
    pub fn label(self) -> String {
        tr(match self {
            Category::Duplicates => "Duplicates",
            Category::Tidy => "Tidy after an import",
            Category::Control => "Check the tree",
        })
    }
}

/// The tools of the Tools section, over `saga_calc::tool`. Two of them do the work of several tools of Gramps; "Merge Citations" is not offered, and the Relationship Calculator is on the person sheet (`crate::relationship_view`): decision of the user (`port/notes.md`, M9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolId {
    /// Gramps' "Find Possible Duplicate People".
    FindDuplicates,
    /// "Duplicate records", a Saga addition.
    DuplicateRecords,
    /// "Correct the names", a Saga addition.
    NormalizeNames,
    /// "Tidy the sources", a Saga addition.
    NormalizeSources,
    /// "Tidy the places", a Saga addition.
    NormalizePlaces,
    /// "Preload the history of the places", a Saga addition.
    History,
    /// "Add the images from Geneanet", a Saga addition.
    Geneanet,
    /// "Compare with another tree", a Saga addition.
    CompareTrees,
    /// Gramps' "Verify the Data" and "Find database loop".
    Verify,
    /// Gramps' "Remove Unused Objects".
    RemoveUnused,
    /// Gramps' "Check and Repair Database", then its "Rebuild Secondary Indexes", "Rebuild Reference Maps" and "Rebuild Gender Statistics".
    Check,
}

/// What the Tools section shows of a tool: its name, description (msgids) and category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolInfo {
    pub id: ToolId,
    pub name: &'static str,
    pub description: &'static str,
    pub category: Category,
}

/// The tools, in the order they are shown.
pub const TOOLS: [ToolInfo; 11] = [
    ToolInfo {
        id: ToolId::FindDuplicates,
        name: "Duplicate people",
        description: "Finds the people who may be the same person, and lets you compare them and merge them pair by pair.",
        category: Category::Duplicates,
    },
    ToolInfo {
        id: ToolId::DuplicateRecords,
        name: "Duplicate records",
        description: "Finds the citations that name the same record or the same web page, and the records cited view by view, and merges those you choose.",
        category: Category::Duplicates,
    },
    ToolInfo {
        id: ToolId::NormalizeNames,
        name: "Correct the names",
        description: "Writes all the surnames and given names in one way: in uppercase, in lowercase, or with a capital then lowercase.",
        category: Category::Tidy,
    },
    ToolInfo {
        id: ToolId::NormalizeSources,
        name: "Tidy the sources",
        description: "Turns the web links in the titles of the sources into repositories, one source per register and citations whose note opens the record in one click.",
        category: Category::Tidy,
    },
    ToolInfo {
        id: ToolId::NormalizePlaces,
        name: "Tidy the places",
        description: "Turns flat places such as “Laon, 02408, Aisne, Picardie, France” into a hierarchy of places, finds the communes on Wikidata (official name, code, coordinates, dated enclosing places) and merges the duplicates.",
        category: Category::Tidy,
    },
    ToolInfo {
        id: ToolId::History,
        name: "Preload the history of the places",
        description: "Asks Wikidata, once, for the wars, epidemics and revolutions of the countries and regions where the people of your tree lived, so that every sheet shows them at once with “With history”.",
        category: Category::Tidy,
    },
    ToolInfo {
        id: ToolId::Geneanet,
        name: "Add the images from Geneanet",
        description: "Adds the photos and the records you put on Geneanet to the people of your tree, from the file that Saga's Firefox extension saves while you look at your tree there.",
        category: Category::Tidy,
    },
    ToolInfo {
        id: ToolId::CompareTrees,
        name: "Compare with another tree",
        description: "Shows what someone else's tree has more than yours, and adds what you choose.",
        category: Category::Tidy,
    },
    ToolInfo {
        id: ToolId::Verify,
        name: "Find inconsistencies",
        description: "Lists what seems impossible or rare, such as a death before a birth, and the people who would be their own ancestor. Changes nothing.",
        category: Category::Control,
    },
    ToolInfo {
        id: ToolId::RemoveUnused,
        name: "Remove unused items",
        description: "Lists the events, sources, places, media and notes that nothing in the tree uses, and removes those you choose.",
        category: Category::Control,
    },
    ToolInfo {
        id: ToolId::Check,
        name: "Repair the tree",
        description: "Looks for broken links and missing records in the file of the tree, shows you the corrections, and makes them once you agree.",
        category: Category::Control,
    },
];

impl ToolId {
    /// What the section shows of the tool.
    pub fn info(self) -> &'static ToolInfo {
        TOOLS
            .iter()
            .find(|info| info.id == self)
            .expect("every tool is in the list")
    }

    /// The tool's name.
    pub fn name(self) -> String {
        tr(self.info().name)
    }

    /// The tool's description.
    pub fn description(self) -> String {
        tr(self.info().description)
    }

    /// The tool's icon (`crate::assets::icon`), drawn for Saga.
    pub fn icon(self) -> &'static str {
        match self {
            ToolId::FindDuplicates => "tool-duplicates",
            ToolId::DuplicateRecords => "tool-merge",
            ToolId::NormalizeNames => "tool-names",
            ToolId::NormalizeSources => "tool-links",
            ToolId::Geneanet => "media",
            ToolId::CompareTrees => "tool-duplicates",
            ToolId::NormalizePlaces => "tool-places",
            ToolId::History => "events",
            ToolId::Check => "tool-check",
            ToolId::RemoveUnused => "tool-unused",
            ToolId::Verify => "tool-verify",
        }
    }

    /// The tool's category.
    pub fn category(self) -> Category {
        self.info().category
    }
}

/// The categories with the tools of each, in the order of [`TOOLS`].
pub fn grouped() -> Vec<(Category, Vec<ToolId>)> {
    let mut groups: Vec<(Category, Vec<ToolId>)> = Vec::new();
    for info in &TOOLS {
        match groups.last_mut() {
            Some((category, tools)) if *category == info.category => tools.push(info.id),
            _ => groups.push((info.category, vec![info.id])),
        }
    }
    groups
}

// ---- Check and repair --------------------------------------------------

thread_local! {
    /// The file environment of the check in this thread, for tests: `None` is the process's.
    static FILE_ENV: RefCell<Option<FileEnv>> = const { RefCell::new(None) };
}

/// Use `env` to expand the media path in the checks of this thread, or the process environment again with `None`; for tests, since the examples' media path names `SAGA_RESOURCES`, which only Gramps' launcher sets.
pub fn set_file_env(env: Option<FileEnv>) {
    FILE_ENV.with(|e| *e.borrow_mut() = env);
}

/// The file environment of the check: the process's (`FileEnv::from_process`), unless [`set_file_env`] gave another.
pub fn file_env() -> FileEnv {
    FILE_ENV
        .with(|e| e.borrow().clone())
        .unwrap_or_else(FileEnv::from_process)
}

/// The message of an error that stopped a tool: a media path that names a variable not set says so.
pub fn error_text(error: &ToolError) -> String {
    match error {
        ToolError::File(variable) => {
            tr("The media path of the tree names %s, which is not set: the media files cannot be found.")
                .replace("%s", variable)
        }
        _ => error.to_string(),
    }
}

/// `Check.__init__` in the window, once the user agreed to the corrections: the passes in one batch transaction; an error rolls it back. `None` when the tree is read-only. The dialog Gramps shows for each missing media file is not asked: the references are kept and listed, as from the command line.
pub fn repair(db: &mut DbGeneric, env: FileEnv) -> Result<Option<Checked>, ToolError> {
    check::repair(db, env).inspect_err(|_| {
        // `DbTxn.__exit__` aborts the transaction on an exception: `check::repair` returns its error with the transaction open.
        db.transaction_abort(&mut saga_db::txn::DbTxn::new("", true));
    })
}

/// The name of a backup without its extension, as `ViewManager.__backup` writes it: `<tree name>-<%Y-%m-%d-%H-%M-%S>`, in the user's time zone; a path separator in the name becomes a hyphen.
pub fn backup_name(title: &str) -> String {
    format!(
        "{}-{}",
        title.replace(['/', '\\'], "-"),
        saga_db::clock::strftime("%Y-%m-%d-%H-%M-%S")
    )
}

/// The folder of the backups: the one of the preferences (`database.backup-path`) or, while that setting is Gramps' default, the home folder, the folder of the tree's file.
fn backup_dir(tree_path: &Path) -> PathBuf {
    crate::preferences::backup_path()
        .or_else(|| tree_path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// How many automatic backups of a tree are kept.
pub const AUTOBACKUPS_KEPT: usize = 10;

/// The backup before a repair, never removed: a copy of the tree in a `.saga` file, which opens as any tree, under the name of its file so that nobody takes it for the original (user's request; Gramps writes its XML, `port/notes.md`, M9).
pub fn backup(db: &mut DbGeneric, tree_path: &Path, title: &str) -> Result<PathBuf, DbError> {
    let name = backup_name(title);
    let path = backup_dir(tree_path).join(format!("{name}.saga"));
    db.save_copy(&path, &name, None).map(|()| path)
}

/// `ViewManager.__backup`, for the automatic backups: as [`backup`], then the oldest automatic backups of this tree are removed, all but [`AUTOBACKUPS_KEPT`] (user's request).
pub fn autobackup(db: &mut DbGeneric, tree_path: &Path, title: &str) -> Result<PathBuf, DbError> {
    let name = backup_name(title);
    let dir = backup_dir(tree_path);
    let path = dir.join(format!("{name}.saga"));
    db.save_copy(&path, &name, Some(tree_path))?;
    for old in old_autobackups(&dir, tree_path) {
        if let Err(error) = std::fs::remove_file(&old) {
            log::warn!("{}: {error}", old.display());
        }
    }
    Ok(path)
}

/// The automatic backups of the tree at `tree_path` in `dir` that are one too many, the oldest ones. Only a file that Saga marked as an automatic backup of this very tree counts, and only while nobody has used it: one that is open, or that was written since, may hold the work of a user who went back to it.
fn old_autobackups(dir: &Path, tree_path: &Path) -> Vec<PathBuf> {
    let mut backups: Vec<(f64, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let at = untouched_autobackup(&path, tree_path)?;
            Some((at, path))
        })
        .collect();
    backups.sort_by(|a, b| b.0.total_cmp(&a.0));
    backups
        .into_iter()
        .skip(AUTOBACKUPS_KEPT)
        .map(|(_, path)| path)
        .collect()
}

/// When the automatic backup at `path` was made; `None` when it is anything else, or was used since.
fn untouched_autobackup(path: &Path, tree_path: &Path) -> Option<f64> {
    /// The seconds between the mark of a backup and the end of its writing.
    const WRITING: f64 = 10.;
    if !has_backup_name(path) || path == tree_path || saga_db::utils::lock_path(path).exists() {
        return None;
    }
    let written = std::fs::metadata(path).ok()?.modified().ok()?;
    let written = written
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs_f64();
    let mut db = DbGeneric::load(path, true).ok()?;
    let mark = db.get_metadata(saga_db::generic::AUTOBACKUP_KEY, Value::Null);
    db.close().ok()?;
    let at = mark["at"].as_f64()?;
    (mark["of"].as_str()? == tree_path.to_string_lossy() && written <= at + WRITING).then_some(at)
}

/// Whether a file is named as [`backup_name`] does, so that no other tree is even opened.
fn has_backup_name(path: &Path) -> bool {
    const TIME: &str = "-0000-00-00-00-00-00";
    path.extension().is_some_and(|e| e == "saga")
        && path.file_stem().is_some_and(|stem| {
            let stem = stem.to_string_lossy();
            let shape: String = stem
                .chars()
                .map(|c| if c.is_ascii_digit() { '0' } else { c })
                .collect();
            shape.ends_with(TIME)
        })
}

// ---- Verify the data ---------------------------------------------------

/// A rule's ID and parameters, as `Rule.report_itself` gives them.
pub type RuleId = (i64, Vec<i64>);

/// `VerifyResults.ignores`: the rules marked for each object.
pub type Ignores = BTreeMap<Handle, BTreeSet<RuleId>>;

thread_local! {
    /// The directory of the marks files in this thread, for tests: `None` is Saga's user data directory.
    static MARKS_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Keep the marks files of this thread in `dir` rather than Saga's user data directory, or there again with `None`; for tests, which must not touch the user's.
pub fn set_marks_dir(dir: Option<PathBuf>) {
    MARKS_DIR.with(|d| *d.borrow_mut() = dir);
}

/// `_set_filename`: the file of a tree's marks, named by the MD5 of the tree's path with the extension `vfm`, in Saga's user data directory (Gramps' `USER_DATA_VERSION`).
pub fn ignores_path(tree_path: &Path) -> PathBuf {
    let dir = MARKS_DIR
        .with(|d| d.borrow().clone())
        .unwrap_or_else(saga_db::recentfiles::user_data_dir);
    let md5 = saga_db::file::md5_hex(tree_path.to_string_lossy().as_bytes());
    dir.join(format!("{md5}.vfm"))
}

/// `load_ignored`: the marks kept in `path`, none when the file is missing or cannot be read. Saga writes JSON (`{handle: [[rule, [parameters…]], …]}`) where Gramps pickles its dictionary.
pub fn load_ignored(path: &Path) -> Ignores {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ignores::new();
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
        return Ignores::new();
    };
    let mut ignores = Ignores::new();
    for (handle, rules) in map {
        let set: BTreeSet<RuleId> = rules
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|rule| {
                let id = rule.get(0)?.as_i64()?;
                let params = rule
                    .get(1)?
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_i64)
                    .collect();
                Some((id, params))
            })
            .collect();
        ignores.insert(handle, set);
    }
    ignores
}

/// `save_ignored`: write the marks to `path`; whether it was written.
pub fn save_ignored(path: &Path, ignores: &Ignores) -> bool {
    let map: serde_json::Map<String, Value> = ignores
        .iter()
        .map(|(handle, rules)| {
            let rules: Vec<Value> = rules
                .iter()
                .map(|(id, params)| json!([id, params]))
                .collect();
            (handle.clone(), Value::Array(rules))
        })
        .collect();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(path, Value::Object(map).to_string()).is_ok()
}

/// A group of `VerifyResults`' tree: the warnings with the same message.
#[derive(Debug, Clone, PartialEq)]
pub struct VerifyGroup {
    pub msg: String,
    /// The rows of the group, indexes into [`VerifyModel::rows`].
    pub rows: Vec<usize>,
    /// The first warning's severity is an error: the line is red.
    pub error: bool,
}

/// The list of `VerifyResults`: the results, each with its mark, grouped by message in the order they came.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VerifyModel {
    pub rows: Vec<(VerifyResult, bool)>,
    pub groups: Vec<VerifyGroup>,
    /// "Hide marked".
    pub hide_marked: bool,
}

impl VerifyModel {
    /// `add_results` for each result: marked when `ignores` has its rule for its object; grouped by message (`parent_iter_cache`, keyed by the message since some rules have messages of their own).
    pub fn new(results: Vec<VerifyResult>, ignores: &Ignores) -> Self {
        let mut model = VerifyModel::default();
        for result in results {
            let marked = ignores
                .get(&result.handle)
                .is_some_and(|rules| rules.contains(&result.rule_id));
            let index = model.rows.len();
            match model.groups.iter_mut().find(|g| g.msg == result.msg) {
                Some(group) => group.rows.push(index),
                None => model.groups.push(VerifyGroup {
                    msg: result.msg.clone(),
                    rows: vec![index],
                    error: result.severity == ERROR,
                }),
            }
            model.rows.push((result, marked));
        }
        model
    }

    /// The number of marked warnings.
    pub fn marked(&self) -> usize {
        self.rows.iter().filter(|(_, m)| *m).count()
    }

    /// Whether every warning of a group is marked: the group's own mark.
    pub fn group_marked(&self, group: usize) -> bool {
        self.groups[group].rows.iter().all(|&r| self.rows[r].1)
    }

    /// `selection_toggled` on a warning.
    pub fn toggle(&mut self, row: usize) {
        self.rows[row].1 = !self.rows[row].1;
    }

    /// `selection_toggled` on a group: its warnings all take the opposite of the group's mark.
    pub fn toggle_group(&mut self, group: usize) {
        let mark = !self.group_marked(group);
        for &row in &self.groups[group].rows {
            self.rows[row].1 = mark;
        }
    }

    /// `mark_unmark`: Mark all, Unmark all.
    pub fn mark_all(&mut self, mark: bool) {
        for row in &mut self.rows {
            row.1 = mark;
        }
    }

    /// `invert_clicked`.
    pub fn invert(&mut self) {
        for row in &mut self.rows {
            row.1 = !row.1;
        }
    }

    /// The groups shown and their warnings shown: all, or with "Hide marked" those not marked (a group whose warnings are all marked is hidden).
    pub fn visible(&self) -> Vec<(usize, Vec<usize>)> {
        self.groups
            .iter()
            .enumerate()
            .map(|(index, group)| {
                let rows: Vec<usize> = group
                    .rows
                    .iter()
                    .copied()
                    .filter(|&r| !(self.hide_marked && self.rows[r].1))
                    .collect();
                (index, rows)
            })
            .filter(|(_, rows)| !rows.is_empty())
            .collect()
    }

    /// `set_parent_text`: the group's message with the number of its warnings shown.
    pub fn group_text(&self, group: usize, shown: usize) -> String {
        format!("{} ({shown})", self.groups[group].msg)
    }

    /// `get_new_marking`: the marks of the warnings listed, to be saved.
    pub fn ignores(&self) -> Ignores {
        let mut ignores = Ignores::new();
        for (result, marked) in &self.rows {
            if *marked {
                ignores
                    .entry(result.handle.clone())
                    .or_default()
                    .insert(result.rule_id.clone());
            }
        }
        ignores
    }
}

/// The table of an object a warning names: Gramps' `Rule.TYPE_PERSON` or `TYPE_FAMILY`.
pub fn verify_key(the_type: &str) -> ObjKey {
    if the_type == "Family" {
        ObjKey::Family
    } else {
        ObjKey::Person
    }
}

// ---- Remove unused objects ---------------------------------------------

/// The options of `RemoveUnusedOptions`, in the order of `TABLES`: every table is searched by default.
pub const UNUSED_DEFAULTS: [bool; 7] = [true; 7];

/// The labels of the check buttons of removeunused.glade, in the order of `TABLES`.
pub const UNUSED_LABELS: [&str; 7] = [
    "Search for events",
    "Search for sources",
    "Search for citations",
    "Search for places",
    "Search for media",
    "Search for repositories",
    "Search for notes",
];

/// The table of a row.
pub fn unused_key(row: &UnusedRow) -> ObjKey {
    TABLES
        .iter()
        .find(|(name, _)| *name == row.the_type)
        .map(|(_, key)| *key)
        .expect("a row of the tool")
}

/// The list of `RemoveUnused`: the unused objects, each with its mark, none marked at first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnusedModel {
    pub rows: Vec<(UnusedRow, bool)>,
}

impl UnusedModel {
    /// The rows of `collect_unused`, unmarked (`add_results` appends `False` in the mark column).
    pub fn new(rows: Vec<UnusedRow>) -> Self {
        UnusedModel {
            rows: rows.into_iter().map(|row| (row, false)).collect(),
        }
    }

    /// `selection_toggled`.
    pub fn toggle(&mut self, row: usize) {
        self.rows[row].1 = !self.rows[row].1;
    }

    /// `mark_clicked`, `unmark_clicked`.
    pub fn mark_all(&mut self, mark: bool) {
        for row in &mut self.rows {
            row.1 = mark;
        }
    }

    /// `invert_clicked`.
    pub fn invert(&mut self) {
        for row in &mut self.rows {
            row.1 = !row.1;
        }
    }

    /// The marked rows, in the list's order.
    pub fn marked(&self) -> Vec<UnusedRow> {
        self.rows
            .iter()
            .filter(|(_, m)| *m)
            .map(|(row, _)| row.clone())
            .collect()
    }

    /// After `do_remove`: the marked rows leave the list (`self.real_model.remove(row.iter)`).
    pub fn drop_marked(&mut self) {
        self.rows.retain(|(_, m)| !*m);
    }
}

// ---- Normalise sources from web links ----------------------------------

/// The words the tool writes in the tree, in the interface's language.
pub fn normalize_wording() -> Wording {
    Wording {
        view: tr("view {n}"),
        register_title: tr("{repository}, register {key}"),
        tree_title: tr("Geneanet, tree of {user}"),
    }
}

/// A row of the preview: a repository, a register or a citation, by their places in [`NormalizeModel::tree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizeRow {
    Repository(usize),
    Register(usize, usize),
    Citation(usize, usize, usize),
}

/// What the preview's panel lists: the repositories, registers and citations, or the original sources removed, kept, or with links not recognised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NormalizeTab {
    #[default]
    Preview,
    Removed,
    Kept,
    Unrecognised,
}

/// The preview of "Normalise sources from web links": the plan, and the repositories and registers unticked.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizeModel {
    pub plan: NormalizePlan,
    /// The whole plan as a tree, whatever is unticked.
    pub tree: Vec<RepositoryView>,
    /// The keys unticked: a site's key or a register's.
    pub excluded: HashSet<String>,
    /// The plan less what is unticked, and the original sources it still rewrites.
    current: NormalizePlan,
    moved: HashSet<Handle>,
}

impl NormalizeModel {
    pub fn new(plan: NormalizePlan) -> Self {
        let tree = plan.tree();
        let mut model = NormalizeModel {
            current: plan.clone(),
            plan,
            tree,
            excluded: HashSet::new(),
            moved: HashSet::new(),
        };
        model.refresh();
        model
    }

    fn refresh(&mut self) {
        let excluded: Vec<String> = self.excluded.iter().cloned().collect();
        self.current = self.plan.without(&excluded);
        self.moved = self
            .current
            .moves
            .iter()
            .map(|m| m.source.handle.clone())
            .collect();
    }

    /// The plan Apply writes.
    pub fn current(&self) -> &NormalizePlan {
        &self.current
    }

    /// The numbers of what Apply writes.
    pub fn summary(&self) -> Summary {
        self.current.summary()
    }

    /// Tick or untick a repository (all its registers) or a register.
    pub fn toggle(&mut self, row: NormalizeRow) {
        let key = match row {
            NormalizeRow::Repository(r) => self.tree[r].site.key.to_owned(),
            NormalizeRow::Register(r, g) | NormalizeRow::Citation(r, g, _) => {
                self.tree[r].registers[g].register.clone()
            }
        };
        if !self.excluded.remove(&key) {
            self.excluded.insert(key);
        }
        self.refresh();
    }

    /// Whether a row is ticked: a register is unticked with its repository.
    pub fn ticked(&self, row: NormalizeRow) -> bool {
        let site = |r: usize| !self.excluded.contains(self.tree[r].site.key);
        match row {
            NormalizeRow::Repository(r) => site(r),
            NormalizeRow::Register(r, g) | NormalizeRow::Citation(r, g, _) => {
                site(r) && !self.excluded.contains(&self.tree[r].registers[g].register)
            }
        }
    }

    /// Whether a citation is in the plan Apply writes: its register is ticked, and so is every other register its original source has a link to.
    pub fn applied(&self, row: NormalizeRow) -> bool {
        match row {
            NormalizeRow::Citation(r, g, c) => self
                .moved
                .contains(&self.tree[r].registers[g].citations[c].from.handle),
            _ => self.ticked(row),
        }
    }

    /// The lines of a list tab: the original source (to open it) and its text. The preview tab has none: it lists [`Self::rows`].
    pub fn lines(&self, tab: NormalizeTab) -> Vec<(Handle, String)> {
        let plan = &self.current;
        match tab {
            NormalizeTab::Preview => Vec::new(),
            NormalizeTab::Removed => plan
                .moves
                .iter()
                .filter(|m| m.kept_because.is_none())
                .map(|m| {
                    (
                        m.source.handle.clone(),
                        format!("{} · {}", m.source.saga_id, m.title),
                    )
                })
                .collect(),
            NormalizeTab::Kept => plan
                .moves
                .iter()
                .filter_map(|m| {
                    m.kept_because.as_ref().map(|why| {
                        (
                            m.source.handle.clone(),
                            format!("{} · {} ({why})", m.source.saga_id, m.title),
                        )
                    })
                })
                .collect(),
            NormalizeTab::Unrecognised => {
                let mut lines: Vec<(Handle, String)> = self
                    .plan
                    .unrecognised
                    .iter()
                    .map(|u| {
                        (
                            u.source.handle.clone(),
                            format!("{} · {}", u.source.saga_id, u.url),
                        )
                    })
                    .collect();
                for m in &plan.moves {
                    lines.extend(m.unrecognised.iter().map(|u| {
                        (
                            m.source.handle.clone(),
                            format!("{} · {u}", m.source.saga_id),
                        )
                    }));
                }
                lines
            }
        }
    }

    /// The rows of the preview, citations under their register.
    pub fn rows(&self) -> Vec<NormalizeRow> {
        let mut rows = Vec::new();
        for (r, repo) in self.tree.iter().enumerate() {
            rows.push(NormalizeRow::Repository(r));
            for (g, register) in repo.registers.iter().enumerate() {
                rows.push(NormalizeRow::Register(r, g));
                rows.extend((0..register.citations.len()).map(|c| NormalizeRow::Citation(r, g, c)));
            }
        }
        rows
    }
}

// ---- Find duplicate records --------------------------------------------

/// The name of the transaction of "Find duplicate records".
pub const RECORDS_TRANSACTION: &str = "Merge duplicate records";

/// A row of the screen: a group, or one of its citations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsRow {
    Group(usize),
    Citation(usize, usize),
}

/// The groups of citations that may be one record, and the citations ticked: those of a group are merged together. Only the groups that are surely one record are ticked at first.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordsModel {
    pub groups: Vec<RecordGroup>,
    ticked: HashSet<(usize, Handle)>,
}

impl RecordsModel {
    pub fn new(groups: Vec<RecordGroup>) -> Self {
        RecordsModel {
            groups: Vec::new(),
            ticked: HashSet::new(),
        }
        .refreshed(groups)
    }

    /// The groups found again after a change of the tree, with the ticks the user gave or took away.
    pub fn refreshed(&self, groups: Vec<RecordGroup>) -> Self {
        let mut before: HashMap<(GroupKind, &Handle), bool> = HashMap::new();
        for (g, group) in self.groups.iter().enumerate() {
            for citation in &group.citations {
                before.insert(
                    (group.kind, &citation.handle),
                    self.ticked(g, &citation.handle),
                );
            }
        }
        let mut ticked = HashSet::new();
        for (g, group) in groups.iter().enumerate() {
            for citation in &group.citations {
                if before
                    .get(&(group.kind, &citation.handle))
                    .copied()
                    .unwrap_or(matches!(group.kind, GroupKind::Same | GroupKind::SameLink))
                {
                    ticked.insert((g, citation.handle.clone()));
                }
            }
        }
        RecordsModel { groups, ticked }
    }

    pub fn ticked(&self, group: usize, citation: &str) -> bool {
        self.ticked.contains(&(group, citation.to_owned()))
    }

    /// Whether the whole group is ticked.
    pub fn group_ticked(&self, group: usize) -> bool {
        self.groups[group]
            .citations
            .iter()
            .all(|c| self.ticked(group, &c.handle))
    }

    pub fn toggle(&mut self, row: RecordsRow) {
        match row {
            RecordsRow::Group(g) => {
                let on = !self.group_ticked(g);
                for citation in &self.groups[g].citations {
                    let key = (g, citation.handle.clone());
                    if on {
                        self.ticked.insert(key);
                    } else {
                        self.ticked.remove(&key);
                    }
                }
            }
            RecordsRow::Citation(g, c) => {
                let key = (g, self.groups[g].citations[c].handle.clone());
                if !self.ticked.remove(&key) {
                    self.ticked.insert(key);
                }
            }
        }
    }

    /// The groups of a kind.
    pub fn count(&self, kind: GroupKind) -> usize {
        self.groups.iter().filter(|g| g.kind == kind).count()
    }

    /// The rows of the groups of a kind.
    pub fn rows(&self, kind: GroupKind) -> Vec<RecordsRow> {
        let mut rows = Vec::new();
        for (g, group) in self.groups.iter().enumerate() {
            if group.kind == kind {
                rows.push(RecordsRow::Group(g));
                rows.extend((0..group.citations.len()).map(|c| RecordsRow::Citation(g, c)));
            }
        }
        rows
    }

    /// What Merge does: the citations ticked of each group, the first one kept.
    pub fn lists(&self) -> Vec<Vec<Handle>> {
        self.groups
            .iter()
            .enumerate()
            .map(|(g, group)| {
                group
                    .citations
                    .iter()
                    .map(|c| c.handle.clone())
                    .filter(|h| self.ticked(g, h))
                    .collect::<Vec<_>>()
            })
            .filter(|list| list.len() > 1)
            .collect()
    }
}

// ---- Correct the names ----------------------------------------------------

/// The name of the transaction of "Correct the names".
pub const NAMES_TRANSACTION: &str = "Correct the names";

/// The preview of "Correct the names": the writings to change, and those unticked.
#[derive(Debug, Clone, PartialEq)]
pub struct NamesModel {
    pub options: normalizenames::Options,
    pub changes: Vec<NameChange>,
    pub excluded: normalizenames::Excluded,
}

impl NamesModel {
    pub fn new(options: normalizenames::Options, changes: Vec<NameChange>) -> Self {
        NamesModel {
            options,
            changes,
            excluded: normalizenames::Excluded::new(),
        }
    }

    pub fn ticked(&self, index: usize) -> bool {
        let change = &self.changes[index];
        !self
            .excluded
            .contains(&(change.part, change.before.clone()))
    }

    pub fn toggle(&mut self, index: usize) {
        let change = &self.changes[index];
        let key = (change.part, change.before.clone());
        if !self.excluded.remove(&key) {
            self.excluded.insert(key);
        }
    }

    /// Tick or untick every writing of a part.
    pub fn tick_all(&mut self, part: Part, on: bool) {
        self.excluded.retain(|(p, _)| *p != part);
        if !on {
            let keys = self.changes.iter().filter(|c| c.part == part);
            self.excluded
                .extend(keys.map(|c| (c.part, c.before.clone())));
        }
    }

    /// The rows of a part, indexes into [`NamesModel::changes`].
    pub fn rows(&self, part: Part) -> Vec<usize> {
        (0..self.changes.len())
            .filter(|&i| self.changes[i].part == part)
            .collect()
    }

    /// The number of writings that Apply changes.
    pub fn count(&self) -> usize {
        self.changes.len() - self.excluded.len()
    }
}

// ---- Add the images from Geneanet --------------------------------------

/// A row of the screen: a person seen on Geneanet, someone of the tree they may be, or one of their images (its rank in [`Candidate::images`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneanetRow {
    Person(usize),
    Candidate(usize, usize),
    Image(usize, usize),
}

/// The people of a recording and their images, who each is in the tree, and the images ticked. Only what is sure is ticked at first.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneanetModel {
    pub recording: Arc<Recording>,
    pub people: Vec<PlannedPerson>,
    /// Who each person is: a rank in their candidates.
    chosen: Vec<Option<usize>>,
    /// The images ticked: the person, and the image's rank in the recording.
    ticked: HashSet<(usize, usize)>,
}

impl GeneanetModel {
    pub fn new(recording: Arc<Recording>, people: Vec<PlannedPerson>) -> Self {
        let mut model = GeneanetModel {
            recording,
            chosen: vec![None; people.len()],
            people,
            ticked: HashSet::new(),
        };
        for p in 0..model.people.len() {
            if model.people[p].sure {
                model.choose(p, 0);
            }
        }
        model
    }

    /// The plan made again after a change of the tree, with the people the user chose and the ticks they took away.
    pub fn refreshed(&self, people: Vec<PlannedPerson>) -> Self {
        let mut model = GeneanetModel::new(self.recording.clone(), people);
        for p in 0..model.people.len().min(self.people.len()) {
            let Some(before) = self.candidate(p) else {
                continue;
            };
            let candidates = &model.people[p].candidates;
            if let Some(c) = candidates.iter().position(|c| c.person == before.person) {
                model.choose(p, c);
                let ticked = &self.ticked;
                model
                    .ticked
                    .retain(|key| key.0 != p || ticked.contains(key));
            }
        }
        model
    }

    /// Who a person is in the tree, once it is known.
    pub fn candidate(&self, person: usize) -> Option<&Candidate> {
        self.people[person].candidates.get(self.chosen[person]?)
    }

    pub fn is_chosen(&self, person: usize, candidate: usize) -> bool {
        self.chosen[person] == Some(candidate)
    }

    /// This person is that one of the tree: tick their images, but not those to look at first (`PlannedImage::is_doubtful`).
    fn choose(&mut self, person: usize, candidate: usize) {
        self.chosen[person] = Some(candidate);
        self.ticked.retain(|(p, _)| *p != person);
        let images = &self.people[person].candidates[candidate].images;
        let open = images.iter().filter(|i| i.is_open() && !i.is_doubtful());
        self.ticked.extend(open.map(|i| (person, i.image)));
    }

    fn image(&self, person: usize, image: usize) -> Option<&PlannedImage> {
        self.candidate(person)?.images.get(image)
    }

    pub fn ticked(&self, person: usize, image: usize) -> bool {
        self.image(person, image)
            .is_some_and(|i| self.ticked.contains(&(person, i.image)))
    }

    /// Whether every image of a person that can be added is ticked.
    pub fn person_ticked(&self, person: usize) -> bool {
        let Some(candidate) = self.candidate(person) else {
            return false;
        };
        let mut open = candidate.images.iter().filter(|i| i.is_open()).peekable();
        open.peek().is_some() && open.all(|i| self.ticked.contains(&(person, i.image)))
    }

    pub fn toggle(&mut self, row: GeneanetRow) {
        match row {
            GeneanetRow::Person(p) => {
                let on = !self.person_ticked(p);
                let Some(candidate) = self.candidate(p) else {
                    return;
                };
                let open = candidate.images.iter().filter(|i| i.is_open());
                let keys: Vec<_> = open.map(|i| (p, i.image)).collect();
                for key in keys {
                    if on {
                        self.ticked.insert(key);
                    } else {
                        self.ticked.remove(&key);
                    }
                }
            }
            GeneanetRow::Candidate(p, c) if self.is_chosen(p, c) => {
                self.chosen[p] = None;
                self.ticked.retain(|(person, _)| *person != p);
            }
            GeneanetRow::Candidate(p, c) => self.choose(p, c),
            GeneanetRow::Image(p, i) => {
                let Some(image) = self.image(p, i).filter(|i| i.is_open()) else {
                    return;
                };
                let key = (p, image.image);
                if !self.ticked.remove(&key) {
                    self.ticked.insert(key);
                }
            }
        }
    }

    /// The people to choose first, then those found, then those the tree does not have.
    pub fn rows(&self) -> Vec<GeneanetRow> {
        let mut order: Vec<usize> = (0..self.people.len()).collect();
        order.sort_by_key(|p| {
            let person = &self.people[*p];
            (person.candidates.is_empty(), person.sure)
        });
        let mut rows = Vec::new();
        for p in order {
            rows.push(GeneanetRow::Person(p));
            if !self.people[p].sure {
                let count = self.people[p].candidates.len();
                rows.extend((0..count).map(|c| GeneanetRow::Candidate(p, c)));
            }
            if let Some(candidate) = self.candidate(p) {
                rows.extend((0..candidate.images.len()).map(|i| GeneanetRow::Image(p, i)));
            }
        }
        rows
    }

    /// The people found, those to choose, and those the tree does not have.
    pub fn counts(&self) -> (usize, usize, usize) {
        let found = self.chosen.iter().flatten().count();
        let missing = self.people.iter().filter(|p| p.candidates.is_empty());
        let missing = missing.count();
        (found, self.people.len() - found - missing, missing)
    }

    /// What Add does: the images ticked.
    pub fn choices(&self) -> Vec<Choice> {
        let mut choices = Vec::new();
        for (p, person) in self.people.iter().enumerate() {
            let Some(candidate) = self.candidate(p) else {
                continue;
            };
            let images = candidate.images.iter();
            let ticked = images.filter(|i| self.ticked.contains(&(p, i.image)));
            choices.extend(ticked.map(|image| Choice {
                seen: person.seen,
                person: candidate.person.clone(),
                image: image.clone(),
            }));
        }
        choices
    }
}

// ---- Normalise places --------------------------------------------------

/// What the tool writes in the tree, in the interface's language: the interface's language first among the names.
pub fn places_options() -> PlacesOptions {
    let mut options = PlacesOptions::default();
    let current = crate::i18n::current_language();
    let code = current
        .split(['_', '.', '@'])
        .next()
        .unwrap_or_default()
        .to_owned();
    if !code.is_empty() {
        options.languages.retain(|l| *l != code);
        options.languages.insert(0, code);
    }
    options
}

/// A row of the preview: a place of the hierarchy, or an original place that becomes it, with its depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacesRow {
    /// `(node, depth)`.
    Node(usize, usize),
    /// `(node, original, depth)`.
    Original(usize, usize, usize),
}

/// What the preview's panel lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlacesTab {
    #[default]
    Preview,
    LeftAlone,
}

/// The preview of "Normalise places": the plan, and what is unticked (node keys and Gramps IDs). The doubtful merges start unticked.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacesModel {
    pub plan: normalizeplaces::NormalizePlan,
    pub excluded: HashSet<String>,
    current: normalizeplaces::NormalizePlan,
    rows: Vec<PlacesRow>,
}

impl PlacesModel {
    pub fn new(plan: normalizeplaces::NormalizePlan) -> Self {
        let excluded: HashSet<String> = plan.doubtful().into_iter().collect();
        let mut rows = Vec::new();
        for (node, depth) in plan.tree() {
            rows.push(PlacesRow::Node(node, depth));
            for original in 0..plan.nodes[node].originals.len() {
                rows.push(PlacesRow::Original(node, original, depth + 1));
            }
        }
        let mut model = PlacesModel {
            current: plan.clone(),
            plan,
            excluded,
            rows,
        };
        model.refresh();
        model
    }

    fn refresh(&mut self) {
        let excluded: Vec<String> = self.excluded.iter().cloned().collect();
        self.current = self.plan.without(&excluded);
    }

    /// The plan Apply writes.
    pub fn current(&self) -> &normalizeplaces::NormalizePlan {
        &self.current
    }

    /// The rows of the preview, the original places under the place they become.
    pub fn rows(&self) -> &[PlacesRow] {
        &self.rows
    }

    fn key(&self, row: PlacesRow) -> String {
        match row {
            PlacesRow::Node(n, _) => self.plan.nodes[n].key.clone(),
            PlacesRow::Original(n, o, _) => self.plan.nodes[n].originals[o]
                .original
                .place
                .saga_id
                .clone(),
        }
    }

    /// Tick or untick a place (with what it encloses) or an original place.
    pub fn toggle(&mut self, row: PlacesRow) {
        let key = self.key(row);
        if !self.excluded.remove(&key) {
            self.excluded.insert(key);
        }
        self.refresh();
    }

    /// Whether a row is ticked.
    pub fn ticked(&self, row: PlacesRow) -> bool {
        !self.excluded.contains(&self.key(row))
    }

    /// Whether a row is in the plan Apply writes.
    pub fn applied(&self, row: PlacesRow) -> bool {
        match row {
            PlacesRow::Node(n, _) => self
                .current
                .nodes
                .iter()
                .any(|c| c.key == self.plan.nodes[n].key),
            PlacesRow::Original(n, o, _) => {
                let id = &self.plan.nodes[n].originals[o].original.place.saga_id;
                self.current
                    .nodes
                    .iter()
                    .any(|c| c.originals.iter().any(|m| m.original.place.saga_id == *id))
            }
        }
    }

    /// The lines of the tab of the places left alone: the place (to open it) and its text.
    pub fn left_alone(&self) -> Vec<(Handle, String)> {
        self.plan
            .left_alone
            .iter()
            .map(|left| {
                let why = if left.ambiguous.is_empty() {
                    tr("not found")
                } else {
                    tr("several fit: %s").replace(
                        "%s",
                        &left
                            .ambiguous
                            .iter()
                            .map(|(name, id)| format!("{name} ({id})"))
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                };
                (
                    left.original.place.handle.clone(),
                    format!(
                        "{} · {} — {why}",
                        left.original.place.saga_id, left.original.text
                    ),
                )
            })
            .collect()
    }
}

/// The progress line of the lookup of "Normalise places".
#[derive(Debug, Clone, PartialEq)]
pub struct LookupProgress {
    /// The stage, and the commune under way.
    pub title: String,
    /// The requests sent and the answers read from the cache.
    pub counts: String,
    /// The pause under way: why, and in how many seconds the lookup goes on.
    pub pause: Option<String>,
    /// That Wikidata works on a long question, and for how long (`crate::history`).
    pub working: Option<String>,
    /// The share of the bar, from 0.05 to 1.
    pub share: f32,
}

/// What the progress line says of `state` at `now`.
pub fn lookup_progress(state: &LookupState, now: std::time::Instant) -> LookupProgress {
    let title = match state.stage {
        Stage::Codes => tr("Looking up the INSEE, NIS and postal codes on Wikidata"),
        Stage::Enclosing => {
            tr("Loading the communes found and their départements, regions and countries")
        }
        Stage::Communes => {
            let text = tr("Looking up the communes on Wikidata: %(done)d of %(total)d")
                .replace("%(done)d", &state.done.to_string())
                .replace("%(total)d", &state.total.to_string());
            if state.current.is_empty() {
                text
            } else {
                format!("{text} · {}", state.current)
            }
        }
    };
    let share = match state.stage {
        Stage::Codes => 0.05,
        Stage::Enclosing => 0.1,
        Stage::Communes if state.total > 0 => 0.1 + 0.9 * state.done as f32 / state.total as f32,
        Stage::Communes => 0.1,
    };
    LookupProgress {
        title,
        counts: counts_text(state),
        pause: pause_text(state, now),
        working: None,
        share,
    }
}

/// The requests sent and the answers read from the cache, in words.
pub(crate) fn counts_text(state: &LookupState) -> String {
    tr("%(requests)d requests sent, %(cached)d answers from the cache")
        .replace("%(requests)d", &state.requests.to_string())
        .replace("%(cached)d", &state.cached.to_string())
}

/// The pause under way: why, and in how many seconds the lookup goes on.
pub(crate) fn pause_text(state: &LookupState, now: std::time::Instant) -> Option<String> {
    state.pause.as_ref().map(|(until, reason)| {
        let seconds = until.saturating_duration_since(now).as_secs_f32().ceil() as u64;
        let why = match reason {
            PauseReason::Rest => {
                return tr("Pause of %d s between two questions, so as not to press Wikidata")
                    .replace("%d", &seconds.to_string());
            }
            PauseReason::SlowDown => tr("Wikidata asks to slow down"),
            PauseReason::Unavailable(status) => {
                tr("Wikidata is unavailable for a moment (HTTP %d)")
                    .replace("%d", &status.to_string())
            }
            PauseReason::Busy => tr("Wikidata's servers are busy"),
        };
        tr("%(why)s: pause, attempt %(attempt)d of 6 in %(seconds)d s")
            .replace("%(why)s", &why)
            .replace("%(attempt)d", &state.attempt.to_string())
            .replace("%(seconds)d", &seconds.to_string())
    })
}

/// Why Wikidata gave no answer, for the user. A refusal gives the hour and the day it ends, in the time of the computer: the message stays right when it is read later.
pub fn lookup_error_text(error: &LookupError) -> String {
    match error {
        LookupError::Refused { until } => {
            let secs = until
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                // The hour shown is never before the end.
                .next_multiple_of(60) as i64;
            let part = |format| saga_db::clock::strftime_at(secs, format);
            let number = |format| part(format).parse().unwrap_or_default();
            let day = saga_date::Date::from_ymd(number("%Y"), number("%m"), number("%d"));
            tr("Wikidata asks to wait until %(time)s on %(date)s")
                .replace("%(time)s", &part("%H:%M"))
                .replace("%(date)s", &crate::date_input::written(&day))
        }
        LookupError::Status(429) => tr("Wikidata asks to slow down"),
        LookupError::Status(status) => {
            tr("Wikidata did not answer the question (HTTP %d)").replace("%d", &status.to_string())
        }
        LookupError::Busy => tr("Wikidata's servers are busy"),
        LookupError::Unreachable(error) => {
            tr("Wikidata cannot be reached (%s)").replace("%s", error)
        }
        LookupError::Other(error) => error.clone(),
    }
}

/// When a place is in the place that encloses it, in the interface's language: "since 1790", "until 2015", "1960 to 2015".
pub fn link_span(link: &normalizeplaces::ParentLink) -> String {
    let year = |d: &saga_calc::tool::wikidata::Ymd| d.year.to_string();
    match (&link.start, &link.end) {
        (Some(s), Some(e)) => tr("%(start)s to %(end)s")
            .replace("%(start)s", &year(s))
            .replace("%(end)s", &year(e)),
        (Some(s), None) => tr("since %s").replace("%s", &year(s)),
        (None, Some(e)) => tr("until %s").replace("%s", &year(e)),
        (None, None) => String::new(),
    }
}
