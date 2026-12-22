//! Port of gramps/gen/plug/_options.py, with the report flavour of gramps/gen/plug/report/_options.py.
//!
//! Gramps has a base collection and parser, then report and document subclasses that add the paper, style and output settings. Here one [`OptionListCollection`] has a [`Flavour`]: `Plain` is the base class, `Report` the report subclass (`report_options.xml`, with its `<last-common>` settings), `Doc` the document options subclass. [`OptionList`] always has the report fields, which the other flavours leave untouched.
//!
//! Deviations (`port/notes.md`, M8): the files are read with `saga_calc::minixml`; a value the report parser cannot convert (`int("x")`, a margin number out of range) is returned as an error where Gramps lets the exception escape; the message Gramps prints to standard error for an unknown saved option is returned by [`OptionHandler::new`].

use indexmap::IndexMap;
use saga_calc::cast;
use saga_calc::minixml::{self, Event};
use saga_calc::pyvalue::PyValue;

use crate::docgen::PAPER_PORTRAIT;
use crate::{escxml, quoteattr, tr};

/// The `docclass` names of Gramps' document generators (gramps/plugins/docgen/docgen.gpr.py), which `get_docgen_names` lists: the saved `docgen-option`s of the options files name them.
pub const GRAMPS_DOCGEN_NAMES: [&str; 9] = [
    "AsciiDoc",
    "GtkPrint",
    "HtmlDoc",
    "LaTeXDoc",
    "ODFDoc",
    "PdfDoc",
    "PsDoc",
    "RTFDoc",
    "SvgDrawDoc",
];

/// `OptionList`: the saved options of one module, and the report settings of `report/_options.py`'s subclass.
#[derive(Debug, Clone)]
pub struct OptionList {
    pub options: IndexMap<String, PyValue>,
    pub style_name: Option<String>,
    pub paper_metric: Option<i64>,
    pub paper_name: Option<String>,
    pub orientation: Option<i64>,
    pub custom_paper_size: Vec<f64>,
    pub margins: Vec<f64>,
    pub format_name: Option<String>,
    pub css_filename: Option<String>,
    pub output: Option<String>,
}

impl Default for OptionList {
    fn default() -> Self {
        OptionList {
            options: IndexMap::new(),
            style_name: None,
            paper_metric: None,
            paper_name: None,
            orientation: None,
            custom_paper_size: vec![29.7, 21.0],
            margins: vec![2.54; 4],
            format_name: None,
            css_filename: None,
            output: None,
        }
    }
}

impl OptionList {
    pub fn new() -> Self {
        OptionList::default()
    }
    pub fn set_options(&mut self, options: IndexMap<String, PyValue>) {
        self.options = options;
    }
    pub fn get_options(&self) -> &IndexMap<String, PyValue> {
        &self.options
    }
    pub fn set_option(&mut self, name: &str, value: PyValue) {
        self.options.insert(name.to_owned(), value);
    }
    pub fn remove_option(&mut self, name: &str) {
        self.options.shift_remove(name);
    }
    pub fn get_option(&self, name: &str) -> Option<&PyValue> {
        self.options.get(name)
    }
}

/// The settings of `<last-common>`: those the last report used, the defaults of the next.
#[derive(Debug, Clone, PartialEq)]
pub struct LastCommon {
    pub default_style_name: String,
    pub default_paper_metric: i64,
    pub default_paper_name: String,
    pub default_orientation: i64,
    pub default_css_filename: String,
    pub default_custom_paper_size: Vec<f64>,
    pub default_margins: Vec<f64>,
    pub default_format_name: String,
    pub last_paper_metric: i64,
    pub last_paper_name: String,
    pub last_orientation: i64,
    pub last_custom_paper_size: Vec<f64>,
    pub last_margins: Vec<f64>,
    pub last_css_filename: String,
    pub last_format_name: String,
}

