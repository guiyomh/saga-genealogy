//! The model of the Reports section, without GPUI: the reports Saga makes and their categories, and the options of the report on screen.
//!
//! What a report computes and writes is `saga_reports`'; this module ports what Gramps' windows add around it:
//! - the Reports menu (gramps/gui/viewmanager.py, `ViewManager.build_plugin_menu` over `standalone_categories` of gramps/gen/plug/report/_constants.py): the categories sorted by their pair, the reports of each by name ([`grouped`]);
//! - the options of the report dialog (gramps/gui/plug/report/_reportdialog.py, `ReportDialog`, and `add_gui_options` of gramps/gui/plug/_guioptions.py): the report's menu with its last values read from `report_options.xml`, the person and family options set as `GuiPersonOption` and `GuiFamilyOption` set them when they are made, each change given to the menu so that its handlers enable, disable or fill the other options, and the values saved ([`ReportForm`]).
//!
//! - the making of the report (`ReportDialog.on_ok_clicked`, then `report` of gramps/gui/plug/report/_reportdialog.py): the document written with the last paper and style sheet of the report, by `saga_reports::report::run`, as the command line writes it ([`ReportForm::export`]).
//!
//! Deviations (`port/notes.md`, M8, report interface): the values are saved as soon as one changes, where Gramps saves them when the report is made (`ReportDialog.on_ok_clicked`, `parse_user_options` then `handler.save_options`); "Reset", which gives the menu its defaults again, is a Saga addition. The graphs show only the Graphviz options that Saga's own layout reads ([`GRAPH_OPTIONS`]). Where Gramps' text names Gramps or Graphviz, or numbers a second category, the interface says it in Saga's words ([`wording`]).

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::displayer;
use saga_calc::pyvalue::PyValue;
use saga_chart::tile;
use saga_db::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_reports::docgen::DocFormat;
use saga_reports::docgen::PAPER_PORTRAIT;
use saga_reports::docgen::graphdoc::GVOptions;
use saga_reports::docgen::stylesheet::{StyleSheet, StyleSheetList};
use saga_reports::drawreport::chartstyle::ChartTexts;
use saga_reports::drawreport::output::MosaicChoice;
use saga_reports::drawreport::output::PaperChoice;
use saga_reports::menu::{MenuOption, OptionKind};
use saga_reports::registry::ReportClass;
use saga_reports::registry::{self, PluginData};
use saga_reports::report::book::BookItem;
use saga_reports::report::constants::{CATEGORY_GRAPHVIZ, standalone_categories};
use saga_reports::report::options::{OptionsClass, ReportOptions, report_collection};
use saga_reports::report::paper::paper_sizes;
use saga_reports::report::run::{self, Output};

use crate::failure::Failure;
use crate::i18n::tr;

/// The Graphviz options (`GVOptions`) that Saga's own layout of the graphs reads: the direction, the pages, the note. The others (fonts, spacing, lines, resolution) are Graphviz's and are not shown.
pub const GRAPH_OPTIONS: [&str; 5] = ["rank_dir", "h_pages", "v_pages", "note", "noteloc"];

/// Saga's words for Gramps' texts that name Gramps or Graphviz, or that number a second category: (Gramps' text, Saga's).
const WORDING: &[(&str, &str)] = &[
    ("Report Options (2)", "Display and privacy"),
    ("Include (2)", "Include, continued"),
    ("Charts 1", "Charts"),
    ("Charts 2", "Charts, continued"),
    ("Person 1", "Person"),
    ("Person 2", "Person, continued"),
    ("Graphviz Layout", "Graph layout"),
    // The option of the calendar, which leaves the deaths in.
    (
        "Include only living people",
        "Births and marriages of living people only",
    ),
    ("Gramps ID", "ID"),
    ("Show Gramps ID", "Show the IDs"),
    ("Whether to show Gramps ID", "Whether to show the IDs"),
    (
        "Whether to include Gramps IDs",
        "Whether to include the IDs",
    ),
    (
        "Whether (and where) to include Gramps IDs",
        "Whether (and where) to include the IDs",
    ),
    (
        "Produces family line graphs using Graphviz.",
        "Produces family line graphs.",
    ),
    (
        "Produces an hourglass graph using Graphviz.",
        "Produces an hourglass graph.",
    ),
    (
        "Produces relationship graphs using Graphviz.",
        "Produces relationship graphs.",
    ),
    (
        "Subgraphs can help Graphviz position spouses together, but with non-trivial graphs will result in longer lines and larger graphs.",
        "Subgraphs help to place spouses together, but with non-trivial graphs give longer lines and larger graphs.",
    ),
    (
        "Graphviz can create very large graphs by spreading the graph across a rectangular array of pages. This controls the number pages in the array horizontally. Only valid for dot and pdf via Ghostscript.",
        "A large graph can be spread across a rectangular array of pages. This is the number of pages across.",
    ),
    (
        "Graphviz can create very large graphs by spreading the graph across a rectangular array of pages. This controls the number pages in the array vertically. Only valid for dot and pdf via Ghostscript.",
        "A large graph can be spread across a rectangular array of pages. This is the number of pages down.",
    ),
];

