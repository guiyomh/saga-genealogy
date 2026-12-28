//! Port of gramps/gen/plug/report/_book.py, with the making of a book of `cl_book` (gramps/cli/plug/__init__.py) that the command line and the interface share.
//!
//! A [`Book`] is a list of [`BookItem`]s, each a report with its options and its style sheet; a [`BookList`] reads and writes the books of `books.xml` in the user data directory.
//!
//! Deviations (`port/notes.md`, M8):
//! - Gramps finds a book item's report and options class through its plugin manager; Saga's options classes read the database (a person by Gramps ID, the tree's tags), so the caller gives a maker ([`ItemMaker`]) that builds the item of a report id, and none for a report Saga does not make yet: the list stops there, as Gramps' parser stops at an item it cannot build.
//! - The file is read with `saga_calc::minixml`, which stops at the first error as the SAX parser does; a file that is not UTF-8 is not read (Gramps tries the system's encoding, UTF-8 on Saga's systems). The errors Gramps lets escape `parse` (a margin number out of range, an option outside an item) come back as [`BookList::new`]'s error.
//! - `Book(obj, exact_copy)` is not ported: it copies books in Gramps' book dialog; Saga's editor (`saga_app::reports::books`) changes the book itself.
//! - Gramps can lose books: quotes in a name make a file it cannot read, and it saves a list it read in part. Saga escapes the quotes, writes the file beside the old one before it takes its place, and says when the list is not whole ([`BookList::is_whole`]).
//! - A book has a look of Saga's own ([`Book::look`]), written in a `<theme>` element Gramps' parser passes over; a book without one is written as Gramps writes it.
//! - [`write_book`] writes the items one after the other; Gramps builds every report before it writes any, prints the error of one it cannot build and then fails on the missing report. Saga's reports are built as they are written, so either error stops the book with the item's name and the report's messages.

use crate::docgen::DocFormat;
use crate::registry::ReportClass;
use saga_calc::pyconv::PyException;
use std::collections::BTreeMap;

use indexmap::IndexMap;
use saga_calc::cast::{get_type_converter_by_name, type_name};
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::minixml::{self, Event};
use saga_calc::pyvalue::PyValue;
use saga_db::DbGeneric;

use super::ReportError;
use super::constants::book_categories;
use super::options::{OptionsClass, ReportOptions, report_collection};
use crate::docgen::{StyleSheet, StyleSheetList, TextDoc};
use crate::menu::Menu;
use crate::options::OptionListCollection;
use crate::registry::{self, PluginData};
use crate::themed::{BookLook, Records, Theme};
use crate::tr;

/// `_UNSUPPORTED`: the category of an item whose plugin is no longer supported. Every report Saga registers is supported.
pub fn unsupported() -> String {
    tr("Unsupported")
}

/// `BookItem`: one report of a book, with its options and the name of its style sheet.
pub struct BookItem {
    name: String,
    translated_name: String,
    category: String,
    /// `write_item`: the report's class, which the caller turns into the report.
    pub reportclass: ReportClass,
    /// The report's category (`CATEGORY_TEXT`, `CATEGORY_DRAW`).
    pub report_category: i64,
    /// The options class, which builds the menu and the default styles.
    pub class: Box<dyn OptionsClass>,
    /// `option_class`: the report's options.
    pub option_class: ReportOptions,
    /// The style sheet's name, `None` where Gramps' parser sets `None`.
    style_name: Option<String>,
}

impl BookItem {
    /// `BookItem(dbase, name)` for the registration `pdata` and its options class: the options are those of `MenuReportOptions(name, dbase)` with their saved values from `collection`. `None` for a category that is neither text nor graphics (`book_categories` has no such key). Returns the messages for unknown saved options as well.
    pub fn new(
        db_name: &str,
        pdata: &PluginData,
        class: Box<dyn OptionsClass>,
        collection: OptionListCollection,
    ) -> Option<(BookItem, Vec<String>)> {
        let category = book_categories()
            .into_iter()
            .find(|(c, _)| *c == pdata.category)?
            .1;
        let mut option_class = ReportOptions::menu_report(pdata.id, db_name, class.as_ref());
        let messages = option_class.load_previous_values(collection);
        Some((
            BookItem {
                name: pdata.id.to_owned(),
                translated_name: pdata.name(),
                category,
                reportclass: pdata.reportclass,
                report_category: pdata.category,
                class,
                option_class,
                style_name: Some("default".to_owned()),
            },
            messages,
        ))
    }

