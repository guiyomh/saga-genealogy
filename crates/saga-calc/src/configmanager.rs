//! Port of gramps/gen/utils/configmanager.py.
//!
//! `ConfigManager` holds preferences by section and setting, each with a default that fixes its type, callbacks called when a value changes, and an `.ini` file read with Python's `configparser.RawConfigParser` and `eval`, and written with `repr`.
//!
//! Deviations (`port/notes.md`, M6): Gramps' `logging.warning` messages (an unreadable file, a setting of the wrong type, an ignored old key) are not printed, Saga having no logger yet; a callback receives the manager and `str(value)`, without the constant `0` and `None` Gramps also passes; `save` writes the clock's time in UTC, as the oracle runs; `register_manager` with an empty override and neither path flag uses an empty directory where Gramps uses its caller's source file's; `write_comments` takes a list of strings, so the type errors Gramps raises for other comments cannot happen; values are read with [`PyValue::eval`], which reads Python literals only.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::pyvalue::{PyType, PyValue};

/// The Python exception `ConfigManager` raises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// `AttributeError(message)`.
    Attribute(String),
    /// `KeyError(key)`.
    Key(String),
    /// `ValueError(message)`, from a type conversion.
    Value(String),
    /// `OSError(message)`, from creating the directory of the `.ini` file.
    Os(String),
    /// `TypeError(message)`.
    Type(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Attribute(m)
            | ConfigError::Value(m)
            | ConfigError::Os(m)
            | ConfigError::Type(m) => f.write_str(m),
            ConfigError::Key(k) => write!(f, "'{k}'"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// A callback connected to a setting: called with the manager and `str(value)`.
pub type Callback = Arc<dyn Fn(&ConfigManager, &str) + Send + Sync>;

/// A Python `dict` keyed by strings: insertion order kept.
#[derive(Clone, Default)]
pub struct Dict<V> {
    items: Vec<(String, V)>,
}

impl<V: std::fmt::Debug> std::fmt::Debug for Dict<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map()
            .entries(self.items.iter().map(|(k, v)| (k, v)))
            .finish()
    }
}

