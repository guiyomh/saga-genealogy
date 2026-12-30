//! The steps of the tools, which the main window runs one at a time on the open tree: what each asks for, its text, what it did.

use std::path::PathBuf;

use saga_calc::tool::normalizesources::{NormalizePlan, TRANSACTION};
use saga_calc::tool::removeunused::UnusedRow;
use saga_calc::tool::verify::VerifyOptions;
use saga_calc::tool::{normalizenames as names, normalizeplaces as places};
use saga_model::baseobj::Handle;
use saga_usecases::received::Whom;
use saga_usecases::tidy_transcriptions::Move;

use crate::i18n::{gramps, tr};
use crate::tools::compare::CompareSource;
use crate::tools::model::{ToolId, records};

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
    /// "Duplicate media": look for them.
    MediaSearch,
    /// Copy the tree, then put each list of media together in its first one.
    MediaMerge(Vec<Vec<Handle>>),
    /// These images look alike and are different.
    MediaDifferent(Vec<Handle>),
    /// "Correct the names": compute the preview.
    NamesPreview(names::Options),
    /// Write the changes, but those left out.
    NamesApply(names::Options, names::Excluded),
    /// "Import a trace": read this file and find its people.
    TraceRead(PathBuf),
    /// Say again who they are, after the user's answers or a change of the tree.
    TracePlan,
    /// Create the people and add the images ticked.
    TraceAdd,
    /// "Link the browser": read the next person sent, and compare them with the tree.
    ReceivedRead,
    /// Compare them again, with whom the user says they are.
    ReceivedPlan(Whom),
    /// The same, once the user said who this relative is.
    ReceivedRelative(Handle, Whom),
    /// Add what is ticked.
    ReceivedAdd,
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
    /// "Tidy the transcriptions": look for those kept with the images.
    TranscriptionsPreview,
    /// Copy the tree, then move these.
    TranscriptionsApply(Vec<Move>),
    /// "Tidy the files": list those that would get another name.
    FilesPreview,
    /// Copy the tree, then the files of these media under their names.
    FilesApply(Vec<Handle>),
    /// Put the former files in a folder of their own.
    FilesPutAside,
    /// "Normalise places": read the tree, then look the communes up on a thread of their own.
    PlacesPreview,
    /// Write this plan.
    PlacesApply(places::NormalizePlan),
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
            ToolRequest::MediaSearch
            | ToolRequest::MediaMerge(_)
            | ToolRequest::MediaDifferent(_) => ToolId::DuplicateMedia,
            ToolRequest::NamesPreview(_) | ToolRequest::NamesApply(..) => ToolId::NormalizeNames,
            ToolRequest::TraceRead(_) | ToolRequest::TracePlan | ToolRequest::TraceAdd => {
                ToolId::Trace
            }
            ToolRequest::ReceivedRead
            | ToolRequest::ReceivedPlan(_)
            | ToolRequest::ReceivedRelative(..)
            | ToolRequest::ReceivedAdd => ToolId::Browser,
            ToolRequest::CompareRead(_) | ToolRequest::CompareAgain | ToolRequest::CompareAdd => {
                ToolId::CompareTrees
            }
            ToolRequest::NormalizePreview | ToolRequest::NormalizeApply(_) => {
                ToolId::NormalizeSources
            }
            ToolRequest::TranscriptionsPreview | ToolRequest::TranscriptionsApply(_) => {
                ToolId::Transcriptions
            }
            ToolRequest::FilesPreview | ToolRequest::FilesApply(_) | ToolRequest::FilesPutAside => {
                ToolId::Files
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
            ToolRequest::RecordsMerge(_) => tr(records::RECORDS_TRANSACTION),
            ToolRequest::MediaSearch => tr("Reading the files of the media"),
            ToolRequest::MediaMerge(_) => tr("Merge duplicate media"),
            ToolRequest::MediaDifferent(_) => tr("Different images"),
            ToolRequest::NamesPreview(_) => tr("Reading the names of the tree"),
            ToolRequest::NamesApply(..) => tr(crate::tools::model::names::NAMES_TRANSACTION),
            ToolRequest::TraceRead(_) | ToolRequest::TracePlan => {
                tr("Looking for the people of the file in the tree")
            }
            ToolRequest::TraceAdd => tr("Adding to your tree"),
            ToolRequest::ReceivedRead
            | ToolRequest::ReceivedPlan(_)
            | ToolRequest::ReceivedRelative(..) => tr("Looking for this person in your tree"),
            ToolRequest::ReceivedAdd => tr("Adding to your tree"),
            ToolRequest::CompareRead(_) => tr("Reading the other tree"),
            ToolRequest::CompareAgain => tr("Comparing the two trees"),
            ToolRequest::CompareAdd => tr("Adding to your tree"),
            ToolRequest::NormalizePreview => tr("Looking for web links in the sources"),
            ToolRequest::NormalizeApply(_) => tr(TRANSACTION),
            ToolRequest::TranscriptionsPreview => tr("Looking for the transcriptions"),
            ToolRequest::TranscriptionsApply(_) => tr("Tidy the transcriptions"),
            ToolRequest::FilesPreview => tr("Reading the files of the media"),
            ToolRequest::FilesApply(_) => tr("Copying the files"),
            ToolRequest::FilesPutAside => tr("Moving the former files"),
            ToolRequest::PlacesPreview => tr("Reading the places of the tree"),
            ToolRequest::PlacesApply(_) => tr(places::TRANSACTION),
        }
    }
}

/// What a step did to the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepOutcome {
    /// Whether the next step may run.
    pub go_on: bool,
    /// The tree changed: the message for the status bar.
    pub changed: Option<String>,
}