    /// `get_name`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `get_translated_name`.
    pub fn get_translated_name(&self) -> &str {
        &self.translated_name
    }

    /// `get_category`.
    pub fn get_category(&self) -> &str {
        &self.category
    }

    /// `set_style_name`.
    pub fn set_style_name(&mut self, style_name: Option<&str>) {
        self.style_name = style_name.map(str::to_owned);
    }

    /// `get_style_name`.
    pub fn get_style_name(&self) -> Option<&str> {
        self.style_name.as_deref()
    }

    /// `option_class.handler.options_dict`: the options the book keeps for this item.
    pub fn options_dict(&self) -> &IndexMap<String, PyValue> {
        match self.option_class.handler.as_ref() {
            Some(handler) => &handler.options_dict,
            None => &self.option_class.options_dict,
        }
    }

    /// `option_class.handler.options_dict.update(options)`. Gramps' handler and options share one dictionary; Saga keeps both.
    pub fn update_options(&mut self, options: &IndexMap<String, PyValue>) {
        for (name, value) in options {
            if let Some(handler) = self.option_class.handler.as_mut() {
                handler.options_dict.insert(name.clone(), value.clone());
            }
            self.option_class
                .options_dict
                .insert(name.clone(), value.clone());
        }
    }

    /// The first part of `cl_book`'s loop: each option the book keeps for the item is given to its menu option.
    pub fn apply_options(&mut self) {
        let options: Vec<(String, PyValue)> = self
            .options_dict()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (name, value) in options {
            if self.option_class.menu.get_option_by_name(&name).is_some() {
                self.option_class.menu.set_value(&name, value);
            }
        }
    }
}

/// `BookItem(dbase, name)` for the book items Saga makes: the report registered as a book item under `name`, with its options and their values saved in `options_file` (`report_options.xml`). `None` for a report Saga does not make, which stops the reading of the book list as an unknown item stops Gramps'.
pub fn book_item(database: &DbGeneric, name: &str, options_file: &str) -> Option<BookItem> {
    let pdata = registry::get_reg_bookitems()
        .into_iter()
        .find(|p| p.id == name && p.implemented())?;
    let class = registry::options_class(database, pdata)?;
    let db_name = database.get_dbname().unwrap_or_default();
    let collection = report_collection(options_file).ok()?;
    BookItem::new(&db_name, pdata, class, collection).map(|(item, _)| item)
}

/// `Book`: a named list of items, the tree it was made for, and the paper settings of the book dialog.
#[derive(Default)]
pub struct Book {
    name: String,
    dbname: String,
    paper_name: Option<String>,
    paper_orientation: Option<i64>,
    paper_metric: Option<i64>,
    paper_custom_size: Option<Vec<f64>>,
    paper_margins: Option<Vec<f64>>,
    paper_format: Option<String>,
    paper_output: Option<String>,
    item_list: Vec<BookItem>,
    /// The look of the pages in PDF, Saga's own; `None` for the look of Saga's other reports.
    pub look: Option<BookLook>,
}

impl Book {
    /// `Book()`: an empty book.
    pub fn new() -> Self {
        Book::default()
    }

