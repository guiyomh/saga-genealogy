//! Port of gramps/gen/filters/__init__.py: the filter framework, the custom filters of the process (`CustomFilters`), and the `FilterError` of gramps/gen/errors.py.
//!
//! A filter ([`GenericFilter`]) is a list of rules ([`Rule`]) joined by a logical operator. The custom filters are the filters of the user's `custom_filters.xml`, which rules such as `MatchesFilter` look up by name.

pub mod filterlist;
pub mod filterparser;
pub mod genericfilter;
pub mod optimizer;
pub mod paramfilter;
pub mod rules;
pub mod searchfilter;

use std::sync::{Arc, RwLock};

use saga_db::DbError;

use crate::utils_db::DisplayError;

pub use filterlist::FilterList;
pub use genericfilter::{GenericFilter, LogicalOp, Namespace, Obj};
pub use paramfilter::ParamFilter;
pub use rules::{Rule, RuleBase, RuleClass};
pub use searchfilter::{ExactSearchFilter, SearchFilter};

/// `FilterError` of gramps/gen/errors.py: a message and a longer explanation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterError {
    /// `value`.
    pub value: String,
    /// `value2`.
    pub value2: String,
}

impl FilterError {
    /// `FilterError(value, value2)`.
    pub fn new(value: impl Into<String>, value2: impl Into<String>) -> Self {
        FilterError {
            value: value.into(),
            value2: value2.into(),
        }
    }

    /// `messages`.
    pub fn messages(&self) -> (&str, &str) {
        (&self.value, &self.value2)
    }
}

impl std::fmt::Display for FilterError {
    /// `__str__`: the first message.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.value)
    }
}

impl std::error::Error for FilterError {}

/// What filters and rules raise.
#[derive(Debug)]
pub enum Error {
    /// `FilterError`.
    Filter(FilterError),
    /// A database error, such as the `HandleError` of a handle that is not in the database.
    Db(DbError),
    /// An error of the name or place displayers.
    Display(DisplayError),
    /// Another Python exception, by name (`IndexError`, `ValueError`, `AttributeError`, `KeyError`, `TypeError`, `Exception`), with its message.
    Raise(&'static str, String),
}

impl Error {
    /// A Python exception by name, with its message.
    pub fn raise(name: &'static str, message: impl Into<String>) -> Self {
        Error::Raise(name, message.into())
    }

    /// The `IndexError` of a rule argument that is not there.
    pub fn index() -> Self {
        Error::raise("IndexError", "list index out of range")
    }

    /// The `AttributeError` of an object without the attribute a rule reads.
    pub fn attribute(class: &str, attribute: &str) -> Self {
        Error::raise(
            "AttributeError",
            format!("'{class}' object has no attribute '{attribute}'"),
        )
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Filter(err) => write!(f, "{err}"),
            Error::Db(err) => write!(f, "{err}"),
            Error::Display(err) => write!(f, "{err}"),
            Error::Raise(name, msg) => write!(f, "{name}: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<FilterError> for Error {
    fn from(err: FilterError) -> Self {
        Error::Filter(err)
    }
}

impl From<DbError> for Error {
    fn from(err: DbError) -> Self {
        Error::Db(err)
    }
}

impl From<DisplayError> for Error {
    fn from(err: DisplayError) -> Self {
        Error::Display(err)
    }
}

impl From<crate::display_place::PlaceDisplayError> for Error {
    fn from(err: crate::display_place::PlaceDisplayError) -> Self {
        Error::Display(DisplayError::Place(err))
    }
}

/// `CustomFilters`: the custom filters of the process, `None` until they are loaded or set.
static CUSTOM_FILTERS: RwLock<Option<Arc<FilterList>>> = RwLock::new(None);

/// `CustomFilters`.
pub fn custom_filters() -> Option<Arc<FilterList>> {
    CUSTOM_FILTERS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// `reload_custom_filters`: load the custom filters of the user's `custom_filters.xml` (`CUSTOM_FILTERS` of gramps/gen/const.py).
pub fn reload_custom_filters() -> Result<(), Error> {
    let file = crate::config::UserDirs::from_process().custom_filters;
    let list = Arc::new(FilterList::new(&file));
    set_custom_filters(Some(list.clone()));
    list.load()
}

/// `set_custom_filters`.
pub fn set_custom_filters(filter_list: Option<Arc<FilterList>>) {
    *CUSTOM_FILTERS.write().unwrap_or_else(|e| e.into_inner()) = filter_list;
}

/// `gettext` of the filter modules.
pub(crate) fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}
