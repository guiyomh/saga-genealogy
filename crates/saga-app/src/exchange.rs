//! Import and export, without GPUI: what the D3 screen runs on a background thread.
//!
//! Ports the GUI side of Gramps' import and export:
//! - `DbLoader.import_file` and `DbLoader.read_file` (gramps/gui/dbloader.py): the importer chosen by the file's extension, run with a `User` whose `callback` moves the progress bar, then the import report (`ImportInfo.info_text`, here [`ImportReport`]);
//! - `CLIDbManager.import_new_db` (gramps/cli/clidbman.py): a new tree, named after the imported file, then the import into it ([`import_new_db`]); `CLIDbManager.rename_database` ([`rename_database`]);
//! - `WriterOptionBox.get_filtered_database` and `apply_proxy` (gramps/gui/plug/export/_exportoptions.py): the export's proxies, applied in the order of the `export.proxy-order` preference ([`with_proxies`]).
//!
//! Deviations (`port/notes.md`, M7): the import report counts the new objects of each type from `ImportInfo` for Gramps XML, and as the difference of the tree's counts for GEDCOM and GeneWeb, whose `ImportInfo` holds only "Results: done"; a new tree whose import fails or is cancelled is deleted (Gramps keeps the empty tree); the exporters take a `DbGeneric`, so an export through proxies copies what the proxies show into a tree in memory first ([`copy_visible`]), without the references to what they hide nor what only that led to, which Gramps writes (`port/notes.md`, M9); the option box offers the privacy, living and person filters of D3 (no note or reference filter, no preview); `icon_values` is `n/a` (Saga has no tree manager). A failed import (D29) is described by [`FailedImport`]: the importer's error, the first lines of the file and what became of the tree.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use saga_calc::dbread::{DbIter, ReadDb};
use saga_calc::filters::{GenericFilter, Namespace};
use saga_calc::proxy::{FilterProxyDb, LivingProxyDb, PrivateProxyDb};
use saga_db::dbconst::ObjKey;
use saga_db::generic::NAME_KEY;
use saga_db::user::User;
use saga_db::{DbError, DbGeneric, DbObject, DbTxn};
use saga_model::baseobj::{Handle, HandleRef};
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::tag::Tag;

use crate::i18n::{gramps, tr};

/// A file format of D3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Gramps XML, `.gramps`, compressed or not: import and export.
    GrampsXml,
    /// GEDCOM 5.5.1, `.ged`: import and export.
    Gedcom,
    /// GeneWeb, `.gw`: import only.
    GeneWeb,
}

impl Format {
    /// The formats of the import list, in the order of D3.
    pub const ALL: [Format; 3] = [Format::GrampsXml, Format::Gedcom, Format::GeneWeb];

    /// The importer of a file, by its extension, as `import_new_db` and `DbLoader` choose the plugin (`plugin.get_extension()`).
    pub fn of(path: &Path) -> Option<Format> {
        let ext = path.extension()?.to_string_lossy().to_lowercase();
        match ext.as_str() {
            "gramps" => Some(Format::GrampsXml),
            "ged" => Some(Format::Gedcom),
            "gw" => Some(Format::GeneWeb),
            _ => None,
        }
    }

    /// The format's name.
    pub fn name(self) -> String {
        match self {
            Format::GrampsXml => tr("Gramps XML"),
            Format::Gedcom => "GEDCOM".to_owned(),
            Format::GeneWeb => "GeneWeb".to_owned(),
        }
    }

    /// The file extension, with its dot.
    pub fn extension(self) -> &'static str {
        match self {
            Format::GrampsXml => ".gramps",
            Format::Gedcom => ".ged",
            Format::GeneWeb => ".gw",
        }
    }

    /// What Saga does with it.
    pub fn note(self) -> String {
        match self {
            Format::GrampsXml => tr("import, export"),
            Format::Gedcom => tr("5.5.1, import, export"),
            Format::GeneWeb => tr("import"),
        }
    }
}

/// How grave a message of the report is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// To examine: what the importer adjusted or could not read (`user.warn`, the GEDCOM report's lines).
    Warning,
    /// What stopped the import (`user.notify_error`).
    Error,
}

/// A message of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub kind: MessageKind,
    pub title: String,
    pub detail: String,
}

impl Message {
    fn warning(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Message {
            kind: MessageKind::Warning,
            title: title.into(),
            detail: detail.into(),
        }
    }

    fn error(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Message {
            kind: MessageKind::Error,
            title: title.into(),
            detail: detail.into(),
        }
    }
}

/// The object types of the report, in the order of D3, then the others in the order of `ImportInfo.keyorder`.
pub const COUNTED: [ObjKey; 10] = [
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Event,
    ObjKey::Place,
    ObjKey::Source,
    ObjKey::Citation,
    ObjKey::Media,
    ObjKey::Repository,
    ObjKey::Note,
    ObjKey::Tag,
];

