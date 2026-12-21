//! Port of gramps/gen/db/exceptions.py
//!
//! The exceptions of the database package, as one enum, with Gramps' translated messages. Saga's format versions take the place of Gramps' schema versions in `DbVersionError` and `DbUpgradeRequiredError` (`port/notes.md`, M5).

use std::fmt;

/// `URL_WIKISTRING` of gramps/gen/const.py.
const URL_WIKISTRING: &str = "http://gramps-project.org/wiki/index.php?title=";
/// `URL_MANUAL_PAGE` of gramps/gen/const.py, for Gramps 6.0.
const URL_MANUAL_PAGE: &str = "Gramps_6.0_Wiki_Manual";

fn url_wiki_start() -> String {
    format!("<a href=\"{URL_WIKISTRING}")
}

fn url_manual_start() -> String {
    format!(
        "{}{URL_MANUAL_PAGE}_-_Manage_Family_Trees",
        url_wiki_start()
    )
}

fn url_backup1_start() -> String {
    format!("{}How_to_make_a_backup\">", url_wiki_start())
}

fn url_backup2_start() -> String {
    format!("{}#Backing_up_a_Family_Tree\">", url_manual_start())
}

fn url_export_start() -> String {
    format!("{}#Export_into_Gramps_formats\">", url_manual_start())
}

fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// Python's `%` with a mapping: every `%(name)s` replaced.
fn format_named(template: &str, values: &[(&str, &str)]) -> String {
    let mut text = template.to_owned();
    for (name, value) in values {
        text = text.replace(&format!("%({name})s"), value);
    }
    text
}

/// The exceptions of gramps/gen/db/exceptions.py.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbException {
    /// `DbException(value)`.
    Generic(String),
    /// `DbWriteFailure(value, value2)`.
    WriteFailure(String, String),
    /// `DbTransactionCancel(value)`.
    TransactionCancel(String),
    /// `DbVersionError(tree_vers, min_vers, max_vers)`.
    Version(i64, i64, i64),
    /// `DbPythonError(tree_vers, min_vers, max_vers)`.
    Python(i64, i64, i64),
    /// `DbUpgradeRequiredError(oldschema, newschema)`.
    UpgradeRequired(i64, i64),
    /// `DbConnectionError(msg, settings_file)`.
    Connection(String, String),
    /// `DbSupportedError(msg)`.
    Supported(String),
}

impl DbException {
    /// `DbWriteFailure.messages`.
    pub fn messages(&self) -> Option<(&str, &str)> {
        match self {
            DbException::WriteFailure(a, b) => Some((a, b)),
            _ => None,
        }
    }
}

impl fmt::Display for DbException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            DbException::Generic(value)
            | DbException::WriteFailure(value, _)
            | DbException::TransactionCancel(value) => value.clone(),
            DbException::Version(tree, min, max) => format_named(
                &tr(
                    "The schema version is not supported by this version of Gramps.\n\nThis Family Tree is schema version %(tree_vers)s, and this version of Gramps supports versions %(min_vers)s to %(max_vers)s\n\nPlease upgrade to the corresponding version or use XML for porting data between different schema versions.",
                ),
                &[
                    ("tree_vers", &tree.to_string()),
                    ("min_vers", &min.to_string()),
                    ("max_vers", &max.to_string()),
                ],
            ),
            DbException::Python(tree, min, max) => format_named(
                &tr(
                    "The Python version is not supported by this version of Gramps.\n\nThis Family Tree is Python version %(tree_vers)s, and this version of Gramps supports versions %(min_vers)s to %(max_vers)s\n\nPlease upgrade to the corresponding version or use XML for porting data between different Python versions.",
                ),
                &[
                    ("tree_vers", &tree.to_string()),
                    ("min_vers", &min.to_string()),
                    ("max_vers", &max.to_string()),
                ],
            ),
            DbException::UpgradeRequired(old, new) => format_named(
                &tr(
                    "The Family Tree you are trying to load is in the schema version %(oldschema)s format. This version of Gramps uses schema version %(newschema)s. Therefore you cannot load this Family Tree without upgrading the schema version of the Family Tree.\n\nIf you upgrade then you won't be able to use the previous version of Gramps, even if you subsequently %(wiki_manual_backup_html_start)sbackup%(html_end)s or %(wiki_manual_export_html_start)sexport%(html_end)s your upgraded Family Tree.\n\nUpgrading is a difficult task which could irretrievably corrupt your Family Tree if it is interrupted or fails.\n\nIf you have not already made a backup of your Family Tree, then you should start your %(bold_start)sold%(bold_end)s version of Gramps and %(wiki_backup_html_start)smake a backup%(html_end)s of your Family Tree.",
                ),
                &[
                    ("wiki_backup_html_start", &url_backup1_start()),
                    ("wiki_manual_backup_html_start", &url_backup2_start()),
                    ("wiki_manual_export_html_start", &url_export_start()),
                    ("html_end", "</a>"),
                    ("bold_start", "<b>"),
                    ("bold_end", "</b>"),
                    ("oldschema", &old.to_string()),
                    ("newschema", &new.to_string()),
                ],
            ),
            DbException::Connection(msg, settings_file) => format_named(
                &tr(
                    "Database connection failed.\n\n%(message)s\nPlease check your connection settings file:\n%(settings_file)s",
                ),
                &[("message", msg), ("settings_file", settings_file)],
            ),
            DbException::Supported(msg) => format_named(
                &tr(
                    "The Family Tree you are trying to load is in the %(dbtype)s database, which is no longer supported.\nTherefore you cannot load this Family Tree without upgrading.\n\nIf you upgrade then you won't be able to use the previous version of Gramps, even if you subsequently %(wiki_manual_backup_html_start)sbackup%(html_end)s or %(wiki_manual_export_html_start)sexport%(html_end)s your upgraded Family Tree.\n\nYou are strongly advised to backup your Family Tree.\n\nIf you have not already made a backup of your Family Tree, then you should start your previous version of Gramps and %(wiki_backup_html_start)smake a backup%(html_end)s of your Family Tree.",
                ),
                &[
                    ("dbtype", msg),
                    ("wiki_manual_backup_html_start", &url_backup2_start()),
                    ("wiki_manual_export_html_start", &url_export_start()),
                    ("wiki_backup_html_start", &url_backup1_start()),
                    ("html_end", "</a>"),
                ],
            ),
        };
        f.write_str(&text)
    }
}

impl std::error::Error for DbException {}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `__main__` block of exceptions.py prints each message; check what they hold.
    #[test]
    fn messages() {
        let text = DbException::Version(2, 1, 1).to_string();
        assert!(text.contains("This Family Tree is schema version 2"));
        assert!(text.contains("supports versions 1 to 1"));
        let text = DbException::UpgradeRequired(1, 2).to_string();
        assert!(text.contains("schema version 1 format"));
        assert!(text.contains("<a href=\"http://gramps-project.org/wiki/index.php?title=How_to_make_a_backup\">make a backup</a>"));
        assert!(text.contains(
            "Gramps_6.0_Wiki_Manual_-_Manage_Family_Trees#Export_into_Gramps_formats\">export</a>"
        ));
        assert_eq!(
            DbException::WriteFailure("a".into(), "b".into()).messages(),
            Some(("a", "b"))
        );
        assert_eq!(DbException::Generic("x".into()).to_string(), "x");
        assert!(
            DbException::Connection("m".into(), "f".into())
                .to_string()
                .ends_with("m\nPlease check your connection settings file:\nf")
        );
    }
}
