//! The Preferences window (D9): after gramps/gui/configure.py, `GrampsPreferences`, as a dialog over the main window.
//!
//! Gramps' eleven panels are listed in its order (`ConfigureDialog.__init__`: Data, General, Family Tree, Import, Limits, Colors, Symbols, ID Formats, Text, Warnings, Researcher). Saga draws the settings it reads: on Data, the name, date, place and coordinates formats, the age precision, the calendars, the leap day anniversaries, the status bar, "Consider single pa/matronymic as surname", the surname guessing and the default family relationship (`add_data_panel`); on General, "Remember last Family Tree" (`add_general_panel`) and the interface language (a Saga addition: Gramps takes it from the environment); on Family Tree, the home person, the base media path (`add_famtree_panel`), where the tree is stored and the backups; the tagging of imports (`add_import_panel`), the calculation limits (`add_limits_panel`), the colours of the graphical views (`add_color_panel`), the genealogical symbols (`add_symbols_panel`), the ID formats (`add_idformats_panel`, which apply to the open tree at once, as `update_gendb` does), the replacement texts (`add_text_panel`), the warnings (`add_warnings_panel`) and the researcher (`add_researcher_panel`). Two more panels, Saga additions, install the model that reads records (`crate::reading_model`) and hold the search sites (`crate::web_search_sites`). Deviations: `port/notes.md`, M7. Every change is written at once, as Gramps' `config.set` callbacks do.

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, Role, Window, div, prelude::*, px, rgb,
    svg,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_calc::config::config;
use saga_model::baseobj::Handle;
use saga_model::sagatype::SagaType;

use crate::editor::{chip, matches, text_input, value};
use crate::i18n::tr;
use crate::{fonts, theme};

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

    fn icon(self) -> &'static str {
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
            Page::Tree => &[Panel::FamilyTree, Panel::Researcher, Panel::IdFormats],
            Page::Reading => &[Panel::Reading],
            Page::Sites => &[Panel::Sites],
            Page::Advanced => &[Panel::Limits, Panel::Text, Panel::Warnings, Panel::Import],
        }
    }
}

/// The panels: Gramps', in its order, with its "Data" panel in two (what is shown, what is entered) and the backups apart from the tree; then Saga's. Each is a part of a [`Page`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Data,
    Input,
    General,
    FamilyTree,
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
    /// Saga: the sites where a person is searched (`crate::web_search_sites`).
    Sites,
}

impl Panel {
    pub const ALL: [Panel; 15] = [
        Panel::Data,
        Panel::Input,
        Panel::General,
        Panel::FamilyTree,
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
    ];

    /// The panel's title, as each `add_*_panel` returns it.
    pub fn title(self) -> String {
        tr(match self {
            Panel::Data => "Data",
            Panel::Input => "Input Options",
            Panel::General => "General",
            Panel::FamilyTree => "Family Tree",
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
        })
    }

    /// A short name, for the selectors.
    pub fn key(self) -> &'static str {
        match self {
            Panel::Data => "data",
            Panel::Input => "input",
            Panel::General => "general",
            Panel::FamilyTree => "tree",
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
const AGE_PRECISIONS: [&str; 3] = ["Years", "Years, Months", "Years, Months, Days"];

/// Where the anniversary of a 29 February shows in the other years, by `preferences.february-29`.
const LEAP_DAYS: [&str; 3] = [
    "On the previous day",
    "On the next day",
    "Only on leap years",
];

/// The choices of `interface.statusbar`, 0 and 2.
const STATUS_BARS: [&str; 2] = ["Active person's name and ID", "Relationship to home person"];

/// The choices of `database.autobackup`.
const AUTOBACKUPS: [&str; 6] = [
    "Never",
    "Every 15 minutes",
    "Every 30 minutes",
    "Every hour",
    "Every 12 hours",
    "Every day",
];

const BACKUP_PATH: &str = "database.backup-path";

/// The folder chosen for the backups, `None` while the setting is Gramps' default: Saga then keeps them next to the tree.
pub fn backup_path() -> Option<std::path::PathBuf> {
    let path = get_text(BACKUP_PATH);
    let default = config()
        .get_default(BACKUP_PATH)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned));
    (!path.is_empty() && Some(&path) != default.as_ref()).then(|| path.into())
}

/// `set_backup_timer`: the time between two automatic backups, `None` for never.
pub fn autobackup_interval() -> Option<std::time::Duration> {
    let minutes = match get_int("database.autobackup") {
        1 => 15,
        2 => 30,
        3 => 60,
        4 => 720,
        5 => 1440,
        _ => return None,
    };
    Some(std::time::Duration::from_secs(minutes * 60))
}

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

