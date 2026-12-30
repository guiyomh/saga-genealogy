//! The model of the Tools section (D23 to D27), without GPUI: the tools Saga ports and their categories, the repair and the backup made before it, the marks of "Verify the Data" and "Remove Unused Objects", and the file where the marks of "Verify the Data" are kept.
//!
//! What each tool computes or repairs is `saga_calc::tool`'s; this module ports what Gramps' windows add around it:
//! - the list of the tools, Saga's own since M9 (Gramps has the Tools dialog of gramps/gui/plug/_dialogs.py and the registrations of gramps/plugins/tool/tools.gpr.py);
//! - `ViewManager.__backup` of gramps/gui/viewmanager.py, the backup, which Saga writes as a copy of the tree ([`backup::backup`]);
//! - `VerifyResults` of gramps/plugins/tool/verify.py: the warnings grouped by message, the marks, Mark all, Unmark all, Invert, Hide marked, and `load_ignored` and `save_ignored` ([`verify::VerifyModel`], [`verify::load_ignored`], [`verify::save_ignored`]);
//! - the marks of `RemoveUnused` of gramps/plugins/tool/removeunused.py ([`unused::UnusedModel`]);
//! - the groups of "Find duplicate records", a Saga addition ([`records::RecordsModel`] over `saga_calc::tool::duplicaterecords`);
//! - the groups of "Duplicate media", a Saga addition ([`duplicate_media::DuplicateMediaModel`] over `saga_usecases::duplicate_media`);
//! - the people and the images of "Add the images from Geneanet", a Saga addition ([`geneanet::GeneanetModel`] over `saga_calc::tool::geneanet`);
//! - the preview of "Normalise sources from web links", a Saga addition ([`sources::NormalizeModel`] over `saga_calc::tool::normalizesources`);
//! - the preview of "Correct the names", a Saga addition ([`names::NamesModel`] over `saga_calc::tool::normalizenames`);
//! - the preview of "Normalise places", a Saga addition ([`places::PlacesModel`] over `saga_calc::tool::normalizeplaces`).
//!
//! Deviations are recorded in `port/notes.md`, M7, batch 12, and M9.

pub mod backup;
pub mod duplicate_media;
pub mod geneanet;
pub mod names;
pub mod places;
pub mod records;
pub mod sources;
pub mod transcriptions;
pub mod unused;
pub mod verify;

use std::cell::RefCell;
use std::path::PathBuf;

use saga_calc::tool::ToolError;
use saga_calc::tool::check::Checked;
use saga_db::DbGeneric;
use saga_db::file::FileEnv;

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

/// The tools of the Tools section, over `saga_calc::tool`. Two of them do the work of several tools of Gramps; "Merge Citations" is not offered, and the Relationship Calculator is on the person sheet (`crate::person::relationship_view`): decision of the user (`port/notes.md`, M9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolId {
    /// Gramps' "Find Possible Duplicate People".
    FindDuplicates,
    /// "Duplicate records", a Saga addition.
    DuplicateRecords,
    /// "Duplicate media", a Saga addition.
    DuplicateMedia,
    /// "Correct the names", a Saga addition.
    NormalizeNames,
    /// "Tidy the sources", a Saga addition.
    NormalizeSources,
    /// "Tidy the transcriptions", a Saga addition.
    Transcriptions,
    /// "Tidy the files", a Saga addition.
    Files,
    /// "Tidy the places", a Saga addition.
    NormalizePlaces,
    /// "Preload the history of the places", a Saga addition.
    History,
    /// "Add the images from Geneanet", a Saga addition.
    Geneanet,
    /// "Link the browser", a Saga addition.
    Browser,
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
pub const TOOLS: [ToolInfo; 15] = [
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
        id: ToolId::DuplicateMedia,
        name: "Duplicate media",
        description: "Finds the images that are several times in the tree, and keeps one of each, linked to all that the others showed.",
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
        description: "Turns the web links of the sources and of their citations into repositories, one source per register and citations whose note opens the record in one click.",
        category: Category::Tidy,
    },
    ToolInfo {
        id: ToolId::Transcriptions,
        name: "Tidy the transcriptions",
        description: "Puts the transcriptions kept with the images with the records they are of, so that each record of a view has its own.",
        category: Category::Tidy,
    },
    ToolInfo {
        id: ToolId::Files,
        name: "Tidy the files",
        description: "Copies the files of your media into one folder for each surname, under names that say the person, the year, the kind of record and the ID of the media.",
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
        description: "Adds the photos and the records of the people you looked at on Geneanet to those of your tree, from the file that Saga's browser extension saves.",
        category: Category::Tidy,
    },
    ToolInfo {
        id: ToolId::Browser,
        name: "Link the browser",
        description: "Receives the person you are looking at in an online tree, sent by Saga's browser extension, and proposes to enrich their record or to create it.",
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

    /// The tool's icon (`crate::ui::assets::icon`), drawn for Saga.
    pub fn icon(self) -> &'static str {
        match self {
            ToolId::FindDuplicates => "tool-duplicates",
            ToolId::DuplicateRecords => "tool-merge",
            ToolId::NormalizeNames => "tool-names",
            ToolId::NormalizeSources => "tool-links",
            ToolId::Transcriptions => "notes",
            ToolId::Files | ToolId::Geneanet | ToolId::DuplicateMedia => "media",
            ToolId::Browser => "screen",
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
                .replace("%s", &variable.0)
        }
        _ => error.to_string(),
    }
}

/// `Check.__init__` in the window, once the user agreed to the corrections: the passes in one batch transaction; an error rolls it back. `None` when the tree is read-only. The dialog Gramps shows for each missing media file is not asked: the references are kept and listed, as from the command line.
pub fn repair(db: &mut DbGeneric, env: FileEnv) -> Result<Option<Checked>, ToolError> {
    saga_usecases::tools::repair(db, env)
}

// ---- Verify the data ---------------------------------------------------

thread_local! {
    /// The directory of the marks files in this thread, for tests: `None` is Saga's user data directory.
    static MARKS_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}
