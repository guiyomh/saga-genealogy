//! The pages of the Preferences window, which group Gramps' panels.

use super::Panel;
use crate::i18n::tr;

/// A page of the window: Saga's seven, each a few of Gramps' panels one under the other (`port/notes.md`, "Corrections after the audit of the screens").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Display,
    Entry,
    Tree,
    Reading,
    Sites,
    Advanced,
}

impl Page {
    pub const ALL: [Page; 7] = [
        Page::General,
        Page::Display,
        Page::Entry,
        Page::Tree,
        Page::Reading,
        Page::Sites,
        Page::Advanced,
    ];

    pub fn title(self) -> String {
        tr(match self {
            Page::General => "General",
            Page::Display => "Display",
            Page::Entry => "Entry",
            Page::Tree => "This tree",
            Page::Reading => "Reading records",
            Page::Sites => "Search sites",
            Page::Advanced => "Advanced",
        })
    }

    /// A short name, for the selectors.
    pub fn key(self) -> &'static str {
        match self {
            Page::General => "general",
            Page::Display => "display",
            Page::Entry => "entry",
            Page::Tree => "tree",
            Page::Reading => "reading",
            Page::Sites => "sites",
            Page::Advanced => "advanced",
        }
    }

    pub(super) fn icon(self) -> &'static str {
        match self {
            Page::General => "pref-general",
            Page::Display => "pref-data",
            Page::Entry => "pref-text",
            Page::Tree => "tree",
            Page::Reading => "pref-reading",
            Page::Sites => "search",
            Page::Advanced => "pref-limits",
        }
    }

    /// The panels of the page, from top to bottom.
    pub fn panels(self) -> &'static [Panel] {
        match self {
            Page::General => &[Panel::General, Panel::Backups],
            Page::Display => &[Panel::Data, Panel::Symbols, Panel::Colors],
            Page::Entry => &[Panel::Input],
            Page::Tree => &[
                Panel::FamilyTree,
                Panel::Records,
                Panel::Researcher,
                Panel::IdFormats,
            ],
            Page::Reading => &[Panel::Reading],
            Page::Sites => &[Panel::Sites],
            Page::Advanced => &[Panel::Limits, Panel::Text, Panel::Warnings, Panel::Import],
        }
    }
}