/// The name of an object type in the report, as `ImportInfo.info_text` names it.
pub fn type_name(key: ObjKey) -> String {
    gramps(match key {
        ObjKey::Person => "People",
        ObjKey::Family => "Families",
        ObjKey::Event => "Events",
        ObjKey::Place => "Places",
        ObjKey::Source => "Sources",
        ObjKey::Citation => "Citations",
        ObjKey::Media => "Media",
        ObjKey::Repository => "Repositories",
        ObjKey::Note => "Notes",
        ObjKey::Tag => "Tags",
    })
}

/// What an import did: the D3 report.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportReport {
    pub file: PathBuf,
    pub format: Format,
    /// The new objects of each type of [`COUNTED`].
    pub counts: Vec<(ObjKey, usize)>,
    /// The warnings to examine, then the errors.
    pub messages: Vec<Message>,
    pub took: Duration,
}

impl ImportReport {
    /// The new objects of a type.
    pub fn count(&self, key: ObjKey) -> usize {
        self.counts
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(0, |(_, n)| *n)
    }
}

/// Why an import did not happen.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportFailure {
    /// No importer for this file's extension.
    UnknownFormat(PathBuf),
    /// The user cancelled: the tree is as it was.
    Cancelled,
    /// The import stopped: the tree is as it was. Gramps' error dialogs, title and message.
    Failed(Vec<Message>),
}

impl ImportFailure {
    /// The messages to show.
    pub fn messages(&self) -> Vec<Message> {
        match self {
            ImportFailure::UnknownFormat(path) => vec![Message::error(
                tr("Unknown file format"),
                path.display().to_string(),
            )],
            ImportFailure::Cancelled => vec![Message::warning(tr("Import cancelled"), "")],
            ImportFailure::Failed(messages) => messages.clone(),
        }
    }
}

/// The number of lines of the file a failed import shows (D29).
pub const FIRST_LINES: usize = 3;

/// A failed import, as D29 shows it: the importer's error, as `DbLoader.import_file` (gramps/gui/dbloader.py) shows it in an `ErrorDialog`, the first lines of the file, and what became of the tree: nothing was added, and the new tree an import into a new tree created was removed (`import_new_db`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedImport {
    pub file: PathBuf,
    /// The title of the new tree that was removed, for an import into a new tree.
    pub new_tree: Option<String>,
    /// The importer's errors (or warnings, when it gave no error).
    pub messages: Vec<Message>,
    /// The first lines of the file, as text.
    pub first_lines: Vec<String>,
}

