//! Port of gramps/cli/plug/__init__.py: the reports (`-a report`) and the books (`-a book`) of the command line.
//!
//! Deviations (`port/notes.md`, M8): Saga makes the reports it has ported (`saga_reports::registry`): the drawn reports in PDF or SVG (`saga_reports::drawreport::output`), the text reports in plain text, HTML or PDF (`saga_reports::textreport::write_document`); of Gramps' document generators' options (`do_doc_options`) only plain text has one, its characters per line. Books (`cl_book`) are written in PDF only (Gramps: OpenDocument, PDF, PostScript, OpenDocument by default), with text reports only; an item that cannot be made, or a drawn report, stops the book (`saga_reports::report::book`). `run_report` comes with the report interface. The people of `show=pid` are sorted by surname with the collation key of the locale, Gramps' database orders by its SQL collation. A report Saga cannot make yet is an unknown report.

use std::io::Write;

use indexmap::IndexMap;
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::displayer;
use saga_calc::pyvalue::PyValue;
use saga_db::DbGeneric;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_reports::docgen::PaperStyle;
use saga_reports::docgen::asciidoc::AsciiDocOptions;
use saga_reports::docgen::{PAPER_LANDSCAPE, PAPER_PORTRAIT, StyleSheet, StyleSheetList};
use saga_reports::drawreport::ancestortree::{self, AncestorTreeOptions};
use saga_reports::drawreport::calendarreport::{self, CalendarOptions};
use saga_reports::drawreport::descendtree::{self, DescendTreeOptions};
use saga_reports::drawreport::fanchart::{self, FanChartOptions};
use saga_reports::drawreport::output::{self, DRAW_FORMATS, PaperChoice};
use saga_reports::drawreport::statisticschart::{self, StatisticsChartOptions};
use saga_reports::drawreport::timeline::{self, TimeLineOptions};
use saga_reports::graph::familylines::{self, FamilyLinesOptions};
use saga_reports::graph::hourglass::{self, HourGlassOptions};
use saga_reports::graph::relgraph::{self, RelGraphOptions};
use saga_reports::menu::OptionKind;
use saga_reports::registry::PluginData;
use saga_reports::report::book::{BOOK_FORMATS, Book, BookItem};
use saga_reports::report::constants::{
    CATEGORY_BOOK, CATEGORY_DRAW, CATEGORY_GRAPHVIZ, CATEGORY_TEXT,
};
use saga_reports::report::options::{
    DocOptions, OptionsClass, ReportOptions, report_collection, report_options_file,
};
use saga_reports::report::paper::paper_sizes;
use saga_reports::report::reportbase::tree_name_formats;
use saga_reports::textreport::alphabeticalindex::{self, AlphabeticalIndexOptions};
use saga_reports::textreport::ancestorreport::{self, AncestorOptions};
use saga_reports::textreport::birthdayreport::{self, BirthdayOptions};
use saga_reports::textreport::custombooktext::{self, CustomTextOptions};
use saga_reports::textreport::descendreport::{self, DescendantOptions};
use saga_reports::textreport::detancestralreport::{self, DetAncestorOptions};
use saga_reports::textreport::detdescendantreport::{self, DetDescendantOptions};
use saga_reports::textreport::endoflinereport::{self, EndOfLineOptions};
use saga_reports::textreport::familygroup::{self, FamilyGroupOptions};
use saga_reports::textreport::indivcomplete::{self, IndivCompleteOptions};
use saga_reports::textreport::kinshipreport::{self, KinshipOptions};
use saga_reports::textreport::notelinkreport::{self, NoteLinkOptions};
use saga_reports::textreport::numberofancestorsreport::{self, NumberOfAncestorsOptions};
use saga_reports::textreport::placereport::{self, PlaceOptions};
use saga_reports::textreport::recordsreport::{self, RecordsReportOptions};
use saga_reports::textreport::simplebooktitle::{self, SimpleBookTitleOptions};
use saga_reports::textreport::summary::{self, SummaryOptions};
use saga_reports::textreport::tableofcontents::{self, TableOfContentsOptions};
use saga_reports::textreport::tagreport::{self, TagOptions};
use saga_reports::textreport::{self, TEXT_FORMATS};

use crate::tr;

/// The third item of an `options_help` entry: a text or a list of lines.
#[derive(Debug, Clone, PartialEq)]
pub enum HelpValues {
    Text(String),
    List(Vec<String>),
}

/// `_convert_str_to_match_type(str_val, type_val)`: the value of `str_val` with the type of `type_val`; the messages Gramps prints for a value that does not convert go to `out`.
pub fn convert_str_to_match_type(
    str_val: &str,
    type_val: &PyValue,
    out: &mut dyn Write,
) -> PyValue {
    let str_val = str_val.trim();
    match type_val {
        PyValue::Str(_) => {
            let quoted = str_val.len() >= 2
                && ((str_val.starts_with('\'') && str_val.ends_with('\''))
                    || (str_val.starts_with('"') && str_val.ends_with('"')));
            if quoted {
                PyValue::Str(str_val[1..str_val.len() - 1].to_owned())
            } else {
                PyValue::Str(str_val.to_owned())
            }
        }
        PyValue::Int(_) => match saga_calc::pyconv::py_int(str_val) {
            Some(v) => PyValue::Int(v),
            None => {
                let _ = writeln!(out, "'{str_val}' is not an integer number");
                PyValue::Int(0)
            }
        },
        PyValue::Float(_) => match saga_calc::pyconv::py_float(str_val) {
            Some(v) => PyValue::Float(v),
            None => {
                let _ = writeln!(out, "'{str_val}' is not a decimal number");
                PyValue::Float(0.0)
            }
        },
        PyValue::Bool(_) => match str_val {
            "True" => PyValue::Bool(true),
            "False" => PyValue::Bool(false),
            _ => {
                let _ = writeln!(out, "'{str_val}' is not a boolean-- try 'True' or 'False'");
                PyValue::Bool(false)
            }
        },
        PyValue::List(_) => {
            let mut ret_val = Vec::new();
            if !(str_val.starts_with('[') && str_val.ends_with(']')) || str_val.len() < 2 {
                let _ = writeln!(out, "'{str_val}' is not a list-- try: [{str_val}]");
                return PyValue::List(ret_val);
            }
            let mut entry = String::new();
            let mut quote_type: Option<char> = None;
            for c in str_val[1..str_val.len() - 1].chars() {
                if (c == '\'' || c == '"') && quote_type.is_none() {
                    quote_type = Some(c);
                } else if Some(c) == quote_type {
                    quote_type = None;
                } else if quote_type.is_none() && c == ',' {
                    ret_val.push(PyValue::Str(entry.trim().to_owned()));
                    entry.clear();
                } else {
                    entry.push(c);
                }
            }
            if !entry.is_empty() {
                ret_val.push(PyValue::Str(entry.trim().to_owned()));
            }
            PyValue::List(ret_val)
        }
        // Gramps returns `None` for any other type.
        _ => PyValue::None,
    }
}