impl<V> Dict<V> {
    pub fn new() -> Self {
        Dict { items: Vec::new() }
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        self.items.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        self.items
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// `d[key] = value`: a new key goes last, an existing one keeps its place.
    pub fn insert(&mut self, key: &str, value: V) {
        match self.get_mut(key) {
            Some(slot) => *slot = value,
            None => self.items.push((key.to_owned(), value)),
        }
    }

    /// `d.setdefault(key, value)`, returning the entry.
    pub fn entry(&mut self, key: &str, value: impl FnOnce() -> V) -> &mut V {
        if !self.contains(key) {
            self.items.push((key.to_owned(), value()));
        }
        self.get_mut(key).expect("just inserted")
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.items.iter().map(|(k, _)| k.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.items.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&str, &mut V)> {
        self.items.iter_mut().map(|(k, v)| (k.as_str(), v))
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// The settings of the sections: `data[section][setting]`.
pub type Sections = Dict<Dict<PyValue>>;

/// `key.split(".", 1)`.
fn split_key(key: &str) -> Option<(&str, &str)> {
    key.split_once('.')
}

fn invalid_name(key: &str) -> ConfigError {
    ConfigError::Attribute(format!("Invalid config section.setting name: '{key}'"))
}

/// A registered plugin manager, shared as Gramps shares the instance.
pub type SharedManager = Arc<Mutex<ConfigManager>>;

/// `ConfigManager.PLUGINS`: the plugin managers of the process, by name.
static PLUGINS: Mutex<Vec<(String, SharedManager)>> = Mutex::new(Vec::new());

/// The `override` of `register_manager`: a path, or a manager to register as it is.
pub enum ManagerOverride {
    Path(String),
    Manager(SharedManager),
}

/// `ConfigManager`.
#[derive(Clone)]
pub struct ConfigManager {
    cb_id: u64,
    /// The directory of the `.ini` file.
    pub config_path: String,
    /// The `.ini` file, a full path.
    pub filename: String,
    /// The directory of plugin `.ini` files, relative to `config_path`.
    pub plugins: Option<String>,
    callbacks: Dict<Dict<Vec<(u64, Callback)>>>,
    default: Sections,
    /// The current values.
    pub data: Sections,
}

impl std::fmt::Debug for ConfigManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigManager")
            .field("filename", &self.filename)
            .field("data", &self.data)
            .finish_non_exhaustive()
    }
}

impl ConfigManager {
    /// `ConfigManager(filename, plugins)`.
    pub fn new(filename: &str, plugins: Option<&str>) -> Self {
        let (config_path, _) = split_path(&saga_db::file::abspath(filename));
        let mut manager = ConfigManager {
            cb_id: 0,
            config_path,
            filename: filename.to_owned(),
            plugins: plugins.map(str::to_owned),
            callbacks: Dict::new(),
            default: Dict::new(),
            data: Dict::new(),
        };
        manager
            .reset(None)
            .expect("reset of all settings never fails");
        manager
    }

    /// `register_manager`: a manager for a plugin, registered process-wide under `name`.
    pub fn register_manager(
        &self,
        name: &str,
        override_: ManagerOverride,
        use_plugins_path: bool,
        use_config_path: bool,
    ) -> SharedManager {
        let plugin = match override_ {
            ManagerOverride::Path(path) => {
                let (mut dir, mut ininame) = if path.is_empty() {
                    (String::new(), String::new())
                } else {
                    split_path(&saga_db::file::abspath(&path))
                };
                if !ininame.ends_with(".ini") {
                    ininame = format!("{name}.ini");
                }
                if use_config_path {
                    dir = self.config_path.clone();
                } else if use_plugins_path {
                    dir = saga_db::file::join(&[
                        &self.config_path,
                        self.plugins.as_deref().unwrap_or_default(),
                    ]);
                }
                let filename = saga_db::file::join(&[&dir, &ininame]);
                Arc::new(Mutex::new(ConfigManager::new(&filename, None)))
            }
            ManagerOverride::Manager(manager) => manager,
        };
        let mut plugins = PLUGINS.lock().unwrap_or_else(|e| e.into_inner());
        match plugins.iter_mut().find(|(n, _)| n == name) {
            Some(entry) => entry.1 = plugin.clone(),
            None => plugins.push((name.to_owned(), plugin.clone())),
        }
        plugin
    }

    /// `get_manager`.
    pub fn get_manager(&self, name: &str) -> Result<SharedManager, ConfigError> {
        PLUGINS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, m)| m.clone())
            .ok_or_else(|| ConfigError::Attribute(format!("config '{name}': does not exist")))
    }

