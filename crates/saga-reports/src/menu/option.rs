//! Port of gramps/gen/plug/menu/_option.py and of the option types of gramps/gen/plug/menu/: `_boolean.py`, `_booleanlist.py`, `_color.py`, `_destination.py`, `_enumeratedlist.py`, `_family.py`, `_filter.py`, `_media.py`, `_note.py`, `_number.py`, `_person.py`, `_personlist.py`, `_placelist.py`, `_string.py`, `_style.py`, `_surnamecolor.py`, `_text.py`.
//!
//! One struct, [`MenuOption`], holds what `Option` holds; [`OptionKind`] is the subclass, with what it adds. The values are Python values ([`PyValue`]), as Gramps keeps them and saves them in `report_options.xml`.
//!
//! Deviation (`port/notes.md`, M8): `EnumeratedListOption.set_value` logs two warnings for a value it does not know; [`MenuOption::set_value`] returns them in [`SetValue::Unknown`], for the caller to show.

use saga_calc::filters::GenericFilter;
use saga_calc::pyconv::PyException;
use saga_calc::pyvalue::PyValue;

use crate::docgen::stylesheet::{StyleSheet, StyleSheetList};
use crate::tr;

/// The items of an `EnumeratedListOption`: `(value, description)` pairs, translated, and the English ones given with `xml_items`.
#[derive(Debug, Clone)]
pub struct EnumItems {
    /// `ini_value`: the value the option was made with.
    pub ini_value: PyValue,
    items: Vec<(PyValue, String)>,
    xml_items: Vec<(PyValue, String)>,
}

impl EnumItems {
    fn new(value: &PyValue) -> Self {
        EnumItems {
            ini_value: value.clone(),
            items: Vec::new(),
            xml_items: Vec::new(),
        }
    }

    /// `add_item(value, description, xml_item=False)`: with `xml_item`, the description is English and translated here.
    pub fn add_item(&mut self, value: PyValue, description: &str, xml_item: bool) {
        if xml_item {
            self.xml_items.push((value.clone(), description.to_owned()));
            self.items
                .push((value, saga_i18n::glocale().sgettext(description, "")));
        } else {
            self.items.push((value, description.to_owned()));
        }
    }

    /// `set_items(items, xml_items=False)`: Gramps replaces the translated items when they are given translated, and adds to them when they are given in English.
    pub fn set_items(&mut self, items: Vec<(PyValue, String)>, xml_items: bool) {
        if xml_items {
            for (value, description) in &items {
                self.items.push((
                    value.clone(),
                    saga_i18n::glocale().sgettext(description, ""),
                ));
            }
            self.xml_items = items;
        } else {
            self.items = items;
        }
    }

    /// `get_items(xml_items=False)`.
    pub fn get_items(&self, xml_items: bool) -> &[(PyValue, String)] {
        if xml_items {
            &self.xml_items
        } else {
            &self.items
        }
    }

    /// `clear`: the translated items only.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    fn contains(&self, value: &PyValue) -> bool {
        self.items.iter().any(|(v, _)| v.py_eq(value))
    }
}

/// What an option type adds to `Option`.
#[derive(Debug, Clone)]
pub enum OptionKind {
    /// `BooleanOption`.
    Boolean,
    /// `BooleanListOption`: the descriptions of its buttons; the value is `"True,False,…"`.
    BooleanList { descriptions: Vec<String> },
    /// `ColorOption`: the value is `"#rrggbb"`.
    Color,
    /// `DestinationOption`: a file or directory name.
    Destination {
        is_directory: bool,
        extension: String,
    },
    /// `EnumeratedListOption`.
    EnumeratedList(EnumItems),
    /// `FamilyOption`: a family's Gramps ID.
    Family,
    /// `FilterOption`: the value is the index of a filter.
    Filter {
        items: EnumItems,
        filters: Vec<GenericFilter>,
    },
    /// `MediaOption`: a media object's Gramps ID.
    Media,
    /// `NoteOption`: a note's Gramps ID.
    Note,
    /// `NumberOption`.
    Number {
        min: PyValue,
        max: PyValue,
        step: PyValue,
    },
    /// `PersonOption`: a person's Gramps ID.
    Person,
    /// `PersonListOption`: Gramps IDs separated by spaces.
    PersonList,
    /// `PlaceListOption`: Gramps IDs separated by spaces.
    PlaceList,
    /// `StringOption`.
    String,
    /// `StyleOption`: the style sheets of a module.
    Style {
        items: EnumItems,
        default_style: Box<StyleSheet>,
        style_file: String,
    },
    /// `SurnameColorOption`: surnames and colours separated by `\xb0`.
    SurnameColor,
    /// `TextOption`: the value is a list of lines.
    Text,
}

