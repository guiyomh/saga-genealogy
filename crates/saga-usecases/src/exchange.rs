//! Import and export, without GPUI: what the D3 screen runs on a background thread.
//!
//! Ports the GUI side of Gramps' import and export:
//! - `DbLoader.import_file` and `DbLoader.read_file` (gramps/gui/dbloader.py): the importer chosen by the file's extension, run with a `User` whose `callback` moves the progress bar, then the import report (`ImportInfo.info_text`, here [`ImportReport`]);
//! - `CLIDbManager.import_new_db` (gramps/cli/clidbman.py): a new tree, named after the imported file, then the import into it ([`import_new_db`]); `CLIDbManager.rename_database` ([`rename_database`]);
//! - `WriterOptionBox.get_filtered_database` and `apply_proxy` (gramps/gui/plug/export/_exportoptions.py): the export's proxies, applied in the order of the `export.proxy-order` preference ([`with_proxies`]).
//!
//! The command line, which has neither option box nor report of its own, calls the part it shares: [`import_data`] and [`write_file`], the importer and the writer of a format with what they tell the user.
//!
//! Deviations (`port/notes.md`, M7): the import report counts the new objects of each type from `ImportInfo` for Gramps XML, and as the difference of the tree's counts for GEDCOM and GeneWeb, whose `ImportInfo` holds only "Results: done"; a new tree whose import fails or is cancelled is deleted (Gramps keeps the empty tree); an export through proxies leaves out the references to what they hide and what only that led to, which Gramps writes ([`VisibleDb`], `port/notes.md`, M9); the option box offers the privacy, living and person filters of D3 (no note or reference filter, no preview); `icon_values` is `n/a` (Saga has no tree manager). A failed import (D29) is described by [`FailedImport`]: the importer's error, the first lines of the file and what became of the tree.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use saga_calc::dbread::ReadDb;
use saga_calc::filters::{GenericFilter, Namespace};
use saga_calc::proxy::{CacheProxyDb, FilterProxyDb, LivingProxyDb, PrivateProxyDb};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::generic::NAME_KEY;
use saga_db::user::User;
use saga_gedcom::importgeneweb::GwOutcome;
use saga_gedcom::options::GedcomOptions;
pub use saga_gedcom::options::GedcomVersion;
use saga_model::baseobj::Handle;
use saga_xml::importxml::{ImportError, ImportInfo, ImportOptions};

use crate::i18n::{gramps, tr};
use crate::visible::VisibleDb;

/// A file format of D3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Gramps XML, `.gramps`, compressed or not: import and export.
    GrampsXml,
    /// GEDCOM 5.5.1 and 7.0, `.ged`: import and export.
    Gedcom,
    /// GeneWeb, `.gw`: import only.
    GeneWeb,
}

impl Format {
    /// The formats of the import list, in its order.
    pub const ALL: [Format; 3] = [Format::Gedcom, Format::GrampsXml, Format::GeneWeb];

    /// The importer of a file, by its extension, as `import_new_db` and `DbLoader` choose the plugin (`plugin.get_extension()`).
    pub fn of(path: &Path) -> Option<Format> {
        Format::from_extension(&path.extension()?.to_string_lossy().to_lowercase())
    }

    /// The importer of an extension without its dot, in lower case: the name of the format on the command line.
    pub fn from_extension(ext: &str) -> Option<Format> {
        match ext {
            "gramps" => Some(Format::GrampsXml),
            "ged" => Some(Format::Gedcom),
            "gw" => Some(Format::GeneWeb),
            _ => None,
        }
    }