impl LastCommon {
    /// `init_common` of the report collection, with the preferences `preferences.paper-metric` and `preferences.paper-preference`.
    pub fn new(paper_metric: i64, paper_name: &str) -> Self {
        LastCommon {
            default_style_name: "default".to_owned(),
            default_paper_metric: paper_metric,
            default_paper_name: paper_name.to_owned(),
            default_orientation: PAPER_PORTRAIT,
            default_css_filename: String::new(),
            default_custom_paper_size: vec![29.7, 21.0],
            default_margins: vec![2.54; 4],
            default_format_name: "print".to_owned(),
            last_paper_metric: paper_metric,
            last_paper_name: paper_name.to_owned(),
            last_orientation: PAPER_PORTRAIT,
            last_custom_paper_size: vec![29.7, 21.0],
            last_margins: vec![2.54; 4],
            last_css_filename: String::new(),
            last_format_name: "print".to_owned(),
        }
    }

    /// `init_common` with the values of Saga's preferences.
    pub fn from_config() -> Self {
        let config = saga_calc::config::config();
        let metric = config
            .get("preferences.paper-metric")
            .ok()
            .and_then(|v| v.as_int())
            .unwrap_or(0);
        let name = config
            .get("preferences.paper-preference")
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "Letter".to_owned());
        LastCommon::new(metric, &name)
    }

    /// `set_last_margin(pos, value)`.
    fn set_last_margin(&mut self, pos: i64, value: f64) -> Result<(), String> {
        let slot = usize::try_from(pos)
            .ok()
            .and_then(|i| self.last_margins.get_mut(i))
            .ok_or_else(|| "IndexError: list assignment index out of range".to_owned())?;
        *slot = value;
        Ok(())
    }
}

/// Which class of collection.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // one per collection
pub enum Flavour {
    /// gramps/gen/plug/_options.py's `OptionListCollection`.
    Plain,
    /// `report/_options.py`'s `OptionListCollection`.
    Report(LastCommon),
    /// `DocOptionListCollection`.
    Doc,
}

/// `OptionListCollection`: the saved options of every module, read from and written to one file.
#[derive(Debug, Clone)]
pub struct OptionListCollection {
    pub filename: String,
    pub option_list_map: IndexMap<String, OptionList>,
    pub docgen_names: Vec<String>,
    pub flavour: Flavour,
}

/// `os.path.expanduser`.
fn expanduser(path: &str) -> String {
    if let Some(rest) = path.strip_prefix('~') {
        if rest.is_empty() || rest.starts_with('/') {
            if let Ok(home) = std::env::var("HOME") {
                return format!("{home}{rest}");
            }
        }
    }
    path.to_owned()
}

impl OptionListCollection {
    /// `OptionListCollection(filename)`: read the file if it exists. A file that is not well formed keeps what was read before the error, as Gramps' SAX handler does.
    pub fn new(filename: &str, flavour: Flavour, docgen_names: &[&str]) -> Result<Self, String> {
        let mut collection = OptionListCollection {
            filename: expanduser(filename),
            option_list_map: IndexMap::new(),
            docgen_names: docgen_names.iter().map(|s| (*s).to_owned()).collect(),
            flavour,
        };
        if let Ok(text) = std::fs::read_to_string(&collection.filename) {
            collection.parse_text(&text)?;
        }
        Ok(collection)
    }

    pub fn get_option_list_map(&self) -> &IndexMap<String, OptionList> {
        &self.option_list_map
    }
    pub fn get_option_list(&self, name: &str) -> Option<&OptionList> {
        self.option_list_map.get(name)
    }
    pub fn get_module_names(&self) -> Vec<String> {
        self.option_list_map.keys().cloned().collect()
    }
    pub fn set_option_list(&mut self, name: &str, option_list: OptionList) {
        self.option_list_map.insert(name.to_owned(), option_list);
    }

    /// `save`: write the file.
    pub fn save(&self) -> std::io::Result<()> {
        std::fs::write(&self.filename, self.to_xml())
    }