/// `_validate_options(options, dbase)`: a person or family option whose ID is not in the tree takes the home person (or the first person) or the home person's first family (or the first family).
pub fn validate_options(options: &mut ReportOptions, dbase: &dyn ReadDb, err: &mut dyn Write) {
    for name in options.menu.get_all_option_names() {
        let Some(option) = options.menu.get_option_by_name(&name) else {
            continue;
        };
        match option.kind {
            OptionKind::Person => {
                let pid = option.get_value().py_str();
                let mut person = dbase.get_person_from_gramps_id(&pid).ok().flatten();
                if person.is_none() {
                    person = dbase.get_default_person().ok().flatten();
                    if person.is_none() {
                        let phandle = dbase.iter_person_handles().next();
                        person = phandle.and_then(|h| dbase.get_person_from_handle(&h).ok());
                        if person.is_none() {
                            let _ = writeln!(err, "{}", tr("ERROR: Please specify a person"));
                        }
                    }
                }
                if let Some(person) = person {
                    options.menu.set_value(
                        &name,
                        PyValue::Str(person.get_gramps_id().cloned().unwrap_or_default()),
                    );
                }
            }
            OptionKind::Family => {
                let fid = option.get_value().py_str();
                if dbase
                    .get_family_from_gramps_id(&fid)
                    .ok()
                    .flatten()
                    .is_none()
                {
                    let person = dbase.get_default_person().ok().flatten();
                    let family_list = person
                        .map(|p| p.get_family_handle_list().to_vec())
                        .unwrap_or_default();
                    let family_handle = match family_list.first() {
                        Some(h) => Some(h.clone()),
                        None => dbase.iter_family_handles().next(),
                    };
                    match family_handle.and_then(|h| dbase.get_family_from_handle(&h).ok()) {
                        Some(family) => {
                            options.menu.set_value(
                                &name,
                                PyValue::Str(family.get_gramps_id().cloned().unwrap_or_default()),
                            );
                        }
                        None => {
                            let _ = writeln!(err, "{}", tr("ERROR: Please specify a family"));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// The person of each Gramps ID, for the options that look people up (Gramps' options keep the database): the tree's people, read once.
fn person_lookup(database: &DbGeneric) -> saga_reports::graph::relgraph::PersonOfId {
    let people: std::collections::HashMap<String, _> = database
        .iter_people()
        .filter_map(Result::ok)
        .filter_map(|p| Some((p.gramps_id.clone()?, p)))
        .collect();
    std::rc::Rc::new(move |gid: &str| people.get(gid).cloned())
}

/// `FamilyGroupOptions`' view of the database: each family of the tree by its Gramps ID, with its parents.
fn family_lookup(database: &DbGeneric) -> saga_reports::textreport::familygroup::FamilyOfId {
    use saga_reports::textreport::familygroup::FamilyParents;
    let person = |handle: Option<&String>| {
        handle
            .filter(|h| !h.is_empty())
            .and_then(|h| database.get_person_from_handle(h).ok())
    };
    let families: std::collections::HashMap<String, FamilyParents> = database
        .iter_families()
        .filter_map(Result::ok)
        .filter_map(|f| {
            let gramps_id = f.gramps_id.clone()?;
            Some((
                gramps_id.clone(),
                FamilyParents {
                    father: person(f.get_father_handle()),
                    mother: person(f.get_mother_handle()),
                    gramps_id,
                },
            ))
        })
        .collect();
    std::rc::Rc::new(move |gid: &str| families.get(gid).cloned())
}

/// The options class of a report Saga makes.
fn options_class(database: &DbGeneric, pdata: &PluginData) -> Option<Box<dyn OptionsClass>> {
    match pdata.optionclass {
        "AncestorTreeOptions" => Some(Box::new(AncestorTreeOptions {
            name: pdata.id.to_owned(),
        })),
        "DescendTreeOptions" => Some(Box::new(DescendTreeOptions {
            name: pdata.id.to_owned(),
        })),
        "HourGlassOptions" => Some(Box::new(HourGlassOptions)),
        "FanChartOptions" => Some(Box::new(FanChartOptions)),
        "FamilyLinesOptions" => Some(Box::new(FamilyLinesOptions)),
        "RelGraphOptions" => Some(Box::new(RelGraphOptions::new(person_lookup(database)))),
        "TimeLineOptions" => Some(Box::new(TimeLineOptions::new(person_lookup(database)))),
        "CalendarOptions" => Some(Box::new(CalendarOptions::new(person_lookup(database)))),
        "StatisticsChartOptions" => Some(Box::new(StatisticsChartOptions::new(person_lookup(
            database,
        )))),
        "AncestorOptions" => Some(Box::new(AncestorOptions)),
        "DescendantOptions" => Some(Box::new(DescendantOptions)),
        "DetAncestorOptions" => Some(Box::new(DetAncestorOptions)),
        "DetDescendantOptions" => Some(Box::new(DetDescendantOptions)),
        "EndOfLineOptions" => Some(Box::new(EndOfLineOptions)),
        "KinshipOptions" => Some(Box::new(KinshipOptions)),
        "FamilyGroupOptions" => Some(Box::new(FamilyGroupOptions::new(family_lookup(database)))),
        "IndivCompleteOptions" => {
            Some(Box::new(IndivCompleteOptions::new(person_lookup(database))))
        }
        "NoteLinkOptions" => Some(Box::new(NoteLinkOptions)),
        "PlaceOptions" => Some(Box::new(PlaceOptions)),
        "RecordsReportOptions" => {
            Some(Box::new(RecordsReportOptions::new(person_lookup(database))))
        }
        "SummaryOptions" => Some(Box::new(SummaryOptions)),
        "SimpleBookTitleOptions" => Some(Box::new(SimpleBookTitleOptions::new(database))),
        "CustomTextOptions" => Some(Box::new(CustomTextOptions)),
        "TableOfContentsOptions" => Some(Box::new(TableOfContentsOptions)),
        "AlphabeticalIndexOptions" => Some(Box::new(AlphabeticalIndexOptions)),
        "TagOptions" => Some(Box::new(TagOptions::new(database))),
        "BirthdayOptions" => Some(Box::new(BirthdayOptions::new(person_lookup(database)))),
        "NumberOfAncestorsOptions" => Some(Box::new(NumberOfAncestorsOptions)),
        _ => None,
    }
}

/// `CommandLineReport`: the options of a report on the command line.
pub struct CommandLineReport {
    pub category: i64,
    pub option_class: ReportOptions,
    pub options_dict: IndexMap<String, PyValue>,
    pub options_help: IndexMap<String, (String, String, HelpValues)>,
    pub show: Option<String>,
    pub paper: PaperChoice,
    /// The extension of the document format.
    pub format: String,
    pub selected_style: Option<StyleSheet>,
    /// `css_filename`: the `css` option of a text report.
    pub css_filename: Option<String>,
    /// `doc_options`: the options of the document generator (plain text's characters per line).
    pub doc_options: Option<DocOptions>,
    /// `raw_name`: the report's name.
    raw_name: String,
    default_style: StyleSheet,
    options_str_dict: IndexMap<String, String>,
}

impl CommandLineReport {
    /// `CommandLineReport(database, name, category, option_class, options_str_dict)`.
    pub fn new(
        database: &DbGeneric,
        name: &str,
        category: i64,
        class: &dyn OptionsClass,
        mut options_str_dict: IndexMap<String, String>,
        out: &mut dyn Write,
        err: &mut dyn Write,
    ) -> Self {
        let db_name = database.get_dbname().unwrap_or_default();
        // A book's options are `ReportOptions(name, dbase)`, without a menu.
        let mut option_class = if category == CATEGORY_BOOK {
            ReportOptions::new(name)
        } else {
            ReportOptions::menu_report(name, &db_name, class)
        };
        if category == CATEGORY_GRAPHVIZ {
            // The Graphviz options, which Saga maps onto its own layout and pages.
            saga_reports::docgen::graphdoc::GVOptions.add_menu_options(&mut option_class.menu);
            for name in option_class.menu.get_all_option_names() {
                if !option_class.options_dict.contains_key(&name) {
                    let value = option_class
                        .menu
                        .get_option_by_name(&name)
                        .map(|o| o.get_value().clone());
                    if let Some(value) = value {
                        option_class.options_dict.insert(name, value);
                    }
                }
            }
        }
        let collection = match report_collection(&report_options_file()) {
            Ok(collection) => collection,
            Err(message) => {
                let _ = writeln!(err, "{message}");
                report_collection("").unwrap_or_else(|_| unreachable!("no file, no error"))
            }
        };
        for message in option_class.load_previous_values(collection) {
            let _ = writeln!(err, "{message}");
        }
        validate_options(&mut option_class, database, err);
        let show = options_str_dict.shift_remove("show");
        let mut default_style = StyleSheet::new();
        class.make_default_style(&mut default_style);
        let mut clr = CommandLineReport {
            category,
            option_class,
            options_dict: IndexMap::new(),
            options_help: IndexMap::new(),
            show,
            paper: PaperChoice {
                size: paper_sizes()[0].clone(),
                orientation: PAPER_PORTRAIT,
                margins: [2.54; 4],
            },
            format: String::new(),
            selected_style: None,
            css_filename: None,
            doc_options: None,
            raw_name: name.to_owned(),
            default_style,
            options_str_dict,
        };
        clr.init_standard_options();
        clr.init_report_options();
        clr.parse_options(out, err);
        clr.init_report_options_help(database, err);
        clr.show_options(out, err);
        clr
    }

    fn handler(&self) -> &saga_reports::options::OptionHandler {
        self.option_class
            .handler
            .as_ref()
            .expect("load_previous_values sets it")
    }

    fn style_list(&self) -> Option<StyleSheetList> {
        let file = self
            .handler()
            .get_stylesheet_savefile(&saga_calc::config::user_dirs().user_data);
        StyleSheetList::new(&file, &self.default_style).ok()
    }

    /// `init_standard_options`.
    fn init_standard_options(&mut self) {
        let handler = self.handler().clone();
        let margin = |i: usize| PyValue::Float(handler.margins.get(i).copied().unwrap_or(0.0));
        self.options_dict = IndexMap::from([
            ("of".to_owned(), PyValue::Str(handler.module_name.clone())),
            ("off".to_owned(), PyValue::Str(handler.format_name.clone())),
            ("style".to_owned(), PyValue::Str(handler.style_name.clone())),
            (
                "papers".to_owned(),
                PyValue::Str(handler.paper_name.clone()),
            ),
            ("papero".to_owned(), PyValue::Int(handler.orientation)),
            ("paperml".to_owned(), margin(0)),
            ("papermr".to_owned(), margin(1)),
            ("papermt".to_owned(), margin(2)),
            ("papermb".to_owned(), margin(3)),
            ("css".to_owned(), PyValue::Str(handler.css_filename.clone())),
        ]);
        let text = |s: &str| HelpValues::Text(s.to_owned());
        let user_home = saga_calc::config::user_dirs().user_home.clone();
        let mut off = Vec::new();
        if self.category == CATEGORY_DRAW || self.category == CATEGORY_GRAPHVIZ {
            for (ext, description) in DRAW_FORMATS {
                off.push(format!("{ext}\t{}", tr(description)));
            }
        } else if self.category == CATEGORY_TEXT {
            for (ext, description) in TEXT_FORMATS {
                off.push(format!("{ext}\t{}", tr(description)));
            }
        } else if self.category == CATEGORY_BOOK {
            for (ext, description) in BOOK_FORMATS {
                off.push(format!("{ext}\t{}", tr(description)));
            }
        }
        let papers = paper_sizes()
            .iter()
            .map(|p| p.get_name().to_owned())
            .filter(|n| n != "Custom Size")
            .collect();
        let styles = self
            .style_list()
            .map(|l| l.get_style_names())
            .unwrap_or_default();
        let entries: [(&str, &str, &str, HelpValues); 10] = [
            (
                "of",
                "=filename",
                "Output file name. MANDATORY",
                text(&format!(
                    "{}/whatever_name",
                    user_home.trim_end_matches('/')
                )),
            ),
            (
                "off",
                "=format",
                "Output file format.",
                HelpValues::List(off),
            ),
            ("style", "=name", "Style name.", HelpValues::List(styles)),
            (
                "papers",
                "=name",
                "Paper size name.",
                HelpValues::List(papers),
            ),
            (
                "papero",
                "=number",
                "Paper orientation number.",
                HelpValues::List(vec![
                    format!("{PAPER_PORTRAIT}\tPortrait"),
                    format!("{PAPER_LANDSCAPE}\tLandscape"),
                ]),
            ),
            (
                "paperml",
                "=number",
                "Left paper margin",
                text(&tr("Size in cm")),
            ),
            (
                "papermr",
                "=number",
                "Right paper margin",
                text(&tr("Size in cm")),
            ),
            (
                "papermt",
                "=number",
                "Top paper margin",
                text(&tr("Size in cm")),
            ),
            (
                "papermb",
                "=number",
                "Bottom paper margin",
                text(&tr("Size in cm")),
            ),
            (
                "css",
                "=css filename",
                "CSS filename to use, html format only",
                text(&format!(
                    "{}/whatever_name.css",
                    user_home.trim_end_matches('/')
                )),
            ),
        ];
        self.options_help = entries
            .into_iter()
            .map(|(key, value, help, values)| (key.to_owned(), (tr(value), tr(help), values)))
            .collect();
    }

    /// `init_report_options`.
    fn init_report_options(&mut self) {
        if self.category == CATEGORY_BOOK {
            // A book has no menu; its options are those of `ReportOptions`, and it cannot be written in HTML, so "css" is meaningless.
            for (key, value) in &self.option_class.options_dict {
                self.options_dict.insert(key.clone(), value.clone());
            }
            self.options_dict.shift_remove("css");
        }
        let menu = &self.option_class.menu;
        for name in menu.get_all_option_names() {
            if let Some(option) = menu.get_option_by_name(&name) {
                self.options_dict.insert(name, option.get_value().clone());
            }
        }
    }

    /// `init_report_options_help`.
    fn init_report_options_help(&mut self, database: &DbGeneric, err: &mut dyn Write) {
        let menu = &self.option_class.menu;
        let display = |handle: &str| {
            database
                .get_person_from_handle(handle)
                .ok()
                .and_then(|p| displayer().display(&p).ok())
                .unwrap_or_default()
        };
        for name in menu.get_all_option_names() {
            let Some(option) = menu.get_option_by_name(&name) else {
                continue;
            };
            let values = match &option.kind {
                OptionKind::Person => {
                    let mut handles: Vec<(String, String)> = Vec::new();
                    let sort = saga_calc::sort::Sort::new(database);
                    for handle in database.get_person_handles() {
                        let key = sort.by_last_name_key(&handle).unwrap_or_default();
                        handles.push((key, handle));
                    }
                    handles.sort_by(|a, b| a.0.cmp(&b.0));
                    HelpValues::List(
                        handles
                            .iter()
                            .filter_map(|(_, h)| {
                                let person = database.get_person_from_handle(h).ok()?;
                                Some(format!(
                                    "{}\t{}",
                                    person.get_gramps_id().map_or("", |s| s.as_str()),
                                    display(h)
                                ))
                            })
                            .collect(),
                    )
                }
                OptionKind::Family => HelpValues::List(
                    database
                        .iter_families()
                        .flatten()
                        .map(|family| {
                            let mname = family
                                .get_mother_handle()
                                .map(|h| display(h))
                                .unwrap_or_default();
                            let fname = family
                                .get_father_handle()
                                .map(|h| display(h))
                                .unwrap_or_default();
                            tr("%(id)s:\t%(father)s, %(mother)s")
                                .replace(
                                    "%(id)s",
                                    family.get_gramps_id().map_or("", |s| s.as_str()),
                                )
                                .replace("%(father)s", &fname)
                                .replace("%(mother)s", &mname)
                        })
                        .collect(),
                ),
                OptionKind::Note => HelpValues::List(
                    database
                        .iter_notes()
                        .flatten()
                        .map(|n| n.get_gramps_id().cloned().unwrap_or_default())
                        .collect(),
                ),
                OptionKind::Media => HelpValues::List(
                    database
                        .iter_media()
                        .flatten()
                        .map(|m| m.get_gramps_id().cloned().unwrap_or_default())
                        .collect(),
                ),
                OptionKind::PersonList => HelpValues::Text(String::new()),
                OptionKind::Number { .. } => HelpValues::Text("A number".to_owned()),
                OptionKind::Boolean => {
                    HelpValues::List(vec!["False".to_owned(), "True".to_owned()])
                }
                OptionKind::Destination { .. } => HelpValues::Text("A file system path".to_owned()),
                OptionKind::String => HelpValues::Text("Any text".to_owned()),
                OptionKind::Text => HelpValues::Text(
                    "A list of text values. Each entry in the list represents one line of text."
                        .to_owned(),
                ),
                OptionKind::EnumeratedList(_)
                | OptionKind::Filter { .. }
                | OptionKind::Style { .. } => HelpValues::List(
                    option
                        .get_items(false)
                        .iter()
                        .map(|(value, description)| {
                            let tabs = match value {
                                PyValue::Str(s) if s.chars().count() < 10 => "\t\t",
                                _ => "\t",
                            };
                            format!("{}{tabs}{description}", value.py_str())
                        })
                        .collect(),
                ),
                // `Option`, the base class: its help.
                _ => {
                    let _ = err;
                    HelpValues::Text(option.get_help().to_owned())
                }
            };
            self.options_help.insert(
                name.clone(),
                (String::new(), option.get_help().to_owned(), values),
            );
        }
    }

    fn valid_options(&self, err: &mut dyn Write) {
        let keys: Vec<&str> = self.options_dict.keys().map(String::as_str).collect();
        let _ = writeln!(
            err,
            "{} {}",
            tr("   Valid options are:"),
            keys.join(&tr(", "))
        );
        let _ = writeln!(
            err,
            "{}",
            tr("   Use '%(donottranslate)s' to see description and acceptable values")
                .replace("%(donottranslate)s", "show=option")
        );
    }

    /// `parse_options`.
    fn parse_options(&mut self, out: &mut dyn Write, err: &mut dyn Write) {
        let format_str = self.options_str_dict.shift_remove("off");
        if let Some(f) = format_str.as_ref().filter(|f| !f.is_empty()) {
            self.options_dict
                .insert("off".to_owned(), PyValue::Str(f.clone()));
        }
        let mut chosen_format = None;
        self.css_filename = None;
        if self.category == CATEGORY_TEXT {
            self.css_filename = Some(self.options_dict["css"].py_str());
            let off = self.options_dict["off"].py_str();
            match TEXT_FORMATS.iter().find(|(ext, _)| *ext == off) {
                Some((ext, _)) => self.format = (*ext).to_owned(),
                None => {
                    self.format = TEXT_FORMATS[0].0.to_owned();
                    chosen_format = Some(TEXT_FORMATS[0].0);
                }
            }
        } else if self.category == CATEGORY_BOOK {
            let off = self.options_dict["off"].py_str();
            match BOOK_FORMATS.iter().find(|(ext, _)| *ext == off) {
                Some((ext, _)) => self.format = (*ext).to_owned(),
                None => {
                    self.format = BOOK_FORMATS[0].0.to_owned();
                    chosen_format = Some(BOOK_FORMATS[0].0);
                }
            }
        } else if self.category == CATEGORY_DRAW || self.category == CATEGORY_GRAPHVIZ {
            let mut off = self.options_dict["off"].py_str();
            // Gramps' PDF formats of graphs, through Graphviz or Ghostscript: Saga's PDF.
            if self.category == CATEGORY_GRAPHVIZ && matches!(off.as_str(), "gvpdf" | "gspdf") {
                off = "pdf".to_owned();
            }
            match DRAW_FORMATS.iter().find(|(ext, _)| *ext == off) {
                Some((ext, _)) => self.format = (*ext).to_owned(),
                None => {
                    self.format = DRAW_FORMATS[0].0.to_owned();
                    chosen_format = Some(DRAW_FORMATS[0].0);
                }
            }
        }
        if let (Some(chosen), Some(_)) =
            (chosen_format, format_str.as_ref().filter(|f| !f.is_empty()))
        {
            let _ = writeln!(
                err,
                "{}",
                tr("Ignoring '%(notranslate1)s=%(notranslate2)s' and using '%(notranslate1)s=%(notranslate3)s'.")
                    .replace("%(notranslate1)s", "off")
                    .replace("%(notranslate2)s", &self.options_dict["off"].py_str())
                    .replace("%(notranslate3)s", chosen)
            );
            let _ = writeln!(
                err,
                "{}",
                tr("Use '%(notranslate)s' to see valid values.")
                    .replace("%(notranslate)s", "show=off")
            );
        }
        self.do_doc_options(out);
        let menu_opt_names = self.option_class.menu.get_all_option_names();
        let options_str_dict = std::mem::take(&mut self.options_str_dict);
        for (opt, value) in &options_str_dict {
            if let Some(current) = self.options_dict.get(opt) {
                let converted = convert_str_to_match_type(value, current, out);
                self.options_dict.insert(opt.clone(), converted.clone());
                if let Some(handler) = self.option_class.handler.as_mut() {
                    handler.options_dict.insert(opt.clone(), converted.clone());
                }
                if menu_opt_names.contains(opt) {
                    self.option_class.menu.set_value(opt, converted);
                }
            } else {
                let _ = writeln!(
                    err,
                    "{}",
                    tr("Ignoring unknown option: %s").replacen("%s", opt, 1)
                );
                self.valid_options(err);
            }
        }
        self.options_str_dict = options_str_dict;
        let of = self.options_dict["of"].py_str();
        self.option_class.set_output(Some(&of));
        let sizes = paper_sizes();
        let papers = self.options_dict["papers"].py_str();
        let size = sizes
            .iter()
            .rev()
            .find(|p| p.get_name() == papers)
            .unwrap_or(&sizes[0])
            .clone();
        let number = |key: &str| self.options_dict[key].as_float().unwrap_or(0.0);
        self.paper = PaperChoice {
            size,
            orientation: self.options_dict["papero"]
                .as_int()
                .unwrap_or(PAPER_PORTRAIT),
            margins: [
                number("paperml"),
                number("papermr"),
                number("papermt"),
                number("papermb"),
            ],
        };
        if self.category == CATEGORY_DRAW || self.category == CATEGORY_TEXT {
            let style_name = self.handler().style_name.clone();
            self.selected_style = self
                .style_list()
                .and_then(|l| l.get_style_sheet(&style_name).cloned());
        }
    }

    /// `do_doc_options`: the options of the document generator, which only plain text has (its characters per line), added to the report's menu and to the options of the command line.
    fn do_doc_options(&mut self, out: &mut dyn Write) {
        self.doc_options = None;
        if !(self.category == CATEGORY_TEXT && self.format == "txt") {
            return;
        }
        let mut doc_options = AsciiDocOptions::doc_options(&self.raw_name);
        let _ = doc_options.load_previous_values(&report_options_file());
        let category = saga_reports::docgen::asciidoc::DOCGEN_OPTIONS;
        for oname in doc_options.options.menu.get_option_names(category) {
            if let Some(value) = self.options_str_dict.get(&oname).cloned()
                && let Some(current) = doc_options.options.options_dict.get(&oname).cloned()
            {
                let converted = convert_str_to_match_type(&value, &current, out);
                doc_options
                    .options
                    .options_dict
                    .insert(oname.clone(), converted);
                self.options_str_dict.shift_remove(&oname);
            }
            if let Some(value) = doc_options.options.options_dict.get(&oname).cloned() {
                doc_options.options.menu.set_value(&oname, value);
            }
            if let Some(option) = doc_options.options.menu.get_option_by_name(&oname) {
                self.option_class
                    .menu
                    .add_option(category, &oname, option.clone());
            }
        }
        for (oname, value) in &doc_options.options.options_dict {
            self.options_dict.insert(oname.clone(), value.clone());
            if let Some((value, help)) = doc_options.options.options_help.get(oname) {
                self.options_help.insert(
                    oname.clone(),
                    (value.clone(), help.clone(), HelpValues::List(Vec::new())),
                );
            }
        }
        self.doc_options = Some(doc_options);
    }

    /// `show_options`: `show=all` lists the options on `out`, `show=<option>` its values.
    fn show_options(&self, out: &mut dyn Write, err: &mut dyn Write) {
        let Some(show) = self.show.as_deref() else {
            return;
        };
        let tabs_of = |key: &str| {
            if key.chars().count() < 10 {
                "\t\t"
            } else {
                "\t"
            }
        };
        if show == "all" {
            let _ = writeln!(out, "{}", tr("   Available options:"));
            let mut keys: Vec<&String> = self.options_dict.keys().collect();
            keys.sort();
            for key in keys {
                let tabs = tabs_of(key);
                match self.options_help.get(key) {
                    Some((value, help, _)) => {
                        let _ = writeln!(out, "      {key}{tabs}{help} ({value})");
                    }
                    None => {
                        let _ = writeln!(out, "      {key}{tabs}{}", tr("(no help available)"));
                    }
                }
            }
            let _ = writeln!(
                out,
                "{}",
                tr("   Use '%(donottranslate)s' to see description and acceptable values")
                    .replace("%(donottranslate)s", "show=option")
            );
        } else if let Some((value, help, values)) = self.options_help.get(show) {
            let _ = writeln!(out, "{}", tr("   Available values are:"));
            let _ = writeln!(out, "      {show}{}{help} ({value})", tabs_of(show));
            match values {
                HelpValues::List(items) => {
                    for item in items {
                        let _ = writeln!(out, "      {item}");
                    }
                }
                HelpValues::Text(text) => {
                    let _ = writeln!(out, "      {text}");
                }
            }
        } else {
            let _ = writeln!(
                err,
                "{}",
                tr("option '%(optionname)s' not valid. Use '%(donottranslate)s' to see all valid options.")
                    .replace("%(optionname)s", show)
                    .replace("%(donottranslate)s", "show=all")
            );
        }
    }
}

/// A text report's `write_report`, as the reports of `saga_reports::textreport` take it.
type WriteTextReport = saga_reports::report::book::WriteItem;

/// The `write_report` of a text report Saga makes, by its report class.
fn text_writer(reportclass: &str) -> Option<&'static WriteTextReport> {
    Some(match reportclass {
        "AncestorReport" => &ancestorreport::write_report,
        "DescendantReport" => &descendreport::write_report,
        "DetAncestorReport" => &detancestralreport::write_report,
        "DetDescendantReport" => &detdescendantreport::write_report,
        "EndOfLineReport" => &endoflinereport::write_report,
        "PlaceReport" => &placereport::write_report,
        "RecordsReport" => &recordsreport::write_report,
        "NoteLinkReport" => &notelinkreport::write_report,
        "TagReport" => &tagreport::write_report,
        "BirthdayReport" => &birthdayreport::write_report,
        "SummaryReport" => &summary::write_report,
        "FamilyGroup" => &familygroup::write_report,
        "IndivCompleteReport" => &indivcomplete::write_report,
        "KinshipReport" => &kinshipreport::write_report,
        "NumberOfAncestorsReport" => &numberofancestorsreport::write_report,
        "SimpleBookTitle" => &simplebooktitle::write_report,
        "CustomText" => &custombooktext::write_report,
        "TableOfContents" => &tableofcontents::write_report,
        "AlphabeticalIndex" => &alphabeticalindex::write_report,
        _ => return None,
    })
}

/// The text part of `cl_report`: the document of the chosen format, with the chosen style sheet (the report's default one when the name is not found), the paper and the document options, written by the report.
fn write_text_report(
    clr: &CommandLineReport,
    database: &DbGeneric,
    filename: &str,
    write: &WriteTextReport,
) -> Result<(), (String, String)> {
    let name_formats = tree_name_formats(&database.name_formats);
    let style = clr
        .selected_style
        .clone()
        .unwrap_or_else(|| clr.default_style.clone());
    let [left, right, top, bottom] = clr.paper.margins;
    let paper = PaperStyle::new(
        &clr.paper.size,
        clr.paper.orientation,
        left,
        right,
        top,
        bottom,
    );
    let creator = database.get_researcher().get_name().to_owned();
    textreport::write_document(
        &clr.format,
        &style,
        &paper,
        clr.doc_options.as_ref(),
        clr.css_filename.as_deref().unwrap_or(""),
        &creator,
        filename,
        &mut |doc| write(database, &clr.option_class.menu, &name_formats, doc),
    )
}

/// `cl_report(database, name, category, report_class, options_class, options_str_dict)`: make the report, or show its options. A report that fails prints Gramps' "Failed to write report." and the error.
pub fn cl_report(
    database: &DbGeneric,
    pdata: &PluginData,
    options_str_dict: IndexMap<String, String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) {
    let Some(class) = options_class(database, pdata) else {
        return;
    };
    let clr = CommandLineReport::new(
        database,
        pdata.id,
        pdata.category,
        class.as_ref(),
        options_str_dict,
        out,
        err,
    );
    if clr.show.is_some() {
        return;
    }
    let filename = clr.option_class.get_output().unwrap_or_default().to_owned();
    let result = match pdata.reportclass {
        "AncestorTree" | "DescendTree" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let menu = &clr.option_class.menu;
            let env = saga_db::file::FileEnv::from_process();
            let image_of = |path: &str| {
                let full = saga_db::file::media_path_full(database, path, None, &env)
                    .unwrap_or_else(|_| path.to_owned());
                saga_reports::graph::image_file(&full)
            };
            let chart = if pdata.reportclass == "AncestorTree" {
                ancestortree::run(database, menu, &name_formats, &image_of).map(|(_, chart)| chart)
            } else {
                descendtree::run(pdata.id, database, menu, &name_formats, &image_of)
                    .map(|(_, chart)| chart)
            };
            chart
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|chart| {
                    output::draw_tree(&chart, menu, &clr.paper, &clr.format, &filename)
                })
        }
        "Calendar" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let menu = &clr.option_class.menu;
            let theme = saga_reports::drawreport::chartstyle::theme_of(menu);
            calendarreport::run(database, menu, &name_formats)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|calendar| {
                    let pages = calendarreport::pages(&calendar, &theme, clr.paper.usable_cm());
                    output::draw_scenes(&pages, &theme, menu, &clr.paper, &clr.format, &filename)
                })
        }
        "StatisticsChart" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let menu = &clr.option_class.menu;
            let theme = saga_reports::drawreport::chartstyle::theme_of(menu);
            statisticschart::run(database, menu, &name_formats)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|stats| {
                    let pages = statisticschart::pages(&stats, &theme, clr.paper.usable_cm().1);
                    output::draw_scenes(&pages, &theme, menu, &clr.paper, &clr.format, &filename)
                })
        }
        "TimeLine" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let menu = &clr.option_class.menu;
            let theme = saga_reports::drawreport::chartstyle::theme_of(menu);
            let paper = &clr.paper;
            timeline::run(database, menu, &name_formats)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|tl| {
                    let pages = timeline::pages(&tl, database, &theme, paper.usable_cm());
                    output::draw_scenes(&pages, &theme, menu, paper, &clr.format, &filename)
                })
        }
        "FanChart" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let menu = &clr.option_class.menu;
            let theme = saga_reports::drawreport::chartstyle::theme_of(menu);
            let paper = &clr.paper;
            fanchart::run(database, menu, &name_formats, paper.usable_cm(), &|title| {
                paper.title_too_wide(title, &theme)
            })
            .map_err(|e| {
                let (m1, m2) = e.messages();
                (m1.to_owned(), m2.to_owned())
            })
            .and_then(|fan| {
                let chart = fanchart::chart(&fan, menu, &theme);
                output::draw_fan(&chart, &theme, menu, paper, &clr.format, &filename)
            })
        }
        "FamilyLinesReport" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let menu = &clr.option_class.menu;
            let mut graph = saga_reports::graph::GraphCollector::default();
            let env = saga_db::file::FileEnv::from_process();
            // Saga's thumbnail of a media file is the file itself, read when the graph is drawn.
            let thumbnail = |path: &str, _rectangle: Option<_>, _size: i64| {
                saga_db::file::media_path_full(database, path, None, &env)
                    .unwrap_or_else(|_| path.to_owned())
            };
            familylines::run(database, menu, &name_formats, &thumbnail, &mut graph)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|()| {
                    let mut chart = saga_reports::graph::layered(
                        &graph,
                        saga_reports::graph::direction_of(menu),
                        false,
                        &|id| saga_reports::graph::gender_accent(database, id),
                        &saga_reports::graph::image_file,
                    );
                    chart.note = saga_reports::graph::note_of(menu);
                    output::draw_layered(&chart, menu, &clr.paper, &clr.format, &filename)
                })
        }
        "RelGraphReport" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let menu = &clr.option_class.menu;
            let mut graph = saga_reports::graph::GraphCollector::default();
            let env = saga_db::file::FileEnv::from_process();
            // Saga's thumbnail of a media file is the file itself, read when the graph is drawn.
            let thumbnail = |path: &str, _rectangle: Option<_>| {
                saga_db::file::media_path_full(database, path, None, &env).unwrap_or_default()
            };
            relgraph::run(database, menu, &name_formats, &thumbnail, &mut graph)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|()| {
                    let mut chart = saga_reports::graph::layered(
                        &graph,
                        saga_reports::graph::direction_of(menu),
                        false,
                        &|id| saga_reports::graph::gender_accent(database, id),
                        &saga_reports::graph::image_file,
                    );
                    chart.note = saga_reports::graph::note_of(menu);
                    output::draw_layered(&chart, menu, &clr.paper, &clr.format, &filename)
                })
        }
        "HourGlassReport" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let menu = &clr.option_class.menu;
            hourglass::chart(database, menu, &name_formats)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|chart| {
                    output::draw_graph(&chart, menu, &clr.paper, &clr.format, &filename)
                })
        }
        reportclass => match text_writer(reportclass) {
            Some(write) => write_text_report(&clr, database, &filename, write),
            None => Ok(()),
        },
    };
    if let Err((msg1, msg2)) = result {
        let _ = writeln!(err, "{}", tr("Failed to write report. "));
        let _ = writeln!(err, "{msg1}");
        if !msg2.is_empty() {
            let _ = writeln!(err, "{msg2}");
        }
    }
}

