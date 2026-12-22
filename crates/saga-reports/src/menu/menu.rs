//! Port of gramps/gen/plug/menu/_menu.py.

use std::rc::Rc;

use indexmap::IndexMap;
use saga_calc::filters::GenericFilter;
use saga_calc::pyvalue::PyValue;

use super::option::{MenuOption, OptionKind, SetValue};

/// The signals of Gramps' options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// `value-changed`.
    ValueChanged,
    /// `avail-changed`.
    AvailChanged,
    /// `options-changed`, of the enumerated and destination options.
    OptionsChanged,
}

/// A function connected to an option's signal; it may change any option of the menu.
pub type Handler = Rc<dyn Fn(&mut Menu)>;

/// `Menu`: the options of a report by category, in the order they were added, and the handlers connected to their signals.
#[derive(Default, Clone)]
pub struct Menu {
    options: IndexMap<String, Vec<(String, MenuOption)>>,
    handlers: Vec<(String, Signal, Handler)>,
}

impl std::fmt::Debug for Menu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Menu")
            .field("options", &self.options)
            .finish()
    }
}

impl Menu {
    /// `Menu()`.
    pub fn new() -> Self {
        Menu::default()
    }

    /// `add_option(category, name, option)`.
    pub fn add_option(&mut self, category: &str, name: &str, option: MenuOption) {
        self.options
            .entry(category.to_owned())
            .or_default()
            .push((name.to_owned(), option));
    }

    /// `get_categories`.
    pub fn get_categories(&self) -> Vec<String> {
        self.options.keys().cloned().collect()
    }

    /// `get_option_names(category)`.
    pub fn get_option_names(&self, category: &str) -> Vec<String> {
        self.options
            .get(category)
            .map(|options| options.iter().map(|(name, _)| name.clone()).collect())
            .unwrap_or_default()
    }

    /// `get_option(category, name)`.
    pub fn get_option(&self, category: &str, name: &str) -> Option<&MenuOption> {
        self.options
            .get(category)?
            .iter()
            .find(|(oname, _)| oname == name)
            .map(|(_, option)| option)
    }

    /// `get_all_option_names`.
    pub fn get_all_option_names(&self) -> Vec<String> {
        self.options
            .values()
            .flat_map(|options| options.iter().map(|(name, _)| name.clone()))
            .collect()
    }

    /// `get_option_by_name`: the first option of that name.
    pub fn get_option_by_name(&self, name: &str) -> Option<&MenuOption> {
        self.options
            .values()
            .flat_map(|options| options.iter())
            .find(|(oname, _)| oname == name)
            .map(|(_, option)| option)
    }

    /// The option of that name, to change without emitting a signal.
    pub fn get_option_by_name_mut(&mut self, name: &str) -> Option<&mut MenuOption> {
        self.options
            .values_mut()
            .flat_map(|options| options.iter_mut())
            .find(|(oname, _)| oname == name)
            .map(|(_, option)| option)
    }

    /// `option.connect(signal, handler)`.
    pub fn connect(&mut self, name: &str, signal: Signal, handler: Handler) {
        self.handlers.push((name.to_owned(), signal, handler));
    }

    /// `option.emit(signal)`: call the handlers connected to it, in the order they were connected.
    pub fn emit(&mut self, name: &str, signal: Signal) {
        let handlers: Vec<Handler> = self
            .handlers
            .iter()
            .filter(|(n, s, _)| n == name && *s == signal)
            .map(|(_, _, h)| h.clone())
            .collect();
        for handler in handlers {
            handler(self);
        }
    }

    /// `option.set_value(value)`, then `value-changed` when it was set. `None` when there is no such option.
    pub fn set_value(&mut self, name: &str, value: PyValue) -> Option<SetValue> {
        let result = self.get_option_by_name_mut(name)?.set_value(value);
        if result == SetValue::Set {
            self.emit(name, Signal::ValueChanged);
        }
        Some(result)
    }

    /// `option.set_available(avail)`, then `avail-changed` when it changed.
    pub fn set_available(&mut self, name: &str, avail: bool) {
        let changed = self
            .get_option_by_name_mut(name)
            .is_some_and(|option| option.set_available_raw(avail));
        if changed {
            self.emit(name, Signal::AvailChanged);
        }
    }

    /// `option.add_item(value, description)`, then `options-changed`.
    pub fn add_item(&mut self, name: &str, value: PyValue, description: &str) {
        if let Some(option) = self.get_option_by_name_mut(name) {
            option.add_item(value, description);
            self.emit(name, Signal::OptionsChanged);
        }
    }

    /// `option.set_items(items, xml_items)`, then `options-changed`.
    pub fn set_items(&mut self, name: &str, items: Vec<(PyValue, String)>, xml_items: bool) {
        if let Some(option) = self.get_option_by_name_mut(name) {
            option.set_items(items, xml_items);
            self.emit(name, Signal::OptionsChanged);
        }
    }

    /// `option.clear()`, then `options-changed`.
    pub fn clear(&mut self, name: &str) {
        if let Some(items) = self
            .get_option_by_name_mut(name)
            .and_then(|option| option.enum_items_mut())
        {
            items.clear();
            self.emit(name, Signal::OptionsChanged);
        }
    }

    /// `DestinationOption.set_directory_entry(is_directory)`, then `options-changed`.
    pub fn set_directory_entry(&mut self, name: &str, directory: bool) {
        if let Some(option) = self.get_option_by_name_mut(name) {
            if let OptionKind::Destination { is_directory, .. } = &mut option.kind {
                *is_directory = directory;
                self.emit(name, Signal::OptionsChanged);
            }
        }
    }

    /// `FilterOption.set_filters(filter_list)`: the items become the filters' names, and the value is set again.
    pub fn set_filters(&mut self, name: &str, filter_list: Vec<GenericFilter>) {
        let Some(option) = self.get_option_by_name(name) else {
            return;
        };
        let curval = option.get_value().clone();
        let items: Vec<(PyValue, String)> = filter_list
            .iter()
            .enumerate()
            .map(|(i, filt)| (PyValue::Int(i as i64), filt.get_name()))
            .collect();
        if let Some(option) = self.get_option_by_name_mut(name) {
            if let OptionKind::Filter { filters, .. } = &mut option.kind {
                *filters = filter_list;
            }
        }
        self.clear(name);
        self.set_items(name, items, false);
        self.set_value(name, curval);
    }
}