    /// `has_manager`.
    pub fn has_manager(&self, name: &str) -> bool {
        PLUGINS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|(n, _)| n == name)
    }

    /// `init`: load the `.ini` file if it exists, else write it.
    pub fn init(&mut self) -> Result<(), ConfigError> {
        if self.filename.is_empty() {
            return Ok(());
        }
        if Path::new(&self.filename).exists() {
            self.load(None, false)
        } else {
            self.save(None, None)
        }
    }

    /// `reset`: one setting (`section.setting`), one section, or everything (`None`) back to the defaults. Callbacks stay connected.
    pub fn reset(&mut self, key: Option<&str>) -> Result<(), ConfigError> {
        let (section, setting) = match key {
            None => (None, None),
            Some(key) => match split_key(key) {
                Some((section, setting)) => (Some(section), Some(setting)),
                None => (Some(key), None),
            },
        };
        match (section, setting) {
            (None, _) => {
                self.data = self.default.clone();
            }
            (Some(section), None) => {
                let defaults = self
                    .default
                    .get(section)
                    .cloned()
                    .ok_or_else(|| ConfigError::Key(section.to_owned()))?;
                self.data.insert(section, defaults);
            }
            (Some(section), Some(setting)) => {
                let value = self
                    .default
                    .get(section)
                    .ok_or_else(|| ConfigError::Key(section.to_owned()))?
                    .get(setting)
                    .cloned()
                    .ok_or_else(|| ConfigError::Key(setting.to_owned()))?;
                self.data
                    .get_mut(section)
                    .ok_or_else(|| ConfigError::Key(section.to_owned()))?
                    .insert(setting, value);
            }
        }
        Ok(())
    }

    /// `get_sections`.
    pub fn get_sections(&self) -> Vec<String> {
        self.data.keys().map(str::to_owned).collect()
    }

    /// `get_section_settings`.
    pub fn get_section_settings(&self, section: &str) -> Result<Vec<String>, ConfigError> {
        self.data
            .get(section)
            .map(|s| s.keys().map(str::to_owned).collect())
            .ok_or_else(|| ConfigError::Key(section.to_owned()))
    }

    /// `load`: read an `.ini` file into the settings; `oldstyle` reads the untyped files of Gramps before 3.2.
    pub fn load(&mut self, filename: Option<&str>, oldstyle: bool) -> Result<(), ConfigError> {
        let filename = filename.unwrap_or(&self.filename).to_owned();
        if filename.is_empty() || !Path::new(&filename).exists() {
            return Ok(());
        }
        // `parser.read(filename, encoding="utf8")`; any error: a warning, and nothing is loaded.
        let Ok(bytes) = fs::read(&filename) else {
            return Ok(());
        };
        let Ok(text) = String::from_utf8(bytes) else {
            return Ok(());
        };
        let Ok(parser) = RawConfigParser::read(&text) else {
            return Ok(());
        };
        for (section, _) in parser.sections.iter() {
            let name = section.to_lowercase();
            self.data.entry(&name, Dict::new);
            if oldstyle {
                self.load_oldstyle_section(section, &parser)?;
            } else {
                self.load_section(section, &parser);
            }
        }
        Ok(())
    }

    /// `_load_section`.
    fn load_section(&mut self, section: &str, parser: &RawConfigParser) {
        let name = section.to_lowercase();
        for option in parser.options(section) {
            let raw_value = get_raw_value(parser, section, &option);
            let setting = option.to_lowercase();
            // `safe_eval`; any exception gives `None`.
            let value = PyValue::eval(&raw_value).unwrap_or(PyValue::None);
            self.load_setting(&name, &setting, value);
        }
    }

    /// `_load_oldstyle_section`.
    fn load_oldstyle_section(
        &mut self,
        section: &str,
        parser: &RawConfigParser,
    ) -> Result<(), ConfigError> {
        let name = section.to_lowercase();
        for option in parser.options(section) {
            let raw_value = get_raw_value(parser, section, &option);
            let setting = option.to_lowercase();
            let key = format!("{name}.{setting}");
            if !self.has_default(&key) {
                continue; // "WARNING: ignoring old key"
            }
            let value = match self.get_default(&key)?.py_type() {
                PyType::Bool => PyValue::Bool(raw_value == "1" || raw_value == "True"),
                PyType::List => continue, // there were no lists in oldstyle
                PyType::Int => PyValue::Int(py_int(&raw_value)?),
                PyType::Float => PyValue::Float(py_float(&raw_value)?),
                PyType::Str => PyValue::Str(raw_value),
                other => {
                    return Err(ConfigError::Value(format!(
                        "cannot convert to {}",
                        other.name()
                    )));
                }
            };
            self.load_setting(&name, &setting, value);
        }
        Ok(())
    }

    /// `_load_setting`.
    fn load_setting(&mut self, name: &str, setting: &str, value: PyValue) {
        let default = self.default.get(name).and_then(|s| s.get(setting)).cloned();
        let section = self.data.entry(name, Dict::new);
        match default {
            Some(default) => {
                let value = if default.py_type() == PyType::Bool {
                    PyValue::Bool(value.truth())
                } else {
                    value
                };
                if check_type(&default, &value) {
                    section.insert(setting, value);
                }
                // else: "WARNING: ignoring key with wrong type"
            }
            // A third-party setting: added as it is.
            None => section.insert(setting, value),
        }
    }

    /// `save`: write the settings to the `.ini` file, or to `filename`; a setting equal to its default is written commented out.
    pub fn save(
        &self,
        filename: Option<&str>,
        comments: Option<&[&str]>,
    ) -> Result<(), ConfigError> {
        let filename = filename.unwrap_or(&self.filename);
        if filename.is_empty() {
            return Ok(());
        }
        // `os.makedirs(head)`: only an existing directory is not an error.
        let (head, _) = split_path(filename);
        if head.is_empty() {
            return Err(ConfigError::Os(
                "[Errno 2] No such file or directory: ''".to_owned(),
            ));
        }
        if let Err(err) = fs::create_dir_all(&head)
            && !Path::new(&head).is_dir()
        {
            return Err(ConfigError::Os(err.to_string()));
        }
        let mut text = String::from(";; Gramps key file\n");
        text.push_str(&format!(
            ";; Automatically created at {}\n\n",
            strftime_now()
        ));
        write_comments(&mut text, comments);
        let mut sections: Vec<&str> = self.data.keys().collect();
        sections.sort_unstable();
        for section in sections {
            text.push_str(&format!("[{section}]\n"));
            let settings = self.data.get(section).expect("listed section");
            let mut keys: Vec<&str> = settings.keys().collect();
            keys.sort_unstable();
            for key in keys {
                let mut value = settings.get(key).expect("listed setting").clone();
                let full = format!("{section}.{key}");
                let mut default = "";
                if let Ok(def) = self.get_default(&full)
                    && value.py_eq(&def)
                {
                    default = ";;";
                }
                // `isinstance(value, int)` holds for a `bool` too: `int(True)` is written `1`.
                if let PyValue::Bool(b) = value {
                    value = PyValue::Int(i64::from(b));
                }
                text.push_str(&format!("{default}{key}={}\n", value.repr()));
            }
            text.push('\n');
        }
        // An `IOError` is a warning, and nothing more.
        if let Ok(mut file) = fs::File::create(filename) {
            let _ = file.write_all(text.as_bytes());
        }
        Ok(())
    }

    /// `get`: the value of `section.setting`.
    pub fn get(&self, key: &str) -> Result<PyValue, ConfigError> {
        let (section, setting) = split_key(key).ok_or_else(|| invalid_name(key))?;
        self.validate_section_and_setting(section, setting)?;
        Ok(self
            .data
            .get(section)
            .and_then(|s| s.get(setting))
            .cloned()
            .expect("validated"))
    }

    /// `_validate_section_and_setting`.
    fn validate_section_and_setting(
        &self,
        section: &str,
        setting: &str,
    ) -> Result<(), ConfigError> {
        let Some(settings) = self.data.get(section) else {
            return Err(ConfigError::Attribute(format!(
                "No such config section name: '{section}'"
            )));
        };
        if !settings.contains(setting) {
            return Err(ConfigError::Attribute(format!(
                "No such config setting name: '{section}.{setting}'"
            )));
        }
        Ok(())
    }

    /// `is_set`: whether the setting exists.
    pub fn is_set(&self, key: &str) -> bool {
        split_key(key).is_some_and(|(section, setting)| {
            self.data.get(section).is_some_and(|s| s.contains(setting))
        })
    }

    /// `has_default`.
    pub fn has_default(&self, key: &str) -> bool {
        split_key(key).is_some_and(|(section, setting)| {
            self.default
                .get(section)
                .is_some_and(|s| s.contains(setting))
        })
    }

    /// `get_default`.
    pub fn get_default(&self, key: &str) -> Result<PyValue, ConfigError> {
        let (section, setting) = split_key(key).ok_or_else(|| invalid_name(key))?;
        let Some(settings) = self.default.get(section) else {
            return Err(ConfigError::Attribute(format!(
                "No such config section name: '{section}'"
            )));
        };
        settings.get(setting).cloned().ok_or_else(|| {
            ConfigError::Attribute(format!(
                "No such config setting name: '{section}.{setting}'"
            ))
        })
    }

    /// `register`: set the default of `section.setting`, and its value if it has none.
    pub fn register(&mut self, key: &str, default: impl Into<PyValue>) -> Result<(), ConfigError> {
        let default = default.into();
        let (section, setting) = split_key(key).ok_or_else(|| invalid_name(key))?;
        let data = self.data.entry(section, Dict::new);
        if !data.contains(setting) {
            data.insert(setting, default.clone());
        }
        self.default
            .entry(section, Dict::new)
            .insert(setting, default);
        self.callbacks
            .entry(section, Dict::new)
            .entry(setting, Vec::new);
        Ok(())
    }

    /// `connect`: call `func` when the setting changes; returns the callback's ID.
    pub fn connect(&mut self, key: &str, func: Callback) -> Result<u64, ConfigError> {
        let (section, setting) = split_key(key).ok_or_else(|| invalid_name(key))?;
        self.validate_section_and_setting(section, setting)?;
        self.cb_id += 1;
        let id = self.cb_id;
        self.callbacks
            .get_mut(section)
            .ok_or_else(|| ConfigError::Key(section.to_owned()))?
            .get_mut(setting)
            .ok_or_else(|| ConfigError::Key(setting.to_owned()))?
            .push((id, func));
        Ok(id)
    }

    /// `disconnect`.
    pub fn disconnect(&mut self, callback_id: u64) {
        for (_, settings) in self.callbacks.iter_mut() {
            for (_, callbacks) in settings.iter_mut() {
                callbacks.retain(|(id, _)| *id != callback_id);
            }
        }
    }

    /// `emit`: call the callbacks of the setting with its value.
    pub fn emit(&self, key: &str) -> Result<(), ConfigError> {
        let (section, setting) = split_key(key).ok_or_else(|| invalid_name(key))?;
        let Some(settings) = self.callbacks.get(section) else {
            return Err(ConfigError::Attribute(format!(
                "No such config section name: '{section}'"
            )));
        };
        let Some(callbacks) = settings.get(setting) else {
            return Err(ConfigError::Attribute(format!(
                "No such config setting name: '{section}.{setting}'"
            )));
        };
        let value = self
            .data
            .get(section)
            .and_then(|s| s.get(setting))
            .ok_or_else(|| ConfigError::Key(setting.to_owned()))?
            .py_str();
        for (_, func) in callbacks.clone() {
            func(self, &value);
        }
        Ok(())
    }

    /// `set`: change the value of a setting, of its default's type; the callbacks are called if the value changed.
    pub fn set(&mut self, key: &str, value: impl Into<PyValue>) -> Result<(), ConfigError> {
        let value = value.into();
        // Gramps' message lacks its `f` prefix and prints `{key}` as it is.
        let (section, setting) = split_key(key).ok_or_else(|| {
            ConfigError::Attribute("Invalid config section.setting name: '{key}'".to_owned())
        })?;
        self.validate_section_and_setting(section, setting)?;
        if self.has_default(key) {
            let default = self.get_default(key)?;
            if !check_type(&default, &value) {
                return Err(ConfigError::Attribute(format!(
                    "attempting to set '{key}' to wrong type '{}'; should be '{}'",
                    value.py_type().class_repr(),
                    default.py_type().class_repr()
                )));
            }
        }
        let settings = self.data.get_mut(section).expect("validated");
        if settings.get(setting).is_some_and(|old| old.py_eq(&value)) {
            return Ok(());
        }
        settings.insert(setting, value);
        if self
            .callbacks
            .get(section)
            .is_some_and(|s| s.contains(setting))
        {
            self.emit(key)?;
        }
        Ok(())
    }
}