impl OptionKind {
    /// The Gramps class name.
    pub fn class_name(&self) -> &'static str {
        match self {
            OptionKind::Boolean => "BooleanOption",
            OptionKind::BooleanList { .. } => "BooleanListOption",
            OptionKind::Color => "ColorOption",
            OptionKind::Destination { .. } => "DestinationOption",
            OptionKind::EnumeratedList(_) => "EnumeratedListOption",
            OptionKind::Family => "FamilyOption",
            OptionKind::Filter { .. } => "FilterOption",
            OptionKind::Media => "MediaOption",
            OptionKind::Note => "NoteOption",
            OptionKind::Number { .. } => "NumberOption",
            OptionKind::Person => "PersonOption",
            OptionKind::PersonList => "PersonListOption",
            OptionKind::PlaceList => "PlaceListOption",
            OptionKind::String => "StringOption",
            OptionKind::Style { .. } => "StyleOption",
            OptionKind::SurnameColor => "SurnameColorOption",
            OptionKind::Text => "TextOption",
        }
    }
}

/// What `set_value` did.
#[derive(Debug, Clone, PartialEq)]
pub enum SetValue {
    /// The value was set; `value-changed` is emitted.
    Set,
    /// An enumerated option kept its value: the value given was its initial value, which is not among its items.
    Kept,
    /// An enumerated option kept its value: the value is not among its items. The two warnings Gramps logs.
    Unknown(String, String),
}

/// `Option` and its subclasses.
#[derive(Debug, Clone)]
pub struct MenuOption {
    label: String,
    value: PyValue,
    help: String,
    available: bool,
    pub kind: OptionKind,
}

impl MenuOption {
    /// `Option(label, value)` of a kind.
    pub fn new(label: &str, value: PyValue, kind: OptionKind) -> Self {
        MenuOption {
            label: label.to_owned(),
            value,
            help: String::new(),
            available: true,
            kind,
        }
    }

    /// `BooleanOption(label, value)`.
    pub fn boolean(label: &str, value: bool) -> Self {
        MenuOption::new(label, PyValue::Bool(value), OptionKind::Boolean)
    }

    /// `BooleanListOption(heading)`.
    pub fn boolean_list(heading: &str) -> Self {
        MenuOption::new(
            heading,
            PyValue::Str(String::new()),
            OptionKind::BooleanList {
                descriptions: Vec::new(),
            },
        )
    }

    /// `ColorOption(label, value)`.
    pub fn color(label: &str, value: &str) -> Self {
        MenuOption::new(label, PyValue::Str(value.to_owned()), OptionKind::Color)
    }

    /// `DestinationOption(label, value)`.
    pub fn destination(label: &str, value: &str) -> Self {
        MenuOption::new(
            label,
            PyValue::Str(value.to_owned()),
            OptionKind::Destination {
                is_directory: false,
                extension: String::new(),
            },
        )
    }

    /// `EnumeratedListOption(label, value)`.
    pub fn enumerated_list(label: &str, value: PyValue) -> Self {
        let items = EnumItems::new(&value);
        MenuOption::new(label, value, OptionKind::EnumeratedList(items))
    }

    /// `FamilyOption(label)`.
    pub fn family(label: &str) -> Self {
        MenuOption::new(label, PyValue::Str(String::new()), OptionKind::Family)
    }

    /// `FilterOption(label, value)`.
    pub fn filter(label: &str, value: i64) -> Self {
        let value = PyValue::Int(value);
        MenuOption::new(
            label,
            value.clone(),
            OptionKind::Filter {
                items: EnumItems::new(&value),
                filters: Vec::new(),
            },
        )
    }