/// The text of a report's name, description, category, option label or help as the interface shows it: Saga's words for the texts of [`WORDING`] (compared in English and in the language of the reports), the text itself otherwise.
pub fn wording(text: &str) -> String {
    for (gramps, saga) in WORDING {
        if text == *gramps || text == crate::i18n::glocale().gettext(gramps, "") {
            return tr(saga);
        }
    }
    // Saga's own texts, such as those of the chart style, are in Saga's catalogue; a text already translated is in none.
    if text.is_empty() {
        return String::new();
    }
    tr(text)
}

/// Saga's words of [`WORDING`], for the check of their translations.
pub fn saga_wording() -> impl Iterator<Item = &'static str> {
    WORDING.iter().map(|(_, saga)| *saga)
}

/// A category of the Reports menu and its reports.
#[derive(Debug, Clone)]
pub struct Group {
    pub category: i64,
    pub label: String,
    pub reports: Vec<&'static PluginData>,
}

/// The reports of the interface that Saga makes, by category, as `build_plugin_menu` lists them: the categories in the order of their pair (key, then name), the reports of each by name.
pub fn grouped() -> Vec<Group> {
    let categories = standalone_categories();
    let mut groups: Vec<(&'static str, Group)> = Vec::new();
    for pdata in registry::get_reg_reports(true) {
        if !pdata.implemented() {
            continue;
        }
        let Some((category, key, label)) = categories.iter().find(|(c, _, _)| *c == pdata.category)
        else {
            continue;
        };
        match groups.iter_mut().find(|(_, g)| g.category == *category) {
            Some((_, group)) => group.reports.push(pdata),
            None => groups.push((
                key,
                Group {
                    category: *category,
                    label: label.clone(),
                    reports: vec![pdata],
                },
            )),
        }
    }
    groups.sort_by(|(ka, a), (kb, b)| (ka, &a.label).cmp(&(kb, &b.label)));
    groups
        .into_iter()
        .map(|(_, mut group)| {
            group.reports.sort_by_key(|p| p.name());
            group
        })
        .collect()
}

/// A report of Saga's list: its name, and the reports of Gramps it stands for, each with the name of the choice that makes it (one report without a name when there is no choice).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: &'static str,
    pub variants: Vec<(&'static str, &'static str)>,
}

impl Entry {
    /// Whether a report of Gramps is one of the entry's.
    pub fn has(&self, id: &str) -> bool {
        self.variants.iter().any(|(_, variant)| *variant == id)
    }

    /// The report the entry opens first.
    pub fn first(&self) -> &'static str {
        self.variants[0].1
    }
}

/// A group of Saga's list of reports: what the report is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shelf {
    pub key: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub entries: Vec<Entry>,
}

