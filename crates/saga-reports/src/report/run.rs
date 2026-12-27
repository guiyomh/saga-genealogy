//! Saga's own, from `gramps/cli/plug/__init__.py` (`cl_report`) and `gramps/gui/plug/report/_reportdialog.py` (`report`): a report made from its menu and written to a file, the part the command line and the interface share. Gramps calls the report class's `write_report` on the document its dialog or command line built; Saga's reports are functions, chosen here by their report class.

use crate::docgen::DocFormat;
use crate::registry::ReportClass;
use std::collections::HashMap;

use saga_db::DbGeneric;

use crate::docgen::{PaperStyle, StyleSheet};
use saga_chart::fan::FanChart;
use saga_chart::graph::NodeKind;
use saga_chart::light::{self, Light};
use saga_chart::page::Page;
use saga_chart::scene::Scene;
use saga_chart::style::Theme;
use saga_chart::tile::{self, TileSettings, Tiling};
use saga_chart::tree::BoxKind;

use crate::drawreport::chartstyle::{self, ChartTexts, CivilLights};
use crate::drawreport::output::{self, MosaicChoice, PaperChoice};
use crate::drawreport::{
    ancestortree, calendarreport, descendtree, fanchart, statisticschart, timeline,
};
use crate::graph::{familylines, hourglass, relgraph};
use crate::menu::Menu;
use crate::report::book::{self, Book, BookItem};
use crate::report::constants::CATEGORY_TEXT;
use crate::report::options::DocOptions;
use crate::report::reportbase::tree_name_formats;
use crate::report::utils::local_copy;
use crate::textreport::{
    self, alphabeticalindex, ancestorreport, birthdayreport, custombooktext, descendreport,
    detancestralreport, detdescendantreport, endoflinereport, familygroup, indivcomplete,
    kinshipreport, notelinkreport, numberofancestorsreport, placereport, recordsreport,
    simplebooktitle, summary, tableofcontents, tagreport,
};
use crate::themed::{self, Surroundings};

/// Where and how a report is written.
pub struct Output<'a> {
    pub format: DocFormat,
    pub paper: &'a PaperChoice,
    /// The style sheet of a text report.
    pub style: &'a StyleSheet,
    /// The options of the document generator (plain text's characters per line).
    pub doc_options: Option<&'a DocOptions>,
    /// The `css` option of a text report in HTML.
    pub css: &'a str,
    pub filename: &'a str,
    /// The mosaic of sheets of a chart, when one is chosen.
    pub mosaic: Option<&'a MosaicChoice>,
    /// Saga's own words on a chart.
    pub texts: &'a ChartTexts,
}

/// Make the report of `reportclass` (`id` tells the two descendant trees apart) from `menu`, and write it as `out` says. The error is Gramps' two messages.
pub fn write_report(
    database: &DbGeneric,
    reportclass: ReportClass,
    id: &str,
    menu: &Menu,
    out: &Output,
) -> Result<(), (String, String)> {
    match drawing(database, reportclass, id, menu, out.paper, out.texts) {
        Some(drawing) => {
            let pages = pages(&drawing?, menu, out.paper, out.mosaic);
            output::write(&pages, out.format, out.filename)
        }
        None => match text_writer(reportclass) {
            Some(write) => write_text_report(database, menu, out, write),
            None => Ok(()),
        },
    }
}

/// A drawn report before it is laid out on paper.
pub enum Drawing {
    /// One chart, laid out on one page, tiled over sheets, or over a mosaic: a tree chart.
    Tree { scene: Scene, theme: Theme },
    /// A graph: laid out by its pages options, or over a mosaic.
    Graph { scene: Scene, theme: Theme },
    /// A fan chart, drawn at the size it is printed.
    Fan { chart: FanChart, theme: Theme },
    /// Pages already cut to the paper: a calendar, statistics charts, a timeline.
    Pages { scenes: Vec<Scene>, theme: Theme },
}

impl Drawing {
    /// The chart whose proportions choose a mosaic; none for the reports already cut into pages.
    pub fn chart(&self) -> Option<Scene> {
        match self {
            Drawing::Tree { scene, .. } | Drawing::Graph { scene, .. } => Some(scene.clone()),
            Drawing::Fan { chart, theme } => Some(output::fan_probe(chart, theme)),
            Drawing::Pages { .. } => None,
        }
    }
}

fn messages(e: crate::report::ReportError) -> (String, String) {
    let (m1, m2) = e.messages();
    (m1.to_owned(), m2.to_owned())
}