/// `check_type`: whether `value2` may replace `value1`: the same type, or two numbers.
pub fn check_type(value1: &PyValue, value2: &PyValue) -> bool {
    let (type1, type2) = (value1.py_type(), value2.py_type());
    type1 == type2
        || (matches!(type1, PyType::Int | PyType::Float)
            && matches!(type2, PyType::Int | PyType::Float))
}

/// `get_raw_value`: the stripped value, without the `u` prefix of Python 2 strings.
fn get_raw_value(parser: &RawConfigParser, section: &str, option: &str) -> String {
    let raw_value = parser.get(section, option).unwrap_or_default();
    let raw_value = py_strip(&raw_value);
    if let Some(rest) = raw_value.strip_prefix("u'") {
        format!("'{rest}")
    } else if raw_value.starts_with('[') {
        raw_value.replace(", u'", ", '").replace("[u'", "['")
    } else {
        raw_value.to_owned()
    }
}

/// `write_comments`.
fn write_comments(out: &mut String, comments: Option<&[&str]>) {
    let Some(comments) = comments.filter(|c| !c.is_empty()) else {
        return;
    };
    out.push('\n');
    for comment in comments {
        let clean = comment.trim_matches(|c| c == ';' || c == ' ' || c == '\n');
        out.push_str(&format!(";; {clean}\n"));
    }
}