/// Saga's list of reports (`port/notes.md`, "Corrections after the audit of the screens"): by what a report is about, where Gramps' menu sorts them by how they are drawn ([`grouped`]), and the reports that tell nearly the same thing under one name, with a choice. The tag report and the note link report are not listed; they stay on the command line and in the books, as every report of Gramps does.
pub fn shelves() -> Vec<Shelf> {
    let one = |name: &'static str, id: &'static str| Entry {
        name,
        variants: vec![("", id)],
    };
    let several = |name: &'static str, variants: &[(&'static str, &'static str)]| Entry {
        name,
        variants: variants.to_vec(),
    };
    let shelves = vec![
        Shelf {
            key: "person",
            label: "One person",
            icon: "report-text",
            entries: vec![
                one("Individual sheet", "indiv_complete"),
                one("Kinship", "kinship_report"),
            ],
        },
        Shelf {
            key: "ancestors",
            label: "Their ancestors",
            icon: "report-chart",
            entries: vec![
                several(
                    "List of ancestors",
                    &[
                        ("Simple", "ancestor_report"),
                        ("Detailed", "det_ancestor_report"),
                    ],
                ),
                one("Tree of ancestors", "ancestor_chart"),
                one("Fan of ancestors", "fan_chart"),
                several(
                    "Ends of branches",
                    &[
                        ("Ends of lines", "endofline_report"),
                        ("Count by generation", "number_of_ancestors"),
                    ],
                ),
            ],
        },
        Shelf {
            key: "descendants",
            label: "Their descendants",
            icon: "report-chart",
            entries: vec![
                several(
                    "List of descendants",
                    &[
                        ("Simple", "descend_report"),
                        ("Detailed", "det_descendant_report"),
                    ],
                ),
                several(
                    "Tree of descendants",
                    &[
                        ("From a person", "descend_chart"),
                        ("From a couple", "family_descend_chart"),
                    ],
                ),
            ],
        },
        Shelf {
            key: "family",
            label: "One family",
            icon: "report-graph",
            entries: vec![
                one("Family sheet", "family_group"),
                one("Hourglass", "hourglass_graph"),
                several(
                    "Links between families",
                    &[
                        ("Family lines", "familylines_graph"),
                        ("Relationships", "rel_graph"),
                    ],
                ),
            ],
        },
        Shelf {
            key: "tree",
            label: "The whole tree",
            icon: "report-text",
            entries: vec![
                several(
                    "Birthday calendar",
                    &[("Grid", "calendar"), ("List", "birthday_report")],
                ),
                several(
                    "Statistics",
                    &[
                        ("Diagrams", "statistics_chart"),
                        ("Summary of the tree", "summary"),
                        ("Record holders", "records"),
                    ],
                ),
                one("Timeline", "timeline"),
                one("Places", "place_report"),
            ],
        },
    ];
    // Only what Saga makes is listed.
    shelves
        .into_iter()
        .map(|mut shelf| {
            for entry in &mut shelf.entries {
                entry.variants.retain(|(_, id)| report(id).is_some());
            }
            shelf.entries.retain(|entry| !entry.variants.is_empty());
            shelf
        })
        .filter(|shelf| !shelf.entries.is_empty())
        .collect()
}

/// The group and the entry of Saga's list that a report of Gramps belongs to.
pub fn entry_of(id: &str) -> Option<(Shelf, Entry)> {
    shelves().into_iter().find_map(|shelf| {
        let entry = shelf.entries.iter().find(|e| e.has(id))?.clone();
        Some((shelf, entry))
    })
}

/// The texts of Saga's list, for the check of their translations.
pub fn shelf_wording() -> Vec<&'static str> {
    let mut texts = Vec::new();
    for shelf in shelves() {
        texts.push(shelf.label);
        for entry in shelf.entries {
            texts.push(entry.name);
            texts.extend(
                entry
                    .variants
                    .iter()
                    .map(|(name, _)| *name)
                    .filter(|n| !n.is_empty()),
            );
        }
    }
    texts
}

/// The icon of a category of reports in the list: a graph, a drawn report, a text report.
pub fn group_icon(category: i64) -> &'static str {
    match category {
        CATEGORY_GRAPHVIZ => "report-graph",
        saga_reports::report::constants::CATEGORY_DRAW => "report-chart",
        _ => "report-text",
    }
}

/// The most columns, or rows, of a mosaic set by hand.
pub const MAX_SIDE: usize = 6;

/// The most sheets of a mosaic Saga suggests.
pub const MAX_SHEETS: usize = 12;

/// The reports drawn as one chart, which a mosaic of sheets can take: the trees, the fan chart, the graphs (the calendar, statistics and timeline are already cut into pages).
pub fn takes_mosaic(pdata: &PluginData) -> bool {
    matches!(
        pdata.reportclass,
        ReportClass::AncestorTree
            | ReportClass::DescendTree
            | ReportClass::FanChart
            | ReportClass::FamilyLinesReport
            | ReportClass::RelGraphReport
            | ReportClass::HourGlassReport
    )
}