/// The drawing of a drawn report (a chart, a graph, a calendar…) from `menu`, on `paper` for the reports cut into pages, with Saga's own words `texts`; `None` for a text report.
pub fn drawing(
    database: &DbGeneric,
    reportclass: ReportClass,
    id: &str,
    menu: &Menu,
    paper: &PaperChoice,
    texts: &ChartTexts,
) -> Option<Result<Drawing, (String, String)>> {
    let name_formats = tree_name_formats(&database.name_formats);
    let env = saga_db::file::FileEnv::from_process();
    let theme = || chartstyle::theme_of(menu);
    let lights = CivilLights::of(database, menu, texts);
    let lights = lights.as_ref();
    // The lights of a chart of boxes: `people` are its boxes that show a person, by their id, with the person's light.
    let with_lights = |scene: &mut Scene, theme: &Theme, people: HashMap<String, Light>| {
        if let Some(lights) = lights {
            light::add_to_boxes(scene, theme, &people, &lights.legend);
        }
    };
    Some(match reportclass {
        ReportClass::AncestorTree | ReportClass::DescendTree => {
            let image_of = |path: &str| {
                let full = saga_db::file::media_path_full(database, path, None, &env)
                    .unwrap_or_else(|_| path.to_owned());
                crate::graph::image_file(&local_copy(full))
            };
            let chart = if reportclass == ReportClass::AncestorTree {
                ancestortree::run(database, menu, &name_formats, &image_of).map(
                    |(canvas, chart)| {
                        let handles = canvas.boxes.into_iter().map(|b| b.handle).collect();
                        (handles, chart)
                    },
                )
            } else {
                descendtree::run(id, database, menu, &name_formats, &image_of).map(
                    |(canvas, chart)| {
                        let handles = canvas.boxes.into_iter().map(|b| b.handle).collect();
                        (handles, chart)
                    },
                )
            };
            chart.map_err(messages).map(|(handles, chart)| {
                let handles: Vec<Option<String>> = handles;
                let (mut scene, theme) = output::tree_scene(&chart, menu);
                let people = chart
                    .boxes
                    .iter()
                    .zip(&handles)
                    .filter(|(b, _)| matches!(b.kind, BoxKind::Person(_)))
                    .filter_map(|(b, h)| Some((b.id.clone(), lights?.of_handle(h.as_deref()?)?)));
                with_lights(&mut scene, &theme, people.collect());
                Drawing::Tree { scene, theme }
            })
        }
        ReportClass::Calendar => calendarreport::run(database, menu, &name_formats)
            .map_err(messages)
            .map(|calendar| {
                let theme = theme();
                let scenes = calendarreport::pages(&calendar, &theme, paper.usable_cm());
                Drawing::Pages { scenes, theme }
            }),
        ReportClass::StatisticsChart => statisticschart::run(database, menu, &name_formats)
            .map_err(messages)
            .map(|stats| {
                let theme = theme();
                let scenes = statisticschart::pages(&stats, &theme, paper.usable_cm().1);
                Drawing::Pages { scenes, theme }
            }),
        ReportClass::TimeLine => timeline::run(database, menu, &name_formats)
            .map_err(messages)
            .map(|tl| {
                let theme = theme();
                let scenes = timeline::pages(&tl, database, &theme, paper.usable_cm(), lights);
                Drawing::Pages { scenes, theme }
            }),
        ReportClass::FanChart => {
            let theme = chartstyle::fan_theme_of(menu);
            fanchart::run(database, menu, &name_formats, paper.usable_cm(), &|title| {
                paper.title_too_wide(title, &theme)
            })
            .map_err(messages)
            .map(|fan| Drawing::Fan {
                chart: fanchart::chart(&fan, menu, lights),
                theme,
            })
        }
        ReportClass::FamilyLinesReport | ReportClass::RelGraphReport => {
            let mut graph = crate::graph::GraphCollector::default();
            // Saga's thumbnail of a media file is the file itself, read when the graph is drawn.
            let full = |path: &str| {
                local_copy(
                    saga_db::file::media_path_full(database, path, None, &env)
                        .unwrap_or_else(|_| path.to_owned()),
                )
            };
            let run = if reportclass == ReportClass::FamilyLinesReport {
                familylines::run(
                    database,
                    menu,
                    &name_formats,
                    &|path: &str, _rectangle: Option<_>, _size: i64| full(path),
                    &mut graph,
                )
                .map_err(messages)
            } else {
                relgraph::run(
                    database,
                    menu,
                    &name_formats,
                    &|path: &str, _rectangle: Option<_>| {
                        local_copy(
                            saga_db::file::media_path_full(database, path, None, &env)
                                .unwrap_or_default(),
                        )
                    },
                    &mut graph,
                )
                .map_err(messages)
            };
            run.map(|()| {
                let mut chart = crate::graph::layered(
                    &graph,
                    crate::graph::direction_of(menu),
                    false,
                    &|id| crate::graph::gender_accent(database, id),
                    &crate::graph::image_file,
                );
                chart.note = crate::graph::note_of(menu);
                let (mut scene, theme) = output::layered_scene(&chart, menu);
                let people = chart
                    .nodes
                    .iter()
                    .filter(|n| matches!(n.kind, NodeKind::Person(_)))
                    .filter_map(|n| Some((n.id.clone(), lights?.of_id(&n.id)?)));
                with_lights(&mut scene, &theme, people.collect());
                Drawing::Graph { scene, theme }
            })
        }
        ReportClass::HourGlassReport => hourglass::chart(database, menu, &name_formats)
            .map_err(messages)
            .map(|chart| {
                let (mut scene, theme) = output::graph_scene(&chart, menu);
                let people = chart
                    .boxes
                    .iter()
                    .filter(|b| matches!(b.kind, BoxKind::Person(_)))
                    .filter_map(|b| Some((b.id.clone(), lights?.of_id(&b.id)?)));
                with_lights(&mut scene, &theme, people.collect());
                Drawing::Graph { scene, theme }
            }),
        _ => return None,
    })
}