    /// The text `save` writes.
    pub fn to_xml(&self) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<options>\n");
        self.write_common(&mut out);
        let mut modules = self.get_module_names();
        modules.sort();
        for module_name in modules {
            let option_list = &self.option_list_map[&module_name];
            let mut module_docgen_opts: IndexMap<&str, Vec<(String, String)>> = self
                .docgen_names
                .iter()
                .map(|name| (name.as_str(), Vec::new()))
                .collect();
            out += &format!("<module name={}>\n", quoteattr(&module_name));
            let mut names: Vec<&String> = option_list.options.keys().collect();
            names.sort();
            for option_name in names {
                let option_data = &option_list.options[option_name];
                match option_data {
                    PyValue::List(items) | PyValue::Tuple(items) => {
                        let docgen = items
                            .first()
                            .and_then(|first| first.as_str())
                            .filter(|first| self.docgen_names.iter().any(|name| name == first));
                        if let Some(docgen) = docgen {
                            let value = items.get(1).map(|v| v.py_str()).unwrap_or_default();
                            if let Some(opts) = module_docgen_opts.get_mut(docgen) {
                                opts.push((option_name.clone(), value));
                            }
                        } else {
                            out += &format!(
                                "  <option name={} value=\"\" length=\"{}\">\n",
                                quoteattr(option_name),
                                items.len()
                            );
                            for (list_index, list_data) in items.iter().enumerate() {
                                out += &format!(
                                    "    <listitem number=\"{list_index}\" value={}/>\n",
                                    quoteattr(&list_data.py_str())
                                );
                            }
                            out += "  </option>\n";
                        }
                    }
                    _ => {
                        out += &format!(
                            "  <option name={} value={}/>\n",
                            quoteattr(option_name),
                            quoteattr(&option_data.py_str())
                        );
                    }
                }
            }
            for (docgen_name, data) in &module_docgen_opts {
                for (name, value) in data {
                    out += &format!(
                        "  <docgen-option docgen={} name={} value={}/>\n",
                        quoteattr(docgen_name),
                        quoteattr(name),
                        quoteattr(value)
                    );
                }
            }
            self.write_module_common(&mut out, option_list);
            out += "</module>\n";
        }
        out += "</options>\n";
        out
    }

    /// `write_common`: the report flavour writes the settings that differ from the defaults.
    fn write_common(&self, out: &mut String) {
        let Flavour::Report(c) = &self.flavour else {
            return;
        };
        *out += "<last-common>\n";
        if c.last_paper_metric != c.default_paper_metric {
            *out += &format!("  <metric value=\"{}\"/>\n", c.last_paper_metric);
        }
        if c.last_custom_paper_size != c.default_custom_paper_size {
            *out += &format!(
                "  <size value=\"{:.6} {:.6}\"/>\n",
                c.last_custom_paper_size[0], c.last_custom_paper_size[1]
            );
        }
        if c.last_paper_name != c.default_paper_name {
            *out += &format!("  <paper name=\"{}\"/>\n", escxml(&c.last_paper_name));
        }
        if c.last_css_filename != c.default_css_filename {
            *out += &format!("  <css name=\"{}\"/>\n", escxml(&c.last_css_filename));
        }
        if c.last_format_name != c.default_format_name {
            *out += &format!("  <format name=\"{}\"/>\n", escxml(&c.last_format_name));
        }
        if c.last_orientation != c.default_orientation {
            *out += &format!("  <orientation value=\"{}\"/>\n", c.last_orientation);
        }
        *out += "</last-common>\n";
    }

    /// `write_module_common`: the report flavour writes the module's report settings.
    fn write_module_common(&self, out: &mut String, option_list: &OptionList) {
        if !matches!(self.flavour, Flavour::Report(_)) {
            return;
        }
        if let Some(format_name) = option_list.format_name.as_deref().filter(|s| !s.is_empty()) {
            *out += &format!("  <format name=\"{}\"/>\n", escxml(format_name));
            if format_name == "html" {
                if let Some(css) = option_list
                    .css_filename
                    .as_deref()
                    .filter(|s| !s.is_empty())
                {
                    *out += &format!("  <css name=\"{}\"/>\n", escxml(css));
                }
            } else {
                if let Some(paper) = option_list.paper_name.as_deref().filter(|s| !s.is_empty()) {
                    *out += &format!("  <paper name=\"{}\"/>\n", escxml(paper));
                }
                if let Some(orientation) = option_list.orientation {
                    *out += &format!("  <orientation value=\"{orientation}\"/>\n");
                }
                if let Some(metric) = option_list.paper_metric {
                    *out += &format!("  <metric value=\"{metric}\"/>\n");
                }
                if !option_list.custom_paper_size.is_empty() {
                    let size = &option_list.custom_paper_size;
                    *out += &format!("  <size value=\"{:.6} {:.6}\"/>\n", size[0], size[1]);
                }
                for (pos, margin) in option_list.margins.iter().enumerate() {
                    *out += &format!("  <margin number=\"{pos}\" value=\"{margin:.6}\"/>\n");
                }
            }
        }
        if let Some(style) = option_list.style_name.as_deref().filter(|s| !s.is_empty()) {
            *out += &format!("  <style name=\"{}\"/>\n", escxml(style));
        }
        if let Some(output) = option_list.output.as_deref().filter(|s| !s.is_empty()) {
            let base = output.rsplit('/').next().unwrap_or(output);
            *out += &format!("  <output name=\"{}\"/>\n", escxml(base));
        }
    }

    /// `parse`, on the text of the file.
    pub fn parse_text(&mut self, text: &str) -> Result<(), String> {
        let (events, _error) = minixml::events(text);
        let mut parser = OptionParser::default();
        for event in events {
            match event {
                Event::Start(tag, attrs) => parser.start_element(self, &tag, &attrs)?,
                Event::End(tag) => parser.end_element(self, &tag),
            }
        }
        Ok(())
    }
}

