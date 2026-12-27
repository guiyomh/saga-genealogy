//! Port of gramps/gen/plug/report/_options.py: `ReportOptions`, `MenuReportOptions`, `DocOptions`, and `MenuOptions` and `Options` of gramps/gen/plug/_options.py, which they build on.
//!
//! The collections, lists, parsers and handlers of both files are in [`crate::options`]. Gramps' report options class is a subclass of `MenuReportOptions` that overrides `add_menu_options`, `make_default_style` and `get_subject`; here a report gives those as an [`OptionsClass`], and [`ReportOptions`] holds the state. The document the handler carries in Gramps (`handler.doc`, set by the report dialog or the command line) is kept by the report itself (`port/notes.md`, M8).

use indexmap::IndexMap;
use saga_calc::pyconv::PyException;
use saga_calc::pyvalue::PyValue;

use crate::docgen::StyleSheet;
use crate::menu::{Menu, MenuOption};
use crate::options::{
    Flavour, GRAMPS_DOCGEN_NAMES, LastCommon, OptionHandler, OptionListCollection,
};

/// What a report's options class overrides.
pub trait OptionsClass {
    /// `add_menu_options(menu)`.
    fn add_menu_options(&self, menu: &mut Menu);
    /// `make_default_style(default_style)`.
    fn make_default_style(&self, _default_style: &mut StyleSheet) {}
}

/// `REPORT_OPTIONS` of gramps/gen/const.py: `report_options.xml` in the user configuration directory.
pub fn report_options_file() -> String {
    let user_config = &saga_calc::config::user_dirs().user_config;
    format!("{}/report_options.xml", user_config.trim_end_matches('/'))
}

/// The collection of `report_options.xml` a report handler reads, with the paper preferences.
pub fn report_collection(filename: &str) -> Result<OptionListCollection, PyException> {
    OptionListCollection::new(
        filename,
        Flavour::Report(LastCommon::from_config()),
        &GRAMPS_DOCGEN_NAMES,
    )
}

/// `ReportOptions` and `MenuReportOptions`: the options of one report.
#[derive(Debug, Clone)]
pub struct ReportOptions {
    pub name: String,
    pub menu: Menu,
    pub options_dict: IndexMap<String, PyValue>,
    /// `options_help`: `["", help]` for each option.
    pub options_help: IndexMap<String, (String, String)>,
    pub handler: Option<OptionHandler>,
}

impl ReportOptions {
    /// `ReportOptions(name, dbase)`: no option.
    pub fn new(name: &str) -> Self {
        ReportOptions {
            name: name.to_owned(),
            menu: Menu::new(),
            options_dict: IndexMap::new(),
            options_help: IndexMap::new(),
            handler: None,
        }
    }

    /// `MenuReportOptions(name, dbase)`: the module name is the report's name and the tree's title (`dbase.db_name`), and the options are those `add_menu_options` adds.
    pub fn menu_report(name: &str, db_name: &str, class: &dyn OptionsClass) -> Self {
        let mut options = ReportOptions::new(&format!("{name} {db_name}"));
        options.init_menu(class);
        options
    }

    /// `MenuOptions.__init__`: build the menu and record each option's value and help.
    pub fn init_menu(&mut self, class: &dyn OptionsClass) {
        class.add_menu_options(&mut self.menu);
        for name in self.menu.get_all_option_names() {
            if let Some(option) = self.menu.get_option_by_name(&name) {
                self.options_dict
                    .insert(name.clone(), option.get_value().clone());
                self.options_help
                    .insert(name, (String::new(), option.get_help().to_owned()));
            }
        }
    }

    /// `MenuOptions.add_menu_option(category, name, option)`.
    pub fn add_menu_option(&mut self, category: &str, name: &str, option: MenuOption) {
        self.options_dict
            .insert(name.to_owned(), option.get_value().clone());
        self.options_help.insert(
            name.to_owned(),
            (String::new(), option.get_help().to_owned()),
        );
        self.menu.add_option(category, name, option);
    }

    /// `MenuReportOptions.load_previous_values`: the handler reads the saved values from `collection`, then each is given to its menu option (which emits `value-changed`). Returns the messages for unknown saved options.
    pub fn load_previous_values(&mut self, collection: OptionListCollection) -> Vec<String> {
        let (handler, messages) =
            OptionHandler::new(&self.name, self.options_dict.clone(), None, collection);
        self.options_dict = handler.options_dict.clone();
        self.handler = Some(handler);
        let names: Vec<String> = self.options_dict.keys().cloned().collect();
        for optname in names {
            if self.menu.get_option_by_name(&optname).is_some() {
                let value = self.options_dict[&optname].clone();
                self.menu.set_value(&optname, value);
            }
        }
        messages
    }

    /// `MenuOptions.add_user_options`: give each option its value of `options_dict`.
    pub fn add_user_options(&mut self) {
        for category in self.menu.get_categories() {
            for name in self.menu.get_option_names(&category) {
                if let Some(value) = self.options_dict.get(&name).cloned() {
                    self.menu.set_value(&name, value);
                }
            }
        }
    }

    /// `MenuOptions.parse_user_options`: read back each option's value into `options_dict`.
    pub fn parse_user_options(&mut self) {
        for name in self.menu.get_all_option_names() {
            if let Some(option) = self.menu.get_option_by_name(&name) {
                self.options_dict
                    .insert(name.clone(), option.get_value().clone());
            }
        }
    }

    /// `get_output`.
    pub fn get_output(&self) -> Option<&str> {
        self.handler.as_ref()?.output.as_deref()
    }

    /// `set_output`.
    pub fn set_output(&mut self, val: Option<&str>) {
        if let Some(handler) = self.handler.as_mut() {
            handler.output = val.map(str::to_owned);
        }
    }

    /// The value of an option of the menu.
    pub fn value(&self, name: &str) -> Option<&PyValue> {
        self.menu.get_option_by_name(name).map(|o| o.get_value())
    }
}

/// `DocOptions(name)`: the options of a document generator, saved as `docgen-option`s of the report modules.
#[derive(Debug, Clone)]
pub struct DocOptions {
    pub options: ReportOptions,
}

impl DocOptions {
    /// `DocOptions(name)`.
    pub fn new(name: &str, class: &dyn OptionsClass) -> Self {
        let mut options = ReportOptions::new(name);
        options.init_menu(class);
        DocOptions { options }
    }

    /// `load_previous_values`: a `DocOptionHandler` on `report_options.xml`.
    pub fn load_previous_values(&mut self, filename: &str) -> Result<(), PyException> {
        let collection = OptionListCollection::new(filename, Flavour::Doc, &GRAMPS_DOCGEN_NAMES)?;
        let (handler, _) = OptionHandler::new(
            &self.options.name,
            self.options.options_dict.clone(),
            None,
            collection,
        );
        self.options.options_dict = handler.options_dict.clone();
        self.options.handler = Some(handler);
        Ok(())
    }
}