/// The pages of a drawing on `paper`: over the mosaic when one is chosen (not for the reports already cut into pages), else as the report's options lay it out.
pub fn pages(
    drawing: &Drawing,
    menu: &Menu,
    paper: &PaperChoice,
    mosaic: Option<&MosaicChoice>,
) -> Vec<Page> {
    tiling(drawing, menu, paper, mosaic)
        .map(|(tiling, _)| tiling.pages)
        .unwrap_or_else(|| match drawing {
            Drawing::Tree { scene, theme } => output::pages(scene, menu, paper, theme),
            Drawing::Graph { scene, theme } => output::graph_pages(scene, menu, paper, theme),
            Drawing::Fan { chart, theme } => output::fan_pages(chart, theme, menu, paper),
            Drawing::Pages { scenes, theme } => output::scene_pages(scenes, theme, menu, paper),
        })
}

/// The tiling of a chart over a mosaic, and its settings; `None` without a mosaic or for the reports already cut into pages. A fan chart is drawn again at the size of the mosaic, so that its text is sized as it is printed.
pub fn tiling(
    drawing: &Drawing,
    _menu: &Menu,
    paper: &PaperChoice,
    mosaic: Option<&MosaicChoice>,
) -> Option<(Tiling, TileSettings)> {
    let settings = output::mosaic_settings(paper, mosaic?);
    let tiling = match drawing {
        Drawing::Tree { scene, theme } | Drawing::Graph { scene, theme } => {
            tile::tile(scene, &settings, theme)
        }
        Drawing::Fan { chart, theme } => {
            let scene =
                output::fan_scene(chart, theme, &|scene| tile::grid(scene, &settings).scale);
            tile::tile(&scene, &settings, theme)
        }
        Drawing::Pages { .. } => return None,
    };
    Some((tiling, settings))
}

/// The mosaic seen whole, for a preview: the sheets side by side, as an SVG document.
pub fn mosaic_preview(
    drawing: &Drawing,
    menu: &Menu,
    paper: &PaperChoice,
    mosaic: &MosaicChoice,
) -> Option<String> {
    let (tiling, settings) = tiling(drawing, menu, paper, Some(mosaic))?;
    let page = tile::assembled(&tiling, &settings);
    Some(saga_chart::svg::write(
        &page,
        // Outlines, as the viewer of the preview does not have Saga's fonts.
        saga_chart::svg::SvgOptions {
            text_as_outlines: true,
        },
    ))
}

/// A text report's `write_report`, as the reports of `crate::textreport` take it.
pub type WriteTextReport = crate::report::book::WriteItem;

/// The `write_report` of a text report Saga makes, by its report class.
pub fn text_writer(reportclass: ReportClass) -> Option<&'static WriteTextReport> {
    Some(match reportclass {
        ReportClass::AncestorReport => &ancestorreport::write_report,
        ReportClass::DescendantReport => &descendreport::write_report,
        ReportClass::DetAncestorReport => &detancestralreport::write_report,
        ReportClass::DetDescendantReport => &detdescendantreport::write_report,
        ReportClass::EndOfLineReport => &endoflinereport::write_report,
        ReportClass::PlaceReport => &placereport::write_report,
        ReportClass::RecordsReport => &recordsreport::write_report,
        ReportClass::NoteLinkReport => &notelinkreport::write_report,
        ReportClass::TagReport => &tagreport::write_report,
        ReportClass::BirthdayReport => &birthdayreport::write_report,
        ReportClass::SummaryReport => &summary::write_report,
        ReportClass::FamilyGroup => &familygroup::write_report,
        ReportClass::IndivCompleteReport => &indivcomplete::write_report,
        ReportClass::KinshipReport => &kinshipreport::write_report,
        ReportClass::NumberOfAncestorsReport => &numberofancestorsreport::write_report,
        ReportClass::SimpleBookTitle => &simplebooktitle::write_report,
        ReportClass::CustomText => &custombooktext::write_report,
        ReportClass::TableOfContents => &tableofcontents::write_report,
        ReportClass::AlphabeticalIndex => &alphabeticalindex::write_report,
        _ => return None,
    })
}