    /// `set_name`.
    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_owned();
    }

    /// `get_name`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `get_dbname`.
    pub fn get_dbname(&self) -> &str {
        &self.dbname
    }

    /// `set_dbname`.
    pub fn set_dbname(&mut self, name: &str) {
        self.dbname = name.to_owned();
    }

    /// `clear`.
    pub fn clear(&mut self) {
        self.item_list.clear();
    }

    /// `append_item`.
    pub fn append_item(&mut self, item: BookItem) {
        self.item_list.push(item);
    }

    /// `insert_item`.
    pub fn insert_item(&mut self, index: usize, item: BookItem) {
        self.item_list.insert(index, item);
    }

    /// `pop_item`.
    pub fn pop_item(&mut self, index: usize) -> BookItem {
        self.item_list.remove(index)
    }

    /// `get_item`.
    pub fn get_item(&self, index: usize) -> &BookItem {
        &self.item_list[index]
    }

    /// `set_item`.
    pub fn set_item(&mut self, index: usize, item: BookItem) {
        self.item_list[index] = item;
    }

    /// `get_item_list`.
    pub fn get_item_list(&self) -> &[BookItem] {
        &self.item_list
    }

    /// The items, to be changed.
    pub fn get_item_list_mut(&mut self) -> &mut [BookItem] {
        &mut self.item_list
    }

    /// `set_paper_name`.
    pub fn set_paper_name(&mut self, paper_name: &str) {
        self.paper_name = Some(paper_name.to_owned());
    }

    /// `get_paper_name`.
    pub fn get_paper_name(&self) -> Option<&str> {
        self.paper_name.as_deref()
    }

    /// `set_orientation`.
    pub fn set_orientation(&mut self, orientation: i64) {
        self.paper_orientation = Some(orientation);
    }

    /// `get_orientation`.
    pub fn get_orientation(&self) -> Option<i64> {
        self.paper_orientation
    }

    /// `set_paper_metric`.
    pub fn set_paper_metric(&mut self, paper_metric: i64) {
        self.paper_metric = Some(paper_metric);
    }

    /// `get_paper_metric`.
    pub fn get_paper_metric(&self) -> Option<i64> {
        self.paper_metric
    }

    /// `set_custom_paper_size`.
    pub fn set_custom_paper_size(&mut self, paper_size: Vec<f64>) {
        self.paper_custom_size = Some(paper_size);
    }

    /// `get_custom_paper_size`.
    pub fn get_custom_paper_size(&self) -> Option<&[f64]> {
        self.paper_custom_size.as_deref()
    }

    /// `set_margins`.
    pub fn set_margins(&mut self, margins: Vec<f64>) {
        self.paper_margins = Some(margins);
    }

    /// `get_margins`.
    pub fn get_margins(&self) -> Option<Vec<f64>> {
        self.paper_margins.clone()
    }

    /// `set_margin`.
    pub fn set_margin(&mut self, pos: usize, value: f64) {
        if let Some(margins) = self.paper_margins.as_mut() {
            margins[pos] = value;
        }
    }

    /// `get_margin`.
    pub fn get_margin(&self, pos: usize) -> Option<f64> {
        self.paper_margins.as_ref()?.get(pos).copied()
    }

    /// `set_format_name`.
    pub fn set_format_name(&mut self, format_name: &str) {
        self.paper_format = Some(format_name.to_owned());
    }

    /// `get_format_name`.
    pub fn get_format_name(&self) -> Option<&str> {
        self.paper_format.as_deref()
    }

    /// `set_output`.
    pub fn set_output(&mut self, output: &str) {
        self.paper_output = Some(output.to_owned());
    }

    /// `get_output`.
    pub fn get_output(&self) -> Option<&str> {
        self.paper_output.as_deref()
    }
}

/// What builds the item of a report id, as Gramps' `BookItem(dbase, name)` finds it among the plugins registered as book items: `None` for an id Saga does not make as a book item.
pub type ItemMaker<'a> = dyn Fn(&str) -> Option<BookItem> + 'a;

/// `BookList`: the books of an XML file, by name.
pub struct BookList {
    /// `file`: the file's path.
    pub file: String,
    bookmap: BTreeMap<String, Book>,
    needs_saving: Option<bool>,
    /// The file was missing, or read to its end without an error.
    whole: bool,
}

impl BookList {
    /// `BookList(filename, dbase)`: the books of `filename` in the user data directory. A file that is missing or that cannot be read gives the books read before the error, as Gramps' `parse` does; the errors Gramps lets escape are returned.
    pub fn new(filename: &str, make_item: &ItemMaker) -> Result<Self, PyException> {
        let user_data = &saga_calc::config::user_dirs().user_data;
        let file = std::path::Path::new(user_data)
            .join(filename)
            .to_string_lossy()
            .into_owned();
        let mut list = BookList {
            file,
            bookmap: BTreeMap::new(),
            needs_saving: None,
            whole: true,
        };
        match std::fs::read_to_string(&list.file) {
            Ok(text) => list.parse_text(&text, make_item)?,
            Err(e) => list.whole = e.kind() == std::io::ErrorKind::NotFound,
        }
        Ok(list)
    }

    /// An empty list, written to `file` by [`BookList::save`].
    pub fn empty(file: &str) -> Self {
        BookList {
            file: file.to_owned(),
            bookmap: BTreeMap::new(),
            needs_saving: None,
            whole: true,
        }
    }

    /// Whether every book of the file was read (Saga): a list that is not whole, saved, loses the books after the error. Gramps says nothing and loses them.
    pub fn is_whole(&self) -> bool {
        self.whole
    }