    /// `MediaOption(label)`.
    pub fn media(label: &str) -> Self {
        MenuOption::new(label, PyValue::Str(String::new()), OptionKind::Media)
    }

    /// `NoteOption(label)`.
    pub fn note(label: &str) -> Self {
        MenuOption::new(label, PyValue::Str(String::new()), OptionKind::Note)
    }

    /// `NumberOption(label, value, min_val, max_val, step=1)`.
    pub fn number(label: &str, value: PyValue, min: PyValue, max: PyValue, step: PyValue) -> Self {
        MenuOption::new(label, value, OptionKind::Number { min, max, step })
    }

    /// `PersonOption(label)`.
    pub fn person(label: &str) -> Self {
        MenuOption::new(label, PyValue::Str(String::new()), OptionKind::Person)
    }

    /// `PersonListOption(label)`.
    pub fn person_list(label: &str) -> Self {
        MenuOption::new(label, PyValue::Str(String::new()), OptionKind::PersonList)
    }

    /// `PlaceListOption(label)`.
    pub fn place_list(label: &str) -> Self {
        MenuOption::new(label, PyValue::Str(String::new()), OptionKind::PlaceList)
    }

    /// `StringOption(label, value)`.
    pub fn string(label: &str, value: &str) -> Self {
        MenuOption::new(label, PyValue::Str(value.to_owned()), OptionKind::String)
    }

    /// `StyleOption(label, default_style, module_name)`: the items are the names of the style sheets of `<module_name>_style.xml`, a path relative to the working directory as in Gramps.
    pub fn style(
        label: &str,
        default_style: &StyleSheet,
        module_name: &str,
    ) -> Result<Self, PyException> {
        let value = PyValue::Str("default".to_owned());
        let mut default_style = default_style.clone();
        default_style.set_name("default");
        let style_file = format!("{module_name}_style.xml");
        let style_list = StyleSheetList::new(&style_file, &default_style)?;
        let mut items = EnumItems::new(&value);
        for style_name in style_list.get_style_names() {
            items.add_item(PyValue::Str(style_name.clone()), &style_name, false);
        }
        Ok(MenuOption::new(
            label,
            value,
            OptionKind::Style {
                items,
                default_style: Box::new(default_style),
                style_file,
            },
        ))
    }

    /// `SurnameColorOption(label)`.
    pub fn surname_color(label: &str) -> Self {
        MenuOption::new(label, PyValue::Str(String::new()), OptionKind::SurnameColor)
    }

    /// `TextOption(label, value)`: `value` is a list of lines.
    pub fn text(label: &str, value: &[&str]) -> Self {
        MenuOption::new(label, PyValue::str_list(value), OptionKind::Text)
    }

    pub fn get_label(&self) -> &str {
        &self.label
    }
    pub fn set_label(&mut self, label: &str) {
        self.label = label.to_owned();
    }
    pub fn get_value(&self) -> &PyValue {
        &self.value
    }
    pub fn get_help(&self) -> &str {
        &self.help
    }
    pub fn set_help(&mut self, help_text: &str) {
        self.help = help_text.to_owned();
    }
    pub fn get_available(&self) -> bool {
        self.available
    }

    /// `set_available`: whether it changed, for `avail-changed`.
    pub(crate) fn set_available_raw(&mut self, avail: bool) -> bool {
        if avail != self.available {
            self.available = avail;
            true
        } else {
            false
        }
    }

    /// `set_value`, without the signal: an enumerated option (and its filter and style subclasses) only takes one of its items.
    pub fn set_value(&mut self, value: PyValue) -> SetValue {
        let items = match &self.kind {
            OptionKind::EnumeratedList(items)
            | OptionKind::Filter { items, .. }
            | OptionKind::Style { items, .. } => Some(items),
            _ => None,
        };
        if let Some(items) = items {
            if items.contains(&value) {
                self.value = value;
                return SetValue::Set;
            }
            if value.py_eq(&items.ini_value) {
                return SetValue::Kept;
            }
            let pairs: Vec<PyValue> = items
                .items
                .iter()
                .map(|(v, d)| PyValue::Tuple(vec![v.clone(), PyValue::Str(d.clone())]))
                .collect();
            return SetValue::Unknown(
                tr("Value '%(val)s' not found for option '%(opt)s'")
                    .replace("%(val)s", &value.py_str())
                    .replace("%(opt)s", &self.label),
                tr("Valid values: ") + &PyValue::List(pairs).repr(),
            );
        }
        self.value = value;
        SetValue::Set
    }

