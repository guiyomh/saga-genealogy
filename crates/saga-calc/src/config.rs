//! Port of gramps/gen/config.py: the process-wide preferences.
//!
//! Gramps registers every preference with its default in one `ConfigManager`, `CONFIGMAN`, when the module is first imported, then loads the user's `gramps.ini`. [`config`] gives that manager, built on first use from the directories of the process ([`UserDirs`]); [`init`] chooses other directories first, as tests do. The module shortcuts (`get`, `set`, `register`…) are [`ConfigManager`]'s methods on it.
//!
//! The directories are those of gramps/gen/const.py (`USER_HOME`, `USER_DATA`, `USER_CONFIG`, `USER_CACHE`, `VERSION_DIR`…), computed the same way from `GRAMPSHOME`, `USERPROFILE`, `APPDATA`, `HOME`, the XDG variables and `SAFEMODE`.
//!
//! Deviations (`port/notes.md`, M6): Saga's directories are named `saga` where Gramps' are named `gramps`, its version directory `saga<major><minor>` where Gramps' is `gramps60`, and its file `saga.ini` where Gramps' is `gramps.ini`, so that Saga never reads nor changes Gramps' preferences; the copy of an old `~/.gramps` directory and the move of an old Windows directory that gramps/gen/const.py makes are not ported; the addons settings are empty, since Saga reads none of Gramps' addons. `SAGAHOME` plays the part of `GRAMPSHOME`, which is still read when `SAGAHOME` is not set ([`saga_db::file::home_var`]).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use saga_db::file::{home_var, join};
use saga_i18n::glocale;

use crate::configmanager::ConfigManager;
use crate::pyvalue::PyValue;

/// Saga's version directory name, the counterpart of `VERSION_DIR_NAME` (`gramps60`).
pub fn version_dir_name() -> String {
    format!(
        "saga{}{}",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR")
    )
}

/// The name of Saga's directories where Gramps' are named `gramps`.
const APP_DIR: &str = "saga";

/// The user directories of gramps/gen/const.py.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserDirs {
    /// `USER_HOME`.
    pub user_home: String,
    /// `USER_DATA`.
    pub user_data: String,
    /// `USER_CONFIG`.
    pub user_config: String,
    /// `USER_CACHE`.
    pub user_cache: String,
    /// `VERSION_DIR`: where the preferences and custom filters are.
    pub version_dir: String,
    /// `USER_DATA_VERSION`.
    pub user_data_version: String,
    /// `USER_PLUGINS`.
    pub user_plugins: String,
    /// `USER_CSS`.
    pub user_css: String,
    /// `THUMB_DIR`.
    pub thumb_dir: String,
    /// `INIFILE` of gramps/gen/config.py: the preferences file.
    pub inifile: String,
    /// `CUSTOM_FILTERS`.
    pub custom_filters: String,
}

impl UserDirs {
    /// The directories of this process.
    pub fn from_process() -> Self {
        Self::from_vars(&std::env::vars().collect())
    }

    /// The directories for the given environment variables.
    pub fn from_vars(vars: &BTreeMap<String, String>) -> Self {
        let var = |name: &str| vars.get(name).cloned();
        let home = var("HOME").unwrap_or_default();
        // GLib's user directories: the XDG variables, or their defaults.
        let glib = |name: &str, default: &str| match vars.get(name) {
            Some(dir) if !dir.is_empty() => dir.clone(),
            _ => join(&[&home, default]),
        };
        let (user_home, user_data, mut user_config) = if let Some(saga_home) = home_var(vars) {
            let data = join(&[&saga_home, APP_DIR]);
            (saga_home, data.clone(), data)
        } else if let Some(profile) = var("USERPROFILE") {
            let data = match var("APPDATA") {
                Some(appdata) => join(&[&appdata, APP_DIR]),
                None => join(&[&profile, "AppData", "Roaming", APP_DIR]),
            };
            (profile, data.clone(), data)
        } else {
            (
                home.clone(),
                join(&[&glib("XDG_DATA_HOME", ".local/share"), APP_DIR]),
                join(&[&glib("XDG_CONFIG_HOME", ".config"), APP_DIR]),
            )
        };
        let user_cache = join(&[&glib("XDG_CACHE_HOME", ".cache"), APP_DIR]);
        if let Some(safe) = var("SAFEMODE") {
            user_config = safe;
        }
        let version_dir = join(&[&user_config, &version_dir_name()]);
        let user_data_version = join(&[&user_data, &version_dir_name()]);
        UserDirs {
            user_plugins: join(&[&user_data_version, "plugins"]),
            user_css: join(&[&user_data, "css"]),
            thumb_dir: join(&[&user_cache, "thumb"]),
            inifile: join(&[&version_dir, "saga.ini"]),
            custom_filters: join(&[&version_dir, "custom_filters.xml"]),
            user_home,
            user_data,
            user_config,
            user_cache,
            version_dir,
            user_data_version,
        }
    }
}