impl FailedImport {
    /// The failure of the import of `file`; `into_new_tree` when the import went into a new tree, which `import_new_db` named after the file and removed.
    pub fn new(file: &Path, into_new_tree: bool, failure: &ImportFailure) -> Self {
        let new_tree = into_new_tree.then(|| {
            file.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        FailedImport {
            file: file.to_owned(),
            new_tree,
            messages: failure.messages(),
            first_lines: first_lines(file, FIRST_LINES),
        }
    }

    /// "Import of “kervella.ged” failed".
    pub fn title(&self) -> String {
        let name = self
            .file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        tr("Import of “%s” failed").replace("%s", &name)
    }

    /// The importer's error: the title and the text of the first error, as Gramps' `ErrorDialog` shows them.
    pub fn reason(&self) -> String {
        let message = self
            .messages
            .iter()
            .find(|m| m.kind == MessageKind::Error)
            .or_else(|| self.messages.first());
        match message {
            Some(m) if m.detail.is_empty() => m.title.clone(),
            Some(m) => format!("{}: {}", m.title.trim_end_matches(['.', ':']), m.detail),
            None => tr("Import failed"),
        }
    }

    /// What became of the tree.
    pub fn outcome(&self) -> String {
        match &self.new_tree {
            Some(name) => {
                tr("Nothing was added: the new tree “%s” was removed.").replace("%s", name)
            }
            None => tr("Nothing was added: the tree is as it was."),
        }
    }

    /// What may have happened (a Saga addition): a web page saved in place of the file, or another format.
    pub fn hints(&self) -> Vec<String> {
        let mut hints = Vec::new();
        let first = self
            .first_lines
            .first()
            .map(|l| l.trim_start())
            .unwrap_or("");
        if first.starts_with('<') {
            hints.push(tr(
                "The download failed and the file holds a web page instead of the tree.",
            ));
        }
        if Format::of(&self.file) == Some(Format::Gedcom) {
            hints.push(tr(
                "The file is not a GEDCOM file: try Gramps XML (.gramps).",
            ));
        }
        hints
    }

    /// Everything above as text, for Copy the details (bug reports).
    pub fn details(&self) -> String {
        let mut text = format!(
            "{}\n{}\n{}\n",
            self.title(),
            self.file.display(),
            self.outcome()
        );
        for message in &self.messages {
            text.push('\n');
            text.push_str(&message.title);
            if !message.detail.is_empty() {
                text.push('\n');
                text.push_str(&message.detail);
            }
        }
        if !self.first_lines.is_empty() {
            text.push_str("\n\n");
            for (i, line) in self.first_lines.iter().enumerate() {
                text.push_str(&format!("{:>3}  {line}\n", i + 1));
            }
        }
        text
    }
}

/// The first `count` lines of `file` as text (the first 4 KB, invalid UTF-8 replaced, a byte order mark dropped, each line cut at 120 characters).
pub fn first_lines(file: &Path, count: usize) -> Vec<String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    if let Ok(f) = std::fs::File::open(file) {
        let _ = f.take(4096).read_to_end(&mut bytes);
    }
    let text = String::from_utf8_lossy(&bytes);
    text.trim_start_matches('\u{feff}')
        .lines()
        .take(count)
        .map(|line| {
            let line = line.trim_end_matches('\r');
            match line.char_indices().nth(120) {
                Some((at, _)) => format!("{}…", &line[..at]),
                None => line.to_owned(),
            }
        })
        .collect()
}

/// The number of objects of each counted type.
fn counts_of(db: &DbGeneric) -> Vec<(ObjKey, usize)> {
    COUNTED
        .iter()
        .map(|key| (*key, db.get_number_of(*key)))
        .collect()
}

/// `DbLoader.import_file`, once the file is chosen: run the importer of `file` on `db`, reporting progress to `user`, who may cancel. `save_path` is the tree's file, for relative media paths. On failure or cancel the importer has rolled the transaction back.
pub fn import_file(
    db: &mut DbGeneric,
    file: &Path,
    save_path: Option<&Path>,
    mut user: Box<dyn User>,
) -> Result<ImportReport, ImportFailure> {
    let format = Format::of(file).ok_or_else(|| ImportFailure::UnknownFormat(file.to_owned()))?;
    let started = Instant::now();
    let before = counts_of(db);
    let name = file.to_string_lossy().into_owned();
    let delta = |db: &DbGeneric| -> Vec<(ObjKey, usize)> {
        counts_of(db)
            .into_iter()
            .zip(&before)
            .map(|((key, after), (_, before))| (key, after.saturating_sub(*before)))
            .collect()
    };
    let (counts, messages) = match format {
        Format::GrampsXml => {
            let options = saga_xml::importxml::ImportOptions {
                save_path: save_path.map(|p| p.to_string_lossy().into_owned()),
                ..Default::default()
            };
            match saga_xml::importxml::import_data_with_user(db, &name, &options, &mut *user) {
                Ok(info) => {
                    let counts = COUNTED
                        .iter()
                        .map(|key| (*key, info.data_newobject[key.number() as usize]))
                        .collect();
                    let mut messages: Vec<Message> = info
                        .messages
                        .iter()
                        .map(|(title, text)| Message::warning(title, text))
                        .collect();
                    let unknown: usize = info.data_unknownobject.iter().sum();
                    if unknown > 0 {
                        messages.push(Message::warning(
                            tr("The imported file was not self-contained"),
                            tr("%d objects were created with the type 'Unknown'.")
                                .replace("%d", &unknown.to_string()),
                        ));
                    }
                    if !info.data_families.is_empty() {
                        messages.push(Message::warning(
                            gramps("Families"),
                            info.data_families.trim().to_owned(),
                        ));
                    }
                    (counts, messages)
                }
                Err(saga_xml::importxml::ImportError::Cancelled) => {
                    return Err(ImportFailure::Cancelled);
                }
                Err(
                    saga_xml::importxml::ImportError::Open(a, b)
                    | saga_xml::importxml::ImportError::Gramps(a, b)
                    | saga_xml::importxml::ImportError::Read(a, b),
                ) => return Err(ImportFailure::Failed(vec![Message::error(a, b)])),
                Err(saga_xml::importxml::ImportError::Uncaught(msg)) => {
                    return Err(ImportFailure::Failed(vec![Message::error(
                        tr("Import error"),
                        msg,
                    )]));
                }
            }
        }
        Format::Gedcom => {
            let outcome = saga_gedcom::importgedcom::import_data_with_user(
                db,
                &name,
                saga_gedcom::importgedcom::GedcomOptions::default(),
                user,
            );
            if outcome.cancelled {
                return Err(ImportFailure::Cancelled);
            }
            let errors: Vec<Message> = outcome
                .notify_error
                .iter()
                .map(|(title, text)| Message::error(title, text))
                .collect();
            if outcome.info.is_none() {
                return Err(ImportFailure::Failed(errors));
            }
            let mut messages: Vec<Message> = outcome
                .warnings
                .iter()
                .map(|(title, text)| Message::warning(title, text))
                .collect();
            if let Some(report) = &outcome.report {
                messages.extend(report_lines(&report.errors));
            }
            messages.extend(errors);
            (delta(db), messages)
        }
        Format::GeneWeb => {
            // Gramps' GeneWeb importer reports no progress.
            drop(user);
            let outcome = saga_gedcom::importgeneweb::import_data(db, &name);
            let mut errors: Vec<Message> = outcome
                .notify_error
                .iter()
                .map(|(title, text)| Message::error(title, text))
                .collect();
            if let Some(exception) = &outcome.exception {
                errors.push(Message::error(tr("Import error"), exception.clone()));
            }
            if outcome.info.is_none() {
                return Err(ImportFailure::Failed(errors));
            }
            (delta(db), errors)
        }
    };
    Ok(ImportReport {
        file: file.to_owned(),
        format,
        counts,
        messages,
        took: started.elapsed(),
    })
}

/// The lines of the GEDCOM import report (`GedcomParser.errors`): each problem, with the lines of the file that follow it, one message.
fn report_lines(errors: &str) -> Vec<Message> {
    let mut messages: Vec<Message> = Vec::new();
    for line in errors.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(char::is_whitespace)
            && let Some(last) = messages.last_mut()
        {
            if !last.detail.is_empty() {
                last.detail.push('\n');
            }
            last.detail.push_str(line.trim());
        } else {
            messages.push(Message::warning(line.trim(), ""));
        }
    }
    messages
}