/// The options class of a book: `ReportOptions` has no menu and no styles.
struct BookOptions;

impl OptionsClass for BookOptions {
    fn add_menu_options(&self, _menu: &mut saga_reports::menu::Menu) {}
}

/// `BookItem(dbase, name)` for the book items Saga makes: the report registered as a book item under `name`, with its options and their saved values. `None` for a report Saga does not make, which stops the reading of the book list as an unknown item stops Gramps'.
pub fn book_item(database: &DbGeneric, name: &str) -> Option<BookItem> {
    let pdata = saga_reports::registry::get_reg_bookitems()
        .into_iter()
        .find(|p| p.id == name && p.implemented())?;
    let class = options_class(database, pdata)?;
    let db_name = database.get_dbname().unwrap_or_default();
    let collection = report_collection(&report_options_file()).ok()?;
    BookItem::new(&db_name, pdata, class, collection).map(|(item, _)| item)
}

/// `cl_book(database, name, book, options_str_dict)`: make the book, or show its options. Each item's options are given to its menu, the style sheets of the items make the book's, and the reports are written one after the other in one document, with a page break between two. A report that fails prints Gramps' "Failed to make '%s' report." and its messages, and the document is not written. Saga writes books in PDF and puts text reports in them; a drawn report stops the book (`port/notes.md`, M8).
pub fn cl_book(
    database: &DbGeneric,
    name: &str,
    mut book: Book,
    options_str_dict: IndexMap<String, String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) {
    let clr = CommandLineReport::new(
        database,
        name,
        CATEGORY_BOOK,
        &BookOptions,
        options_str_dict,
        out,
        err,
    );
    if clr.show.is_some() {
        return;
    }
    let user_data = saga_calc::config::user_dirs().user_data.clone();
    let style = match saga_reports::report::book::prepare_book(&mut book, &user_data) {
        Ok(style) => style,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return;
        }
    };
    let name_formats = tree_name_formats(&database.name_formats);
    let [left, right, top, bottom] = clr.paper.margins;
    let paper = PaperStyle::new(
        &clr.paper.size,
        clr.paper.orientation,
        left,
        right,
        top,
        bottom,
    );
    let creator = database.get_researcher().get_name().to_owned();
    let filename = clr.option_class.get_output().unwrap_or_default().to_owned();
    let write_of = |item: &BookItem| {
        if item.report_category == CATEGORY_TEXT {
            text_writer(item.reportclass)
        } else {
            None
        }
    };
    let mut failed = String::new();
    let result = textreport::write_document(
        &clr.format,
        &style,
        &paper,
        None,
        "",
        &creator,
        &filename,
        &mut |doc| {
            saga_reports::report::book::write_book(database, &book, &name_formats, &write_of, doc)
                .map_err(|e| {
                    failed = e.item;
                    e.error
                })
        },
    );
    if let Err((msg1, msg2)) = result {
        if !failed.is_empty() {
            let _ = writeln!(
                err,
                "{}",
                tr("Failed to make '%s' report.").replacen("%s", &failed, 1)
            );
        }
        let _ = writeln!(err, "{msg1}");
        if !msg2.is_empty() {
            let _ = writeln!(err, "{msg2}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value (as `Debug` shows it) and what was printed.
    fn convert(s: &str, t: PyValue) -> (String, String) {
        let mut out = Vec::new();
        let v = convert_str_to_match_type(s, &t, &mut out);
        (format!("{v:?}"), String::from_utf8(out).unwrap())
    }

    fn dbg(v: PyValue) -> String {
        format!("{v:?}")
    }

    #[test]
    fn convert_str_to_match_type_follows_gramps() {
        assert_eq!(
            convert(" 'a b' ", PyValue::Str(String::new())).0,
            dbg(PyValue::Str("a b".into()))
        );
        assert_eq!(convert("12", PyValue::Int(0)).0, dbg(PyValue::Int(12)));
        assert_eq!(
            convert("x", PyValue::Int(0)),
            (
                dbg(PyValue::Int(0)),
                "'x' is not an integer number\n".into()
            )
        );
        assert_eq!(
            convert("1.5", PyValue::Float(0.0)).0,
            dbg(PyValue::Float(1.5))
        );
        assert_eq!(
            convert("True", PyValue::Bool(false)).0,
            dbg(PyValue::Bool(true))
        );
        assert_eq!(
            convert("true", PyValue::Bool(false)),
            (
                dbg(PyValue::Bool(false)),
                "'true' is not a boolean-- try 'True' or 'False'\n".into()
            )
        );
        assert_eq!(
            convert("['a, b', c]", PyValue::List(vec![])).0,
            dbg(PyValue::List(vec![
                PyValue::Str("a, b".into()),
                PyValue::Str("c".into())
            ]))
        );
        assert_eq!(
            convert("a", PyValue::List(vec![])),
            (
                dbg(PyValue::List(vec![])),
                "'a' is not a list-- try: [a]\n".into()
            )
        );
    }
}