    /// The format's name.
    pub fn name(self) -> String {
        match self {
            Format::GrampsXml => "Gramps".to_owned(),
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
            Format::Gedcom => tr("5.5.1 and 7.0, import, export"),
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

    pub(crate) fn error(title: impl Into<String>, detail: impl Into<String>) -> Self {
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

/// What an importer did and what it told Gramps' `User`, whatever the format.
#[derive(Debug, Clone, Default)]
pub struct Imported {
    /// The import is done; if not, the importer has rolled its transaction back.
    pub done: bool,
    /// The user cancelled it.
    pub cancelled: bool,
    /// `user.warn`: title, then text.
    pub warnings: Vec<(String, String)>,
    /// `user.notify_error`: title, then text.
    pub errors: Vec<(String, String)>,
    /// `user.info`: the message of the GEDCOM import report, then its lines.
    pub report: Option<(String, String)>,
    /// The exception Gramps lets out.
    pub exception: Option<String>,
    /// The `ImportInfo` of Gramps XML; that of the other formats says only "Results: done".
    pub info: Option<ImportInfo>,
}

/// `import_function(dbase, filename, user)`, for the importer of `format`: import the file into `db`, reporting progress to `user`, who may cancel. `save_path` is the tree's file, for relative media paths; `gedcom` is what Saga reads beyond Gramps.
pub fn import_data(
    db: &mut DbGeneric,
    filename: &str,
    format: Format,
    save_path: Option<&Path>,
    gedcom: GedcomOptions,
    mut user: Box<dyn User>,
) -> Imported {
    match format {
        Format::GrampsXml => {
            let options = ImportOptions {
                save_path: save_path.map(|p| p.to_string_lossy().into_owned()),
                ..Default::default()
            };
            let mut imported = Imported::default();
            match saga_xml::importxml::import_data_with_user(db, filename, &options, &mut *user) {
                Ok(info) => {
                    imported.done = true;
                    imported.warnings.clone_from(&info.messages);
                    imported.info = Some(info);
                }
                Err(ImportError::Cancelled) => imported.cancelled = true,
                Err(
                    ImportError::Open(title, text)
                    | ImportError::Gramps(title, text)
                    | ImportError::Read(title, text),
                ) => imported.errors.push((title, text)),
                Err(ImportError::Uncaught(exception)) => imported.exception = Some(exception),
            }
            imported
        }
        Format::Gedcom => {
            let outcome =
                saga_gedcom::importgedcom::import_data_with_user(db, filename, gedcom, user);
            Imported {
                done: outcome.info.is_some(),
                cancelled: outcome.cancelled,
                warnings: outcome.warnings,
                errors: outcome.notify_error,
                report: outcome.report.map(|report| (report.message, report.errors)),
                ..Imported::default()
            }
        }
        Format::GeneWeb => {
            // Gramps' GeneWeb importer reports no progress.
            drop(user);
            let outcome = saga_gedcom::importgeneweb::import_data_with(db, filename, tr);
            let warnings = geneweb_warnings(&outcome);
            let mut errors = outcome.notify_error;
            if outcome.not_geneweb {
                errors.push((
                    tr("This is not a GeneWeb file, or it is empty"),
                    tr("Saga found nobody in it. Nothing was added to the tree."),
                ));
            }
            Imported {
                done: outcome.info.is_some(),
                warnings,
                errors,
                exception: outcome.exception,
                ..Imported::default()
            }
        }
    }
}

/// What a GeneWeb file holds that did not reach the tree: titles, then texts.
fn geneweb_warnings(outcome: &GwOutcome) -> Vec<(String, String)> {
    let mut warnings = Vec::new();
    if !outcome.unfinished.is_empty() {
        warnings.push((
            tr("The file seems to have been cut"),
            tr("These lines are missing: %s. What they closed was read as far as it goes.")
                .replace("%s", &outcome.unfinished.join(", ")),
        ));
    }
    if !outcome.ignored.is_empty() {
        let lines = outcome.ignored.iter().map(|(number, text)| {
            tr("Line %d: %s")
                .replacen("%d", &number.to_string(), 1)
                .replacen("%s", text, 1)
        });
        warnings.push((
            tr("Some of the file was not understood, and is not in the tree"),
            lines.collect::<Vec<_>>().join("\n"),
        ));
    }
    if !outcome.missing_images.is_empty() {
        warnings.push((
            tr("Images not found: put them beside the tree’s other images"),
            outcome.missing_images.join("\n"),
        ));
    }
    warnings
}

/// `DbLoader.import_file`, once the file is chosen: run the importer of `file` on `db`, reporting progress to `user`, who may cancel. `save_path` is the tree's file, for relative media paths. On failure or cancel the importer has rolled the transaction back.
pub fn import_file(
    db: &mut DbGeneric,
    file: &Path,
    save_path: Option<&Path>,
    user: Box<dyn User>,
) -> Result<ImportReport, ImportFailure> {
    let format = Format::of(file).ok_or_else(|| ImportFailure::UnknownFormat(file.to_owned()))?;
    let started = Instant::now();
    let before = counts_of(db);
    let name = file.to_string_lossy();
    let imported = import_data(db, &name, format, save_path, GedcomOptions::default(), user);
    if imported.cancelled {
        return Err(ImportFailure::Cancelled);
    }
    let mut errors: Vec<Message> = imported
        .errors
        .iter()
        .map(|(title, text)| Message::error(title, text))
        .collect();
    if let Some(exception) = imported.exception {
        errors.push(Message::error(tr("Import error"), exception));
    }
    if !imported.done {
        return Err(ImportFailure::Failed(errors));
    }
    let mut messages: Vec<Message> = imported
        .warnings
        .iter()
        .map(|(title, text)| Message::warning(title, text))
        .collect();
    let counts = if let Some(info) = &imported.info {
        messages.extend(info_lines(info));
        COUNTED
            .iter()
            .map(|key| (*key, info.data_newobject[key.number() as usize]))
            .collect()
    } else {
        counts_of(db)
            .into_iter()
            .zip(&before)
            .map(|((key, after), (_, before))| (key, after.saturating_sub(*before)))
            .collect()
    };
    if let Some((_, lines)) = &imported.report {
        messages.extend(report_lines(lines));
    }
    messages.extend(errors);
    Ok(ImportReport {
        file: file.to_owned(),
        format,
        counts,
        messages,
        took: started.elapsed(),
    })
}

/// What `ImportInfo` of Gramps XML says besides the counts: the "Unknown" objects made, the family links added.
fn info_lines(info: &ImportInfo) -> Vec<Message> {
    let mut messages = Vec::new();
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
    messages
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
    let path = crate::tree::saga_path(new_path);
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

/// `import_file` into the tree at `path`, through a connection of its own: what the background thread of an import into the open tree runs, while the window has closed the tree (`saga_app::shell`). That connection takes the ID formats of the preferences, as the open tree has them in Gramps. The tree is closed again after, which writes its metadata and removes the lock.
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
    crate::tree::apply_prefixes(&mut db);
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
    if let Some(item) = recent.recent_files.iter_mut().find(|item| item.path == key) {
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

impl ExportFormat {
    /// The writer of an extension without its dot: the name of the format on the command line.
    pub fn from_extension(ext: &str) -> Option<ExportFormat> {
        match ext {
            "gramps" => Some(ExportFormat::GrampsXml),
            "ged" => Some(ExportFormat::Gedcom),
            _ => None,
        }
    }
}

/// The people the export keeps: the person filter of `WriterOptionBox`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// "Include all selected people": no person filter.
    Whole,
    /// "Ancestors of %s": `IsAncestorOf([saga_id, 1])`, the active person included.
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
    /// GEDCOM: the version of the standard.
    pub version: GedcomVersion,
    /// GEDCOM 5.5.1: write the witnesses as associations (`GedcomOptions::witnesses`).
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
            version: GedcomVersion::default(),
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

/// Why what a choice asks to show of a tree cannot be shown.
#[derive(Debug)]
pub enum ContentError {
    /// The tree does not give an object that the choice names.
    Db(saga_db::DbError),
    /// A filter does not apply.
    Filter(saga_calc::filters::Error),
    /// No custom filter of people has this name.
    NoSuchFilter(String),
}

impl std::fmt::Display for ContentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Db(error) => error.fmt(f),
            Self::Filter(error) => error.fmt(f),
            Self::NoSuchFilter(name) => {
                f.write_str(&tr("No filter named “%s”.").replace("%s", name))
            }
        }
    }
}

impl std::error::Error for ContentError {}

impl From<saga_db::DbError> for ContentError {
    fn from(error: saga_db::DbError) -> Self {
        Self::Db(error)
    }
}

impl From<saga_calc::filters::Error> for ContentError {
    fn from(error: saga_calc::filters::Error) -> Self {
        Self::Filter(error)
    }
}

/// The person filter of the content, `None` for the whole tree: `__define_person_filters` for the ancestors, the custom filter by name otherwise.
pub fn person_filter(
    db: &dyn ReadDb,
    content: &Content,
) -> Result<Option<GenericFilter>, ContentError> {
    match content {
        Content::Whole => Ok(None),
        Content::Ancestors(handle) => {
            let person = db.get_person_from_handle(handle)?;
            let saga_id = person.saga_id.clone().unwrap_or_default();
            let name = saga_calc::display_name::displayer()
                .display(&person)
                .unwrap_or_default();
            let mut filter = GenericFilter::new(Namespace::Person);
            filter.set_name(&tr("Ancestors of %s").replace("%s", &name));
            filter.add_rule(
                saga_calc::filters::rules::person::isancestorof::CLASS.new_rule(
                    vec![saga_id, "1".to_owned()],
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
                .ok_or_else(|| ContentError::NoSuchFilter(name.clone()))
        }
    }
}

/// `get_filtered_database` then the export: apply the proxies the choice asks for, in the preference's order (`apply_proxy`), and give the result to `f`.
pub fn with_proxies<R>(
    db: &dyn ReadDb,
    choice: &ExportChoice,
    f: &mut dyn FnMut(&dyn ReadDb) -> R,
) -> Result<R, ContentError> {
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
) -> Result<R, ContentError> {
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
            let proxy = FilterProxyDb::new(db, filter, None, None)?;
            apply(&proxy, rest, choice, filter, f)
        }
        _ => apply(db, rest, choice, filter, f),
    }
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

/// Why a file was not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// `user.notify_error`: title, then text.
    File(String, String),
    /// `user.notify_db_error`: an object of the tree does not load.
    Database(String),
}

/// `export_data(database, filename, user)`, for the writer of `format`: write the whole of `db`, a tree or what filters show of it, to `filename` as it is given, reporting progress to `user`. `compress` is for Gramps XML; `gedcom` is what Saga writes beyond Gramps.
pub fn write_file(
    db: &dyn ReadDb,
    filename: &str,
    format: ExportFormat,
    compress: bool,
    gedcom: GedcomOptions,
    user: &mut dyn User,
) -> Result<(), WriteError> {
    match format {
        ExportFormat::GrampsXml => {
            use saga_xml::exportxml::{ExportError, export_data_with_user};
            export_data_with_user(db, filename, compress, user).map_err(|error| match error {
                ExportError::Write(title, text) => WriteError::File(title, text),
                ExportError::Db(message) => WriteError::Database(message),
            })
        }
        ExportFormat::Gedcom => {
            let outcome =
                saga_gedcom::exportgedcom::export_data_with_user(db, filename, gedcom, user);
            if outcome.ok {
                return Ok(());
            }
            // `notify_error(title, message)`, which the outcome keeps as one text.
            let error = outcome.errors.join("\n");
            let (title, text) = error.split_once('\n').unwrap_or((&error, ""));
            Err(WriteError::File(title.to_owned(), text.to_owned()))
        }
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
    let gedcom = GedcomOptions {
        version: choice.version,
        witnesses: choice.witnesses,
        ..GedcomOptions::default()
    };
    let mut write = |db: &dyn ReadDb| -> Result<(usize, usize), Vec<String>> {
        write_file(db, &filename, choice.format, choice.compress, gedcom, user).map_err(
            |error| match error {
                WriteError::File(title, text) => vec![format!("{title}\n{text}")],
                WriteError::Database(message) => vec![message],
            },
        )?;
        Ok((db.get_number_of_people(), db.get_number_of_families()))
    };
    let (people, families) = if choice.filtered() {
        with_proxies(db, choice, &mut |proxy| {
            // The view and the writers read each object several times, and the proxies compute it each time.
            let cache = CacheProxyDb::new(proxy);
            let view = VisibleDb::new(&cache).map_err(|error| vec![error.to_string()])?;
            write(&view)
        })
        .map_err(|error| vec![error.to_string()])??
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
