//! The sections of the main window.

use gpui::SharedString;

use crate::i18n::{gramps, tr};
use crate::records::list::model::ListModel;

/// The sections of the left rail, as the mockups' rail: the views of the tree, then Search, Import and export, and Tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Person,
    Family,
    Tree,
    Events,
    Places,
    Sources,
    Media,
    Notes,
    Search,
    Todo,
    Exchange,
    Reports,
    Tools,
}

impl Section {
    pub const ALL: [Section; 13] = [
        Section::Person,
        Section::Family,
        Section::Tree,
        Section::Events,
        Section::Places,
        Section::Sources,
        Section::Media,
        Section::Notes,
        Section::Search,
        Section::Todo,
        Section::Exchange,
        Section::Reports,
        Section::Tools,
    ];

    pub fn label(self) -> String {
        match self {
            Section::Person => gramps("People"),
            Section::Family => gramps("Families"),
            Section::Tree => tr("Tree"),
            Section::Events => gramps("Events"),
            Section::Places => gramps("Places"),
            Section::Sources => gramps("Sources"),
            Section::Media => gramps("Media"),
            Section::Notes => gramps("Notes"),
            Section::Search => tr("Search"),
            Section::Todo => tr("To do"),
            Section::Exchange => tr("Import and export"),
            Section::Reports => tr("Reports"),
            Section::Tools => tr("Tools"),
        }
    }

    /// The icon of the section in the folded rail (`crate::ui::assets`).
    pub fn icon(self) -> SharedString {
        crate::ui::assets::icon(match self {
            Section::Person => "person",
            Section::Family => "family",
            Section::Tree => "tree",
            Section::Events => "events",
            Section::Places => "places",
            Section::Sources => "sources",
            Section::Media => "media",
            Section::Notes => "notes",
            Section::Search => "search",
            Section::Todo => "todo",
            Section::Exchange => "exchange",
            Section::Reports => "reports",
            Section::Tools => "tools",
        })
    }

    /// The list sections (D12 to D16), drawn by `crate::records::list`.
    pub fn is_list(self) -> bool {
        matches!(
            self,
            Section::Events | Section::Places | Section::Sources | Section::Media | Section::Notes
        )
    }

    /// The model of a list section, `None` while its batch has not built it.
    pub(crate) fn list_model(self) -> Option<Box<dyn ListModel>> {
        match self {
            Section::Events => crate::records::event_list::model(),
            Section::Places => crate::places::place_list::model(),
            Section::Sources => crate::records::source_list::model(),
            Section::Media => crate::media::media_list::model(),
            Section::Notes => crate::records::note_list::model(),
            _ => None,
        }
    }

    /// Shown without an open tree: the import, which can create one.
    pub(crate) fn without_tree(self) -> bool {
        self == Section::Exchange
    }

    /// The first entry after the gap of the rail.
    pub(crate) fn after_gap(self) -> bool {
        self == Section::Search
    }
}