    /// `delete_book`.
    pub fn delete_book(&mut self, name: &str) {
        self.bookmap.remove(name);
    }

    /// `get_book`.
    pub fn get_book(&self, name: &str) -> Option<&Book> {
        self.bookmap.get(name)
    }

    /// The book of `name`, to be changed or made.
    pub fn get_book_mut(&mut self, name: &str) -> Option<&mut Book> {
        self.bookmap.get_mut(name)
    }

    /// Take the book of `name` out of the list.
    pub fn take_book(&mut self, name: &str) -> Option<Book> {
        self.bookmap.remove(name)
    }

    /// `get_book_names`: the names, sorted.
    pub fn get_book_names(&self) -> Vec<String> {
        self.bookmap.keys().cloned().collect()
    }

    /// `set_book`.
    pub fn set_book(&mut self, name: &str, book: Book) {
        self.bookmap.insert(name.to_owned(), book);
    }

    /// `set_needs_saving`.
    pub fn set_needs_saving(&mut self, needs_saving: bool) {
        self.needs_saving = Some(needs_saving);
    }

    /// `get_needs_saving`.
    pub fn get_needs_saving(&self) -> Option<bool> {
        self.needs_saving
    }

    /// `save`: the list written to its file, through a file beside it that takes its place once written, so that a failure keeps the books (Gramps writes over the file).
    pub fn save(&self) -> std::io::Result<()> {
        if let Some(folder) = std::path::Path::new(&self.file).parent() {
            std::fs::create_dir_all(folder)?;
        }
        let part = format!("{}.part", self.file);
        std::fs::write(&part, self.to_xml())?;
        std::fs::rename(&part, &self.file)
    }

    /// The text `save` writes.
    pub fn to_xml(&self) -> String {
        let mut b_f = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<booklist>\n");
        for (name, book) in &self.bookmap {
            let dbname = escape_attr(book.get_dbname());
            b_f += &format!(
                "  <book name=\"{}\" database=\"{dbname}\">\n",
                escape_attr(name)
            );
            for item in book.get_item_list() {
                b_f += &format!(
                    "    <item name=\"{}\" trans_name=\"{}\">\n",
                    item.get_name(),
                    item.get_translated_name()
                );
                let options = item.options_dict();
                let mut names: Vec<&String> = options.keys().collect();
                names.sort();
                for option_name in names {
                    match &options[option_name] {
                        PyValue::List(values) | PyValue::Tuple(values) => {
                            b_f += &format!(
                                "      <option name=\"{}\" value=\"\" length=\"{}\">\n",
                                escape(option_name),
                                values.len()
                            );
                            for (list_index, v) in values.iter().enumerate() {
                                b_f += &format!(
                                    "        <listitem number=\"{list_index}\" type=\"{}\" value=\"{}\"/>\n",
                                    type_name(v),
                                    escape_attr(&v.py_str())
                                );
                            }
                            b_f += "      </option>\n";
                        }
                        option_value => {
                            b_f += &format!(
                                "      <option name=\"{}\" type=\"{}\" value=\"{}\"/>\n",
                                escape(option_name),
                                type_name(option_value),
                                escape_attr(&option_value.py_str())
                            );
                        }
                    }
                }
                let style = item.get_style_name().unwrap_or("None");
                b_f += &format!("      <style name=\"{style}\"/>\n");
                b_f += "    </item>\n";
            }
            if let Some(look) = &book.look {
                b_f += &format!(
                    "    <theme name=\"{}\" map=\"{}\" records=\"{}\"/>\n",
                    look.theme.id(),
                    i64::from(look.map),
                    look.records.id()
                );
            }
            if let Some(paper) = book.get_paper_name().filter(|p| !p.is_empty()) {
                b_f += &format!("    <paper name=\"{paper}\"/>\n");
            }
            if let Some(orientation) = book.get_orientation() {
                b_f += &format!("    <orientation value=\"{orientation}\"/>\n");
            }
            if let Some(metric) = book.get_paper_metric() {
                b_f += &format!("    <metric value=\"{metric}\"/>\n");
            }
            if let Some(size) = book.get_custom_paper_size().filter(|s| !s.is_empty()) {
                b_f += &format!(
                    "    <size value=\"{:.6} {:.6}\"/>\n",
                    size[0],
                    size.get(1).copied().unwrap_or_default()
                );
            }
            if let Some(margins) = book.get_margins().filter(|m| !m.is_empty()) {
                for (pos, margin) in margins.iter().enumerate() {
                    b_f += &format!("    <margin number=\"{pos}\" value=\"{margin:.6}\"/>\n");
                }
            }
            if let Some(format) = book.get_format_name().filter(|f| !f.is_empty()) {
                b_f += &format!("    <format name=\"{format}\"/>\n");
            }
            if let Some(output) = book.get_output().filter(|o| !o.is_empty()) {
                b_f += &format!("    <output name=\"{}\"/>\n", escape_attr(output));
            }
            b_f += "  </book>\n";
        }
        b_f += "</booklist>\n";
        b_f
    }