/// The formats a report can be written in, `(extension, description)`: those of the drawn reports, or of the text reports.
pub fn formats(pdata: &PluginData) -> &'static [(DocFormat, &'static str)] {
    if pdata.category == saga_reports::report::constants::CATEGORY_TEXT {
        &saga_reports::textreport::TEXT_FORMATS
    } else {
        &saga_reports::drawreport::output::DRAW_FORMATS
    }
}

/// The paper sizes the export offers.
pub const PAPERS: [&str; 4] = ["A4", "A3", "A5", "Letter"];

/// What an export writes besides the report's options: its format (one of [`formats`]), its paper (a name of [`PAPERS`]) and orientation, and for a chart the mosaic of sheets it fills.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportChoice {
    pub format: DocFormat,
    pub paper: String,
    pub orientation: i64,
    pub mosaic: Option<MosaicChoice>,
}

impl ExportChoice {
    /// PDF, the report's last paper when it is one of [`PAPERS`] (else A4; and A4 for Gramps' Letter until a paper is chosen, `crate::preferences::paper_chosen`) and its last orientation, no mosaic yet.
    pub fn of(form: &ReportForm) -> ExportChoice {
        let handler = form.options.handler.as_ref();
        let paper = handler
            .map(|h| h.paper_name.clone())
            .filter(|p| PAPERS.contains(&p.as_str()))
            // Gramps' first paper is Letter: Saga keeps it only once a paper was chosen.
            .filter(|p| p != "Letter" || crate::preferences::paper_chosen())
            .unwrap_or_else(|| PAPERS[0].to_owned());
        ExportChoice {
            format: DocFormat::Pdf,
            paper,
            orientation: handler.map_or(PAPER_PORTRAIT, |h| h.orientation),
            mosaic: None,
        }
    }
}

/// The mosaics suggested for a chart and the preview of the one chosen.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub suggestions: Vec<tile::Mosaic>,
    /// An SVG document.
    pub preview: Option<String>,
}

/// The report's two messages, joined.
pub(crate) fn joined((first, second): (String, String)) -> String {
    if second.is_empty() {
        first
    } else {
        format!("{first}\n{second}")
    }
}

/// The options of a report: its menu, and for a graph the options of the graph document, as `_GraphvizReportDialog` adds them (Saga: as `CommandLineReport` does).
fn new_options(pdata: &PluginData, db_name: &str, class: &dyn OptionsClass) -> ReportOptions {
    let mut options = ReportOptions::menu_report(pdata.id, db_name, class);
    if pdata.category == CATEGORY_GRAPHVIZ {
        GVOptions.add_menu_options(&mut options.menu);
        for name in options.menu.get_all_option_names() {
            if !options.options_dict.contains_key(&name) {
                if let Some(option) = options.menu.get_option_by_name(&name) {
                    let value = option.get_value().clone();
                    options.options_dict.insert(name, value);
                }
            }
        }
    }
    options
}

/// For the work done away from the window: the tree read again from `tree_path`, read only, and the report opened on it with `values`, the values of the options on screen.
pub fn reopen(
    tree_path: &std::path::Path,
    pdata: &'static PluginData,
    values: &[(String, PyValue)],
    options_file: &str,
) -> Result<(DbGeneric, ReportForm), Failure> {
    let db = DbGeneric::load(tree_path, true)?;
    let mut form = ReportForm::open(&db, pdata, &Active::default(), options_file)
        .ok_or_else(|| tr("This report cannot be made on this tree."))?;
    for (name, value) in values {
        if form.option(name).is_some() {
            form.options.menu.set_value(name, value.clone());
        }
    }
    form.options.parse_user_options();
    Ok((db, form))
}

/// The texts printed on the sheets of a mosaic, in the interface's language.
pub fn mosaic_texts() -> tile::TileTexts {
    tile::TileTexts {
        glue_here: tr("glue here"),
        plan_title: tr("Assembly plan"),
        plan_order: tr("Glue the sheets left to right, then top to bottom."),
        blank: tr("blank"),
    }
}

/// Saga's own words printed on a chart, in the interface's language.
pub fn chart_texts() -> ChartTexts {
    ChartTexts {
        lights: saga_chart::light::Legend {
            title: tr("Civil status"),
            green: tr("Complete"),
            yellow: tr("Partial"),
            red: tr("Without source"),
        },
    }
}