/// `CLIDbManager.import_new_db(filename, user)`: create the tree at `new_path` (a `.saga` file, where Gramps creates a directory in its database path), titled with the imported file's name without its extension, import `file` into it and close it. Returns the tree's path and title with the report. A failed or cancelled import deletes the new tree.
pub fn import_new_db(
    file: &Path,
    new_path: &Path,
    user: Box<dyn User>,
) -> Result<(PathBuf, String, ImportReport), ImportFailure> {
    if Format::of(file).is_none() {
        return Err(ImportFailure::UnknownFormat(file.to_owned()));
    }
    let path = saga_usecases::tree::saga_path(new_path);
    if path.exists() {
        return Err(ImportFailure::Failed(vec![Message::error(
            tr("A file with this name exists already"),
            path.display().to_string(),
        )]));
    }
    let name = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut db = saga_db::utils::create_database(&path, &name).map_err(|error| {
        ImportFailure::Failed(vec![Message::error(
            gramps("Cannot open database"),
            error.to_string(),
        )])
    })?;
    let result = import_file(&mut db, file, Some(&path), user);
    if let Err(error) = db.close() {
        log::error!("closing {}: {error}", path.display());
    }
    match result {
        Ok(report) => {
            saga_db::recentfiles::recent_files(&path.to_string_lossy(), &name);
            Ok((path, name, report))
        }
        Err(failure) => {
            let _ = std::fs::remove_file(&path);
            saga_db::utils::clear_lock_file(&path);
            Err(failure)
        }
    }
}

/// `import_file` into the tree at `path`, through a connection of its own: what the background thread of an import into the open tree runs, while the window has closed the tree (`crate::shell`). The tree is closed again after, which writes its metadata and removes the lock.
pub fn import_into_tree(
    path: &Path,
    file: &Path,
    user: Box<dyn User>,
) -> Result<ImportReport, ImportFailure> {
    let mut db = DbGeneric::load(path, false).map_err(|error| {
        ImportFailure::Failed(vec![Message::error(
            gramps("Cannot open database"),
            error.to_string(),
        )])
    })?;
    let result = import_file(&mut db, file, Some(path), user);
    if let Err(error) = db.close() {
        log::error!("closing {}: {error}", path.display());
    }
    result
}

/// `CLIDbManager.rename_database`, with the rules of the tree manager's `DbManager.__change_name` and `__rename_database` (gramps/gui/dbman.py): the title is stripped and its characters `':<>|,;="[].+*/?\` become `_`; an empty title changes nothing. Gramps writes the tree's `name.txt`; Saga's title is in the tree's metadata. The recent list takes the new title (`rename_filename`), found by the tree's path, where Gramps looks for the old title. Returns the old and new titles, or `None` when nothing changed. Gramps' manager also refuses the title of another tree it lists; Saga's trees are files anywhere, and two may share a title.
pub fn rename_database(
    db: &mut DbGeneric,
    path: &Path,
    new_text: &str,
) -> Option<(String, String)> {
    let new_text: String = new_text
        .chars()
        .map(|c| {
            if "':<>|,;=\"[].+*/?\\".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let new_text = new_text.trim();
    if new_text.is_empty() {
        return None;
    }
    let old_text = db.get_dbname().unwrap_or_default();
    if old_text.trim() == new_text {
        return None;
    }
    db.set_metadata(NAME_KEY, serde_json::Value::from(new_text));
    let key = path.to_string_lossy();
    let mut recent = saga_db::recentfiles::RecentFiles::new();
    if let Some(item) = recent
        .gramps_recent_files
        .iter_mut()
        .find(|item| item.path == key)
    {
        new_text.clone_into(&mut item.name);
        recent.save();
    }
    Some((old_text, new_text.to_owned()))
}

/// The export formats of D3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    GrampsXml,
    Gedcom,
}

/// The people the export keeps: the person filter of `WriterOptionBox`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// "Include all selected people": no person filter.
    Whole,
    /// "Ancestors of %s": `IsAncestorOf([gramps_id, 1])`, the active person included.
    Ancestors(Handle),
    /// A custom person filter, by name (`CustomFilters.get_filters("Person")`).
    Filter(String),
}