static DIRS: OnceLock<UserDirs> = OnceLock::new();
static CONFIGMAN: OnceLock<Mutex<ConfigManager>> = OnceLock::new();

/// Choose the directories before the preferences are first read; `false` if they were already chosen.
pub fn init(dirs: UserDirs) -> bool {
    DIRS.set(dirs).is_ok()
}

/// The directories of the process, as gramps/gen/const.py computes them on import.
///
/// In tests (`cfg(test)`, or the `test-home` feature the crates' tests enable), a process without `SAGAHOME` gets an empty `SAGAHOME` of its own, so that no test reads the user's preferences, saved report options or custom filters (`port/notes.md`, M8). A test that gives one keeps it.
pub fn user_dirs() -> &'static UserDirs {
    DIRS.get_or_init(|| {
        #[cfg(any(test, feature = "test-home"))]
        {
            UserDirs::from_vars(&test_vars(std::env::vars().collect()))
        }
        #[cfg(not(any(test, feature = "test-home")))]
        {
            UserDirs::from_process()
        }
    })
}

/// The variables of a test process: the cache in an empty directory of the process, and `SAGAHOME` too when it is not given.
#[cfg(any(test, feature = "test-home"))]
fn test_vars(mut vars: BTreeMap<String, String>) -> BTreeMap<String, String> {
    let home = std::env::temp_dir().join(format!("saga-test-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::create_dir_all(&home);
    // The cache does not follow `SAGAHOME`.
    vars.insert(
        "XDG_CACHE_HOME".to_owned(),
        home.join("cache").to_string_lossy().into_owned(),
    );
    if home_var(&vars).is_none() {
        vars.insert("SAGAHOME".to_owned(), home.to_string_lossy().into_owned());
    }
    vars.remove("SAFEMODE");
    vars
}

/// `config` (`CONFIGMAN`): the preferences of the process. A callback connected to a setting must read the manager it is given, not call this again.
///
/// The preferences dates read stay in `saga_date::config`, which `saga-date` cannot take from here: they are copied there when the preferences are first read, and again whenever one of them changes.
pub fn config() -> MutexGuard<'static, ConfigManager> {
    CONFIGMAN
        .get_or_init(|| {
            let mut cm = configman(user_dirs());
            sync_date_config(&cm);
            for key in DATE_KEYS {
                let _ = cm.connect(
                    key,
                    Arc::new(|cm: &ConfigManager, _: &str| sync_date_config(cm)),
                );
            }
            Mutex::new(cm)
        })
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The name of the tag the preferences put on what an import adds ("Add tag on import"), or `None`: `config.get("preferences.tag-on-import-format") if config.get("preferences.tag-on-import") else None` of the importers, expanded by `time.strftime` as their parsers do.
pub fn import_tag_name() -> Option<String> {
    let format = {
        let cm = config();
        if !cm.get("preferences.tag-on-import").is_ok_and(|v| v.truth()) {
            return None;
        }
        cm.get("preferences.tag-on-import-format").ok()?
    };
    format
        .as_str()
        .filter(|format| !format.is_empty())
        .map(saga_db::clock::strftime)
}

/// The preferences of `saga_date::config`.
const DATE_KEYS: [&str; 6] = [
    "behavior.date-before-range",
    "behavior.date-after-range",
    "behavior.date-about-range",
    "behavior.max-age-prob-alive",
    "preferences.age-rounded-year",
    "preferences.february-29",
];

/// Copy the preferences dates read into `saga_date::config`.
pub fn sync_date_config(cm: &ConfigManager) {
    let int =
        |key: &str, default: i64| cm.get(key).ok().and_then(|v| v.as_int()).unwrap_or(default);
    let defaults = saga_date::config::DateConfig::GRAMPS_DEFAULTS;
    saga_date::config::set(saga_date::config::DateConfig {
        date_before_range: int("behavior.date-before-range", defaults.date_before_range),
        date_after_range: int("behavior.date-after-range", defaults.date_after_range),
        date_about_range: int("behavior.date-about-range", defaults.date_about_range),
        max_age_prob_alive: int("behavior.max-age-prob-alive", defaults.max_age_prob_alive),
        age_rounded_year: cm
            .get("preferences.age-rounded-year")
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(defaults.age_rounded_year),
        february_29: int("preferences.february-29", defaults.february_29),
    });
}

/// `_T_`: a deferred translation, the message as written.
fn deferred(value: &str) -> String {
    value.to_owned()
}

/// What importing gramps/gen/config.py does: a manager on `INIFILE` with every preference registered, an older preference file read if this version has none, then the user's file loaded and fixed.
///
/// Before that, Saga copies the version directory of an earlier Saga when this version has none ([`bring_former_version`]).
pub fn configman(dirs: &UserDirs) -> ConfigManager {
    bring_former_version(dirs);
    let mut cm = ConfigManager::new(&dirs.inifile, Some("plugins"));
    register_all(&mut cm, dirs);
    if !Path::new(&cm.filename).exists() {
        let keys = join(&[&dirs.user_config, "keys.ini"]);
        if Path::new(&keys).exists() {
            let _ = cm.load(Some(&keys), true);
        }
        let (fullpath, previous) = match cm.filename.rsplit_once('/') {
            Some((dir, _)) => match dir.rsplit_once('/') {
                Some((parent, name)) => (parent.to_owned(), name.to_owned()),
                None => (String::new(), dir.to_owned()),
            },
            None => (String::new(), String::new()),
        };
        let filename = cm
            .filename
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        let oldpath = join(&[&dirs.user_home, &format!(".{APP_DIR}")]);
        if let Some(digits) = previous.strip_prefix(APP_DIR) {
            let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(current) = digits.parse::<i64>() {
                for i in 1..20 {
                    let name = format!("{APP_DIR}{}", current - i);
                    let ini = join(&[&fullpath, &name, &filename]);
                    if load_previous(&mut cm, &ini) {
                        break;
                    }
                    let ini = join(&[&oldpath, &name, &filename]);
                    if load_previous(&mut cm, &ini) {
                        break;
                    }
                }
            }
        }
    }
    let _ = cm.load(None, false);
    if cm
        .get("database.backend")
        .is_ok_and(|b| b.py_eq(&"bsddb".into()))
    {
        let _ = cm.set("database.backend", "sqlite");
    }
    cm
}

/// Copy the files of the latest earlier version directory (the preferences, the interface language, the settings of the views, the custom filters) when this version has no directory yet. A Saga addition: Gramps takes only its preferences file from an earlier version, by names that lose the zero of `saga00` (`port/notes.md`, M9). The earlier directory stays as it is.
fn bring_former_version(dirs: &UserDirs) {
    let number = |name: &str| {
        name.strip_prefix(APP_DIR)
            .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|digits| digits.parse::<u32>().ok())
    };
    let here = Path::new(&dirs.version_dir);
    let (Some(current), Some(parent)) = (number(&version_dir_name()), here.parent()) else {
        return;
    };
    if here.exists() {
        return;
    }
    let former = std::fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some((number(entry.file_name().to_str()?)?, entry.path())))
        .filter(|(version, path)| *version < current && path.is_dir())
        .max();
    let Some((_, former)) = former else {
        return;
    };
    let Ok(files) = std::fs::read_dir(former) else {
        return;
    };
    if std::fs::create_dir_all(here).is_err() {
        return;
    }
    for file in files.flatten() {
        if file.path().is_file() {
            let _ = std::fs::copy(file.path(), here.join(file.file_name()));
        }
    }
}