/// `time.strftime('%Y/%m/%d %H:%M:%S')`, in UTC as the oracle runs.
fn strftime_now() -> String {
    let secs = saga_db::clock::time() as i64;
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    // 2440588 is the serial day number of 1970-01-01.
    let (y, m, d) = saga_date::gcalendar::gregorian_ymd(2_440_588 + days);
    format!(
        "{y:04}/{m:02}/{d:02} {:02}:{:02}:{:02}",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

/// `os.path.split` (POSIX).
fn split_path(path: &str) -> (String, String) {
    match path.rfind('/') {
        Some(i) => {
            let head = &path[..=i];
            let head = if head.chars().all(|c| c == '/') {
                head
            } else {
                head.trim_end_matches('/')
            };
            (head.to_owned(), path[i + 1..].to_owned())
        }
        None => (String::new(), path.to_owned()),
    }
}

/// Python's `str.strip()`.
pub(crate) fn py_strip(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c))
}

/// `int(text)`.
pub(crate) fn py_int(text: &str) -> Result<i64, ConfigError> {
    let clean: String = py_strip(text).chars().filter(|c| *c != '_').collect();
    clean.parse::<i64>().map_err(|_| {
        ConfigError::Value(format!(
            "invalid literal for int() with base 10: {}",
            crate::pyvalue::str_repr(text)
        ))
    })
}