    /// `parse`, on the text of the file: the books are set as their end tags are read; at the first error Gramps' `parse` catches (`IOError`, `ValueError`, `SAXParseException`, `KeyError`, `AttributeError`) the books read so far stay and `Ok` is returned; an error Gramps lets escape is returned as its exception's name.
    pub fn parse_text(&mut self, text: &str, make_item: &ItemMaker) -> Result<(), PyException> {
        let (events, error) = minixml::events(text);
        self.whole = false;
        let mut parser = BookParser::default();
        for event in events {
            let result = match event {
                Event::Start(tag, attrs) => parser.start_element(&tag, &attrs, make_item),
                Event::End(tag) => parser.end_element(self, &tag),
            };
            match result {
                Ok(()) => {}
                Err(ParseError::Caught) => return Ok(()),
                Err(ParseError::Escapes(name)) => return Err(name.into()),
            }
        }
        self.whole = error.is_none();
        Ok(())
    }
}

/// `xml.sax.saxutils.escape`: `&`, `<` and `>`.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// [`escape`], and `"`. Gramps escapes the quotes of the option values only: a book whose name, tree or output has one makes a file that cannot be read again, which loses the books from there on; Saga escapes them everywhere.
fn escape_attr(text: &str) -> String {
    escape(text).replace('"', "&quot;")
}

/// How an error of the parser ends `parse`.
enum ParseError {
    /// An exception `parse` catches: the books read so far stay.
    Caught,
    /// An exception that escapes `parse`, by its name.
    Escapes(String),
}

/// `BookParser`.
#[derive(Default)]
struct BookParser {
    book: Option<Book>,
    item: Option<BookItem>,
    option: Option<IndexMap<String, PyValue>>,
    an_opt_name: Option<String>,
    an_opt_value: Option<PyValue>,
    style: Option<String>,
    bname: Option<String>,
    b_p_name: Option<String>,
    b_p_orient: Option<i64>,
    b_p_metric: Option<i64>,
    b_p_size: Option<Vec<f64>>,
    b_p_margins: Option<Vec<f64>>,
    b_p_format: Option<String>,
    b_p_output: Option<String>,
    look: Option<BookLook>,
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Result<&'a str, ParseError> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .ok_or(ParseError::Caught)
}

fn int(text: &str) -> Result<i64, ParseError> {
    match get_type_converter_by_name("int").apply(text) {
        Ok(PyValue::Int(value)) => Ok(value),
        _ => Err(ParseError::Caught),
    }
}

fn float(text: &str) -> Result<f64, ParseError> {
    match get_type_converter_by_name("float").apply(text) {
        Ok(PyValue::Float(value)) => Ok(value),
        _ => Err(ParseError::Caught),
    }
}

fn convert(type_attr: &str, text: &str) -> Result<PyValue, ParseError> {
    get_type_converter_by_name(type_attr)
        .apply(text)
        .map_err(|_| ParseError::Caught)
}

