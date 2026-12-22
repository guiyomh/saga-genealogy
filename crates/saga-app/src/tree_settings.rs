//! The settings of the tree view: the view's own configuration file, as Gramps' pedigree view keeps them (`PageView.init_config` of gramps/gui/views/pageview.py registers a manager named after the view, `Ancestry_pedigreeview`, in the configuration directory; `PedigreeView.CONFIGSETTINGS` and `config_panel` of gramps/plugins/view/pedigreeview.py list them).
//!
//! Saga draws "Show images", "Show marriage data", "Show unknown people", "Show tags" and the tree size (the generations). It keeps "Tree style" and "Tree direction" in the file but does not draw Gramps' compact and expanded styles nor the other directions yet; its own extended style, which adds the person's brothers, sisters and spouses, is a Saga setting of the same file (see `port/notes.md`, M7).

use std::sync::atomic::{AtomicBool, Ordering};

use saga_calc::config::config;
use saga_calc::configmanager::{ManagerOverride, SharedManager};

/// The name of the view's manager: `PageView.ident`, the category and the view's id.
pub const IDENT: &str = "Ancestry_pedigreeview";

/// Gramps' `PedigreeView.CONFIGSETTINGS`, then Saga's extended style.
const SETTINGS: [(&str, Setting); 8] = [
    ("interface.pedview-tree-size", Setting::Int(5)),
    ("interface.pedview-layout", Setting::Int(0)),
    ("interface.pedview-show-images", Setting::Bool(true)),
    ("interface.pedview-show-marriage", Setting::Bool(true)),
    ("interface.pedview-show-tags", Setting::Bool(false)),
    ("interface.pedview-tree-direction", Setting::Int(2)),
    ("interface.pedview-show-unknown-people", Setting::Bool(true)),
    ("interface.pedview-saga-extended", Setting::Bool(false)),
];

#[derive(Clone, Copy)]
enum Setting {
    Int(i64),
    Bool(bool),
}

/// The settings the view reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeSettings {
    /// The generations shown (Gramps' tree size).
    pub size: usize,
    pub show_images: bool,
    pub show_marriage: bool,
    pub show_unknown: bool,
    pub show_tags: bool,
    /// Saga's extended style: the brothers, sisters and spouses beside the person.
    pub extended: bool,
}

impl Default for TreeSettings {
    /// Gramps' defaults.
    fn default() -> Self {
        TreeSettings {
            size: 5,
            show_images: true,
            show_marriage: true,
            show_unknown: true,
            show_tags: false,
            extended: false,
        }
    }
}

/// Whether the settings are read from and written to the file: the application turns it on ([`use_file`]); the tests leave it off, so that they never touch the user's configuration and each starts from Gramps' defaults.
static FILE: AtomicBool = AtomicBool::new(false);

/// Read and write the settings in the view's file, in the configuration directory.
pub fn use_file() {
    FILE.store(true, Ordering::Relaxed);
}

/// The view's manager, registered with its settings and loaded on first use (`init_config`).
fn manager() -> SharedManager {
    let cm = config();
    if let Ok(manager) = cm.get_manager(IDENT) {
        return manager;
    }
    let manager = cm.register_manager(IDENT, ManagerOverride::Path(String::new()), true, true);
    drop(cm);
    {
        let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
        for (key, value) in SETTINGS {
            let _ = match value {
                Setting::Int(i) => m.register(key, i),
                Setting::Bool(b) => m.register(key, b),
            };
        }
        if FILE.load(Ordering::Relaxed) {
            let _ = m.init();
        }
    }
    manager
}

impl TreeSettings {
    /// The settings of the file, or Gramps' defaults.
    pub fn load() -> TreeSettings {
        if !FILE.load(Ordering::Relaxed) {
            return TreeSettings::default();
        }
        let manager = manager();
        let m = manager.lock().unwrap_or_else(|e| e.into_inner());
        let int =
            |key: &str, default: i64| m.get(key).ok().and_then(|v| v.as_int()).unwrap_or(default);
        let flag =
            |key: &str, default: bool| m.get(key).ok().and_then(|v| v.as_bool()).unwrap_or(default);
        let d = TreeSettings::default();
        TreeSettings {
            size: usize::try_from(int("interface.pedview-tree-size", d.size as i64))
                .unwrap_or(d.size),
            show_images: flag("interface.pedview-show-images", d.show_images),
            show_marriage: flag("interface.pedview-show-marriage", d.show_marriage),
            show_unknown: flag("interface.pedview-show-unknown-people", d.show_unknown),
            show_tags: flag("interface.pedview-show-tags", d.show_tags),
            extended: flag("interface.pedview-saga-extended", d.extended),
        }
    }

    /// Write the settings to the file.
    pub fn save(&self) {
        if !FILE.load(Ordering::Relaxed) {
            return;
        }
        let manager = manager();
        let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
        let _ = m.set("interface.pedview-tree-size", self.size as i64);
        let _ = m.set("interface.pedview-show-images", self.show_images);
        let _ = m.set("interface.pedview-show-marriage", self.show_marriage);
        let _ = m.set("interface.pedview-show-unknown-people", self.show_unknown);
        let _ = m.set("interface.pedview-show-tags", self.show_tags);
        let _ = m.set("interface.pedview-saga-extended", self.extended);
        if FILE.load(Ordering::Relaxed) {
            let _ = m.save(None, None);
        }
    }
}
