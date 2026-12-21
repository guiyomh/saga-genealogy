//! Port of gramps/plugins/importer/importgedcom.py: `importData`.
//!
//! Gramps reports through its `User`: `user.info` gets the import report, `user.notify_error` the errors that stop the import. Saga returns them in an [`ImportOutcome`].

use saga_db::DbGeneric;

use crate::libformatting::ImportInfo;
use crate::libgedcom::parser::{GedcomParser, ImportReport, ParseError};
use crate::libgedcom::stageone::GedcomStageOne;
use crate::tr;

/// What `importData` returns and what it tells the user.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportOutcome {
    /// The return value: `None` when the import stopped on an error.
    pub info: Option<ImportInfo>,
    /// What `user.info` received: the import report.
    pub report: Option<ImportReport>,
    /// What `user.notify_error` received, title then text.
    pub notify_error: Vec<(String, String)>,
}

/// What Saga reads beyond Gramps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GedcomOptions {
    /// Read the witnesses written as associations (`ASSO` under an event, `ASSO` with `TYPE FAM`), which Gramps drops; see `libgedcom/witnesses.rs`.
    pub witnesses: bool,
}

impl Default for GedcomOptions {
    fn default() -> Self {
        GedcomOptions { witnesses: true }
    }
}

impl GedcomOptions {
    /// Exactly what Gramps does, for the oracle tests.
    pub fn gramps() -> Self {
        GedcomOptions { witnesses: false }
    }
}

/// [`import_data_with`] with the default options, which keep the witnesses Gramps drops.
pub fn import_data(database: &mut DbGeneric, filename: &str) -> ImportOutcome {
    import_data_with(database, filename, GedcomOptions::default())
}

/// `importData(database, filename, user)`. Gramps asks the user for the character set of an ANSEL file without a `SOUR GRAMPS` header only when it has a window; without one, as here, it reads the file as its header says.
pub fn import_data_with(
    database: &mut DbGeneric,
    filename: &str,
    options: GedcomOptions,
) -> ImportOutcome {
    let mut outcome = ImportOutcome::default();
    let data = match std::fs::read(filename) {
        Ok(data) => data,
        Err(err) => {
            outcome.notify_error.push((
                tr("%s could not be opened\n").replacen("%s", filename, 1),
                err.to_string(),
            ));
            return outcome;
        }
    };
    let mut stage_one = GedcomStageOne::new();
    if let Err(msg) = stage_one.parse(&data) {
        outcome.notify_error.push((
            tr("Invalid GEDCOM file"),
            format!(
                "{}\n{}",
                tr("%s could not be imported").replacen("%s", filename, 1),
                msg.0
            ),
        ));
        return outcome;
    }
    // Gramps parses in one batch transaction, which a `GedcomError` rolls back: Saga keeps a copy to restore.
    let backup = database.clone();
    let db = std::mem::take(database);
    let mut gedparse = match GedcomParser::new(db, &data, filename, &stage_one, false, None) {
        Ok(parser) => parser,
        Err(ParseError::Gedcom(msg)) => {
            *database = backup;
            outcome.notify_error.push((
                tr("Invalid GEDCOM file"),
                format!(
                    "{}\n{}",
                    tr("%s could not be imported").replacen("%s", filename, 1),
                    msg.0
                ),
            ));
            return outcome;
        }
        Err(ParseError::Db(err)) => {
            *database = backup;
            outcome.notify_error.push((String::new(), err.to_string()));
            return outcome;
        }
    };
    gedparse.witnesses = options.witnesses;
    let result = gedparse.parse_gedcom_file();
    outcome.report = gedparse.report.take();
    *database = gedparse.dbase;
    match result {
        Ok(()) => {
            let mut info = indexmap::IndexMap::new();
            info.insert(tr("Results"), tr("done"));
            outcome.info = Some(ImportInfo::new(Some(info)));
        }
        Err(ParseError::Gedcom(msg)) => {
            *database = backup;
            outcome
                .notify_error
                .push((tr("Error reading GEDCOM file"), msg.0));
        }
        Err(ParseError::Db(err)) => {
            *database = backup;
            outcome.notify_error.push((String::new(), err.to_string()));
        }
    }
    outcome
}