/// The choices of the export: format, content and the option box's filters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportChoice {
    pub format: ExportFormat,
    /// Gramps XML: compress with gzip (`WriterOptionBoxWithCompression`).
    pub compress: bool,
    /// GEDCOM: write the witnesses as associations (`GedcomOptions::witnesses`).
    pub witnesses: bool,
    pub content: Content,
    /// "Do not include living people" of the living filter (`LivingProxyDb.MODE_EXCLUDE_ALL`).
    pub hide_living: bool,
    /// "Do not include records marked private" (`PrivateProxyDb`).
    pub private: bool,
}

impl Default for ExportChoice {
    /// Gramps XML, compressed, the whole tree, and the filters as the `export.proxy-order` preference sets them (off by default).
    fn default() -> Self {
        let order = proxy_order();
        let on = |name: &str| order.iter().any(|(n, v)| n == name && *v != 0);
        ExportChoice {
            format: ExportFormat::GrampsXml,
            compress: true,
            witnesses: true,
            content: Content::Whole,
            hide_living: on("living"),
            private: on("privacy"),
        }
    }
}

impl ExportChoice {
    /// Whether a proxy is needed: anything but the whole tree as it is.
    pub fn filtered(&self) -> bool {
        self.hide_living || self.private || self.content != Content::Whole
    }
}