impl BookParser {
    fn start_element(
        &mut self,
        tag: &str,
        attrs: &[(String, String)],
        make_item: &ItemMaker,
    ) -> Result<(), ParseError> {
        match tag {
            "book" => {
                let mut book = Book::new();
                let bname = attr(attrs, "name")?;
                book.set_name(bname);
                book.set_dbname(attr(attrs, "database")?);
                self.bname = Some(bname.to_owned());
                self.book = Some(book);
                self.b_p_name = None;
                self.b_p_orient = None;
                self.b_p_metric = None;
                self.b_p_size = None;
                self.b_p_margins = None;
                self.b_p_format = None;
                self.b_p_output = None;
                self.look = None;
            }
            // An unknown theme (of a later Saga) leaves the book its plain look.
            "theme" => {
                self.look = Theme::from_id(attr(attrs, "name")?).map(|theme| BookLook {
                    theme,
                    map: attr(attrs, "map").is_ok_and(|v| v == "1"),
                    records: Records::from_id(attr(attrs, "records").unwrap_or_default()),
                });
            }
            "item" => {
                // An item Gramps cannot find has no options class: its end tag raises `AttributeError`, which `parse` catches.
                self.item = Some(make_item(attr(attrs, "name")?).ok_or(ParseError::Caught)?);
                self.option = Some(IndexMap::new());
            }
            "option" => {
                self.an_opt_name = Some(attr(attrs, "name")?.to_owned());
                self.an_opt_value = Some(if attrs.iter().any(|(k, _)| k == "length") {
                    PyValue::List(Vec::new())
                } else {
                    convert(attr(attrs, "type")?, attr(attrs, "value")?)?
                });
            }
            "listitem" => {
                let value = convert(attr(attrs, "type")?, attr(attrs, "value")?)?;
                match self.an_opt_value.as_mut() {
                    Some(PyValue::List(values)) => values.push(value),
                    _ => return Err(ParseError::Caught),
                }
            }
            "style" => self.style = Some(attr(attrs, "name")?.to_owned()),
            "paper" => self.b_p_name = Some(attr(attrs, "name")?.to_owned()),
            "orientation" => self.b_p_orient = Some(int(attr(attrs, "value")?)?),
            "metric" => self.b_p_metric = Some(int(attr(attrs, "value")?)?),
            "size" => {
                let value = attr(attrs, "value")?;
                let parts: Vec<&str> = value.split_whitespace().collect();
                let [width, height] = parts[..] else {
                    return Err(ParseError::Caught);
                };
                self.b_p_size = Some(vec![float(width)?, float(height)?]);
            }
            "margin" => {
                let margins = self.b_p_margins.get_or_insert_with(|| vec![0.0; 4]);
                let number = int(attr(attrs, "number")?)?;
                let value = float(attr(attrs, "value")?)?;
                // A Python list index: from the end when negative.
                let index = if number < 0 { number + 4 } else { number };
                if !(0..4).contains(&index) {
                    return Err(ParseError::Escapes("IndexError".to_owned()));
                }
                margins[index as usize] = value;
            }
            "format" => self.b_p_format = Some(attr(attrs, "name")?.to_owned()),
            "output" => self.b_p_output = Some(attr(attrs, "name")?.to_owned()),
            _ => {}
        }
        Ok(())
    }

    fn end_element(&mut self, booklist: &mut BookList, tag: &str) -> Result<(), ParseError> {
        match tag {
            "option" => {
                let option = self
                    .option
                    .as_mut()
                    .ok_or_else(|| ParseError::Escapes("TypeError".to_owned()))?;
                if let (Some(name), Some(value)) =
                    (self.an_opt_name.clone(), self.an_opt_value.clone())
                {
                    option.insert(name, value);
                }
            }
            "item" => {
                let mut item = self.item.take().ok_or(ParseError::Caught)?;
                if let Some(option) = self.option.as_ref() {
                    item.update_options(option);
                }
                item.set_style_name(self.style.as_deref());
                self.book
                    .as_mut()
                    .ok_or(ParseError::Caught)?
                    .append_item(item);
            }
            "book" => {
                let mut book = self.book.take().ok_or(ParseError::Caught)?;
                book.look = self.look.take();
                if let Some(name) = self.b_p_name.as_deref().filter(|n| !n.is_empty()) {
                    book.set_paper_name(name);
                }
                if let Some(orient) = self.b_p_orient {
                    book.set_orientation(orient);
                }
                if let Some(metric) = self.b_p_metric {
                    book.set_paper_metric(metric);
                }
                if let Some(size) = self.b_p_size.clone().filter(|s| !s.is_empty()) {
                    book.set_custom_paper_size(size);
                }
                if let Some(margins) = self.b_p_margins.clone().filter(|m| !m.is_empty()) {
                    book.set_margins(margins);
                }
                if let Some(format) = self.b_p_format.as_deref().filter(|f| !f.is_empty()) {
                    book.set_format_name(format);
                }
                if let Some(output) = self.b_p_output.as_deref().filter(|o| !o.is_empty()) {
                    book.set_output(output);
                }
                let bname = self.bname.clone().unwrap_or_default();
                booklist.set_book(&bname, book);
            }
            _ => {}
        }
        Ok(())
    }
}