/// The paper of a text document.
fn paper_style(paper: &PaperChoice) -> PaperStyle {
    let [left, right, top, bottom] = paper.margins;
    PaperStyle::new(&paper.size, paper.orientation, left, right, top, bottom)
}

/// The text part of `cl_report`: the document of the chosen format, with the chosen style sheet, the paper and the document options, written by the report.
fn write_text_report(
    database: &DbGeneric,
    menu: &Menu,
    out: &Output,
    write: &WriteTextReport,
) -> Result<(), (String, String)> {
    let name_formats = tree_name_formats(&database.name_formats);
    let paper = paper_style(out.paper);
    let creator = database.get_researcher().get_name().to_owned();
    textreport::write_document(
        out.format,
        out.style,
        &paper,
        out.doc_options,
        out.css,
        &creator,
        out.filename,
        &mut |doc| write(database, menu, &name_formats, doc),
    )
}

/// Why a book was not written: the item that failed, by its translated name (none when the book itself or its file did), and the two messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookFailure {
    pub item: Option<String>,
    pub messages: (String, String),
}

/// The pages of a book that has a look of Saga's, in its theme: what [`write_book_file`] writes in the PDF. `None` for a book without a look.
pub fn book_pages(
    database: &DbGeneric,
    book: &mut Book,
    paper: &PaperChoice,
    around: &Surroundings,
) -> Option<Result<Vec<saga_chart::page::Page>, BookFailure>> {
    let look = book.look?;
    let user_data = saga_calc::config::user_dirs().user_data.clone();
    if let Err(message) = book::prepare_book(book, &user_data) {
        return Some(Err(BookFailure {
            item: None,
            messages: (message.0, String::new()),
        }));
    }
    let pages = themed::compose(
        database,
        book,
        look,
        &paper_style(paper),
        &item_writer,
        around,
    );
    Some(pages.map_err(|e| BookFailure {
        item: Some(e.item).filter(|i| !i.is_empty()),
        messages: messages(e.error),
    }))
}

/// The making of a book of `cl_book`: each item's options given to its menu, the style sheets of the items making the book's, and the reports written one after the other in one document of `format` on `paper`, with a page break between two. A drawn report stops the book (`port/notes.md`, M8). In PDF, the pages of a book that has a look of Saga's are those of its theme (`crate::themed`), which takes the words and the maps from `around`.
pub fn write_book_file(
    database: &DbGeneric,
    book: &mut Book,
    format: DocFormat,
    paper: &PaperChoice,
    around: &Surroundings,
    filename: &str,
) -> Result<(), BookFailure> {
    let user_data = saga_calc::config::user_dirs().user_data.clone();
    let style = book::prepare_book(book, &user_data).map_err(|message| BookFailure {
        item: None,
        messages: (message.0, String::new()),
    })?;
    if let Some(look) = book.look.filter(|_| format == DocFormat::Pdf) {
        return themed::write(
            database,
            book,
            look,
            &paper_style(paper),
            &item_writer,
            around,
            filename,
        )
        .map_err(|e| BookFailure {
            item: Some(e.item).filter(|i| !i.is_empty()),
            messages: messages(e.error),
        });
    }
    let name_formats = tree_name_formats(&database.name_formats);
    let creator = database.get_researcher().get_name().to_owned();
    let mut failed = None;
    let result = textreport::write_document(
        format,
        &style,
        &paper_style(paper),
        None,
        "",
        &creator,
        filename,
        &mut |doc| {
            book::write_book(database, book, &name_formats, &item_writer, doc).map_err(|e| {
                failed = Some(e.item);
                e.error
            })
        },
    );
    result.map_err(|messages| BookFailure {
        item: failed,
        messages,
    })
}

/// The `write_report` of a book item: that of a text report.
pub fn item_writer(item: &BookItem) -> Option<&'static WriteTextReport> {
    (item.report_category == CATEGORY_TEXT)
        .then(|| text_writer(item.reportclass))
        .flatten()
}