/// `float(text)`.
pub(crate) fn py_float(text: &str) -> Result<f64, ConfigError> {
    let clean: String = py_strip(text).chars().filter(|c| *c != '_').collect();
    clean.parse::<f64>().map_err(|_| {
        ConfigError::Value(format!(
            "could not convert string to float: {}",
            crate::pyvalue::str_repr(text)
        ))
    })
}

/// What `configparser.RawConfigParser` reads from an `.ini` file, as `ConfigManager.load` uses it: sections in file order, each with its options (lower case) and raw values; the `DEFAULT` section's options appear in every section.
#[derive(Debug, Default)]
struct RawConfigParser {
    defaults: Dict<String>,
    sections: Dict<Dict<String>>,
}

impl RawConfigParser {
    /// `read`: an error stops the whole read, as `ConfigManager.load` catches it.
    fn read(text: &str) -> Result<Self, String> {
        let mut parser = RawConfigParser::default();
        // Values as lists of lines, joined at the end (`_join_multiline_values`).
        let mut defaults: Dict<Vec<String>> = Dict::new();
        let mut sections: Dict<Dict<Vec<String>>> = Dict::new();
        let mut cursect: Option<String> = None; // "DEFAULT" for the defaults
        let mut optname: Option<String> = None;
        let mut indent_level = 0usize;
        let mut errors = false;
        let mut seen_options: Vec<(String, String)> = Vec::new();
        for raw_line in text.split_inclusive('\n') {
            let line = raw_line
                .strip_suffix('\n')
                .map(|l| l.strip_suffix('\r').unwrap_or(l))
                .unwrap_or(raw_line);
            let stripped = py_strip(line);
            let is_comment = stripped.starts_with('#') || stripped.starts_with(';');
            let value = if is_comment { "" } else { stripped };
            if value.is_empty() {
                // `empty_lines_in_values`: an empty line inside a value is kept.
                if !is_comment && let (Some(sect), Some(opt)) = (&cursect, &optname) {
                    let lines = if sect == "DEFAULT" {
                        defaults.get_mut(opt)
                    } else {
                        sections.get_mut(sect).and_then(|s| s.get_mut(opt))
                    };
                    if let Some(lines) = lines {
                        lines.push(String::new());
                    }
                } else {
                    indent_level = usize::MAX;
                }
                continue;
            }
            let cur_indent_level = line.len() - line.trim_start_matches(char::is_whitespace).len();
            if let (Some(sect), Some(opt)) = (&cursect, &optname)
                && cur_indent_level > indent_level
            {
                let lines = if sect == "DEFAULT" {
                    defaults.get_mut(opt)
                } else {
                    sections.get_mut(sect).and_then(|s| s.get_mut(opt))
                };
                if let Some(lines) = lines {
                    lines.push(value.to_owned());
                }
                continue;
            }
            indent_level = cur_indent_level;
            // `SECTCRE`: `\[(?P<header>.+)\]`, matched at the start.
            if let Some(header) = section_header(value) {
                if header == "DEFAULT" {
                    cursect = Some(header);
                } else if sections.contains(&header) {
                    return Err(format!("DuplicateSectionError: {header}"));
                } else {
                    sections.insert(&header, Dict::new());
                    cursect = Some(header);
                }
                optname = None;
                continue;
            }
            let Some(sect) = cursect.clone() else {
                return Err("MissingSectionHeaderError".to_owned());
            };
            // `OPTCRE`: `(?P<option>.*?)\s*(?P<vi>=|:)\s*(?P<value>.*)$`.
            let Some(pos) = value.find(['=', ':']) else {
                errors = true;
                continue;
            };
            let option = value[..pos]
                .trim_end_matches(char::is_whitespace)
                .to_lowercase();
            if option.is_empty() {
                errors = true;
                continue;
            }
            let val = py_strip(&value[pos + 1..]).to_owned();
            if seen_options.contains(&(sect.clone(), option.clone())) {
                return Err(format!("DuplicateOptionError: {sect} {option}"));
            }
            seen_options.push((sect.clone(), option.clone()));
            if sect == "DEFAULT" {
                defaults.insert(&option, vec![val]);
            } else if let Some(s) = sections.get_mut(&sect) {
                s.insert(&option, vec![val]);
            }
            optname = Some(option);
        }
        if errors {
            return Err("ParsingError".to_owned());
        }
        let join = |lines: &Vec<String>| lines.join("\n").trim_end().to_owned();
        for (key, lines) in defaults.iter() {
            parser.defaults.insert(key, join(lines));
        }
        for (name, options) in sections.iter() {
            let mut joined = Dict::new();
            for (key, lines) in options.iter() {
                joined.insert(key, join(lines));
            }
            parser.sections.insert(name, joined);
        }
        Ok(parser)
    }