/// `load_previous`: read the preference file of an earlier version, if it exists.
fn load_previous(cm: &mut ConfigManager, ini_file: &str) -> bool {
    if Path::new(ini_file).exists() {
        let _ = cm.load(Some(ini_file), false);
        return true;
    }
    false
}

/// A pair of colours, light and dark scheme.
fn colors(light: &str, dark: &str) -> PyValue {
    PyValue::str_list(&[light, dark])
}

/// The settings whose default is a text of the user's language, with that default.
fn translated_defaults() -> [(&'static str, String); 6] {
    let tr = glocale();
    let bracketed = |text: &str| format!("[{}]", tr.gettext(text, ""));
    [
        (
            "preferences.tag-on-import-format",
            tr.gettext("Imported %Y/%m/%d %H:%M:%S", ""),
        ),
        ("preferences.no-given-text", bracketed("Missing Given Name")),
        ("preferences.no-record-text", bracketed("Missing Record")),
        ("preferences.no-surname-text", bracketed("Missing Surname")),
        (
            "preferences.private-record-text",
            bracketed("Private Record"),
        ),
        (
            "test.january",
            tr.gettext("January", "localized lexeme inflections"),
        ),
    ]
}

/// Give the settings whose default is a text the language of `glocale()` as it is now; one the user changed keeps its value. Gramps knows its language before it registers the preferences; Saga reads its language from the preferences themselves, so it registers them first. Nothing to do when they are not read yet.
pub fn translate_defaults() {
    if CONFIGMAN.get().is_none() {
        return;
    }
    let mut cm = config();
    for (key, text) in translated_defaults() {
        let unchanged = match (cm.get(key), cm.get_default(key)) {
            (Ok(value), Ok(default)) => value.py_eq(&default),
            _ => false,
        };
        let _ = cm.register(key, text.as_str());
        if unchanged {
            let _ = cm.set(key, text.as_str());
        }
    }
}

/// The `register` calls of gramps/gen/config.py, in order.
fn register_all(cm: &mut ConfigManager, dirs: &UserDirs) {
    let tr = glocale();
    let home = dirs.user_home.as_str();
    let mut reg = |key: &str, value: PyValue| {
        cm.register(key, value).expect("registered keys are valid");
    };
    let s = |text: &str| PyValue::from(text);
    let i = PyValue::Int;
    let b = PyValue::Bool;
    let empty = || PyValue::List(Vec::new());

    reg("behavior.addmedia-image-dir", s(""));
    reg("behavior.addmedia-relative-path", b(false));
    reg("behavior.autoload", b(false));
    reg("behavior.avg-generation-gap", i(20));
    reg("behavior.check-for-addon-updates", i(0));
    reg(
        "behavior.check-for-addon-update-types",
        PyValue::str_list(&["new"]),
    );
    reg("behavior.last-check-for-addon-updates", s("1970/01/01"));
    reg("behavior.previously-seen-addon-updates", empty());
    reg(
        "behavior.do-not-show-previously-seen-addon-updates",
        b(true),
    );
    reg("behavior.date-about-range", i(50));
    reg("behavior.date-after-range", i(50));
    reg("behavior.date-before-range", i(50));
    reg("behavior.generation-depth", i(15));
    reg("behavior.max-age-prob-alive", i(110));
    reg("behavior.max-sib-age-diff", i(20));
    reg("behavior.min-generation-years", i(13));
    reg("behavior.owner-warn", b(false));
    reg("behavior.immediate-warn", b(false));
    reg("behavior.pop-plugin-status", b(false));
    reg("behavior.recent-export-type", i(3));
    reg("behavior.runcheck", b(false));
    reg("behavior.spellcheck", b(false));
    reg("behavior.startup", i(0));
    reg("behavior.surname-guessing", i(0));
    reg("behavior.translator-needed", b(true));
    reg("behavior.use-tips", b(true));
    reg("behavior.welcome", i(100));
    reg(
        "behavior.web-search-url",
        s("https://google.com/search?q=%(text)s"),
    );
    reg("behavior.addons-url", s(""));
    reg("behavior.addons-projects", empty());
    reg("behavior.addons-allow-install", b(false));

    reg("csv.dialect", s("excel"));
    reg("csv.delimiter", s(","));

    reg("database.backend", s("sqlite"));
    reg("database.compress-backup", b(true));
    reg("database.backup-path", s(home));
    reg("database.backup-on-exit", b(true));
    reg("database.autobackup", i(0));
    reg("database.path", s(&join(&[&dirs.user_data, "sagadb"])));
    reg("database.host", s(""));
    reg("database.port", s(""));

    reg(
        "export.proxy-order",
        PyValue::List(
            ["privacy", "living", "person", "note", "reference"]
                .iter()
                .map(|name| PyValue::List(vec![s(name), i(0)]))
                .collect(),
        ),
    );

    reg("geography.center-lon", PyValue::Float(0.0));
    reg("geography.lock", b(false));
    reg("geography.center-lat", PyValue::Float(0.0));
    reg("geography.map_service", i(1));
    reg("geography.zoom", i(0));
    reg("geography.zoom_when_center", i(12));
    reg("geography.show_cross", b(false));
    reg("geography.path", s(""));
    reg("geography.use-keypad", b(true));
    reg("geography.personal-map", s(""));

    reg("interface.dont-ask", b(false));
    reg(
        "interface.view-categories",
        PyValue::str_list(&[
            "Dashboard",
            "People",
            "Relationships",
            "Families",
            "Ancestry",
            "Events",
            "Places",
            "Geography",
            "Sources",
            "Citations",
            "Repositories",
            "Media",
            "Notes",
        ]),
    );
    reg("interface.filter", b(false));
    reg("interface.fullscreen", b(false));
    reg("interface.grampletbar-close", b(true));
    reg("interface.ignore-gexiv2", b(false));
    reg("interface.ignore-pil", b(false));
    reg("interface.ignore-osmgpsmap", b(false));
    reg("interface.main-window-height", i(500));
    reg("interface.main-window-horiz-position", i(15));
    reg("interface.main-window-vert-position", i(10));
    reg("interface.main-window-width", i(775));
    reg("interface.mapservice", s("OpenStreetMap"));
    reg("interface.open-with-default-viewer", b(false));
    reg("interface.pedview-layout", i(0));
    reg("interface.pedview-show-images", b(true));
    reg("interface.pedview-show-marriage", b(false));
    reg("interface.pedview-tree-size", i(5));
    reg("interface.pedview-tree-direction", i(2));
    reg("interface.pedview-show-unknown-people", b(false));
    reg("interface.place-name-height", i(100));
    reg("interface.place-name-width", i(450));
    reg("interface.sidebar-text", b(true));
    reg("interface.size-checked", b(false));
    reg("interface.statusbar", i(1));
    reg("interface.toolbar-on", b(true));
    reg("interface.toolbar-style", i(0));
    reg("interface.hide-lds", b(false));
    reg("interface.toolbar-clipboard", b(true));
    reg("interface.toolbar-addons", b(true));
    reg("interface.toolbar-preference", b(true));
    reg("interface.toolbar-reports", b(true));
    reg("interface.toolbar-tools", b(true));
    reg("interface.view", b(true));
    reg("interface.surname-box-height", i(150));
    reg("interface.treemodel-cache-size", i(1000));

    reg("paths.recent-export-dir", s(home));
    reg("paths.recent-file", s(""));
    reg("paths.recent-import-dir", s(home));
    reg("paths.report-directory", s(home));
    reg("paths.website-directory", s(home));
    reg("paths.website-cms-uri", s(""));
    reg("paths.website-cal-uri", s(""));
    reg("paths.website-extra-page-uri", s(""));
    reg("paths.website-extra-page-name", s(""));
    reg("paths.quick-backup-directory", s(home));
    reg(
        "paths.quick-backup-filename",
        s("%(filename)s_%(year)d-%(month)02d-%(day)02d.%(extension)s"),
    );

    reg("preferences.quick-backup-include-mode", b(false));
    reg("preferences.date-format", i(0));
    reg("preferences.calendar-format-report", i(0));
    reg("preferences.calendar-format-input", i(0));
    reg("preferences.february-29", i(0));
    reg("preferences.cprefix", s("C%04d"));
    reg("preferences.default-source", b(false));
    reg("preferences.tag-on-import", b(false));
    reg(
        "preferences.tag-on-import-format",
        s(&tr.gettext("Imported %Y/%m/%d %H:%M:%S", "")),
    );
    reg("preferences.eprefix", s("E%04d"));
    reg("preferences.family-warn", b(false));
    reg("preferences.fprefix", s("F%04d"));
    reg("preferences.hide-ep-msg", b(false));
    reg("preferences.invalid-date-format", s("<b>%s</b>"));
    reg("preferences.iprefix", s("I%04d"));
    reg("preferences.name-format", i(1));
    reg("preferences.place-format", i(0));
    reg("preferences.place-auto", b(true));
    reg("preferences.coord-format", i(0));
    reg("preferences.patronimic-surname", b(false));
    reg(
        "preferences.no-given-text",
        s(&format!("[{}]", tr.gettext("Missing Given Name", ""))),
    );
    reg(
        "preferences.no-record-text",
        s(&format!("[{}]", tr.gettext("Missing Record", ""))),
    );
    reg(
        "preferences.no-surname-text",
        s(&format!("[{}]", tr.gettext("Missing Surname", ""))),
    );
    reg("preferences.nprefix", s("N%04d"));
    reg("preferences.online-maps", b(false));
    reg("preferences.oprefix", s("O%04d"));
    reg("preferences.paper-metric", i(0));
    reg("preferences.paper-preference", s("Letter"));
    reg("preferences.pprefix", s("P%04d"));
    reg("preferences.private-given-text", s(&deferred("[Living]")));
    reg(
        "preferences.private-record-text",
        s(&format!("[{}]", tr.gettext("Private Record", ""))),
    );
    reg("preferences.private-surname-text", s(&deferred("[Living]")));
    reg("preferences.rprefix", s("R%04d"));
    reg("preferences.sprefix", s("S%04d"));
    reg("preferences.use-last-view", b(false));
    reg("preferences.last-view", s(""));
    reg("preferences.last-views", empty());
    reg("preferences.family-relation-type", i(3));
    reg("preferences.age-display-precision", i(1));
    reg("preferences.age-after-death", b(true));
    reg("preferences.age-rounded-year", b(true));
    reg("preferences.cite-plugin", s("cite-legacy"));

    reg("colors.scheme", i(0));
    reg("colors.male-alive", colors("#b8cee6", "#1f344a"));
    reg("colors.male-dead", colors("#b8cee6", "#2d3039"));
    reg("colors.female-alive", colors("#feccf0", "#62242D"));
    reg("colors.female-dead", colors("#feccf0", "#3a292b"));
    reg("colors.other-alive", colors("#94ef9e", "#285b27"));
    reg("colors.other-dead", colors("#94ef9e", "#062304"));
    reg("colors.unknown-alive", colors("#f3dbb6", "#75507B"));
    reg("colors.unknown-dead", colors("#f3dbb6", "#35103b"));
    reg("colors.family", colors("#eeeeee", "#454545"));
    reg("colors.family-married", colors("#eeeeee", "#454545"));
    reg("colors.family-unmarried", colors("#eeeeee", "#454545"));
    reg("colors.family-civil-union", colors("#eeeeee", "#454545"));
    reg("colors.family-unknown", colors("#eeeeee", "#454545"));
    reg("colors.family-divorced", colors("#ffdede", "#5c3636"));
    reg("colors.home-person", colors("#bbe68a", "#304918"));
    reg("colors.border-male-alive", colors("#1f4986", "#171d26"));
    reg("colors.border-male-dead", colors("#000000", "#000000"));
    reg("colors.border-female-alive", colors("#861f69", "#261111"));
    reg("colors.border-female-dead", colors("#000000", "#000000"));
    reg("colors.border-other-alive", colors("#2a5f16", "#26a269"));
    reg("colors.border-other-dead", colors("#000000", "#000000"));
    reg("colors.border-unknown-alive", colors("#8e5801", "#8e5801"));
    reg("colors.border-unknown-dead", colors("#000000", "#000000"));
    reg("colors.border-family", colors("#cccccc", "#252525"));
    reg(
        "colors.border-family-divorced",
        colors("#ff7373", "#720b0b"),
    );

    for key in [
        "researcher-addr",
        "researcher-locality",
        "researcher-city",
        "researcher-country",
        "researcher-email",
        "researcher-name",
        "researcher-phone",
        "researcher-postal",
        "researcher-state",
    ] {
        reg(&format!("researcher.{key}"), s(""));
    }

    reg("plugin.hiddenplugins", empty());
    reg("plugin.addonplugins", empty());

    reg("utf8.in-use", b(false));
    reg("utf8.selected-font", s(""));
    reg("utf8.death-symbol", i(2));
    reg("utf8.birth-symbol", s("*"));
    reg("utf8.baptism-symbol", s("~"));
    reg("utf8.marriage-symbol", s("oo"));
    reg("utf8.engaged-symbol", s("o"));
    reg("utf8.divorce-symbol", s("o|o"));
    reg("utf8.partner-symbol", s("o-o"));
    reg("utf8.dead-symbol", s("✝"));
    reg("utf8.buried-symbol", s("[]"));
    reg("utf8.cremated-symbol", s("⚱"));
    reg("utf8.killed-symbol", s("x"));

    // `if __debug__:`, true unless Python runs with `-O`.
    reg(
        "test.january",
        s(&tr.gettext("January", "localized lexeme inflections")),
    );
}