/// The paper of a document: the size and orientation chosen, with these margins (left, right, top, bottom, in cm).
pub(crate) fn paper_choice(choice: &ExportChoice, margins: &[f64]) -> PaperChoice {
    let sizes = paper_sizes();
    let margin = |i: usize| margins.get(i).copied().unwrap_or(2.54);
    PaperChoice {
        size: sizes
            .iter()
            .find(|p| p.get_name() == choice.paper)
            .unwrap_or(&sizes[0])
            .clone(),
        orientation: choice.orientation,
        margins: [margin(0), margin(1), margin(2), margin(3)],
    }
}

/// A suggested mosaic, chosen.
pub fn mosaic_choice(mosaic: &tile::Mosaic) -> MosaicChoice {
    MosaicChoice {
        columns: mosaic.columns,
        rows: mosaic.rows,
        orientation: mosaic.orientation,
        texts: mosaic_texts(),
    }
}

/// The registration of a report by its id.
pub fn report(id: &str) -> Option<&'static PluginData> {
    registry::get_reg_reports(true)
        .into_iter()
        .find(|p| p.id == id && p.implemented())
}

/// What the interface has active when a report opens, as Gramps' `uistate.get_active`.
#[derive(Debug, Clone, Default)]
pub struct Active {
    pub person: Option<Handle>,
    pub family: Option<Handle>,
}

/// The options of the report on screen.
pub struct ReportForm {
    pub pdata: &'static PluginData,
    class: Box<dyn OptionsClass>,
    pub options: ReportOptions,
    /// The messages for saved options the report does not know.
    pub messages: Vec<String>,
}

impl ReportForm {
    /// The report's options, with its last values read from `file` (`report_options.xml`), then its person and family options set as the dialog's widgets set them.
    pub fn open(
        db: &DbGeneric,
        pdata: &'static PluginData,
        active: &Active,
        file: &str,
    ) -> Option<ReportForm> {
        let class = registry::options_class(db, pdata)?;
        let db_name = db.get_dbname().unwrap_or_default();
        let mut options = new_options(pdata, &db_name, class.as_ref());
        let collection = report_collection(file)
            .or_else(|_| report_collection(""))
            .ok()?;
        let messages = options.load_previous_values(collection);
        let mut form = ReportForm {
            pdata,
            class,
            options,
            messages,
        };
        form.set_people(db, active);
        Some(form)
    }

    /// The options of an item of a book, with the values the book keeps (`BookItemDialog`, whose `is_from_saved_book` keeps the people of the book).
    pub fn of_item(db: &DbGeneric, item: &BookItem) -> Option<ReportForm> {
        let pdata = registry::get_reg_bookitems()
            .into_iter()
            .find(|p| p.id == item.get_name())?;
        let class = registry::options_class(db, pdata)?;
        let db_name = db.get_dbname().unwrap_or_default();
        let mut options = new_options(pdata, &db_name, class.as_ref());
        for (name, value) in item.options_dict() {
            if options.menu.get_option_by_name(name).is_some() {
                options.menu.set_value(name, value.clone());
            }
        }
        options.parse_user_options();
        Some(ReportForm {
            pdata,
            class,
            options,
            messages: Vec::new(),
        })
    }

    /// `GuiPersonOption.__init__` and `GuiFamilyOption.__initialize_family` (without `override`): each person option takes the active person, else its saved value, else the home person, else the first person; each family option the active family, else the first family of the active person, else its saved value, else the first family of the home person, else the first family.
    fn set_people(&mut self, db: &DbGeneric, active: &Active) {
        for name in self.options.menu.get_all_option_names() {
            let Some(option) = self.options.menu.get_option_by_name(&name) else {
                continue;
            };
            let saved = option.get_value().py_str();
            let gid = match option.kind {
                OptionKind::Person => person_option_value(db, active, &saved),
                OptionKind::Family => family_option_value(db, active, &saved),
                _ => continue,
            };
            if let Some(gid) = gid {
                self.set_value(&name, PyValue::Str(gid));
            }
        }
    }