    /// The items of an enumerated, filter or style option.
    pub fn enum_items(&self) -> Option<&EnumItems> {
        match &self.kind {
            OptionKind::EnumeratedList(items)
            | OptionKind::Filter { items, .. }
            | OptionKind::Style { items, .. } => Some(items),
            _ => None,
        }
    }

    pub(crate) fn enum_items_mut(&mut self) -> Option<&mut EnumItems> {
        match &mut self.kind {
            OptionKind::EnumeratedList(items)
            | OptionKind::Filter { items, .. }
            | OptionKind::Style { items, .. } => Some(items),
            _ => None,
        }
    }

    /// `EnumeratedListOption.add_item`, without `options-changed`.
    pub fn add_item(&mut self, value: PyValue, description: &str) {
        if let Some(items) = self.enum_items_mut() {
            items.add_item(value, description, false);
        }
    }

    /// `EnumeratedListOption.add_item(value, description, xml_item=True)`, without `options-changed`.
    pub fn add_xml_item(&mut self, value: PyValue, description: &str) {
        if let Some(items) = self.enum_items_mut() {
            items.add_item(value, description, true);
        }
    }

    /// `EnumeratedListOption.set_items`, without `options-changed`.
    pub fn set_items(&mut self, items: Vec<(PyValue, String)>, xml_items: bool) {
        if let Some(own) = self.enum_items_mut() {
            own.set_items(items, xml_items);
        }
    }

    /// `EnumeratedListOption.get_items(xml_items)`: empty for another kind.
    pub fn get_items(&self, xml_items: bool) -> &[(PyValue, String)] {
        self.enum_items()
            .map_or(&[], |items| items.get_items(xml_items))
    }

    /// `BooleanListOption.add_button(description, default)`.
    pub fn add_button(&mut self, description: &str, default: bool) {
        if let OptionKind::BooleanList { descriptions } = &mut self.kind {
            descriptions.push(description.to_owned());
            let default = if default { "True" } else { "False" };
            let value = match self.value.as_str() {
                Some("") | None => default.to_owned(),
                Some(value) => format!("{value},{default}"),
            };
            self.value = PyValue::Str(value);
        }
    }

    /// `BooleanListOption.get_descriptions`.
    pub fn get_descriptions(&self) -> &[String] {
        match &self.kind {
            OptionKind::BooleanList { descriptions } => descriptions,
            _ => &[],
        }
    }

    /// `BooleanListOption.get_selected`: the descriptions whose value is `True`.
    pub fn get_selected(&self) -> Vec<String> {
        let values: Vec<&str> = self.value.as_str().unwrap_or("").split(',').collect();
        self.get_descriptions()
            .iter()
            .zip(values)
            .filter(|(_, value)| *value == "True")
            .map(|(description, _)| description.clone())
            .collect()
    }

    /// `NumberOption.get_min`, `get_max`, `get_step`.
    pub fn get_min(&self) -> Option<&PyValue> {
        match &self.kind {
            OptionKind::Number { min, .. } => Some(min),
            _ => None,
        }
    }
    pub fn get_max(&self) -> Option<&PyValue> {
        match &self.kind {
            OptionKind::Number { max, .. } => Some(max),
            _ => None,
        }
    }
    pub fn get_step(&self) -> Option<&PyValue> {
        match &self.kind {
            OptionKind::Number { step, .. } => Some(step),
            _ => None,
        }
    }

    /// `DestinationOption.get_directory_entry`.
    pub fn get_directory_entry(&self) -> bool {
        matches!(
            self.kind,
            OptionKind::Destination {
                is_directory: true,
                ..
            }
        )
    }

    /// `DestinationOption.set_extension`.
    pub fn set_extension(&mut self, ext: &str) {
        if let OptionKind::Destination { extension, .. } = &mut self.kind {
            *extension = ext.to_owned();
        }
    }

    /// `DestinationOption.get_extension`.
    pub fn get_extension(&self) -> &str {
        match &self.kind {
            OptionKind::Destination { extension, .. } => extension,
            _ => "",
        }
    }

