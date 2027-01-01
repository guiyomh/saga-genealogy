//! The panels of the window, and the preferences each one lists.

use crate::i18n::tr;

/// The panels: Gramps', in its order, with its "Data" panel in two (what is shown, what is entered) and the backups apart from the tree; then Saga's. Each is a part of a [`Page`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Data,
    Input,
    General,
    FamilyTree,
    /// Saga: from which level a record is complete (`crate::preferences::view::records`).
    Records,
    Backups,
    Import,
    Limits,
    Colors,
    Symbols,
    IdFormats,
    Text,
    Warnings,
    Researcher,
    /// Saga: the model that reads the handwriting of records.
    Reading,
    /// Saga: the sites where a person is searched (`crate::search::web_search_sites`).
    Sites,
    /// Saga: the registers of the departments (`crate::search::web_search_archives`).
    Archives,
    /// Saga: how to connect an AI assistant to the tree (`crate::preferences::assistant`).
    Assistant,
}

impl Panel {
    pub const ALL: [Panel; 18] = [
        Panel::Data,
        Panel::Input,
        Panel::General,
        Panel::FamilyTree,
        Panel::Records,
        Panel::Backups,
        Panel::Import,
        Panel::Limits,
        Panel::Colors,
        Panel::Symbols,
        Panel::IdFormats,
        Panel::Text,
        Panel::Warnings,
        Panel::Researcher,
        Panel::Reading,
        Panel::Sites,
        Panel::Archives,
        Panel::Assistant,
    ];

    /// The panel's title, as each `add_*_panel` returns it.
    pub fn title(self) -> String {
        tr(match self {
            Panel::Data => "Data",
            Panel::Input => "Input Options",
            Panel::General => "General",
            Panel::FamilyTree => "Family Tree",
            Panel::Records => "Records to find",
            Panel::Backups => "Backup Management",
            Panel::Import => "Import",
            Panel::Limits => "Limits",
            Panel::Colors => "Colors",
            Panel::Symbols => "Genealogical Symbols",
            Panel::IdFormats => "ID Formats",
            Panel::Text => "Text",
            Panel::Warnings => "Warnings",
            Panel::Researcher => "Researcher",
            Panel::Reading => "Reading records",
            Panel::Sites => "Search sites",
            Panel::Archives => "Departmental archives",
            Panel::Assistant => "AI assistant",
        })
    }

    /// A short name, for the selectors.
    pub fn key(self) -> &'static str {
        match self {
            Panel::Data => "data",
            Panel::Input => "input",
            Panel::General => "general",
            Panel::FamilyTree => "tree",
            Panel::Records => "records",
            Panel::Backups => "backups",
            Panel::Import => "import",
            Panel::Limits => "limits",
            Panel::Colors => "colors",
            Panel::Symbols => "symbols",
            Panel::IdFormats => "ids",
            Panel::Text => "text",
            Panel::Warnings => "warnings",
            Panel::Researcher => "researcher",
            Panel::Reading => "reading",
            Panel::Sites => "sites",
            Panel::Archives => "archives",
            Panel::Assistant => "assistant",
        }
    }

    /// The page the panel is a part of.
    pub fn page(self) -> Page {
        Page::ALL
            .into_iter()
            .find(|page| page.panels().contains(&self))
            .unwrap_or(Page::General)
    }

    /// Whether Saga reads this panel's settings.
    pub fn ready(self) -> bool {
        true
    }
}

/// `add_limits_panel`: the label and key of each limit.
pub const LIMITS: [(&str, &str); 8] = [
    (
        "Date 'about' year range: (date ± #)",
        "behavior.date-about-range",
    ),
    (
        "Date 'after' year range:  (date + #)",
        "behavior.date-after-range",
    ),
    (
        "Date 'before' year range: (date - #)",
        "behavior.date-before-range",
    ),
    ("Maximum age probably alive", "behavior.max-age-prob-alive"),
    (
        "Maximum sibling age difference",
        "behavior.max-sib-age-diff",
    ),
    (
        "Minimum years between generations",
        "behavior.min-generation-years",
    ),
    (
        "Average years between generations",
        "behavior.avg-generation-gap",
    ),
    (
        "Max generations for relationships",
        "behavior.generation-depth",
    ),
];