/// The `export.proxy-order` preference: the proxies' names and values, in the order `get_filtered_database` applies them.
pub fn proxy_order() -> Vec<(String, i64)> {
    use saga_calc::pyvalue::PyValue;
    let default = || {
        ["privacy", "living", "person", "note", "reference"]
            .iter()
            .map(|n| ((*n).to_owned(), 0))
            .collect()
    };
    match saga_calc::config::config().get("export.proxy-order") {
        Ok(PyValue::List(items)) => {
            let order: Vec<(String, i64)> = items
                .iter()
                .filter_map(|item| match item {
                    PyValue::List(pair) | PyValue::Tuple(pair) => match pair.as_slice() {
                        [PyValue::Str(name), PyValue::Int(value)] => Some((name.clone(), *value)),
                        [PyValue::Str(name), PyValue::Bool(value)] => {
                            Some((name.clone(), i64::from(*value)))
                        }
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            if order.is_empty() { default() } else { order }
        }
        _ => default(),
    }
}

/// The names of the user's custom person filters, loaded first if they are not yet.
pub fn person_filters() -> Vec<String> {
    if saga_calc::filters::custom_filters().is_none() {
        let _ = saga_calc::filters::reload_custom_filters();
    }
    saga_calc::filters::custom_filters()
        .map(|list| {
            list.get_filters(Namespace::Person.name())
                .iter()
                .map(|f| f.get_name())
                .collect()
        })
        .unwrap_or_default()
}

/// The person filter of the content, `None` for the whole tree: `__define_person_filters` for the ancestors, the custom filter by name otherwise.
pub fn person_filter(db: &dyn ReadDb, content: &Content) -> Result<Option<GenericFilter>, String> {
    match content {
        Content::Whole => Ok(None),
        Content::Ancestors(handle) => {
            let person = db
                .get_person_from_handle(handle)
                .map_err(|e| e.to_string())?;
            let gramps_id = person.gramps_id.clone().unwrap_or_default();
            let name = saga_calc::display_name::displayer()
                .display(&person)
                .unwrap_or_default();
            let mut filter = GenericFilter::new(Namespace::Person);
            filter.set_name(&tr("Ancestors of %s").replace("%s", &name));
            filter.add_rule(
                saga_calc::filters::rules::person::isancestorof::CLASS.new_rule(
                    vec![gramps_id, "1".to_owned()],
                    false,
                    false,
                ),
            );
            Ok(Some(filter))
        }
        Content::Filter(name) => {
            if saga_calc::filters::custom_filters().is_none() {
                let _ = saga_calc::filters::reload_custom_filters();
            }
            saga_calc::filters::custom_filters()
                .and_then(|list| {
                    list.get_filters(Namespace::Person.name())
                        .into_iter()
                        .find(|f| f.get_name() == *name)
                })
                .map(|f| Some(GenericFilter::from_source(&f)))
                .ok_or_else(|| tr("No filter named “%s”.").replace("%s", name))
        }
    }
}

/// `get_filtered_database` then the export: apply the proxies the choice asks for, in the preference's order (`apply_proxy`), and give the result to `f`.
pub fn with_proxies<R>(
    db: &dyn ReadDb,
    choice: &ExportChoice,
    f: &mut dyn FnMut(&dyn ReadDb) -> R,
) -> Result<R, String> {
    let filter = person_filter(db, &choice.content)?;
    let names: Vec<String> = proxy_order().into_iter().map(|(n, _)| n).collect();
    apply(db, &names, choice, filter.as_ref(), f)
}

/// `apply_proxy` for each name, the first wrapping `db`, each next one wrapping the last.
fn apply<R>(
    db: &dyn ReadDb,
    names: &[String],
    choice: &ExportChoice,
    filter: Option<&GenericFilter>,
    f: &mut dyn FnMut(&dyn ReadDb) -> R,
) -> Result<R, String> {
    let Some((name, rest)) = names.split_first() else {
        return Ok(f(db));
    };
    match name.as_str() {
        "privacy" if choice.private => {
            let proxy = PrivateProxyDb::new(db);
            apply(&proxy, rest, choice, filter, f)
        }
        "living" if choice.hide_living => {
            let proxy = LivingProxyDb::new(db, LivingProxyDb::MODE_EXCLUDE_ALL, None, 0, None);
            apply(&proxy, rest, choice, filter, f)
        }
        "person" if filter.is_some_and(|f| !f.is_empty()) => {
            let proxy =
                FilterProxyDb::new(db, filter, None, None).map_err(|error| error.to_string())?;
            apply(&proxy, rest, choice, filter, f)
        }
        _ => apply(db, rest, choice, filter, f),
    }
}

/// The objects a filtered export writes, as `get_referenced_handles` names them.
type Shown = HashSet<HandleRef>;

/// Copy the objects of one type into `dst`, with their change time: each is read by handle, as Gramps' exporters do, since the proxies' iterators give objects that are not sanitized; `clean` removes what is left of the hidden objects.
fn copy_objects<T: DbObject>(
    dst: &mut DbGeneric,
    txn: &mut DbTxn,
    handles: DbIter<'_, Handle>,
    get: impl Fn(&str) -> Result<T, DbError>,
    clean: impl Fn(&mut T),
) -> Result<(), DbError> {
    for handle in handles {
        let mut object = get(&handle)?;
        clean(&mut object);
        let change = object.get_change_time() as f64;
        dst.commit(&mut object, txn, Some(change));
    }
    Ok(())
}

/// What the proxies of `src` show. A citation whose source is hidden is left out: `PrivateProxyDb` keeps it but removes every reference to it.
fn shown_objects(src: &dyn ReadDb) -> Result<Shown, DbError> {
    let mut shown = Shown::new();
    for (class, handles) in [
        ("Person", src.iter_person_handles()),
        ("Family", src.iter_family_handles()),
        ("Event", src.iter_event_handles()),
        ("Place", src.iter_place_handles()),
        ("Source", src.iter_source_handles()),
        ("Media", src.iter_media_handles()),
        ("Repository", src.iter_repository_handles()),
        ("Note", src.iter_note_handles()),
        ("Tag", src.iter_tag_handles()),
    ] {
        shown.extend(handles.map(|handle| (class.to_owned(), handle)));
    }
    for handle in src.iter_citation_handles() {
        let source = src.get_citation_from_handle(&handle)?.source_handle;
        if source.is_none_or(|source| shown.contains(&("Source".to_owned(), source))) {
            shown.insert(("Citation".to_owned(), handle));
        }
    }
    Ok(shown)
}

/// Remove the references of an object to those that are not `shown`: the proxies leave some (an association with a living person, a link in a note…), which Gramps writes. A deviation (`port/notes.md`, M9).
fn remove_hidden_references<T: BasicPrimaryObject>(object: &mut T, shown: &Shown) {
    for reference in object.get_referenced_handles_recursively() {
        if !shown.contains(&reference) {
            let (class, handle) = reference;
            object.remove_handle_references(&class, &[handle]);
        }
    }
}

/// Each object of a tree, with those it refers to.
type References = HashMap<HandleRef, Vec<HandleRef>>;

fn references(db: &DbGeneric) -> Result<References, DbError> {
    fn add<T: DbObject>(db: &DbGeneric, to: &mut References) -> Result<(), DbError> {
        for object in db.iter_objects::<T>() {
            let object = object?;
            let handle = object.handle().cloned().unwrap_or_default();
            to.insert(
                (T::KEY.class_name().to_owned(), handle),
                object.get_referenced_handles_recursively(),
            );
        }
        Ok(())
    }
    let mut references = References::new();
    add::<Person>(db, &mut references)?;
    add::<Family>(db, &mut references)?;
    add::<Event>(db, &mut references)?;
    add::<Place>(db, &mut references)?;
    add::<Source>(db, &mut references)?;
    add::<Citation>(db, &mut references)?;
    add::<Media>(db, &mut references)?;
    add::<Repository>(db, &mut references)?;
    add::<Note>(db, &mut references)?;
    add::<Tag>(db, &mut references)?;
    Ok(references)
}

/// The objects `roots` lead to, themselves included.
fn reached<'a>(
    references: &'a References,
    roots: impl Iterator<Item = &'a HandleRef>,
) -> HashSet<&'a HandleRef> {
    let mut reached = HashSet::new();
    let mut next: Vec<_> = roots.collect();
    while let Some(object) = next.pop() {
        if reached.insert(object) {
            next.extend(references.get(object).into_iter().flatten());
        }
    }
    reached
}

/// The objects of `copy` that only hidden records of `base` led to: the event of a living person, its place, its source… They are reached in `base` from a person or from an object nothing refers to, and no longer in `copy`. What nothing led to in `base` is not among them. A deviation (`port/notes.md`, M9).
fn left_alone(base: &DbGeneric, copy: &DbGeneric) -> Result<Vec<HandleRef>, DbError> {
    let before = references(base)?;
    let referred: HashSet<_> = before.values().flatten().collect();
    let is_root = |object: &&HandleRef| object.0 == "Person" || !referred.contains(*object);
    let led_to = reached(&before, before.keys().filter(is_root));
    let after = references(copy)?;
    let kept = reached(
        &after,
        after
            .keys()
            .filter(|object| is_root(object) || !led_to.contains(*object)),
    );
    Ok(after
        .keys()
        .filter(|object| !kept.contains(*object))
        .cloned()
        .collect())
}

/// `text` with single spaces, as `name_grouping_data` looks up a pa/matronymic.
fn spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The surnames the people of `db` bear, in their primary and alternate names: the keys of the surname groups an export writes. Gramps writes every group, so the surnames of hidden people too: a deviation (`port/notes.md`, M9).
fn surnames(db: &DbGeneric) -> Result<HashSet<String>, DbError> {
    let mut surnames = HashSet::new();
    for person in db.iter_objects::<Person>() {
        let person = person?;
        for name in std::iter::once(&person.primary_name).chain(&person.alternate_names) {
            surnames.extend(name.surname_list.iter().map(|s| spaced(&s.surname)));
        }
    }
    Ok(surnames)
}

/// What the proxies show of `base`, as a tree in memory, for the exporters, which take a `DbGeneric`: every object, the researcher, the home person, the media path, the name formats, the bookmarks and the surname groups, as Gramps' proxies pass them on (`ProxyDbBase.__init__`, `get_researcher`, `get_default_handle`…), without the references and bookmarks to what the proxies hide, nor what only that led to, nor the groups of surnames no one shown bears.
pub fn copy_visible(src: &dyn ReadDb, base: &DbGeneric) -> Result<DbGeneric, DbError> {
    let mut shown = shown_objects(src)?;
    let is_shown =
        |class: &str, handle: &str| shown.contains(&(class.to_owned(), handle.to_owned()));
    let mut dst = DbGeneric::new();
    let mut txn = dst.transaction_begin("", true);
    macro_rules! copy {
        ($handles:ident, $get:ident, $clean:expr) => {
            copy_objects(&mut dst, &mut txn, src.$handles(), |h| src.$get(h), $clean)?
        };
        ($handles:ident, $get:ident) => {
            copy!($handles, $get, |object| remove_hidden_references(
                object, &shown
            ))
        };
    }
    copy!(iter_tag_handles, get_tag_from_handle, |_| ());
    copy!(iter_note_handles, get_note_from_handle);
    copy!(iter_repository_handles, get_repository_from_handle);
    copy!(iter_media_handles, get_media_from_handle);
    // `PrimaryObject.remove_handle_references` does not reach the notes of a repository reference, nor the enclosing places.
    copy!(iter_source_handles, get_source_from_handle, |source| {
        for reference in &mut source.reporef_list {
            reference.note_list.retain(|note| is_shown("Note", note));
        }
        remove_hidden_references(source, &shown);
    });
    let citations = src
        .iter_citation_handles()
        .filter(|handle| is_shown("Citation", handle));
    copy_objects(
        &mut dst,
        &mut txn,
        Box::new(citations),
        |h| src.get_citation_from_handle(h),
        |citation| remove_hidden_references(citation, &shown),
    )?;
    copy!(iter_place_handles, get_place_from_handle, |place| {
        place.placeref_list.retain(|reference| {
            let place = reference.r#ref.as_deref();
            place.is_some_and(|place| is_shown("Place", place))
        });
        remove_hidden_references(place, &shown);
    });
    copy!(iter_event_handles, get_event_from_handle);
    copy!(iter_family_handles, get_family_from_handle);
    copy!(iter_person_handles, get_person_from_handle);
    for object in left_alone(base, &dst)? {
        if let Some(key) = ObjKey::from_class_name(&object.0) {
            dst.remove(key, &object.1, &mut txn);
        }
        shown.remove(&object);
    }
    dst.transaction_commit(&mut txn)?;
    dst.set_researcher(&src.get_researcher());
    dst.set_mediapath(src.get_mediapath().as_deref());
    dst.set_default_person_handle(src.get_default_handle().as_deref());
    let surnames = surnames(&dst)?;
    for key in src.get_name_group_keys() {
        if !surnames.contains(&spaced(&key)) {
            continue;
        }
        let group = src.get_name_group_mapping(&key);
        dst.set_name_group_mapping(&key, Some(&group));
    }
    dst.name_formats = base.name_formats.clone();
    for (marks, all, class) in [
        (&mut dst.bookmarks, &base.bookmarks, "Person"),
        (&mut dst.family_bookmarks, &base.family_bookmarks, "Family"),
        (&mut dst.event_bookmarks, &base.event_bookmarks, "Event"),
        (&mut dst.place_bookmarks, &base.place_bookmarks, "Place"),
        (
            &mut dst.citation_bookmarks,
            &base.citation_bookmarks,
            "Citation",
        ),
        (&mut dst.source_bookmarks, &base.source_bookmarks, "Source"),
        (&mut dst.repo_bookmarks, &base.repo_bookmarks, "Repository"),
        (&mut dst.media_bookmarks, &base.media_bookmarks, "Media"),
        (&mut dst.note_bookmarks, &base.note_bookmarks, "Note"),
    ] {
        marks.clone_from(all);
        marks
            .bookmarks
            .retain(|handle| shown.contains(&(class.to_owned(), handle.clone())));
    }
    Ok(dst)
}

/// What an export wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportReport {
    pub path: PathBuf,
    pub people: usize,
    pub families: usize,
    pub took: Duration,
}