/// The colour of `key` in the current scheme (`config.get(key)[scheme]`), or its default when `default`.
pub fn scheme_color(key: &str, default: bool) -> String {
    let cm = config();
    let scheme = cm
        .get("colors.scheme")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let value = if default {
        cm.get_default(key)
    } else {
        cm.get(key)
    };
    value
        .ok()
        .and_then(|v| {
            v.as_list()?
                .get(usize::try_from(scheme).ok()?)?
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

/// The colour of `key` in the current scheme set to `hex`, the other scheme's kept.
pub fn set_scheme_color(key: &str, hex: &str) {
    use saga_calc::pyvalue::PyValue;
    let (scheme, mut list) = {
        let cm = config();
        let scheme = cm
            .get("colors.scheme")
            .ok()
            .and_then(|v| v.as_int())
            .unwrap_or(0)
            .max(0) as usize;
        let list = cm
            .get(key)
            .ok()
            .and_then(|v| v.as_list().map(<[PyValue]>::to_vec))
            .unwrap_or_default();
        (scheme, list)
    };
    if let Some(slot) = list.get_mut(scheme) {
        *slot = PyValue::Str(hex.to_owned());
        set(key, PyValue::List(list));
    }
}

/// `#rrggbb` (as `Gdk.RGBA.parse` takes it), as a number.
pub fn parse_hex(text: &str) -> Option<u32> {
    let hex = text.trim().strip_prefix('#')?;
    (hex.len() == 6)
        .then(|| u32::from_str_radix(hex, 16).ok())
        .flatten()
}

/// `_surname_styles`, by `behavior.surname-guessing` value.
pub const SURNAME_STYLES: [&str; 4] = [
    "Father's surname",
    "None",
    "Combination of mother's and father's surname",
    "Icelandic style",
];

static FILE: AtomicBool = AtomicBool::new(false);

/// Read and write the preference files: the application turns it on; tests leave it off, and then nothing is written.
pub fn use_file() {
    FILE.store(true, Ordering::Relaxed);
}

/// Saga's own preferences (the interface language), kept apart from Gramps' in `Saga_preferences.ini`.
fn saga_manager() -> saga_calc::configmanager::SharedManager {
    use saga_calc::configmanager::ManagerOverride;
    const IDENT: &str = "Saga_preferences";
    let cm = config();
    if let Ok(manager) = cm.get_manager(IDENT) {
        return manager;
    }
    let manager = cm.register_manager(IDENT, ManagerOverride::Path(String::new()), true, true);
    drop(cm);
    {
        let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
        let _ = m.register("preferences.language", "");
        let _ = m.register("interface.sheet-with-history", false);
        let _ = m.register("preferences.date-format-chosen", false);
        let _ = m.register("preferences.paper-chosen", false);
        if FILE.load(Ordering::Relaxed) {
            let _ = m.init();
        }
    }
    manager
}

/// The interface language chosen in the preferences, or `None` to follow the system.
pub fn chosen_language() -> Option<String> {
    if !FILE.load(Ordering::Relaxed) {
        return None;
    }
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    m.get("preferences.language")
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|code| !code.is_empty())
}

/// Whether a paper was chosen for a report or a book: until then Saga starts with A4, where Gramps starts with Letter (`preferences.paper-preference`).
pub fn paper_chosen() -> bool {
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    m.get("preferences.paper-chosen")
        .map(|v| v.truth())
        .unwrap_or(false)
}

/// Whether a paper was chosen: once one is, Letter is kept when it is the last paper of a report.
pub fn set_paper_chosen(chosen: bool) {
    let manager = saga_manager();
    let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
    let _ = m.set("preferences.paper-chosen", chosen);
    if FILE.load(Ordering::Relaxed) {
        let _ = m.save(None, None);
    }
}

/// The date format Saga writes dates in: the one chosen in the preferences; until one is chosen, the day, the month in letters and the year ("21 juin 1855"), where Gramps starts with the ISO form (`port/notes.md`, M9). `None` when the language has no such format: Gramps' default stays.
pub fn date_format() -> Option<usize> {
    let stored = usize::try_from(get_int("preferences.date-format")).ok();
    let chosen = {
        let manager = saga_manager();
        let m = manager.lock().unwrap_or_else(|e| e.into_inner());
        m.get("preferences.date-format-chosen")
            .map(|v| v.truth())
            .unwrap_or(false)
    };
    if chosen || stored != Some(0) {
        return stored;
    }
    let formats = saga_date::datehandler::get_date_formats(&saga_i18n::English);
    formats
        .iter()
        .position(|name| name == "Day Month Year" || name == "Jour Mois Année")
        .or(stored)
}

/// Whether the life on a person's sheet shows the history of their places (`crate::history`).
pub fn sheet_with_history() -> bool {
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    m.get("interface.sheet-with-history")
        .map(|v| v.truth())
        .unwrap_or(false)
}

pub fn set_sheet_with_history(shown: bool) {
    let manager = saga_manager();
    let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
    let _ = m.set("interface.sheet-with-history", shown);
    if FILE.load(Ordering::Relaxed) {
        let _ = m.save(None, None);
    }
}

fn set_language(code: Option<&str>) {
    let manager = saga_manager();
    let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
    let _ = m.set("preferences.language", code.unwrap_or_default());
    if FILE.load(Ordering::Relaxed) {
        let _ = m.save(None, None);
    }
}

/// `config.set(key, value)`, then the file written.
pub fn set(key: &str, value: impl Into<saga_calc::pyvalue::PyValue>) {
    let mut cm = config();
    let _ = cm.set(key, value);
    if FILE.load(Ordering::Relaxed) {
        let _ = cm.save(None, None);
    }
}

pub fn get_int(key: &str) -> i64 {
    config()
        .get(key)
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or_default()
}

pub fn get_bool(key: &str) -> bool {
    config().get(key).map(|v| v.truth()).unwrap_or(false)
}

pub fn get_text(key: &str) -> String {
    config()
        .get(key)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The open tree, as the Family Tree panel shows it.
#[derive(Debug, Clone, Default)]
pub struct TreeInfo {
    pub title: String,
    pub path: String,
    /// The file's size, in bytes.
    pub size: u64,
    pub home: Option<(Handle, String)>,
    pub mediapath: Option<String>,
    /// The tree's people, to change the home person.
    pub people: Vec<(Handle, String)>,
    pub readonly: bool,
    /// The home person's primary name: the example of the name format editor.
    pub example: Option<saga_model::name::Name>,
}

/// What the window asks of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreferencesEvent {
    Close,
    /// A setting that changes what the views show: they are drawn again.
    Changed,
    /// The ID formats changed: the open tree takes them (`update_gendb`).
    Prefixes,
    SetHome(Handle),
    /// The base media path, or `None` to clear it.
    MediaPath(Option<String>),
    /// "Choose…" of the base media path.
    ChooseMediaPath,
    /// "Choose…" of the backup folder.
    ChooseBackupPath,
    /// The custom name formats changed: the open tree keeps them (`db.name_formats`).
    NameFormats(Vec<saga_calc::display_name::NameFormat>),
}

/// A custom name format in the editor: its number and the field of its name, the format in the interface language.
pub struct NameRow {
    pub num: i64,
    pub text: Entity<InputState>,
    /// Why the text is not taken: a format that exists already, or one that cannot be read.
    pub error: Option<String>,
}

/// The place format editor (`EditPlaceFormat`): the format chosen and its fields.
pub struct PlaceEditor {
    pub index: usize,
    pub name: Entity<InputState>,
    pub levels: Entity<InputState>,
    pub language: Entity<InputState>,
    /// The levels cannot be read (`_validate`).
    pub error: bool,
}

/// The Preferences window.
pub struct Preferences {
    /// The panel asked for: its page is shown, scrolled to it.
    pub panel: Panel,
    scroll: gpui::ScrollHandle,
    pub tree: Option<TreeInfo>,
    /// The search of the home person, open after "Change…".
    pub home_query: Option<Entity<InputState>>,
    pub language_query: Entity<InputState>,
    language_scroll: gpui::ScrollHandle,
    /// The next drawing scrolls the list of languages to the one chosen.
    reveal_language: bool,
    mediapath: Entity<InputState>,
    fields: Vec<(&'static str, Entity<InputState>)>,
    /// The name format editor, open after "Edit…" (`DisplayNameEditor`).
    pub name_editor: Option<Vec<NameRow>>,
    /// The place format editor, open after "Edit…".
    pub place_editor: Option<PlaceEditor>,
    /// The colour fields, by key, in the order of `COLORS`.
    pub colors: Vec<(&'static str, Entity<InputState>)>,
    /// The model that reads records, shared by the application.
    reading: Entity<crate::reading_model::Installation>,
    /// The sites where a person is searched.
    pub sites: Entity<crate::web_search_sites::SearchSites>,
}

impl EventEmitter<PreferencesEvent> for Preferences {}

impl Preferences {
    /// The window on `tree`; `sites` is where the search sites are kept.
    pub fn new(
        tree: Option<TreeInfo>,
        sites: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut fields = Vec::new();
        for (_, key) in LIMITS {
            let state = text_input(window, cx, &get_int(key).to_string(), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event
                    && let Ok(number) = value(&state, cx).trim().parse::<i64>()
                {
                    set(key, number);
                    cx.emit(PreferencesEvent::Changed);
                }
            })
            .detach();
            fields.push((key, state));
        }
        for (_, key) in ID_FORMATS {
            let state = text_input(window, cx, &get_text(key), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    set(key, value(&state, cx).trim().to_owned());
                    cx.emit(PreferencesEvent::Prefixes);
                }
            })
            .detach();
            fields.push((key, state));
        }
        for (_, key) in RESEARCHER {
            let state = text_input(window, cx, &get_text(key), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    set(key, value(&state, cx));
                }
            })
            .detach();
            fields.push((key, state));
        }
        for (_, key) in TEXTS {
            let state = text_input(window, cx, &get_text(key), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    set(key, value(&state, cx));
                    cx.emit(PreferencesEvent::Changed);
                }
            })
            .detach();
            fields.push((key, state));
        }
        for (_, key, _) in SYMBOLS {
            let state = text_input(window, cx, &get_text(key), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    set(key, value(&state, cx));
                    cx.emit(PreferencesEvent::Changed);
                }
            })
            .detach();
            fields.push((key, state));
        }
        // `add_import_panel`: an empty tag format takes the default, and the tagging is turned off.
        const TAG: &str = "preferences.tag-on-import-format";
        if get_text(TAG).is_empty() {
            let default = config()
                .get_default(TAG)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            set("preferences.tag-on-import", false);
            set(TAG, default);
        }
        let state = text_input(window, cx, &get_text(TAG), String::new());
        cx.subscribe(&state, |_, state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                set(TAG, value(&state, cx));
            }
        })
        .detach();
        fields.push((TAG, state));
        // `set_backup_path`; an empty field is the default.
        let state = text_input(
            window,
            cx,
            &backup_path()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            tr("Next to the tree"),
        );
        cx.subscribe(&state, |_, state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                let path = value(&state, cx).trim().to_owned();
                if path.is_empty() {
                    if let Ok(default) = config().get_default(BACKUP_PATH) {
                        set(BACKUP_PATH, default);
                    }
                } else {
                    set(BACKUP_PATH, path);
                }
            }
        })
        .detach();
        fields.push((BACKUP_PATH, state));
        let mut colors = Vec::new();
        for (_, key, _) in COLORS {
            let state = text_input(window, cx, &scheme_color(key, false), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    let text = value(&state, cx);
                    if parse_hex(&text).is_some() && text.trim() != scheme_color(key, false) {
                        set_scheme_color(key, text.trim());
                        cx.emit(PreferencesEvent::Changed);
                    }
                    cx.notify();
                }
            })
            .detach();
            colors.push((key, state));
        }
        let mediapath = text_input(
            window,
            cx,
            tree.as_ref()
                .and_then(|t| t.mediapath.as_deref())
                .unwrap_or_default(),
            String::new(),
        );
        let language_query = text_input(window, cx, "", tr("Search a language"));
        cx.subscribe(&language_query, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.language_scroll.set_offset(gpui::Point::default());
                this.reveal_language = true;
                cx.notify();
            }
        })
        .detach();
        let reading = crate::reading_model::Installation::shared(cx);
        cx.observe(&reading, |_, _, cx| cx.notify()).detach();
        Preferences {
            panel: Panel::General,
            scroll: gpui::ScrollHandle::new(),
            tree,
            home_query: None,
            language_query,
            language_scroll: gpui::ScrollHandle::new(),
            reveal_language: true,
            mediapath,
            fields,
            name_editor: None,
            place_editor: None,
            colors,
            reading,
            sites: cx.new(|_| crate::web_search_sites::SearchSites::new(sites)),
        }
    }

    /// Show the page of a panel, scrolled to the panel.
    pub fn set_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        if panel.page() != self.panel.page() {
            self.scroll.set_offset(gpui::Point::default());
        }
        self.panel = panel;
        let at = panel
            .page()
            .panels()
            .iter()
            .position(|p| *p == panel)
            .unwrap_or_default();
        self.scroll.scroll_to_top_of_item(at);
        cx.notify();
    }

    /// The page shown.
    pub fn page(&self) -> Page {
        self.panel.page()
    }

    /// Show a page from its top.
    pub fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.set_panel(page.panels()[0], cx);
    }

    /// The open tree changed (home person, media path, closed…).
    pub fn set_tree(
        &mut self,
        tree: Option<TreeInfo>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = tree
            .as_ref()
            .and_then(|t| t.mediapath.clone())
            .unwrap_or_default();
        if value(&self.mediapath, cx) != path {
            self.mediapath
                .update(cx, |state, cx| state.set_value(path, window, cx));
        }
        self.tree = tree;
        cx.notify();
    }

    /// The field of a setting, by key.
    pub fn field(&self, key: &str) -> Option<&Entity<InputState>> {
        self.fields.iter().find(|(k, _)| *k == key).map(|(_, s)| s)
    }

    /// The name format chosen, by number (`set_default_format`).
    pub fn set_name_format(&mut self, num: i64, cx: &mut Context<Self>) {
        set("preferences.name-format", num);
        saga_calc::display_name::displayer().set_default_format(num);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// The date format chosen (`preferences.date-format`, then `_dateutils.set_format`).
    pub fn set_date_format(&mut self, index: usize, cx: &mut Context<Self>) {
        set("preferences.date-format", index as i64);
        {
            let manager = saga_manager();
            let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
            let _ = m.set("preferences.date-format-chosen", true);
            if FILE.load(Ordering::Relaxed) {
                let _ = m.save(None, None);
            }
        }
        saga_date::datehandler::set_format(index);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// The place format chosen (`cb_place_fmt_changed`).
    pub fn set_place_format(&mut self, index: usize, cx: &mut Context<Self>) {
        set("preferences.place-format", index as i64);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// "Consider single pa/matronymic as surname" (`cb_pa_sur_changed`).
    pub fn set_pat_as_surname(&mut self, on: bool, cx: &mut Context<Self>) {
        set("preferences.patronimic-surname", on);
        saga_calc::display_name::displayer().set_pat_as_surn(on);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    pub fn set_surname_guessing(&mut self, index: usize, cx: &mut Context<Self>) {
        set("behavior.surname-guessing", index as i64);
        cx.notify();
    }

    pub fn set_family_relation(&mut self, code: i32, cx: &mut Context<Self>) {
        set("preferences.family-relation-type", i64::from(code));
        saga_model::config::update(|c| c.family_relation_type = code);
        cx.notify();
    }

    /// A setting kept as a number, and the views drawn again.
    pub fn set_number(&mut self, key: &str, number: i64, cx: &mut Context<Self>) {
        set(key, number);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// The backup folder chosen.
    pub fn set_backup_path(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        set(BACKUP_PATH, path.to_owned());
        if let Some(state) = self.field(BACKUP_PATH).cloned() {
            state.update(cx, |state, cx| state.set_value(path.to_owned(), window, cx));
        }
        cx.notify();
    }

    pub fn set_autoload(&mut self, on: bool, cx: &mut Context<Self>) {
        set("behavior.autoload", on);
        cx.notify();
    }

    /// The interface language, or `None` to follow the system: used at the next start.
    pub fn set_language(&mut self, code: Option<&str>, cx: &mut Context<Self>) {
        set_language(code);
        self.reveal_language = true;
        cx.notify();
    }

    /// "Change…" of the home person: the search opens, or closes.
    pub fn toggle_home_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.home_query = match self.home_query {
            Some(_) => None,
            None => {
                let query = text_input(window, cx, "", tr("Search a person"));
                cx.observe(&query, |_, _, cx| cx.notify()).detach();
                query.update(cx, |state, cx| state.focus(window, cx));
                Some(query)
            }
        };
        cx.notify();
    }

    pub fn choose_home(&mut self, handle: Handle, cx: &mut Context<Self>) {
        self.home_query = None;
        cx.emit(PreferencesEvent::SetHome(handle));
        cx.notify();
    }

    /// The base media path typed, written when the field is left or Enter pressed.
    pub fn apply_mediapath(&mut self, cx: &mut Context<Self>) {
        let path = value(&self.mediapath, cx).trim().to_owned();
        cx.emit(PreferencesEvent::MediaPath(
            (!path.is_empty()).then_some(path),
        ));
    }
}

// ---- Drawing ------------------------------------------------------------

/// A row: the label on the left, the setting on the right, as D9 draws it.
pub(crate) fn row(label: String, body: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_start()
        .gap(px(18.))
        .py(px(14.))
        .border_b_1()
        .border_color(rgb(0xeef0ed))
        .child(
            div()
                .w(px(210.))
                .flex_none()
                .pt(px(5.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(body),
        )
}

pub(crate) fn hint(text: String) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

pub(crate) fn heading(text: String) -> impl IntoElement {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(22.))
        .font_weight(FontWeight::SEMIBOLD)
        .mb_1p5()
        .child(text)
}

/// A checkbox line.
fn check(id: String, label: String, on: bool) -> gpui::Stateful<gpui::Div> {
    let selector = id.clone();
    div()
        .id(gpui::ElementId::Name(id.into()))
        .debug_selector(move || selector.clone())
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .gap_2p5()
        .text_size(px(14.))
        .cursor_pointer()
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(if on { theme::ACCENT } else { 0xb8bfbb }))
                .bg(rgb(if on { theme::ACCENT } else { theme::PANEL }))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .text_color(rgb(theme::PANEL))
                .when(on, |d| d.child("✓")),
        )
        // A long label wraps instead of leaving the panel.
        .child(div().flex_1().min_w_0().child(label))
}

/// A row of choices, the current one marked.
fn choices(
    id: &'static str,
    items: Vec<(String, bool)>,
    cx: &mut Context<Preferences>,
    on_pick: impl Fn(&mut Preferences, usize, &mut Context<Preferences>) + Clone + 'static,
) -> impl IntoElement {
    let mut line = div().flex().flex_wrap().gap_2();
    for (i, (text, on)) in items.into_iter().enumerate() {
        let on_pick = on_pick.clone();
        line = line.child(
            chip(format!("{id}-{i}"), text, on)
                .debug_selector(move || format!("{id}-{i}"))
                .on_click(cx.listener(move |this, _, _, cx| on_pick(this, i, cx))),
        );
    }
    line
}

/// The items of [`choices`], the one at `current` marked.
fn numbered(texts: &[&str], current: i64) -> Vec<(String, bool)> {
    texts
        .iter()
        .enumerate()
        .map(|(i, text)| (tr(text), i as i64 == current))
        .collect()
}

/// `Date.ui_calendar_names`, the one of the setting `key` marked.
fn calendars(key: &str) -> Vec<(String, bool)> {
    let current = get_int(key);
    saga_date::date::Calendar::ALL
        .into_iter()
        .map(|c| (crate::date_input::calendar_label(c), c as i64 == current))
        .collect()
}

fn input_row(label: &str, state: Option<&Entity<InputState>>, width: f32) -> impl IntoElement {
    row(
        tr(label),
        div().w(px(width)).children(state.map(Input::new)),
    )
}

impl Preferences {
    fn render_data(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let names: Vec<(i64, String)> = {
            let nd = saga_calc::display_name::displayer();
            nd.get_name_format(false, false, true)
                .into_iter()
                .map(|(num, name, _, _)| (num, name))
                .collect()
        };
        let name_format = get_int("preferences.name-format");
        let name_items = names
            .iter()
            .map(|(num, name)| (name.clone(), *num == name_format))
            .collect();
        let nums: Vec<i64> = names.iter().map(|(n, _)| *n).collect();
        let preview = self.tree.as_ref().and_then(|t| t.home.clone());
        let dates = saga_date::datehandler::get_date_formats(saga_i18n::glocale().as_ref());
        let date_format = date_format().unwrap_or_default();
        let today = saga_date::datehandler::display(&saga_date::date::Date::from_ymd(1867, 4, 22));
        let places: Vec<String> = saga_calc::display_place::displayer()
            .get_formats()
            .iter()
            .map(|f| f.name.clone())
            .collect();
        let place_format = get_int("preferences.place-format") as usize;
        let pat = get_bool("preferences.patronimic-surname");
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Display Options")))
            .child(row(
                tr("Name format"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-name-format",
                        name_items,
                        cx,
                        move |this, i, cx| this.set_name_format(nums[i], cx),
                    ))
                    .when_some(preview, |d, (_, name)| {
                        d.child(hint(format!("{} : {name}", tr("Home person"))))
                    })
                    .when(self.tree.is_some(), |d| {
                        d.child(
                            crate::editor::link("pref-name-edit", format!("{}…", tr("Edit")))
                                .debug_selector(|| "pref-name-edit".to_owned())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_name_editor(window, cx)
                                })),
                        )
                    })
                    .children(self.render_name_editor(cx))
                    .child(
                        check(
                            "pref-pat-surname".into(),
                            tr("Consider single pa/matronymic as surname"),
                            pat,
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.set_pat_as_surname(!pat, cx)),
                        ),
                    ),
            ))
            .child(row(
                tr("Date format"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-date-format",
                        dates
                            .into_iter()
                            .enumerate()
                            .map(|(i, name)| (name, i == date_format))
                            .collect(),
                        cx,
                        |this, i, cx| this.set_date_format(i, cx),
                    ))
                    .child(hint(today)),
            ))
            .child(row(
                tr("Place format"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-place-format",
                        places
                            .into_iter()
                            .enumerate()
                            .map(|(i, name)| (name, i == place_format))
                            .collect(),
                        cx,
                        |this, i, cx| this.set_place_format(i, cx),
                    ))
                    .child(
                        crate::editor::link("pref-place-edit", format!("{}…", tr("Edit")))
                            .debug_selector(|| "pref-place-edit".to_owned())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_place_editor(window, cx)
                            })),
                    )
                    .children(self.render_place_editor(cx)),
            ))
            .child(row(
                tr("Coordinates format"),
                choices(
                    "pref-coord-format",
                    saga_reports::report::stdoptions::coord_formats_desc()
                        .into_iter()
                        .enumerate()
                        .map(|(i, text)| (text, i as i64 == get_int("preferences.coord-format")))
                        .collect(),
                    cx,
                    |this, i, cx| this.set_number("preferences.coord-format", i as i64, cx),
                ),
            ))
            .child(row(
                tr("Age display precision"),
                choices(
                    "pref-age-precision",
                    numbered(
                        &AGE_PRECISIONS,
                        get_int("preferences.age-display-precision") - 1,
                    ),
                    cx,
                    |this, i, cx| {
                        this.set_number("preferences.age-display-precision", i as i64 + 1, cx)
                    },
                ),
            ))
            .child(row(
                tr("Calendar on reports"),
                choices(
                    "pref-calendar-report",
                    calendars("preferences.calendar-format-report"),
                    cx,
                    |this, i, cx| {
                        this.set_number("preferences.calendar-format-report", i as i64, cx)
                    },
                ),
            ))
            .child(row(
                tr("Show leap day anniversaries"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-february-29",
                        numbered(&LEAP_DAYS, get_int("preferences.february-29")),
                        cx,
                        |this, i, cx| this.set_number("preferences.february-29", i as i64, cx),
                    ))
                    .child(hint(tr("For non leap years, anniversaries are displayed on either February 28, March 1 or not at all in Gregorian calendars"))),
            ))
            .child(row(
                tr("Status bar"),
                choices(
                    "pref-statusbar",
                    numbered(
                        &STATUS_BARS,
                        i64::from(get_int("interface.statusbar") > 1),
                    ),
                    cx,
                    |this, i, cx| this.set_number("interface.statusbar", 2 * i as i64, cx),
                ),
            ))
            .into_any_element()
    }

    /// "Input Options" of Gramps' data panel: what Saga proposes when something new is entered.
    fn render_input(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let guessing = get_int("behavior.surname-guessing") as usize;
        let relation = saga_model::config::family_relation_type();
        let relations = [0, 1, 2, 3].map(|code| {
            (
                saga_model::familyreltype::FamilyRelType::from_value(code).to_string(),
                code == relation,
            )
        });
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Input Options")))
            .child(row(
                tr("Calendar on input"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-calendar-input",
                        calendars("preferences.calendar-format-input"),
                        cx,
                        |this, i, cx| {
                            this.set_number("preferences.calendar-format-input", i as i64, cx)
                        },
                    ))
                    .child(hint(tr(
                        "For the new dates; a date already entered keeps its calendar.",
                    ))),
            ))
            .child(row(
                tr("Surname guessing"),
                choices(
                    "pref-surname-guessing",
                    SURNAME_STYLES
                        .iter()
                        .enumerate()
                        .map(|(i, s)| (tr(s), i == guessing))
                        .collect(),
                    cx,
                    |this, i, cx| this.set_surname_guessing(i, cx),
                ),
            ))
            .child(row(
                tr("Default family relationship"),
                choices(
                    "pref-family-relation",
                    relations.to_vec(),
                    cx,
                    |this, i, cx| this.set_family_relation(i as i32, cx),
                ),
            ))
            .into_any_element()
    }

    fn render_general(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let autoload = get_bool("behavior.autoload");
        let chosen = chosen_language_any();
        let listed = chosen.as_deref().map(listed_language);
        let found = languages(
            &value(&self.language_query, cx),
            &crate::i18n::current_language(),
        );
        // The list is longer than its frame: the language chosen is brought into view.
        if std::mem::take(&mut self.reveal_language)
            && let Some(at) = found
                .iter()
                .position(|(code, _)| Some(code) == listed.as_ref())
        {
            self.language_scroll.scroll_to_item(at);
        }
        let mut list = div()
            .id("pref-lang-list")
            .debug_selector(|| "pref-lang-list".into())
            .max_h(px(300.))
            .overflow_y_scroll()
            .track_scroll(&self.language_scroll)
            .flex()
            .flex_col()
            .p_1();
        if found.is_empty() {
            list = list.child(
                div()
                    .px_2p5()
                    .py_1p5()
                    .text_size(px(14.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("No language found")),
            );
        }
        for (code, name) in found {
            let on = listed.as_deref() == Some(code.as_str());
            let pick = code.clone();
            list = list.child(
                div()
                    .id(gpui::ElementId::Name(format!("pref-lang-{code}").into()))
                    .debug_selector({
                        let code = code.clone();
                        move || format!("pref-lang-{code}")
                    })
                    .role(Role::ListBoxOption)
                    .aria_label(name.clone())
                    .aria_selected(on)
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2p5()
                    .px_2p5()
                    .py_1p5()
                    .rounded(px(7.))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .map(|d| match on {
                        true => d.bg(rgb(theme::ACCENT_TINT)),
                        false => d.hover(|d| d.bg(rgb(theme::HOVER))),
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.set_language(Some(&pick), cx)))
                    .child(div().flex_1().child(name))
                    .when(on, |d| {
                        d.child(div().text_color(rgb(theme::ACCENT)).child("✓"))
                    })
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(theme::MUTED))
                            .child(code.clone()),
                    ),
            );
        }
        let follow = chosen.is_none();
        div()
            .flex()
            .flex_col()
            .child(heading(tr("General")))
            .child(row(
                tr("Interface language"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        check(
                            "pref-lang-system".into(),
                            tr("Follow the system's language"),
                            follow,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if follow {
                                let current = crate::i18n::current_language();
                                let current = saga_calc::sagalocale::check_available_translations(&current)
                                    .unwrap_or(current);
                                this.set_language(Some(&current), cx)
                            } else {
                                this.set_language(None, cx)
                            }
                        })),
                    )
                    .child(
                        div()
                            .w(px(340.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(rgb(theme::LINE))
                            .bg(rgb(theme::PANEL))
                            .overflow_hidden()
                            .child(div().p_1().child(Input::new(&self.language_query)))
                            // The wheel over the list scrolls the list, not the page under it.
                            .child(div().occlude().child(list)),
                    )
                    .child(hint(tr(
                        "The 34 Gramps 6.0.8 catalogues with a date format. Saga's own texts are translated in French only for now; the others show in English. Applies at the next start.",
                    ))),
            ))
            .child(row(
                tr("Environment Settings"),
                check(
                    "pref-autoload".into(),
                    tr("Remember last Family Tree"),
                    autoload,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.set_autoload(!autoload, cx))),
            ))
            .into_any_element()
    }

    fn render_tree(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(tree) = self.tree.clone() else {
            return div()
                .flex()
                .flex_col()
                .child(heading(tr("Family Tree")))
                .child(hint(tr(
                    "These settings are those of the open tree: open one to change them.",
                )))
                .child(self.render_backups(cx))
                .into_any_element();
        };
        let mut search = div().flex().flex_col().gap_1();
        if let Some(query) = &self.home_query {
            let text = value(query, cx);
            let mut found = div().flex().flex_col();
            for (i, (handle, name)) in matches(&tree.people, &text, 6).into_iter().enumerate() {
                let handle = handle.clone();
                found = found.child(
                    div()
                        .id(("pref-home-choice", i))
                        .debug_selector(move || format!("pref-home-choice-{i}"))
                        .role(Role::ListBoxOption)
                        .aria_label(name.clone())
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .text_sm()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.choose_home(handle.clone(), cx)),
                        )
                        .child(name.clone()),
                );
            }
            search = search.w(px(420.)).child(Input::new(query)).child(found);
        }
        let size = format!("{:.1} Mo", tree.size as f64 / 1_000_000.0).replace('.', ",");
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Family Tree")))
            .child(hint(
                tr("These settings are saved in the open tree, %s.").replace("%s", &tree.title),
            ))
            .child(row(
                tr("Home person"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .w(px(420.))
                            .px_3p5()
                            .py_2p5()
                            .rounded(px(12.))
                            .border_1()
                            .border_color(rgb(theme::LINE))
                            .bg(rgb(theme::PANEL))
                            .child(
                                div()
                                    .id("pref-home")
                                    .debug_selector(|| "pref-home".to_owned())
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(fonts::TITLE)
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        tree.home
                                            .as_ref()
                                            .map_or_else(|| tr("No home person"), |(_, n)| n.clone()),
                                    ),
                            )
                            .when(!tree.readonly, |d| {
                                d.child(
                                    crate::editor::button("pref-home-change", tr("Change…"), false)
                                        .flex_none()
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.toggle_home_search(window, cx)
                                        })),
                                )
                            }),
                    )
                    .child(search)
                    .child(hint(tr(
                        "Where the tree and the Home button start; the relationships of the sheet are counted from this person.",
                    ))),
            ))
            .child(row(
                tr("Base media path"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .w(px(420.))
                                    .on_action(cx.listener(|this, _: &gpui_component::input::Enter, _, cx| {
                                        this.apply_mediapath(cx)
                                    }))
                                    .child(Input::new(&self.mediapath)),
                            )
                            .when(!tree.readonly, |d| {
                                d.child(
                                    crate::editor::button("pref-media-apply", tr("Apply"), false)
                                        .on_click(cx.listener(|this, _, _, cx| this.apply_mediapath(cx))),
                                )
                                .child(
                                    crate::editor::button("pref-media-choose", tr("Choose…"), false)
                                        .on_click(cx.listener(|_, _, _, cx| {
                                            cx.emit(PreferencesEvent::ChooseMediaPath)
                                        })),
                                )
                            }),
                    )
                    .child(hint(tr(
                        "Documents saved with a relative path start from this folder.",
                    ))),
            ))
            .child(row(
                tr("Storage"),
                div()
                    .text_size(px(14.))
                    .text_color(rgb(0x3d474f))
                    .child(format!("SQLite · {} · {size}", tree.path)),
            ))
            .into_any_element()
    }

    /// "Backup Management" of `add_famtree_panel`: for every tree, not only the open one.
    fn render_backups(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Backup Management")))
            .child(row(
                tr("Backup path"),
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .max_w(px(420.))
                            .children(self.field(BACKUP_PATH).map(Input::new)),
                    )
                    .child(
                        crate::editor::button("pref-backup-choose", tr("Choose…"), false)
                            .flex_none()
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(PreferencesEvent::ChooseBackupPath)
                            })),
                    ),
            ))
            .child(row(
                tr("Backup on exit"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.checkbox("database.backup-on-exit", "Backup on exit", cx))
                    .child(hint(tr(
                        "Only when the tree changed since its last automatic backup.",
                    ))),
            ))
            .child(row(
                tr("Autobackup"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-autobackup",
                        numbered(&AUTOBACKUPS, get_int("database.autobackup")),
                        cx,
                        |this, i, cx| this.set_number("database.autobackup", i as i64, cx),
                    ))
                    .child(hint(
                        tr("Saga keeps the last %d automatic backups of a tree and removes the older ones.")
                            .replace("%d", &crate::tools::AUTOBACKUPS_KEPT.to_string()),
                    )),
            ))
            .into_any_element()
    }

    fn render_fields(&mut self, panel: Panel) -> AnyElement {
        let (title, list, width): (String, &[(&str, &str)], f32) = match panel {
            Panel::Limits => (tr("Calculation limits"), &LIMITS, 120.),
            Panel::IdFormats => (tr("ID Formats"), &ID_FORMATS, 200.),
            Panel::Text => (tr("Conditional Text Replacements"), &TEXTS, 320.),
            _ => (tr("Researcher"), &RESEARCHER, 420.),
        };
        let mut body = div().flex().flex_col().child(heading(title));
        for (label, key) in list {
            body = body.child(input_row(label, self.field(key), width));
        }
        if panel == Panel::IdFormats {
            body = body.child(hint(tr(
                "The formats apply to the open tree at once, to the IDs given from now on.",
            )));
        }
        body.into_any_element()
    }
}