/// `add_idformats_panel`: the label and key of each ID format.
pub const ID_FORMATS: [(&str, &str); 9] = [
    ("Person", "preferences.iprefix"),
    ("Family", "preferences.fprefix"),
    ("Place", "preferences.pprefix"),
    ("Source", "preferences.sprefix"),
    ("Citation", "preferences.cprefix"),
    ("Media Object", "preferences.oprefix"),
    ("Event", "preferences.eprefix"),
    ("Repository", "preferences.rprefix"),
    ("Note", "preferences.nprefix"),
];

/// `add_researcher_panel`: the label and key of each field.
pub const RESEARCHER: [(&str, &str); 9] = [
    ("Name", "researcher.researcher-name"),
    ("Address", "researcher.researcher-addr"),
    ("Locality", "researcher.researcher-locality"),
    ("City", "researcher.researcher-city"),
    ("State/County", "researcher.researcher-state"),
    ("Country", "researcher.researcher-country"),
    ("ZIP/Postal Code", "researcher.researcher-postal"),
    ("Phone", "researcher.researcher-phone"),
    ("Email", "researcher.researcher-email"),
];

/// `add_text_panel`: the label and key of each replacement text something reads. Gramps 6.0.8 also shows "Missing given name", "Missing record" and "Private record", which nothing in it reads (`port/notes.md`, M7).
pub const TEXTS: [(&str, &str); 3] = [
    ("Missing surname", "preferences.no-surname-text"),
    ("Private surname", "preferences.private-surname-text"),
    ("Private given name", "preferences.private-given-text"),
];

/// `add_warnings_panel`: the label and key of each checkbox that has an effect. Gramps 6.0.8 also shows the one about a missing researcher, which nothing in it reads, and the one about plugins, which Saga has not (`port/notes.md`, M7).
pub const WARNINGS: [(&str, &str); 3] = [
    (
        "Suppress warning when adding parents to a child",
        "preferences.family-warn",
    ),
    (
        "Suppress warning when canceling with changed data",
        "interface.dont-ask",
    ),
    (
        "Suppress tooltip warnings about data being saved immediately",
        "behavior.immediate-warn",
    ),
];

/// `add_date_panel`'s `age_precision`, from precision 1.
pub(crate) const AGE_PRECISIONS: [&str; 3] = ["Years", "Years, Months", "Years, Months, Days"];

/// Where the anniversary of a 29 February shows in the other years, by `preferences.february-29`.
pub(crate) const LEAP_DAYS: [&str; 3] = [
    "On the previous day",
    "On the next day",
    "Only on leap years",
];

/// The choices of `interface.statusbar`, 0 and 2.
pub(crate) const STATUS_BARS: [&str; 2] =
    ["Active person's name and ID", "Relationship to home person"];

/// The choices of `database.autobackup`.
pub(crate) const AUTOBACKUPS: [&str; 6] = [
    "Never",
    "Every 15 minutes",
    "Every 30 minutes",
    "Every hour",
    "Every 12 hours",
    "Every day",
];

/// `add_color_panel`: the groups of colours, by `color_type`.
pub const COLOR_GROUPS: [(&str, &str); 6] = [
    ("Male", "Colors for Male persons"),
    ("Female", "Colors for Female persons"),
    ("Other", "Colors for people who are neither male nor female"),
    ("Unknown", "Colors for Unknown persons"),
    ("Family", "Colors for Family nodes"),
    ("Misc", "Other colors"),
];