/// The file of an export: the format's extension added when missing.
pub fn export_path(path: &Path, format: ExportFormat) -> PathBuf {
    let ext = match format {
        ExportFormat::GrampsXml => "gramps",
        ExportFormat::Gedcom => "ged",
    };
    if path
        .extension()
        .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case(ext))
    {
        path.to_owned()
    } else {
        path.with_extension(ext)
    }
}

/// `export_data(database, filename, user, option_box)` of the chosen format: the proxies of the choice, then the writer, reporting progress to `user`. Returns the errors Gramps would show (`notify_error`) on failure.
pub fn export_tree(
    db: &DbGeneric,
    path: &Path,
    choice: &ExportChoice,
    user: &mut dyn User,
) -> Result<ExportReport, Vec<String>> {
    let started = Instant::now();
    let path = export_path(path, choice.format);
    let filename = path.to_string_lossy().into_owned();
    let mut write = |db: &DbGeneric| -> Result<(usize, usize), Vec<String>> {
        match choice.format {
            ExportFormat::GrampsXml => {
                saga_xml::exportxml::export_data_with_user(db, &filename, choice.compress, user)
                    .map_err(|error| match error {
                        saga_xml::exportxml::ExportError::Write(a, b) => vec![format!("{a}\n{b}")],
                        saga_xml::exportxml::ExportError::Db(msg) => vec![msg],
                    })?;
            }
            ExportFormat::Gedcom => {
                let options = saga_gedcom::importgedcom::GedcomOptions {
                    witnesses: choice.witnesses,
                };
                let outcome =
                    saga_gedcom::exportgedcom::export_data_with_user(db, &filename, options, user);
                if !outcome.ok {
                    return Err(outcome.errors);
                }
            }
        }
        Ok((
            db.get_number_of(ObjKey::Person),
            db.get_number_of(ObjKey::Family),
        ))
    };
    let (people, families) = if choice.filtered() {
        let copy = with_proxies(db, choice, &mut |proxy| copy_visible(proxy, db))
            .map_err(|e| vec![e])?
            .map_err(|e| vec![e.to_string()])?;
        write(&copy)?
    } else {
        write(db)?
    };
    Ok(ExportReport {
        path,
        people,
        families,
        took: started.elapsed(),
    })
}