/// `OptionParser` and its report and document subclasses.
#[derive(Default)]
struct OptionParser {
    mname: Option<String>,
    option_list: Option<OptionList>,
    oname: Option<String>,
    odict: IndexMap<String, PyValue>,
    an_o: Option<PyValue>,
    common: bool,
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Result<&'a str, String> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .ok_or_else(|| format!("KeyError: '{name}'"))
}

fn int(text: &str) -> Result<i64, String> {
    match cast::convert(&PyValue::Int(0), text) {
        Ok(PyValue::Int(value)) => Ok(value),
        _ => Err(format!(
            "ValueError: invalid literal for int() with base 10: '{text}'"
        )),
    }
}

fn float(text: &str) -> Result<f64, String> {
    match cast::convert(&PyValue::Float(0.0), text) {
        Ok(PyValue::Float(value)) => Ok(value),
        _ => Err(format!(
            "ValueError: could not convert string to float: '{text}'"
        )),
    }
}

impl OptionParser {
    fn list(&mut self) -> Result<&mut OptionList, String> {
        self.option_list
            .as_mut()
            .ok_or_else(|| "AttributeError: 'NoneType' object".to_owned())
    }

    fn start_element(
        &mut self,
        collection: &mut OptionListCollection,
        tag: &str,
        attrs: &[(String, String)],
    ) -> Result<(), String> {
        let report = matches!(collection.flavour, Flavour::Report(_));
        let doc = matches!(collection.flavour, Flavour::Doc);
        if report {
            match tag {
                "last-common" => {
                    self.common = true;
                    return Ok(());
                }
                "docgen-option" => {
                    if !self.common {
                        self.docgen_option(attrs)?;
                    }
                    return Ok(());
                }
                "style" => {
                    let name = attr(attrs, "name")?.to_owned();
                    self.list()?.style_name = Some(name);
                    return Ok(());
                }
                "paper" | "css" | "format" => {
                    let name = attr(attrs, "name")?.to_owned();
                    if self.common {
                        if let Flavour::Report(c) = &mut collection.flavour {
                            match tag {
                                "paper" => c.last_paper_name = name,
                                // Gramps' `set_last_css_filename` sets `last_css_name`, a typo: the CSS file name is not read back.
                                "css" => {}
                                _ => c.last_format_name = name,
                            }
                        }
                    } else {
                        let list = self.list()?;
                        match tag {
                            "paper" => list.paper_name = Some(name),
                            "css" => list.css_filename = Some(name),
                            _ => list.format_name = Some(name),
                        }
                    }
                    return Ok(());
                }
                "orientation" | "metric" => {
                    let value = int(attr(attrs, "value")?)?;
                    if self.common {
                        if let Flavour::Report(c) = &mut collection.flavour {
                            if tag == "orientation" {
                                c.last_orientation = value;
                            } else {
                                c.last_paper_metric = value;
                            }
                        }
                    } else {
                        let list = self.list()?;
                        if tag == "orientation" {
                            list.orientation = Some(value);
                        } else {
                            list.paper_metric = Some(value);
                        }
                    }
                    return Ok(());
                }
                "size" => {
                    let text = attr(attrs, "value")?;
                    let parts: Vec<&str> = text.split_whitespace().collect();
                    if parts.len() != 2 {
                        return Err(format!(
                            "ValueError: expected 2 values to unpack, got {}",
                            parts.len()
                        ));
                    }
                    let size = vec![float(parts[0])?, float(parts[1])?];
                    if self.common {
                        if let Flavour::Report(c) = &mut collection.flavour {
                            c.last_custom_paper_size = size;
                        }
                    } else {
                        self.list()?.custom_paper_size = size;
                    }
                    return Ok(());
                }
                "margin" => {
                    let pos = int(attr(attrs, "number")?)?;
                    let value = float(attr(attrs, "value")?)?;
                    if self.common {
                        if let Flavour::Report(c) = &mut collection.flavour {
                            c.set_last_margin(pos, value)?;
                        }
                    } else {
                        let slot = usize::try_from(pos)
                            .ok()
                            .and_then(|i| self.list().ok()?.margins.get_mut(i))
                            .ok_or_else(|| {
                                "IndexError: list assignment index out of range".to_owned()
                            })?;
                        *slot = value;
                    }
                    return Ok(());
                }
                "output" => {
                    if !self.common {
                        let name = attr(attrs, "name")?.to_owned();
                        self.list()?.output = Some(name);
                    }
                    return Ok(());
                }
                _ => {}
            }
        } else if doc && tag == "docgen-option" {
            return self.docgen_option(attrs);
        }
        match tag {
            "report" | "module" => {
                self.mname = Some(attr(attrs, "name")?.to_owned());
                self.option_list = Some(OptionList::new());
                self.odict = IndexMap::new();
            }
            "option" => {
                self.oname = Some(attr(attrs, "name")?.to_owned());
                if attrs.iter().any(|(k, _)| k == "length") {
                    self.an_o = Some(PyValue::List(Vec::new()));
                } else {
                    self.an_o = Some(PyValue::Str(attr(attrs, "value")?.to_owned()));
                }
            }
            "listitem" => {
                let value = attr(attrs, "value")?.to_owned();
                match self.an_o.as_mut() {
                    Some(PyValue::List(items)) => items.push(PyValue::Str(value)),
                    _ => {
                        return Err("AttributeError: 'str' object has no attribute 'append'".into());
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn docgen_option(&mut self, attrs: &[(String, String)]) -> Result<(), String> {
        self.oname = Some(attr(attrs, "name")?.to_owned());
        self.an_o = Some(PyValue::List(vec![
            PyValue::Str(attr(attrs, "docgen")?.to_owned()),
            PyValue::Str(attr(attrs, "value")?.to_owned()),
        ]));
        Ok(())
    }

    fn end_element(&mut self, collection: &mut OptionListCollection, tag: &str) {
        let report = matches!(collection.flavour, Flavour::Report(_));
        let doc = matches!(collection.flavour, Flavour::Doc);
        if report && tag == "last-common" {
            self.common = false;
            return;
        }
        match tag {
            "option" => self.store_option(),
            "docgen-option" if report || doc => self.store_option(),
            "report" | "module" => {
                if let (Some(name), Some(mut list)) = (self.mname.clone(), self.option_list.take())
                {
                    list.set_options(std::mem::take(&mut self.odict));
                    collection.set_option_list(&name, list.clone());
                    self.option_list = Some(list);
                }
            }
            _ => {}
        }
    }

    fn store_option(&mut self) {
        if let (Some(name), Some(value)) = (self.oname.clone(), self.an_o.clone()) {
            self.odict.insert(name, value);
        }
    }
}

/// `get_type_converter(default)(saved)`: the saved value converted to the type of the default, as Python's `str`, `int`, `float`, `cast_to_bool` and `list` do on a string or on a list; `None` where Python raises `ValueError` or `TypeError`.
pub fn convert_saved(default: &PyValue, saved: &PyValue) -> Option<PyValue> {
    let converter = cast::get_type_converter(default)?;
    match saved {
        PyValue::Str(text) => converter.apply(text).ok(),
        PyValue::List(_) | PyValue::Tuple(_) => match converter {
            cast::Converter::Str => Some(PyValue::Str(saved.py_str())),
            cast::Converter::Bool => Some(PyValue::Bool(false)),
            cast::Converter::List => Some(match saved {
                PyValue::Tuple(items) => PyValue::List(items.clone()),
                other => other.clone(),
            }),
            cast::Converter::Int | cast::Converter::Float => None,
        },
        _ => None,
    }
}

/// `OptionHandler` (gramps/gen/plug/_options.py) with the report subclass's settings (`report/_options.py`): the options of one module, their defaults, and the saved values read from the collection.
#[derive(Debug, Clone)]
pub struct OptionHandler {
    pub module_name: String,
    pub default_options_dict: IndexMap<String, PyValue>,
    pub options_dict: IndexMap<String, PyValue>,
    pub option_list_collection: OptionListCollection,
    pub saved_option_list: OptionList,
    pub person_id: Option<String>,
    /// The report settings (`init_common` of the report handler).
    pub output: Option<String>,
    pub style_name: String,
    pub paper_metric: i64,
    pub paper_name: String,
    pub orientation: i64,
    pub custom_paper_size: Vec<f64>,
    pub css_filename: String,
    pub margins: Vec<f64>,
    pub format_name: String,
}

impl OptionHandler {
    /// `OptionHandler(module_name, options_dict, person_id)` on a collection: the saved values of the module replace the defaults they can be converted to. Returns the handler and the messages Gramps prints for saved options the module does not know.
    pub fn new(
        module_name: &str,
        options_dict: IndexMap<String, PyValue>,
        person_id: Option<&str>,
        collection: OptionListCollection,
    ) -> (Self, Vec<String>) {
        let common = match &collection.flavour {
            Flavour::Report(c) => c.clone(),
            _ => LastCommon::new(0, ""),
        };
        let saved = collection.get_option_list(module_name).cloned();
        let mut handler = OptionHandler {
            module_name: module_name.to_owned(),
            default_options_dict: options_dict.clone(),
            options_dict,
            saved_option_list: OptionList::new(),
            option_list_collection: collection,
            person_id: person_id.map(str::to_owned),
            output: None,
            style_name: common.default_style_name.clone(),
            paper_metric: common.last_paper_metric,
            paper_name: common.last_paper_name.clone(),
            orientation: common.last_orientation,
            custom_paper_size: common.last_custom_paper_size.clone(),
            css_filename: common.last_css_filename.clone(),
            margins: common.last_margins.clone(),
            format_name: common.last_format_name.clone(),
        };
        let mut messages = Vec::new();
        match saved {
            Some(saved) => {
                handler.saved_option_list = saved;
                messages = handler.set_options();
            }
            None => {
                handler
                    .option_list_collection
                    .set_option_list(module_name, OptionList::new());
            }
        }
        (handler, messages)
    }

    fn is_doc(&self) -> bool {
        matches!(self.option_list_collection.flavour, Flavour::Doc)
    }

    fn is_report(&self) -> bool {
        matches!(self.option_list_collection.flavour, Flavour::Report(_))
    }

    /// `set_options`: convert the saved values; drop the unknown ones, with Gramps' message for those that are not document options. `DocOptionHandler.set_options` takes only the document options of the module.
    fn set_options(&mut self) -> Vec<String> {
        let docgen_names = self.option_list_collection.docgen_names.clone();
        let is_docgen = |data: &PyValue| match data {
            PyValue::List(items) => items
                .first()
                .and_then(|first| first.as_str())
                .is_some_and(|first| docgen_names.iter().any(|n| n == first)),
            _ => false,
        };
        let options = self.saved_option_list.options.clone();
        if self.is_doc() {
            for (option_name, option_data) in &options {
                if let (Some(default), true) =
                    (self.options_dict.get(option_name), is_docgen(option_data))
                {
                    if let PyValue::List(items) = option_data {
                        if let Some(value) = items.get(1).and_then(|v| convert_saved(default, v)) {
                            self.options_dict.insert(option_name.clone(), value);
                        }
                    }
                }
            }
            return Vec::new();
        }
        let mut bad_opts = Vec::new();
        for (option_name, option_data) in &options {
            let Some(default) = self.options_dict.get(option_name) else {
                bad_opts.push(option_name.clone());
                continue;
            };
            if let Some(value) = convert_saved(default, option_data) {
                self.options_dict.insert(option_name.clone(), value);
            }
        }
        let mut messages = Vec::new();
        for option_name in bad_opts {
            if !is_docgen(&options[&option_name]) {
                messages.push(
                    tr("Option '%(opt_name)s' is present in %(file)s\n  but is not known to the module.  Ignoring...")
                        .replace("%(opt_name)s", &option_name)
                        .replace("%(file)s", &self.option_list_collection.filename),
                );
            }
            self.saved_option_list.remove_option(&option_name);
        }
        self.set_common_options();
        messages
    }

    /// `set_common_options` of the report handler.
    fn set_common_options(&mut self) {
        if !self.is_report() {
            return;
        }
        let saved = &self.saved_option_list;
        if let Some(style) = saved.style_name.as_deref().filter(|s| !s.is_empty()) {
            self.style_name = style.to_owned();
        }
        if let Some(orientation) = saved.orientation {
            self.orientation = orientation;
        }
        if !saved.custom_paper_size.is_empty() {
            self.custom_paper_size = saved.custom_paper_size.clone();
        }
        if !saved.margins.is_empty() {
            self.margins = saved.margins.clone();
        }
        if let Some(css) = saved.css_filename.as_deref().filter(|s| !s.is_empty()) {
            self.css_filename = css.to_owned();
        }
        if let Some(metric) = saved.paper_metric {
            self.paper_metric = metric;
        }
        if let Some(paper) = saved.paper_name.as_deref().filter(|s| !s.is_empty()) {
            self.paper_name = paper.to_owned();
        }
        if let Some(format) = saved.format_name.as_deref().filter(|s| !s.is_empty()) {
            self.format_name = format.to_owned();
        }
        if let Some(output) = saved.output.as_deref().filter(|s| !s.is_empty()) {
            self.output = Some(output.to_owned());
        }
    }

    /// `save_options`: the base handler saves the values that differ from the defaults, the report handler every value; then the file is written.
    pub fn save_options(&mut self) -> std::io::Result<()> {
        let options: Vec<(String, PyValue)> = self
            .options_dict
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (option_name, option_data) in options {
            let same = self
                .default_options_dict
                .get(&option_name)
                .is_some_and(|default| default.py_eq(&option_data));
            if same && !self.is_report() {
                self.saved_option_list.remove_option(&option_name);
            } else {
                self.saved_option_list.set_option(&option_name, option_data);
            }
        }
        self.save_common_options();
        self.option_list_collection.save()
    }

    /// `save_common_options`: the report handler keeps its settings in the module's list and as the last used ones.
    fn save_common_options(&mut self) {
        if !self.is_report() {
            return;
        }
        let saved = &mut self.saved_option_list;
        saved.style_name = Some(self.style_name.clone());
        saved.output = self.output.clone();
        saved.orientation = Some(self.orientation);
        saved.custom_paper_size = self.custom_paper_size.clone();
        saved.margins = self.margins.clone();
        saved.paper_metric = Some(self.paper_metric);
        saved.paper_name = Some(self.paper_name.clone());
        saved.css_filename = Some(self.css_filename.clone());
        saved.format_name = Some(self.format_name.clone());
        let list = saved.clone();
        self.option_list_collection
            .set_option_list(&self.module_name, list);
        if let Flavour::Report(c) = &mut self.option_list_collection.flavour {
            c.last_orientation = self.orientation;
            c.last_custom_paper_size = self.custom_paper_size.clone();
            c.last_margins = self.margins.clone();
            c.last_paper_metric = self.paper_metric;
            c.last_paper_name = self.paper_name.clone();
            // Gramps' `set_last_css_filename` sets `last_css_name`: the last CSS file name never changes.
            c.last_format_name = self.format_name.clone();
        }
    }

    /// `get_stylesheet_savefile`: `<module>.xml` in the user data directory, the module name taken before its first comma.
    pub fn get_stylesheet_savefile(&self, user_data: &str) -> String {
        let module = self.module_name.split(',').next().unwrap_or("");
        format!("{}/{module}.xml", user_data.trim_end_matches('/'))
    }
}