/// The languages whose name or code holds `query`, capitals and accents aside: their code and their name in the language `spoken`, in the order of these names.
pub fn languages(query: &str, spoken: &str) -> Vec<(String, String)> {
    let vars = [("LANG".to_owned(), spoken.to_owned())].into();
    let locale = saga_calc::sagalocale::SagaLocale::from_vars(&vars);
    let query = crate::search::fold(query.trim());
    let mut found: Vec<(String, String)> = saga_calc::sagalocale::get_available_translations()
        .into_iter()
        .map(|code| {
            let name = locale.get_language_string(&code);
            (code.clone(), name.unwrap_or(code))
        })
        .filter(|(code, name)| {
            crate::search::fold(name).contains(&query) || code.to_lowercase().contains(&query)
        })
        .collect();
    found.sort_by(|a, b| locale.strcoll(&a.1, &b.1).cmp(&0));
    found
}

/// The line of the list that stands for the language `code`: the list has one English, `en`, where a system may ask for `en_GB`.
fn listed_language(code: &str) -> String {
    match code.starts_with("en") {
        true => "en".to_owned(),
        false => code.to_owned(),
    }
}

/// The language chosen, read even when the file is not used (the window shows what was chosen in this session).
fn chosen_language_any() -> Option<String> {
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    m.get("preferences.language")
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|code| !code.is_empty())
}