/// The progress of a job, shared between its background thread and the window.
#[derive(Debug, Default)]
pub struct Progress {
    percent: std::sync::atomic::AtomicI64,
    text: std::sync::Mutex<String>,
    cancel: std::sync::atomic::AtomicBool,
}

impl Progress {
    /// The last percentage.
    pub fn percent(&self) -> i64 {
        self.percent.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The last text.
    pub fn text(&self) -> String {
        self.text.lock().map(|t| t.clone()).unwrap_or_default()
    }

    /// Ask the job to stop.
    pub fn cancel(&self) {
        self.cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether the job was asked to stop.
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// The GUI's user (gramps/gui/user.py, the progress part): `callback` sets the progress the window shows, as `uistate.pulse_progressbar` does in Gramps' status bar; `begin_progress` and `step_progress` count steps into a percentage, as `ProgressMeter` does; the window's Cancel sets [`User::cancelled`].
#[derive(Debug, Clone)]
pub struct ProgressUser {
    progress: std::sync::Arc<Progress>,
    steps: i64,
    step: i64,
}

impl ProgressUser {
    pub fn new(progress: std::sync::Arc<Progress>) -> Self {
        ProgressUser {
            progress,
            steps: 0,
            step: 0,
        }
    }
}

impl User for ProgressUser {
    fn begin_progress(&mut self, _title: &str, message: &str, steps: i64) {
        self.steps = steps;
        self.step = 0;
        self.callback(0, Some(message));
    }

    fn step_progress(&mut self) {
        self.step += 1;
        if self.steps > 0 {
            let percent = 100 * self.step / self.steps;
            self.progress
                .percent
                .store(percent, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn end_progress(&mut self) {
        self.callback(100, None);
    }

    fn callback(&mut self, percentage: i64, text: Option<&str>) {
        self.progress
            .percent
            .store(percentage, std::sync::atomic::Ordering::Relaxed);
        if let (Some(text), Ok(mut shown)) = (text, self.progress.text.lock()) {
            text.clone_into(&mut shown);
        }
    }

    fn cancelled(&self) -> bool {
        self.progress.is_cancelled()
    }
}