    /// The categories of the menu and the names of their options, in the menu's order.
    ///
    /// The Graphviz options Saga's layout does not read are left out, and so is a category left empty.
    pub fn categories(&self) -> Vec<(String, Vec<String>)> {
        let graph = self.pdata.category == CATEGORY_GRAPHVIZ;
        let gv = if graph {
            let mut menu = saga_reports::menu::Menu::new();
            GVOptions.add_menu_options(&mut menu);
            menu.get_all_option_names()
        } else {
            Vec::new()
        };
        self.options
            .menu
            .get_categories()
            .into_iter()
            .map(|category| {
                let names = self
                    .options
                    .menu
                    .get_option_names(&category)
                    .into_iter()
                    .filter(|name| !gv.contains(name) || GRAPH_OPTIONS.contains(&name.as_str()))
                    .collect::<Vec<_>>();
                // The person or family first: the filters after it are named after it.
                let (mut names, others): (Vec<_>, Vec<_>) = names.into_iter().partition(|name| {
                    self.option(name)
                        .is_some_and(|o| matches!(o.kind, OptionKind::Person | OptionKind::Family))
                });
                names.extend(others);
                (category, names)
            })
            .filter(|(_, names)| !names.is_empty())
            .collect()
    }

    /// An option by name.
    pub fn option(&self, name: &str) -> Option<&MenuOption> {
        self.options.menu.get_option_by_name(name)
    }

    /// Give an option a value: the menu's handlers run (`value-changed`), then the values are read back (`parse_user_options`).
    pub fn set_value(&mut self, name: &str, value: PyValue) {
        self.options.menu.set_value(name, value);
        self.options.parse_user_options();
    }

    /// The menu's defaults again, with the person and family options set as when the report opens (a Saga addition).
    pub fn reset(&mut self, db: &DbGeneric, active: &Active) {
        let handler = self.options.handler.take();
        let db_name = db.get_dbname().unwrap_or_default();
        self.options = new_options(self.pdata, &db_name, self.class.as_ref());
        self.options.handler = handler;
        self.set_people(db, active);
    }