impl Render for Preferences {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut nav = div()
            .w(px(250.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_0p5()
            .px_3()
            .py_3p5()
            .border_r_1()
            .border_color(rgb(theme::LINE));
        let shown = self.page();
        for page in Page::ALL {
            let on = page == shown;
            let key = page.key();
            nav = nav.child(
                div()
                    .id(gpui::ElementId::Name(format!("pref-page-{key}").into()))
                    .debug_selector(move || format!("pref-page-{key}"))
                    .role(Role::Tab)
                    .aria_label(page.title())
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .px_2p5()
                    .py(px(7.))
                    .rounded(px(8.))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .when(on, |d| {
                        d.bg(rgb(0xe3efec))
                            .text_color(rgb(0x0b4f49))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_page(page, cx)))
                    .child(
                        svg()
                            .path(crate::assets::icon(page.icon()))
                            .size(px(16.))
                            .flex_none()
                            .text_color(rgb(if on { 0x0b4f49 } else { theme::INK })),
                    )
                    .child(page.title()),
            );
        }
        // The panels of the page, one under the other; the first says that changes are saved at once (Gramps' tooltip on the window, shown as a line).
        let mut sections: Vec<AnyElement> = Vec::new();
        for (i, panel) in shown.panels().iter().copied().enumerate() {
            let content = match panel {
                Panel::Data => self.render_data(cx),
                Panel::Input => self.render_input(cx),
                Panel::General => self.render_general(cx),
                Panel::FamilyTree => self.render_tree(cx),
                Panel::Backups => self.render_backups(cx),
                Panel::Limits | Panel::IdFormats | Panel::Researcher | Panel::Text => {
                    self.render_fields(panel)
                }
                Panel::Import => self.render_import(cx),
                Panel::Colors => self.render_colors(cx),
                Panel::Symbols => self.render_symbols(cx),
                Panel::Warnings => self.render_warnings(cx),
                Panel::Reading => crate::reading_model::panel(&self.reading, cx),
                Panel::Sites => self.sites.clone().into_any_element(),
            };
            let key = panel.key();
            sections.push(
                div()
                    .id(gpui::ElementId::Name(format!("pref-panel-{key}").into()))
                    .debug_selector(move || format!("pref-panel-{key}"))
                    .flex()
                    .flex_col()
                    .when(i > 0, |d| d.pt(px(28.)))
                    .when(i == 0 && !get_bool("behavior.immediate-warn"), |d| {
                        d.child(
                            div()
                                .id("pref-immediate")
                                .debug_selector(|| "pref-immediate".to_owned())
                                .child(hint(tr("Any changes are saved immediately"))),
                        )
                    })
                    .child(content)
                    .into_any_element(),
            );
        }
        div()
            .id("preferences-scrim")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x16201f52))
            .child(
                div()
                    .id("preferences")
                    .debug_selector(|| "preferences".to_owned())
                    .role(Role::Dialog)
                    .aria_label(tr("Preferences"))
                    .occlude()
                    .w(gpui::relative(0.9))
                    .max_w(px(1000.))
                    .h(gpui::relative(0.88))
                    .max_h(px(780.))
                    .flex()
                    .flex_col()
                    .rounded(px(16.))
                    .bg(rgb(0xfbfbf9))
                    .shadow_lg()
                    .overflow_hidden()
                    .font_family(fonts::TEXT)
                    .text_color(rgb(theme::INK))
                    .child(
                        div()
                            .h(px(44.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .px_4()
                            .border_b_1()
                            .border_color(rgb(theme::LINE))
                            .bg(rgb(theme::PANEL))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .flex()
                                    .justify_center()
                                    .child(format!("{} · {}", tr("Preferences"), shown.title())),
                            )
                            .child(
                                crate::editor::button("preferences-close", tr("Close"), false)
                                    .on_click(
                                        cx.listener(|_, _, _, cx| cx.emit(PreferencesEvent::Close)),
                                    ),
                            ),
                    )
                    .child(
                        div().flex_1().min_h_0().flex().child(nav).child(
                            div()
                                .id("preferences-page")
                                .flex_1()
                                .min_w_0()
                                .overflow_y_scroll()
                                .track_scroll(&self.scroll)
                                .px(px(34.))
                                .py(px(22.))
                                .children(sections),
                        ),
                    ),
            )
    }
}

