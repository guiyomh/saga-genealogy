//! The tools of gramps/plugins/tool/ that M6 ports: what each computes or repairs, without its GTK windows (`port/plans/etape-6-fin.md`).
//!
//! Gramps runs a tool through its plugin framework (`gramps/gui/plug/tool.py`), with a window in the GUI or printing to the terminal from the command line. Here a tool is a function or a struct that takes the database and the tool's options and returns what Gramps shows: for the command line tools, the lines Gramps prints.

pub mod alikeplaces;
pub mod check;
pub mod comparetrees;
pub mod duplicaterecords;
pub mod finddupes;
pub mod findloop;
pub mod geneanet;
pub mod geneanet_tree;
pub mod mergecitations;
pub mod normalizenames;
pub mod normalizeplaces;
pub mod normalizesources;
pub mod rebuild;
pub mod rebuildgenderstat;
pub mod rebuildrefmap;
pub mod recordimage;
pub mod recordimagebatch;
pub mod relcalc;
pub mod removeunused;
pub mod verify;
pub mod wikidata;

/// `_ = glocale.translation.gettext`.
pub(crate) fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// An error a tool stops on: the database's, or a name format's while the tool displays a name.
#[derive(Debug)]
pub enum ToolError {
    Db(saga_db::DbError),
    Name(crate::display_name::NameDisplayError),
    Relationship(crate::relationship::RelationshipError),
    Place(crate::display_place::PlaceDisplayError),
    Filter(crate::filters::Error),
    Display(crate::utils_db::DisplayError),
    /// A media path that cannot be expanded (`expand_path`).
    File(saga_db::file::UnknownVariable),
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolError::Db(err) => write!(f, "{err}"),
            ToolError::Name(err) => write!(f, "{err}"),
            ToolError::Relationship(err) => write!(f, "{err}"),
            ToolError::Place(err) => write!(f, "{err}"),
            ToolError::Filter(err) => write!(f, "{err}"),
            ToolError::Display(err) => write!(f, "{err}"),
            ToolError::File(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for ToolError {}

impl From<saga_db::file::UnknownVariable> for ToolError {
    fn from(err: saga_db::file::UnknownVariable) -> Self {
        ToolError::File(err)
    }
}

impl From<saga_db::DbError> for ToolError {
    fn from(err: saga_db::DbError) -> Self {
        ToolError::Db(err)
    }
}

impl From<crate::display_name::NameDisplayError> for ToolError {
    fn from(err: crate::display_name::NameDisplayError) -> Self {
        ToolError::Name(err)
    }
}

impl From<crate::relationship::RelationshipError> for ToolError {
    fn from(err: crate::relationship::RelationshipError) -> Self {
        ToolError::Relationship(err)
    }
}

impl From<crate::display_place::PlaceDisplayError> for ToolError {
    fn from(err: crate::display_place::PlaceDisplayError) -> Self {
        ToolError::Place(err)
    }
}

impl From<crate::filters::Error> for ToolError {
    fn from(err: crate::filters::Error) -> Self {
        ToolError::Filter(err)
    }
}

impl From<crate::utils_db::DisplayError> for ToolError {
    fn from(err: crate::utils_db::DisplayError) -> Self {
        ToolError::Display(err)
    }
}

/// `_nd.display(person)`.
pub(crate) fn display(person: &saga_model::person::Person) -> Result<String, ToolError> {
    Ok(crate::display_name::displayer().display(person)?)
}