    /// The values of the options, as the report reads them.
    pub fn values(&mut self) -> Vec<(String, PyValue)> {
        self.options.parse_user_options();
        self.options
            .options_dict
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    /// The paper of an export: the size chosen, the report's last orientation and margins (Gramps' defaults: portrait, margins of 2.54 cm, 1 cm for a chart).
    pub fn paper(&self, choice: &ExportChoice) -> PaperChoice {
        let handler = self.options.handler.as_ref();
        let margins = handler
            .map(|h| h.margins.clone())
            .filter(|m| m.len() == 4)
            .unwrap_or_else(|| vec![2.54; 4]);
        let margins =
            saga_reports::drawreport::output::report_margins(self.pdata.category, &margins);
        paper_choice(choice, &margins)
    }

    /// The report's last style sheet, else its default one.
    fn style(&self) -> StyleSheet {
        let mut default_style = StyleSheet::new();
        self.class.make_default_style(&mut default_style);
        self.options
            .handler
            .as_ref()
            .and_then(|h| {
                let file = h.get_stylesheet_savefile(&saga_calc::config::user_dirs().user_data);
                StyleSheetList::new(&file, &default_style)
                    .ok()?
                    .get_style_sheet(&h.style_name)
                    .cloned()
            })
            .unwrap_or(default_style)
    }

    /// `ReportDialog.on_ok_clicked` then `report`: the report made from the options on screen and written to `filename` as `choice` says, with the report's last style sheet; the paper chosen is remembered as the report's. The error is the report's two messages, joined.
    pub fn export(
        &mut self,
        db: &DbGeneric,
        choice: &ExportChoice,
        filename: &str,
    ) -> Result<(), Failure> {
        self.options.parse_user_options();
        let paper = self.paper(choice);
        let style = self.style();
        if let Some(handler) = self.options.handler.as_mut() {
            handler.paper_name = choice.paper.clone();
            handler.orientation = choice.orientation;
        }
        let mosaic = choice.mosaic.as_ref().filter(|_| takes_mosaic(self.pdata));
        run::write_report(
            db,
            self.pdata.reportclass,
            self.pdata.id,
            &self.options.menu,
            &Output {
                format: choice.format,
                paper: &paper,
                style: &style,
                doc_options: None,
                css: "",
                filename,
                mosaic,
                texts: &chart_texts(),
            },
        )
        .map_err(|messages| joined(messages).into())
    }

    /// The mosaics Saga suggests for the chart on `choice`'s paper, one for each number of sheets up to [`MAX_SHEETS`], and the preview of the mosaic chosen (an SVG document); for a report that takes no mosaic, nothing.
    pub fn layout(&mut self, db: &DbGeneric, choice: &ExportChoice) -> Result<Layout, Failure> {
        if !takes_mosaic(self.pdata) {
            return Ok(Layout::default());
        }
        self.options.parse_user_options();
        let paper = self.paper(choice);
        let menu = &self.options.menu;
        let Some(drawing) = run::drawing(
            db,
            self.pdata.reportclass,
            self.pdata.id,
            menu,
            &paper,
            &chart_texts(),
        ) else {
            return Ok(Layout::default());
        };
        let drawing = drawing.map_err(joined)?;
        let Some(chart) = drawing.chart() else {
            return Ok(Layout::default());
        };
        let poster = MosaicChoice {
            columns: 2,
            rows: 1,
            orientation: saga_chart::page::Orientation::Portrait,
            texts: Default::default(),
        };
        let mut suggestions = tile::suggestions(
            &chart,
            &saga_reports::drawreport::output::mosaic_settings(&paper, &poster),
            MAX_SHEETS,
        );
        // One sheet has no overlap or marks: its own fill.
        if let Some(first) = suggestions.first_mut() {
            for orientation in [
                saga_chart::page::Orientation::Portrait,
                saga_chart::page::Orientation::Landscape,
            ] {
                let one = MosaicChoice {
                    columns: 1,
                    rows: 1,
                    orientation,
                    texts: Default::default(),
                };
                let mut settings = saga_reports::drawreport::output::mosaic_settings(&paper, &one);
                settings.orientation = saga_chart::page::OrientationChoice::Fixed(orientation);
                let grid = tile::grid(&chart, &settings);
                if orientation == saga_chart::page::Orientation::Portrait || grid.fill > first.fill
                {
                    *first = tile::Mosaic {
                        columns: 1,
                        rows: 1,
                        orientation,
                        scale: grid.scale,
                        fill: grid.fill,
                    };
                }
            }
        }
        let preview = choice
            .mosaic
            .as_ref()
            .and_then(|mosaic| run::mosaic_preview(&drawing, menu, &paper, mosaic));
        Ok(Layout {
            suggestions,
            preview,
        })
    }

    pub fn save(&mut self) -> std::io::Result<()> {
        self.options.parse_user_options();
        let values = self.options.options_dict.clone();
        match self.options.handler.as_mut() {
            Some(handler) => {
                handler.options_dict = values;
                handler.save_options()
            }
            None => Ok(()),
        }
    }
}

pub(crate) fn person_option_value(db: &DbGeneric, active: &Active, saved: &str) -> Option<String> {
    let person = active
        .person
        .as_ref()
        .and_then(|h| db.get_person_from_handle(h).ok())
        .or_else(|| db.get_person_from_saga_id(saved).ok().flatten())
        .or_else(|| db.get_default_person().ok().flatten())
        .or_else(|| db.find_initial_person().ok().flatten())?;
    person.get_saga_id().cloned()
}

pub(crate) fn family_option_value(db: &DbGeneric, active: &Active, saved: &str) -> Option<String> {
    let saved_family = db
        .get_family_from_saga_id(saved)
        .ok()
        .flatten()
        .and_then(|f| f.handle);
    let first_family = |handle: Option<Handle>| {
        handle
            .and_then(|h| db.get_person_from_handle(&h).ok())
            .and_then(|p| p.get_family_handle_list().first().cloned())
    };
    let handle = active
        .family
        .clone()
        .or_else(|| first_family(active.person.clone()))
        .or(saved_family)
        .or_else(|| {
            db.get_default_person()
                .ok()
                .flatten()
                .and_then(|p| p.get_family_handle_list().first().cloned())
        })
        .or_else(|| db.iter_family_handles().next())?;
    db.get_family_from_handle(&handle)
        .ok()?
        .get_saga_id()
        .cloned()
}

/// `GuiPersonOption.__update_person`: "Name (ID)".
pub fn person_label(db: &DbGeneric, gid: &str) -> Option<String> {
    let person = db.get_person_from_saga_id(gid).ok().flatten()?;
    let name = displayer().display(&person).unwrap_or_default();
    Some(format!("{name} ({gid})"))
}

/// `GuiFamilyOption.__update_family`: "Father and Mother (ID)", with "unknown father" or "unknown mother" for a missing parent.
pub fn family_label(db: &DbGeneric, gid: &str) -> Option<String> {
    let family = db.get_family_from_saga_id(gid).ok().flatten()?;
    let parent = |handle: Option<&String>, unknown: &str| {
        handle
            .filter(|h| !h.is_empty())
            .and_then(|h| db.get_person_from_handle(h).ok())
            .map(|p| displayer().display(&p).unwrap_or_default())
            .unwrap_or_else(|| tr(unknown))
    };
    Some(
        tr("%(father_name)s and %(mother_name)s (%(family_id)s)")
            .replace(
                "%(father_name)s",
                &parent(family.get_father_handle(), "unknown father"),
            )
            .replace(
                "%(mother_name)s",
                &parent(family.get_mother_handle(), "unknown mother"),
            )
            .replace("%(family_id)s", gid),
    )
}

/// The families of the tree, labelled as [`family_label`], for a picker: the Gramps ID as the handle.
pub fn family_choices(db: &DbGeneric) -> Vec<(Handle, String)> {
    db.iter_families()
        .filter_map(Result::ok)
        .filter_map(|f| {
            let gid = f.saga_id.clone()?;
            let label = family_label(db, &gid)?;
            Some((gid, label))
        })
        .collect()
}

/// The people of the tree, labelled as [`person_label`], for a picker: the Gramps ID as the handle.
pub fn person_choices(db: &DbGeneric) -> Vec<(Handle, String)> {
    db.iter_people()
        .filter_map(Result::ok)
        .filter_map(|p| {
            let gid = p.saga_id.clone()?;
            let name = displayer().display(&p).unwrap_or_default();
            Some((gid.clone(), format!("{name} ({gid})")))
        })
        .collect()
}

/// The lines of a `TextOption`'s value.
pub fn text_lines(value: &PyValue) -> String {
    match value {
        PyValue::List(lines) | PyValue::Tuple(lines) => lines
            .iter()
            .map(PyValue::py_str)
            .collect::<Vec<_>>()
            .join("\n"),
        other => other.py_str(),
    }
}

/// A `TextOption`'s value from the text of its field, a line per item (`GuiTextOption.__text_changed`: `text.split("\n")`).
pub fn text_value(text: &str) -> PyValue {
    PyValue::List(
        text.split('\n')
            .map(|line| PyValue::Str(line.to_owned()))
            .collect(),
    )
}

/// The ticks of a `BooleanListOption`: its value `"True,False,…"` read as `GuiBooleanListOption` reads it.
pub fn boolean_list(value: &PyValue, count: usize) -> Vec<bool> {
    let text = value.py_str();
    let mut ticks: Vec<bool> = text.split(',').map(|v| v == "True").collect();
    ticks.resize(count, false);
    ticks
}

/// The Gramps IDs of a `PersonListOption` or `PlaceListOption` (space separated).
pub fn id_list(value: &PyValue) -> Vec<String> {
    value
        .py_str()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// The surnames and colours of a `SurnameColorOption`, as `GuiSurnameColorOption.__value_changed` reads them: surname and colour, alternately, separated by `\xb0` (or by spaces, the format before Gramps 3.0.2).
pub fn surname_colors(value: &PyValue) -> Vec<(String, String)> {
    let text = value.py_str();
    let parts: Vec<&str> = if text.contains('\u{b0}') {
        text.split('\u{b0}').collect()
    } else {
        text.split(' ').collect()
    };
    parts
        .chunks_exact(2)
        .map(|pair| (pair[0].to_owned(), pair[1].to_owned()))
        .collect()
}

/// The value of a `SurnameColorOption` (`GuiSurnameColorOption.__update_value`): each surname and colour followed by `\xb0`.
pub fn surname_colors_value(pairs: &[(String, String)]) -> PyValue {
    PyValue::Str(
        pairs
            .iter()
            .map(|(s, c)| format!("{s}\u{b0}{c}\u{b0}"))
            .collect(),
    )
}

/// The value of a `BooleanListOption` from its ticks (`GuiBooleanListOption.__list_changed`: `str(active)` joined by commas).
pub fn boolean_list_value(ticks: &[bool]) -> PyValue {
    PyValue::Str(
        ticks
            .iter()
            .map(|t| if *t { "True" } else { "False" })
            .collect::<Vec<_>>()
            .join(","),
    )
}