// ---- The format editors -------------------------------------------------

/// Replace, from left to right, each occurrence of one of `words` (longest first) by `map` of it: the `re.sub` of `"|".join(re.escape(k) for k in words)` that `__change_name` runs.
pub fn replace_words(text: &str, words: &[String], map: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = text;
    'outer: while !rest.is_empty() {
        for word in words.iter().filter(|w| !w.is_empty()) {
            if let Some(after) = rest.strip_prefix(word.as_str()) {
                out.push_str(&map(word));
                rest = after;
                continue 'outer;
            }
        }
        let c = rest.chars().next().unwrap_or_default();
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// A format written with the keywords, in the interface language (`get_translation_from_keyword`).
pub fn translate_format(pattern: &str) -> String {
    use saga_calc::keyword::{get_keywords, get_translation_from_keyword};
    replace_words(pattern, &get_keywords(), get_translation_from_keyword)
}

/// A format typed in the interface language, as the keywords store it, and its name: `__change_name`, where a text between double quotes is kept as typed.
pub fn pattern_of(text: &str) -> (String, String) {
    use saga_calc::keyword::{get_keyword_from_translation, get_translations};
    if text.chars().count() > 2 && text.starts_with('"') && text.ends_with('"') {
        return (text.to_owned(), text.to_owned());
    }
    let pattern = replace_words(text, &get_translations(), get_keyword_from_translation);
    (pattern.clone(), translate_format(&pattern))
}

/// `_validate` of `EditPlaceFormat`: levels separated by commas, each one or two integers (with an optional `p`) around a colon.
pub fn levels_valid(text: &str) -> bool {
    text.split(',').all(|level| {
        let parts: Vec<&str> = level.split(':').collect();
        parts.len() <= 2
            && parts.iter().all(|part| {
                let integer = part.replace('p', "");
                integer.is_empty() || integer.trim().parse::<i64>().is_ok()
            })
    })
}

/// The first of the formats `__new_name` picks from (Gramps picks one at random): "Surname, Given Suffix (Common)".
pub const NEW_NAME_FORMAT: &str = "Surname, Given Suffix (Common)";

/// Take the custom name formats of the tree out of the displayer, when it closes; opening a tree gives it those of the tree (`saga_usecases::tree::apply_preferences`).
pub fn clear_name_formats() {
    let mut nd = saga_calc::display_name::displayer();
    nd.clear_custom_formats();
    nd.set_name_format(&[]);
}

fn custom_formats() -> Vec<saga_calc::display_name::NameFormat> {
    saga_calc::display_name::displayer().get_name_format(false, true, false)
}

impl Preferences {
    fn name_row(
        &self,
        num: i64,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> NameRow {
        let state = text_input(window, cx, text, String::new());
        // Taken on Enter or when the field is left, as Gramps' cell editor (`edited`): not at each key, which would store every step of the typing.
        cx.subscribe(&state, move |this, state, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } | InputEvent::Blur = event {
                let text = value(&state, cx);
                this.change_name_format(num, &text, cx);
            }
        })
        .detach();
        NameRow {
            num,
            text: state,
            error: None,
        }
    }

    /// "Edit…" of the name format: the custom formats of the open tree, or the editor closed.
    pub fn toggle_name_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.name_editor.take().is_none() {
            let rows = custom_formats()
                .into_iter()
                .filter(|(_, _, _, act)| *act)
                .map(|(num, name, _, _)| self.name_row(num, &name, window, cx))
                .collect();
            self.name_editor = Some(rows);
        }
        cx.notify();
    }

    /// `__new_name`: a new custom format, its text to edit.
    pub fn add_name_format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = translate_format(NEW_NAME_FORMAT);
        let num = saga_calc::display_name::displayer().add_name_format(&name, NEW_NAME_FORMAT);
        let row = self.name_row(num, &name, window, cx);
        row.text.update(cx, |state, cx| state.focus(window, cx));
        if let Some(rows) = &mut self.name_editor
            && !rows.iter().any(|r| r.num == num)
        {
            rows.push(row);
        }
        cx.emit(PreferencesEvent::NameFormats(custom_formats()));
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// `__change_name`: the format typed, taken when it is new and can be read.
    pub fn change_name_format(&mut self, num: i64, text: &str, cx: &mut Context<Self>) {
        let text = text.trim();
        let (pattern, translation) = pattern_of(text);
        let error = {
            let nd = saga_calc::display_name::displayer();
            let exists = nd
                .get_name_format(true, false, false)
                .iter()
                .any(|(n, name, _, act)| *n != num && *act && *name == translation);
            let readable = match self.tree.as_ref().and_then(|t| t.example.as_ref()) {
                Some(name) => nd.format_str(name, &pattern).is_ok(),
                None => nd
                    .format_str(&saga_model::name::Name::default(), &pattern)
                    .is_ok(),
            };
            if text.is_empty() {
                Some(String::new())
            } else if exists {
                Some(tr("This format exists already."))
            } else if !readable {
                Some(tr("Invalid or incomplete format definition."))
            } else {
                None
            }
        };
        if error.is_none() {
            saga_calc::display_name::displayer().edit_name_format(num, &translation, &pattern);
            cx.emit(PreferencesEvent::NameFormats(custom_formats()));
            cx.emit(PreferencesEvent::Changed);
        }
        if let Some(row) = self
            .name_editor
            .as_mut()
            .and_then(|rows| rows.iter_mut().find(|r| r.num == num))
        {
            row.error = error.filter(|e| !e.is_empty());
        }
        cx.notify();
    }

    /// `cb_del_fmt_str`: the format made inactive; the default format goes back to the first one if it was this one.
    pub fn remove_name_format(&mut self, num: i64, cx: &mut Context<Self>) {
        let first = {
            let mut nd = saga_calc::display_name::displayer();
            let was_default = nd.get_default_format() == num;
            nd.set_format_inactive(num);
            was_default.then(|| nd.get_name_format(false, false, true).first().map(|f| f.0))
        };
        if let Some(Some(first)) = first {
            self.set_name_format(first, cx);
        }
        if let Some(rows) = &mut self.name_editor {
            rows.retain(|r| r.num != num);
        }
        cx.emit(PreferencesEvent::NameFormats(custom_formats()));
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    fn render_name_editor(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let rows = self.name_editor.as_ref()?;
        let example = self.tree.as_ref().and_then(|t| t.example.clone());
        let keywords = saga_calc::keyword::keywords_table()
            .into_iter()
            .map(|k| saga_calc::keyword::get_translation_from_keyword(k.keyword))
            .collect::<Vec<_>>()
            .join(", ");
        let mut list = div().flex().flex_col().gap_2();
        for (i, row) in rows.iter().enumerate() {
            let num = row.num;
            let shown = {
                let nd = saga_calc::display_name::displayer();
                let pattern = nd
                    .get_name_format(false, true, false)
                    .into_iter()
                    .find(|f| f.0 == num)
                    .map(|f| f.2)
                    .unwrap_or_default();
                example
                    .as_ref()
                    .and_then(|name| nd.format_str(name, &pattern).ok())
                    .unwrap_or_default()
            };
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&row.text)))
                            .child(
                                crate::editor::link(format!("pref-name-remove-{i}"), tr("Remove"))
                                    .debug_selector(move || format!("pref-name-remove-{i}"))
                                    .text_color(rgb(theme::DANGER))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_name_format(num, cx)
                                    })),
                            ),
                    )
                    .child(match &row.error {
                        Some(error) => div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::DANGER))
                            .child(error.clone()),
                        None => div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(shown),
                    }),
            );
        }
        Some(
            div()
                .id("pref-name-editor")
                .debug_selector(|| "pref-name-editor".to_owned())
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(14.))
                        .child(tr("Display Name Editor")),
                )
                .child(hint(format!("{} {keywords}", tr("Keywords:"))))
                .child(hint(tr(
                    "UPPERCASE keyword forces uppercase. Extra parentheses, commas are removed. Other text appears literally.",
                )))
                .child(list)
                .child(hint(tr("Custom name display options are unique to each family tree.")))
                .child(
                    div().flex().gap_2().child(
                        crate::editor::button("pref-name-add", tr("Add"), false).on_click(
                            cx.listener(|this, _, window, cx| this.add_name_format(window, cx)),
                        ),
                    ),
                )
                .into_any_element(),
        )
    }

    /// "Edit…" of the place format (`cb_place_fmt_dialog`): the editor on the format chosen, or closed.
    pub fn toggle_place_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.place_editor.take().is_none() {
            let index = get_int("preferences.place-format").max(0) as usize;
            self.select_place_format(index, window, cx);
        }
        cx.notify();
    }

    /// `__format_changed`: the fields of the format at `index`.
    pub fn select_place_format(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fmt = {
            let pd = saga_calc::display_place::displayer();
            let formats = pd.get_formats();
            formats.get(index).or_else(|| formats.first()).cloned()
        };
        let Some(fmt) = fmt else {
            return;
        };
        let index = index.min(saga_calc::display_place::displayer().get_formats().len() - 1);
        let field = |this: &mut Self, text: &str, window: &mut Window, cx: &mut Context<Self>| {
            let state = text_input(window, cx, text, String::new());
            cx.subscribe(&state, |this: &mut Self, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    this.save_place_format(cx);
                }
            })
            .detach();
            let _ = this;
            state
        };
        let name = field(self, &fmt.name, window, cx);
        let levels = field(self, &fmt.levels, window, cx);
        let language = field(self, &fmt.language, window, cx);
        self.place_editor = Some(PlaceEditor {
            index,
            name,
            levels,
            language,
            error: !levels_valid(&fmt.levels),
        });
        cx.notify();
    }

    /// `__save_format`, then `save_formats`: the fields written into the format, at once.
    pub fn save_place_format(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.place_editor else {
            return;
        };
        if editor.index == 0 {
            return;
        }
        let levels = value(&editor.levels, cx);
        editor.error = !levels_valid(&levels);
        let name = value(&editor.name, cx);
        let language = value(&editor.language, cx);
        let error = editor.error;
        let index = editor.index;
        self.edit_place_format(index, cx, |fmt| {
            fmt.name = name;
            fmt.language = language;
            if !error {
                fmt.levels = levels;
            }
        });
    }

    fn edit_place_format(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut saga_calc::display_place::PlaceFormat),
    ) {
        {
            let mut pd = saga_calc::display_place::displayer();
            let mut formats = pd.get_formats().to_vec();
            if let Some(fmt) = formats.get_mut(index) {
                change(fmt);
            }
            pd.set_formats(formats);
            if FILE.load(Ordering::Relaxed) {
                let _ = pd.save_formats();
            }
        }
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    pub fn set_place_street(&mut self, street: i64, cx: &mut Context<Self>) {
        if let Some(index) = self
            .place_editor
            .as_ref()
            .map(|e| e.index)
            .filter(|i| *i > 0)
        {
            self.edit_place_format(index, cx, |fmt| fmt.street = street);
        }
    }

    pub fn set_place_reverse(&mut self, reverse: bool, cx: &mut Context<Self>) {
        if let Some(index) = self
            .place_editor
            .as_ref()
            .map(|e| e.index)
            .filter(|i| *i > 0)
        {
            self.edit_place_format(index, cx, |fmt| fmt.reverse = reverse);
        }
    }

    /// `__add`: a new format, "New", chosen.
    pub fn add_place_format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = {
            let mut pd = saga_calc::display_place::displayer();
            let mut formats = pd.get_formats().to_vec();
            formats.push(saga_calc::display_place::PlaceFormat::new(
                &tr("New"),
                ":",
                "",
                0,
                false,
            ));
            let index = formats.len() - 1;
            pd.set_formats(formats);
            if FILE.load(Ordering::Relaxed) {
                let _ = pd.save_formats();
            }
            index
        };
        self.select_place_format(index, window, cx);
        cx.emit(PreferencesEvent::Changed);
    }

    /// `__remove`: the format chosen removed (never the first), the last one chosen.
    pub fn remove_place_format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self
            .place_editor
            .as_ref()
            .map(|e| e.index)
            .filter(|i| *i > 0)
        else {
            return;
        };
        let last = {
            let mut pd = saga_calc::display_place::displayer();
            let mut formats = pd.get_formats().to_vec();
            formats.remove(index);
            let last = formats.len() - 1;
            pd.set_formats(formats);
            if FILE.load(Ordering::Relaxed) {
                let _ = pd.save_formats();
            }
            last
        };
        let chosen = get_int("preferences.place-format").max(0) as usize;
        if chosen == index {
            self.set_place_format(0, cx);
        } else if chosen > index {
            self.set_place_format(chosen - 1, cx);
        }
        self.select_place_format(last, window, cx);
        cx.emit(PreferencesEvent::Changed);
    }

    fn render_place_editor(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let editor = self.place_editor.as_ref()?;
        let formats = saga_calc::display_place::displayer().get_formats().to_vec();
        let current = formats.get(editor.index).cloned()?;
        let fixed = editor.index == 0;
        let mut tabs = div().flex().flex_wrap().gap_2();
        for (i, f) in formats.iter().enumerate() {
            tabs = tabs.child(
                chip(
                    format!("pref-place-fmt-{i}"),
                    f.name.clone(),
                    i == editor.index,
                )
                .debug_selector(move || format!("pref-place-fmt-{i}"))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.select_place_format(i, window, cx)),
                ),
            );
        }
        let field = |label: String, state: &Entity<InputState>| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(130.))
                        .flex_none()
                        .text_size(px(13.))
                        .child(label),
                )
                .child(div().flex_1().child(Input::new(state).disabled(fixed)))
        };
        let streets = [tr("Number Street"), tr("Street Number")];
        let reverse = current.reverse;
        Some(
            div()
                .id("pref-place-editor")
                .debug_selector(|| "pref-place-editor".to_owned())
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(14.))
                        .child(tr("Place Format Editor")),
                )
                .child(tabs)
                .child(field(tr("Name:"), &editor.name))
                .child(field(tr("Levels:"), &editor.levels))
                .when(editor.error, |d| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::DANGER))
                            .child(tr("Invalid format string")),
                    )
                })
                .child(field(tr("Language:"), &editor.language))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(130.))
                                .flex_none()
                                .text_size(px(13.))
                                .child(tr("Street format:")),
                        )
                        .child(choices(
                            "pref-place-street",
                            streets
                                .into_iter()
                                .enumerate()
                                .map(|(i, s)| (s, i as i64 == current.street))
                                .collect(),
                            cx,
                            |this, i, cx| this.set_place_street(i as i64, cx),
                        )),
                )
                .child(
                    check(
                        "pref-place-reverse".into(),
                        tr("Reverse display order"),
                        reverse,
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.set_place_reverse(!reverse, cx)),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            crate::editor::button("pref-place-add", tr("Add"), false).on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.add_place_format(window, cx)
                                }),
                            ),
                        )
                        .when(!fixed, |d| {
                            d.child(
                                crate::editor::button("pref-place-remove", tr("Remove"), false)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.remove_place_format(window, cx)
                                    })),
                            )
                        }),
                )
                .into_any_element(),
        )
    }
}