/// `append_styles(selected_style, item)`: the styles of the item's style sheet added to `selected_style`. The item's style sheets are those of its style file in `user_data`, with its default styles; an unknown style sheet name is Gramps' `KeyError`, returned as an error.
pub fn append_styles(
    selected_style: &mut StyleSheet,
    item: &mut BookItem,
    user_data: &str,
) -> Result<(), PyException> {
    let style_name = item.get_style_name().map(str::to_owned);
    if let Some(handler) = item.option_class.handler.as_mut() {
        handler.style_name = style_name.clone().unwrap_or_else(|| "None".to_owned());
    }
    let mut default_style = StyleSheet::new();
    item.class.make_default_style(&mut default_style);
    let style_file = item
        .option_class
        .handler
        .as_ref()
        .map(|h| h.get_stylesheet_savefile(user_data))
        .unwrap_or_default();
    let style_list = StyleSheetList::new(&style_file, &default_style)?;
    let style_name = style_name.unwrap_or_else(|| "None".to_owned());
    let style_sheet = style_list
        .get_style_sheet(&style_name)
        .ok_or_else(|| format!("KeyError: '{style_name}'"))?;
    for name in style_sheet.get_paragraph_style_names() {
        if let Some(style) = style_sheet.get_paragraph_style(&name) {
            selected_style.add_paragraph_style(&name, &style);
        }
    }
    for name in style_sheet.get_draw_style_names() {
        if let Some(style) = style_sheet.get_draw_style(&name) {
            selected_style.add_draw_style(&name, &style);
        }
    }
    for name in style_sheet.get_table_style_names() {
        if let Some(style) = style_sheet.get_table_style(&name) {
            selected_style.add_table_style(&name, &style);
        }
    }
    for name in style_sheet.get_cell_style_names() {
        if let Some(style) = style_sheet.get_cell_style(&name) {
            selected_style.add_cell_style(&name, &style);
        }
    }
    Ok(())
}

/// The document formats of books, `__bookdoc_plugins` of `CommandLineReport`: the generators that write text and drawings. Gramps has OpenDocument, PDF and PostScript, OpenDocument first; Saga writes books in PDF.
pub const BOOK_FORMATS: [(DocFormat, &str); 1] =
    [(DocFormat::Pdf, "Generates documents in PDF format (.pdf).")];

/// A text report's `write_report`, as the reports of `crate::textreport` take it.
pub type WriteItem =
    dyn Fn(&dyn ReadDb, &Menu, &[NameFormat], &mut dyn TextDoc) -> Result<(), ReportError>;

/// Why a book could not be made: the item, by its translated name, and the report's messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookError {
    pub item: String,
    pub error: ReportError,
}

/// The first part of `cl_book`: each item's options given to its menu, and the style sheet of the book, made of the style sheets of its items in order.
pub fn prepare_book(book: &mut Book, user_data: &str) -> Result<StyleSheet, PyException> {
    let mut selected_style = StyleSheet::new();
    for item in book.get_item_list_mut() {
        item.apply_options();
        append_styles(&mut selected_style, item, user_data)?;
    }
    Ok(selected_style)
}

/// The second part of `cl_book`, on an open document: each item's report written, with a page break between two reports. `write_of` gives the `write_report` of a report class; an item without one (a report Saga cannot put in a book yet) stops the book with Gramps' "Failed to make '%s' report." as its error, as does a report that fails.
pub fn write_book(
    database: &dyn ReadDb,
    book: &Book,
    name_formats: &[NameFormat],
    write_of: &dyn Fn(&BookItem) -> Option<&'static WriteItem>,
    doc: &mut dyn TextDoc,
) -> Result<(), BookError> {
    let mut newpage = false;
    for item in book.get_item_list() {
        let fail = |error: ReportError| BookError {
            item: item.get_translated_name().to_owned(),
            error,
        };
        let write = write_of(item).ok_or_else(|| {
            fail(ReportError::new(
                "Saga cannot put this report in a book yet.",
                "",
            ))
        })?;
        if newpage {
            doc.page_break();
        }
        newpage = true;
        write(database, &item.option_class.menu, name_formats, doc).map_err(fail)?;
    }
    Ok(())
}
