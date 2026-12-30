//! The preferences read and written, without GPUI: what the rest of Saga asks of them.

use std::sync::atomic::{AtomicBool, Ordering};

use saga_calc::config::config;

pub(crate) static FILE: AtomicBool = AtomicBool::new(false);

/// Read and write the preference files: the application turns it on; tests leave it off, and then nothing is written.
pub fn use_file() {
    FILE.store(true, Ordering::Relaxed);
}

/// Saga's own preferences (the interface language), kept apart from Gramps' in `Saga_preferences.ini`.
pub(crate) fn saga_manager() -> saga_calc::configmanager::SharedManager {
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
        let _ = m.register("interface.sheet-todo-open", true);
        let _ = m.register("interface.record-text-size", 16);
        let _ = m.register("interface.record-text-width", 540);
        let _ = m.register("preferences.date-format-chosen", false);
        let _ = m.register("preferences.paper-chosen", false);
        let _ = m.register("updates.check", "");
        let _ = m.register("updates.last-check", 0);
        let _ = m.register("updates.known", "");
        let _ = m.register("updates.hidden", "");
        if FILE.load(Ordering::Relaxed) {
            let _ = m.init();
        }
    }
    manager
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

/// `config.set(key, value)`, then the file written.
pub fn set(key: &str, value: impl Into<saga_calc::pyvalue::PyValue>) {
    let mut cm = config();
    let _ = cm.set(key, value);
    if FILE.load(Ordering::Relaxed) {
        let _ = cm.save(None, None);
    }
}

/// The folder chosen for the backups, `None` while the setting is Gramps' default: Saga then keeps them next to the tree.
pub fn backup_path() -> Option<std::path::PathBuf> {
    let path = get_text(BACKUP_PATH);
    let default = config()
        .get_default(BACKUP_PATH)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned));
    (!path.is_empty() && Some(&path) != default.as_ref()).then(|| path.into())
}

pub(crate) const BACKUP_PATH: &str = "database.backup-path";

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

pub(crate) fn set_language(code: Option<&str>) {
    let manager = saga_manager();
    let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
    let _ = m.set("preferences.language", code.unwrap_or_default());
    if FILE.load(Ordering::Relaxed) {
        let _ = m.save(None, None);
    }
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

/// Whether the life on a person's sheet shows the history of their places (`crate::person::history`).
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

/// A number of Saga's own preferences, kept within `range`.
fn own_number(key: &str, range: std::ops::RangeInclusive<i64>) -> i64 {
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    let kept = m.get(key).ok().and_then(|v| v.as_int());
    kept.unwrap_or_default().clamp(*range.start(), *range.end())
}

fn set_own_number(key: &str, number: i64) {
    let manager = saga_manager();
    let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
    let _ = m.set(key, number);
    if FILE.load(Ordering::Relaxed) {
        let _ = m.save(None, None);
    }
}

/// The size the text of a record is read at beside its image, in pixels.
pub fn record_text_size() -> i64 {
    own_number("interface.record-text-size", 12..=24)
}

pub fn set_record_text_size(size: i64) {
    set_own_number("interface.record-text-size", size);
}

/// The width of that text, in pixels.
pub fn record_text_width() -> i64 {
    own_number("interface.record-text-width", 420..=4000)
}

pub fn set_record_text_width(width: i64) {
    set_own_number("interface.record-text-width", width);
}

/// Whether the panel "To do" of a person's sheet is unfolded: it is, until the user folds it.
pub fn sheet_todo_open() -> bool {
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    m.get("interface.sheet-todo-open")
        .map(|v| v.truth())
        .unwrap_or(true)
}

pub fn set_sheet_todo_open(open: bool) {
    let manager = saga_manager();
    let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
    let _ = m.set("interface.sheet-todo-open", open);
    if FILE.load(Ordering::Relaxed) {
        let _ = m.save(None, None);
    }
}

/// Whether Saga looks for new versions by itself (`crate::shell::updates`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateCheck {
    /// The user was not asked yet: it does not.
    NotAsked,
    /// At each start, then once a day while Saga stays open.
    Automatic,
    Never,
}

pub fn update_check() -> UpdateCheck {
    match own_text("updates.check").as_str() {
        "daily" => UpdateCheck::Automatic,
        "never" => UpdateCheck::Never,
        _ => UpdateCheck::NotAsked,
    }
}

pub fn set_update_check(check: UpdateCheck) {
    set_own(&[(
        "updates.check",
        match check {
            UpdateCheck::NotAsked => "",
            // The word of the first versions that looked, once a day only.
            UpdateCheck::Automatic => "daily",
            UpdateCheck::Never => "never",
        }
        .into(),
    )]);
}

/// The last search that GitHub answered, in seconds since 1970; 0 for never.
pub fn update_last_check() -> i64 {
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    m.get("updates.last-check")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or_default()
}

/// The newer version found by the last search, empty when there was none.
pub fn update_known() -> String {
    own_text("updates.known")
}

/// What a search found, at `time`: the next start announces it at once, before GitHub answers.
pub fn set_update_found(version: &str, time: i64) {
    set_own(&[
        ("updates.known", version.into()),
        ("updates.last-check", time.into()),
    ]);
}

/// The version whose notice the user closed.
pub fn update_hidden() -> String {
    own_text("updates.hidden")
}

pub fn set_update_hidden(version: &str) {
    set_own(&[("updates.hidden", version.into())]);
}

/// A text of Saga's own preferences.
fn own_text(key: &str) -> String {
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    m.get(key)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Set several of Saga's own preferences, then write their file.
fn set_own(values: &[(&str, saga_calc::pyvalue::PyValue)]) {
    let manager = saga_manager();
    let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
    for (key, value) in values {
        let _ = m.set(key, value.clone());
    }
    if FILE.load(Ordering::Relaxed) {
        let _ = m.save(None, None);
    }
}

/// Take the custom name formats of the tree out of the displayer, when it closes; opening a tree gives it those of the tree (`saga_usecases::tree::apply_preferences`).
pub fn clear_name_formats() {
    let mut nd = saga_calc::display_name::displayer();
    nd.clear_custom_formats();
    nd.set_name_format(&[]);
}

pub(crate) fn custom_formats() -> Vec<saga_calc::display_name::NameFormat> {
    saga_calc::display_name::displayer().get_name_format(false, true, false)
}
