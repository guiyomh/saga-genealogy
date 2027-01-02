//! Port of gramps/plugins/importer/importgedcom.py: `importData`.
//!
//! Progress goes to the user's `callback` ([`import_data_with_user`]). Gramps reports through its `User`: `user.info` gets the import report, `user.notify_error` the errors that stop the import. Saga returns them in an [`ImportOutcome`].

use saga_calc::config::{config, import_tag_name};
use saga_db::DbGeneric;
use saga_db::user::{NoUser, User};

use crate::libformatting::ImportInfo;
use crate::libgedcom::parser::{GedcomParser, ImportReport, ParseError};
use crate::libgedcom::readers::decode_cp1252;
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
    /// What `user.warn` received, title then text.
    pub warnings: Vec<(String, String)>,
    /// The user cancelled the import (Saga): the transaction was rolled back.
    pub cancelled: bool,
}

pub use crate::options::GedcomOptions;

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
    import_data_with_user(database, filename, options, Box::new(NoUser))
}

/// The lines of a file in GEDCOM 7.0, as the parser reads them. The frames on its images are in pixels: their files tell how big they are.
fn lines_of_seven(data: &[u8], filename: &str) -> Option<crate::seven::Lines> {
    let folder = std::path::Path::new(filename).parent()?;
    let size_of = |path: &str| {
        let path = folder.join(path);
        crate::seven::size_of(&saga_model::path::text(&path))
    };
    // 7.0 is always in UTF-8: a letter that is not is taken for one of Windows.
    let text: String = data
        .utf8_chunks()
        .map(|chunk| chunk.valid().to_owned() + &decode_cp1252(chunk.invalid()))
        .collect();
    let mut lines = crate::seven::read(&text, &size_of)?;
    // The mark of a text in UTF-8, which 7.0 always is.
    lines.text.insert(0, '\u{FEFF}');
    Some(lines)
}

/// [`import_data_with`], reporting progress to `user`, one step per line read, as Gramps' `GedcomParser` does through `UpdateCallback`. A user who cancels stops the parse, and the transaction rolls back as on an error.
pub fn import_data_with_user(
    database: &mut DbGeneric,
    filename: &str,
    options: GedcomOptions,
    user: Box<dyn User>,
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
    let seven = lines_of_seven(&data, filename).filter(|_| options.complete);
    let (data, lines) = match seven {
        Some(mut lines) => (std::mem::take(&mut lines.text).into_bytes(), lines),
        None => (data, crate::seven::Lines::default()),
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
    // Gramps parses in one batch transaction, which a `GedcomError` rolls back.
    let mut txn = database.transaction_begin(&tr("GEDCOM import"), true);
    let default_source = config()
        .get("preferences.default-source")
        .is_ok_and(|v| v.truth());
    let default_tag = import_tag_name();
    let mut gedparse = match GedcomParser::new(
        database,
        &data,
        filename,
        &stage_one,
        default_source,
        default_tag.as_deref(),
    ) {
        Ok(parser) => parser,
        Err(ParseError::Gedcom(msg)) => {
            database.transaction_abort(&mut txn);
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
            database.transaction_abort(&mut txn);
            outcome.notify_error.push((String::new(), err.to_string()));
            return outcome;
        } // The parser reads no line before it is built.
        Err(ParseError::Cancelled) => {
            database.transaction_abort(&mut txn);
            outcome.cancelled = true;
            return outcome;
        }
    };
    gedparse.witnesses = options.witnesses;
    gedparse.own_tags = options.complete;
    gedparse.lexer.numbers = lines.numbers;
    if options.complete {
        gedparse.private_lines = gedparse.lexer.private_lines();
    }
    gedparse.set_user(user);
    let result = gedparse.parse_gedcom_file();
    outcome.report = gedparse.report.take();
    outcome.warnings = std::mem::take(&mut gedparse.warnings);
    drop(gedparse);
    let result = match result {
        Ok(()) => database
            .transaction_commit(&mut txn)
            .map_err(ParseError::Db),
        Err(err) => {
            database.transaction_abort(&mut txn);
            Err(err)
        }
    };
    match result {
        Ok(()) => {
            let mut info = indexmap::IndexMap::new();
            info.insert(tr("Results"), tr("done"));
            outcome.info = Some(ImportInfo::new(Some(info)));
        }
        Err(ParseError::Gedcom(msg)) => {
            outcome
                .notify_error
                .push((tr("Error reading GEDCOM file"), msg.0));
        }
        Err(ParseError::Db(err)) => {
            outcome.notify_error.push((String::new(), err.to_string()));
        }
        Err(ParseError::Cancelled) => outcome.cancelled = true,
    }
    outcome
}