/// `add_color_panel`'s `color_list`: label, key (after `colors.`) and group, in Gramps' order.
pub const COLORS: [(&str, &str, &str); 25] = [
    ("Background for Alive", "colors.male-alive", "Male"),
    ("Background for Dead", "colors.male-dead", "Male"),
    ("Border for Alive", "colors.border-male-alive", "Male"),
    ("Border for Dead", "colors.border-male-dead", "Male"),
    ("Background for Alive", "colors.female-alive", "Female"),
    ("Background for Dead", "colors.female-dead", "Female"),
    ("Border for Alive", "colors.border-female-alive", "Female"),
    ("Border for Dead", "colors.border-female-dead", "Female"),
    ("Background for Alive", "colors.other-alive", "Other"),
    ("Background for Dead", "colors.other-dead", "Other"),
    ("Border for Alive", "colors.border-other-alive", "Other"),
    ("Border for Dead", "colors.border-other-dead", "Other"),
    ("Background for Alive", "colors.unknown-alive", "Unknown"),
    ("Background for Dead", "colors.unknown-dead", "Unknown"),
    ("Border for Alive", "colors.border-unknown-alive", "Unknown"),
    ("Border for Dead", "colors.border-unknown-dead", "Unknown"),
    ("Default background", "colors.family", "Family"),
    ("Background for Married", "colors.family-married", "Family"),
    (
        "Background for Unmarried",
        "colors.family-unmarried",
        "Family",
    ),
    (
        "Background for Civil union",
        "colors.family-civil-union",
        "Family",
    ),
    ("Background for Unknown", "colors.family-unknown", "Family"),
    (
        "Background for Divorced",
        "colors.family-divorced",
        "Family",
    ),
    ("Default border", "colors.border-family", "Family"),
    (
        "Border for Divorced",
        "colors.border-family-divorced",
        "Family",
    ),
    ("Background for Home Person", "colors.home-person", "Misc"),
];

/// `show_default_symbols`' `symbol_list` and `reset_substitution_symbol`'s values: label, key and default.
pub const SYMBOLS: [(&str, &str, &str); 10] = [
    ("Birth", "utf8.birth-symbol", "*"),
    ("Baptism", "utf8.baptism-symbol", "~"),
    ("Engaged", "utf8.engaged-symbol", "o"),
    ("Marriage", "utf8.marriage-symbol", "oo"),
    ("Partner", "utf8.partner-symbol", "o-o"),
    ("Divorce", "utf8.divorce-symbol", "o|o"),
    ("Death", "utf8.dead-symbol", "+"),
    ("Killed", "utf8.killed-symbol", "x"),
    ("Buried", "utf8.buried-symbol", "[]"),
    ("Cremated/Funeral urn", "utf8.cremated-symbol", "⚱"),
];

/// `_surname_styles`, by `behavior.surname-guessing` value.
pub const SURNAME_STYLES: [&str; 4] = [
    "Father's surname",
    "None",
    "Combination of mother's and father's surname",
    "Icelandic style",
];

/// The first of the formats `__new_name` picks from (Gramps picks one at random): "Surname, Given Suffix (Common)".
pub const NEW_NAME_FORMAT: &str = "Surname, Given Suffix (Common)";

/// A page of the window: Saga's nine, each a few of Gramps' panels one under the other (`port/notes.md`, "Corrections after the audit of the screens").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Display,
    Entry,
    Tree,
    Reading,
    Sites,
    Archives,
    Assistant,
    Advanced,
}

impl Page {
    pub const ALL: [Page; 9] = [
        Page::General,
        Page::Display,
        Page::Entry,
        Page::Tree,
        Page::Reading,
        Page::Sites,
        Page::Archives,
        Page::Assistant,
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
            Page::Archives => "Departmental archives",
            Page::Assistant => "AI assistant",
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
            Page::Archives => "archives",
            Page::Assistant => "assistant",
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
            Page::Archives => "places",
            Page::Assistant => "pref-assistant",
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
            Page::Archives => &[Panel::Archives],
            Page::Assistant => &[Panel::Assistant],
            Page::Advanced => &[Panel::Limits, Panel::Text, Panel::Warnings, Panel::Import],
        }
    }
}