    /// `options(section)`: the section's options, then the defaults' it does not have.
    fn options(&self, section: &str) -> Vec<String> {
        let mut options: Vec<String> = self
            .sections
            .get(section)
            .map(|s| s.keys().map(str::to_owned).collect())
            .unwrap_or_default();
        for key in self.defaults.keys() {
            if !options.iter().any(|o| o == key) {
                options.push(key.to_owned());
            }
        }
        options
    }

    /// `get(section, option)`, raw.
    fn get(&self, section: &str, option: &str) -> Option<String> {
        self.sections
            .get(section)
            .and_then(|s| s.get(option))
            .or_else(|| self.defaults.get(option))
            .cloned()
    }
}

/// The header of a section line: `[name]`, the name being the longest text before a `]`.
fn section_header(value: &str) -> Option<String> {
    let rest = value.strip_prefix('[')?;
    let end = rest.rfind(']')?;
    (end > 0).then(|| rest[..end].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_reads_gramps_files() {
        let text = ";; Gramps key file\n\n[section]\n;;setting1=1\nsetting2=8.6\nlong=[1,\n  2]\n[DEFAULT]\nshared = 'x'\n";
        let parser = RawConfigParser::read(text).unwrap();
        assert_eq!(parser.options("section"), ["setting2", "long", "shared"]);
        assert_eq!(parser.get("section", "long").unwrap(), "[1,\n2]");
        assert!(RawConfigParser::read("key=1\n").is_err());
        assert!(RawConfigParser::read("[a]\nk=1\nk=2\n").is_err());
        assert!(RawConfigParser::read("[a]\nnovalue\n").is_err());
    }

    #[test]
    fn split_path_is_posix() {
        assert_eq!(
            split_path("/a/b.ini"),
            ("/a".to_owned(), "b.ini".to_owned())
        );
        assert_eq!(split_path("/b.ini"), ("/".to_owned(), "b.ini".to_owned()));
        assert_eq!(split_path("b.ini"), (String::new(), "b.ini".to_owned()));
    }
}