// ---- Import, Colors, Symbols and Warnings --------------------------------

impl Preferences {
    /// A checkbox of the preferences: `add_checkbox`, the key turned over at each click.
    pub fn toggle(&mut self, key: &'static str, cx: &mut Context<Self>) {
        set(key, !get_bool(key));
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    fn checkbox(&self, key: &'static str, label: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let id = format!("pref-{}", key.replace('.', "-"));
        check(id, tr(label), get_bool(key))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(key, cx)))
    }

    fn render_import(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tagging = get_bool("preferences.tag-on-import");
        let tag = self.field("preferences.tag-on-import-format").cloned();
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Import")))
            .child(row(
                tr("Tag Records"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.checkbox("preferences.tag-on-import", "Add tag on import", cx))
                    .child(
                        div()
                            .w(px(320.))
                            .children(tag.map(|state| Input::new(&state).disabled(!tagging))),
                    )
                    .child(hint(tr(
                        "Specified tag will be added to all records on import.\nClear to set default value.",
                    ))),
            ))
            .child(row(
                tr("Source GEDCOM import"),
                self.checkbox(
                    "preferences.default-source",
                    "Add default source on GEDCOM import",
                    cx,
                ),
            ))
            .into_any_element()
    }

    fn render_warnings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div().flex().flex_col().gap_3();
        for (label, key) in WARNINGS {
            list = list.child(self.checkbox(key, label, cx));
        }
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Warnings")))
            .child(row(tr("Warnings and Error dialogs"), list))
            .into_any_element()
    }

    /// The colour fields shown again, after a change of scheme or a restore.
    fn reload_colors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (key, state) in self.colors.clone() {
            let color = scheme_color(key, false);
            state.update(cx, |state, cx| state.set_value(color, window, cx));
        }
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// `color_scheme_changed`.
    pub fn set_color_scheme(&mut self, scheme: i64, window: &mut Window, cx: &mut Context<Self>) {
        set("colors.scheme", scheme);
        self.reload_colors(window, cx);
    }

    /// `restore_colors`: the colours of the current scheme put back to their defaults.
    pub fn restore_colors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (key, _) in &self.colors {
            let default = scheme_color(key, true);
            set_scheme_color(key, &default);
        }
        self.reload_colors(window, cx);
    }

    fn render_colors(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let scheme = get_int("colors.scheme");
        let mut body = div()
            .flex()
            .flex_col()
            .child(heading(tr("Colors")))
            .child(hint(tr("Colors used for boxes in the graphical views")))
            .child(hint(tr(
                "Saga's tree has its own colours for people: a colour you change here takes their place; the family colours colour the family view.",
            )))
            .child(row(
                tr("Color scheme"),
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        div().flex().gap_2().children(
                            [tr("Light colors"), tr("Dark colors")]
                                .into_iter()
                                .enumerate()
                                .map(|(i, text)| {
                                    chip(format!("pref-scheme-{i}"), text, scheme == i as i64)
                                        .debug_selector(move || format!("pref-scheme-{i}"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.set_color_scheme(i as i64, window, cx)
                                        }))
                                }),
                        ),
                    )
                    .child(
                        crate::editor::link("pref-colors-restore", tr("Restore to defaults"))
                            .debug_selector(|| "pref-colors-restore".to_owned())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.restore_colors(window, cx)),
                            ),
                    ),
            ));
        for (group, title) in COLOR_GROUPS {
            let mut list = div().flex().flex_wrap().gap_x(px(24.)).gap_y_2();
            for ((label, _, g), (key, state)) in COLORS.iter().zip(self.colors.iter()) {
                if *g != group {
                    continue;
                }
                let color = parse_hex(&scheme_color(key, false)).unwrap_or(0xffffff);
                list = list.child(
                    div()
                        .w(px(300.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(22.))
                                .flex_none()
                                .rounded(px(6.))
                                .border_1()
                                .border_color(rgb(theme::LINE))
                                .bg(rgb(color)),
                        )
                        .child(div().w(px(96.)).flex_none().child(Input::new(state)))
                        .child(div().text_size(px(13.)).child(tr(label))),
                );
            }
            body = body.child(row(tr(title), list));
        }
        body.into_any_element()
    }

    /// `utf8_update_death_symbol`.
    pub fn set_death_symbol(&mut self, index: usize, cx: &mut Context<Self>) {
        set("utf8.death-symbol", index as i64);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// `reset_substitution_symbol`.
    pub fn reset_symbols(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (_, key, default) in SYMBOLS {
            set(key, default);
            if let Some(state) = self.field(key).cloned() {
                state.update(cx, |state, cx| state.set_value(default, window, cx));
            }
        }
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    fn render_symbols(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let symbols = saga_calc::symbols::Symbols::new();
        let in_use = get_bool("utf8.in-use");
        let death = get_int("utf8.death-symbol").max(0) as usize;
        let deaths: Vec<(String, bool)> = symbols
            .get_death_symbols()
            .iter()
            .enumerate()
            .map(|(i, (name, character, _))| (format!("{character} {name}"), i == death))
            .collect();
        let sample = symbols
            .all_symbols
            .iter()
            .map(|(_, character, _)| character.as_str())
            .chain(
                symbols
                    .get_death_symbols()
                    .get(death)
                    .map(|(_, character, _)| character.as_str()),
            )
            .collect::<Vec<_>>()
            .join("  ");
        let mut replacements = div().flex().flex_wrap().gap_x(px(24.)).gap_y_2();
        for (label, key, _) in SYMBOLS {
            replacements = replacements.child(
                div()
                    .w(px(260.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(150.))
                            .flex_none()
                            .text_size(px(13.))
                            .child(tr(label)),
                    )
                    .child(
                        div()
                            .w(px(90.))
                            .children(self.field(key).map(|s| Input::new(s).disabled(in_use))),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Genealogical Symbols")))
            .child(row(
                tr("Use symbols"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.checkbox("utf8.in-use", "Use symbols", cx))
                    .child(hint(tr(
                        "If checked, use the standard genealogic symbols (death symbol is user selectable).\nIf not checked, you can use the lower panel to customize the symbols yourself.",
                    ))),
            ))
            .child(row(
                tr("Select default death symbol"),
                choices("pref-death-symbol", deaths, cx, |this, i, cx| {
                    this.set_death_symbol(i, cx)
                }),
            ))
            .child(row(
                tr("Symbols"),
                div()
                    .text_size(px(20.))
                    .line_height(px(30.))
                    .child(sample),
            ))
            .child(row(
                tr("Default genealogy symbols replacement"),
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(replacements)
                    .child(
                        crate::editor::link("pref-symbols-restore", tr("Restore to defaults"))
                            .debug_selector(|| "pref-symbols-restore".to_owned())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reset_symbols(window, cx)
                            })),
                    ),
            ))
            .into_any_element()
    }
}