    /// `FilterOption.get_filter`: the filter the value chooses, indexed as Python indexes a list (a negative value counts from the end); `None` where Gramps raises `IndexError`.
    pub fn get_filter(&self) -> Option<&GenericFilter> {
        match (&self.kind, &self.value) {
            (OptionKind::Filter { filters, .. }, PyValue::Int(index)) => {
                let len = i64::try_from(filters.len()).ok()?;
                let index = if *index < 0 { index + len } else { *index };
                usize::try_from(index).ok().and_then(|i| filters.get(i))
            }
            _ => None,
        }
    }

    /// `StyleOption.get_default_style`, `get_style_file`.
    pub fn get_default_style(&self) -> Option<&StyleSheet> {
        match &self.kind {
            OptionKind::Style { default_style, .. } => Some(default_style),
            _ => None,
        }
    }
    pub fn get_style_file(&self) -> Option<&str> {
        match &self.kind {
            OptionKind::Style { style_file, .. } => Some(style_file),
            _ => None,
        }
    }

    /// `StyleOption.get_style`: the style sheet the value names, read again from the file.
    pub fn get_style(&self) -> Result<Option<StyleSheet>, PyException> {
        match &self.kind {
            OptionKind::Style {
                default_style,
                style_file,
                ..
            } => {
                let list = StyleSheetList::new(style_file, default_style)?;
                Ok(self
                    .value
                    .as_str()
                    .and_then(|name| list.get_style_sheet(name))
                    .cloned())
            }
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    //! The option types of a single value (`_color.py`, `_family.py`, `_media.py`, `_note.py`, `_person.py`, `_personlist.py`, `_placelist.py`, `_string.py`, `_surnamecolor.py`) and `StyleOption` (`_style.py`). Gramps has no unit test of them.

    use super::*;
    use crate::docgen::ParagraphStyle;

    /// Each type with what its constructor gives: the class, the value and no item.
    #[test]
    fn single_value_options_start_as_gramps_makes_them() {
        let cases = [
            (
                MenuOption::color("Males", "#e0e0ff"),
                "ColorOption",
                "#e0e0ff",
            ),
            (MenuOption::family("Center Family"), "FamilyOption", ""),
            (MenuOption::media("Image"), "MediaOption", ""),
            (MenuOption::note("Title Note"), "NoteOption", ""),
            (MenuOption::person("Center Person"), "PersonOption", ""),
            (MenuOption::person_list("People"), "PersonListOption", ""),
            (MenuOption::place_list("Places"), "PlaceListOption", ""),
            (
                MenuOption::string("Header", "Gramps"),
                "StringOption",
                "Gramps",
            ),
            (MenuOption::surname_color("Lines"), "SurnameColorOption", ""),
        ];
        for (option, class, value) in cases {
            assert_eq!(option.kind.class_name(), class);
            assert_eq!(option.get_value().as_str(), Some(value), "{class}");
            assert!(option.get_available(), "{class}");
            assert_eq!(option.get_help(), "", "{class}");
            assert!(option.enum_items().is_none(), "{class}");
        }
    }

    /// `Option.set_value`: these types take any value, unchecked (an ID the tree lacks, a colour that is not one, a list in any form).
    #[test]
    fn single_value_options_take_any_value() {
        let values = [
            (MenuOption::color("Males", "#e0e0ff"), "not a colour"),
            (MenuOption::family("Center Family"), "F9999"),
            (MenuOption::media("Image"), "O9999"),
            (MenuOption::note("Title Note"), "N9999"),
            (MenuOption::person("Center Person"), "I9999"),
            (MenuOption::person_list("People"), "I0001  I0002 I9999"),
            (MenuOption::place_list("Places"), "P0001 P0001"),
            (MenuOption::string("Header", "Gramps"), ""),
            (
                MenuOption::surname_color("Lines"),
                "Garner\u{b0}#ff0000\u{b0}Zieliński\u{b0}#00ff00",
            ),
        ];
        for (mut option, value) in values {
            let class = option.kind.class_name();
            assert_eq!(
                option.set_value(PyValue::Str(value.to_owned())),
                SetValue::Set,
                "{class}"
            );
            assert_eq!(option.get_value().as_str(), Some(value), "{class}");
        }
        let mut person = MenuOption::person("Center Person");
        assert_eq!(person.set_value(PyValue::Int(3)), SetValue::Set);
        assert!(person.get_value().py_eq(&PyValue::Int(3)));
    }

    fn style_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("saga-menu-style-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn default_sheet() -> StyleSheet {
        let mut sheet = StyleSheet::new();
        sheet.set_name("Report's own");
        sheet.add_paragraph_style("R-Normal", &ParagraphStyle::new());
        sheet
    }

    #[test]
    fn style_option_lists_the_default_then_the_file_s_sheets() {
        let dir = style_dir("list");
        let module = dir.join("report").to_string_lossy().into_owned();
        let style_file = format!("{module}_style.xml");
        let mut list = StyleSheetList::new(&style_file, &default_sheet()).unwrap();
        let mut custom = default_sheet();
        custom.add_paragraph_style("R-Extra", &ParagraphStyle::new());
        list.set_style_sheet("Custom", custom);
        list.set_style_sheet("Another", default_sheet());
        list.save().unwrap();

        let mut option = MenuOption::style("Style", &default_sheet(), &module).unwrap();
        assert_eq!(option.kind.class_name(), "StyleOption");
        assert_eq!(option.get_value().as_str(), Some("default"));
        assert_eq!(option.get_style_file(), Some(style_file.as_str()));
        assert_eq!(option.get_default_style().unwrap().get_name(), "default");
        let names: Vec<&str> = option
            .get_items(false)
            .iter()
            .map(|(_, d)| d.as_str())
            .collect();
        // `StyleSheetList.get_style_names`: the default, then the file's sheets as saved (sorted by name).
        assert_eq!(names, ["default", "Another", "Custom"]);
        assert!(option.get_items(true).is_empty());
        assert!(
            option
                .get_items(false)
                .iter()
                .all(|(v, d)| v.as_str() == Some(d.as_str()))
        );

        // `get_style`: the sheet the value names, read again from the file.
        let default = option.get_style().unwrap().unwrap();
        assert_eq!(default.get_name(), "default");
        assert_eq!(default.get_paragraph_style_names(), ["R-Normal"]);
        assert_eq!(
            option.set_value(PyValue::Str("Custom".into())),
            SetValue::Set
        );
        let custom = option.get_style().unwrap().unwrap();
        assert_eq!(custom.get_name(), "Custom");
        assert_eq!(custom.get_paragraph_style_names(), ["R-Normal", "R-Extra"]);

        // A name that is not a sheet of the file is refused, as an enumerated option refuses it.
        assert!(matches!(
            option.set_value(PyValue::Str("Missing".into())),
            SetValue::Unknown(..)
        ));
        assert_eq!(option.get_value().as_str(), Some("Custom"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn style_option_without_a_file_has_the_default_only() {
        let dir = style_dir("none");
        let module = dir.join("absent").to_string_lossy().into_owned();
        let option = MenuOption::style("Style", &default_sheet(), &module).unwrap();
        let items: Vec<(Option<&str>, &str)> = option
            .get_items(false)
            .iter()
            .map(|(v, d)| (v.as_str(), d.as_str()))
            .collect();
        assert_eq!(items, [(Some("default"), "default")]);
        assert_eq!(option.get_style().unwrap().unwrap().get_name(), "default");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn style_option_s_sheet_changed_after_it_was_made_is_read_again() {
        // `get_style` makes a new `StyleSheetList`: a sheet saved since the option was made is read, a sheet deleted is not found (Gramps raises `KeyError`).
        let dir = style_dir("reread");
        let module = dir.join("report").to_string_lossy().into_owned();
        let style_file = format!("{module}_style.xml");
        let mut list = StyleSheetList::new(&style_file, &default_sheet()).unwrap();
        list.set_style_sheet("Custom", default_sheet());
        list.save().unwrap();
        let mut option = MenuOption::style("Style", &default_sheet(), &module).unwrap();
        option.set_value(PyValue::Str("Custom".into()));
        list.delete_style_sheet("Custom");
        list.save().unwrap();
        assert!(option.get_style().unwrap().is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}
