//! Citation formatters: port of gramps/plugins/cite/cite.gpr.py, and of `get_cite` of gramps/gen/plug/utils.py.
//!
//! Gramps' plugin manager scans its `CITE` registrations and `get_cite` loads the module of the one the preference `preferences.cite-plugin` names, then makes its `Formatter`. Saga's formatters are compiled in: [`CITE_PLUGINS`] are the registrations, and [`get_cite`] returns the formatter of the one the preference names. Gramps 6.0.8 has one, `cite-legacy` (`port/notes.md`, M8).

pub mod legacy;

use crate::tr;

/// A `CITE` registration of a `.gpr.py` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CitePluginData {
    pub id: &'static str,
    /// The name, untranslated (`_()` marks it).
    name: &'static str,
    description: &'static str,
    pub version: &'static str,
    pub fname: &'static str,
}

impl CitePluginData {
    /// The name in the language of the interface.
    pub fn name(&self) -> String {
        tr(self.name)
    }

    /// The description in the language of the interface.
    pub fn description(&self) -> String {
        tr(self.description)
    }
}

/// The registrations of cite.gpr.py, in its order.
pub const CITE_PLUGINS: &[CitePluginData] = &[CitePluginData {
    id: "cite-legacy",
    name: "Legacy",
    description: "Legacy citation formatter",
    version: "1.0",
    fname: "legacy.py",
}];

/// `get_cite()`: the formatter of the registration the preference `preferences.cite-plugin` names, `None` when none has that id (Gramps then returns `None` too).
pub fn get_cite() -> Option<legacy::Formatter> {
    let wanted = saga_calc::config::config()
        .get("preferences.cite-plugin")
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    CITE_PLUGINS
        .iter()
        .find(|pdata| pdata.id == wanted)
        // The registration's `Formatter`: legacy.py's, the only one.
        .map(|_| legacy::Formatter::new())
}
