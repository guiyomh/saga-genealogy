//! Saga's own, from `gramps/cli/plug/__init__.py` (`cl_report`) and `gramps/gui/plug/report/_reportdialog.py` (`report`): a report made from its menu and written to a file, the part the command line and the interface share. Gramps calls the report class's `write_report` on the document its dialog or command line built; Saga's reports are functions, chosen here by their report class.

use saga_db::DbGeneric;

use crate::docgen::{PaperStyle, StyleSheet};
use crate::drawreport::output::{self, PaperChoice};
use crate::drawreport::{
    ancestortree, calendarreport, descendtree, fanchart, statisticschart, timeline,
};
use crate::graph::{familylines, hourglass, relgraph};
use crate::menu::Menu;
use crate::report::options::DocOptions;
use crate::report::reportbase::tree_name_formats;
use crate::textreport::{
    self, alphabeticalindex, ancestorreport, birthdayreport, custombooktext, descendreport,
    detancestralreport, detdescendantreport, endoflinereport, familygroup, indivcomplete,
    kinshipreport, notelinkreport, numberofancestorsreport, placereport, recordsreport,
    simplebooktitle, summary, tableofcontents, tagreport,
};

/// Where and how a report is written.
pub struct Output<'a> {
    /// The extension of the document format.
    pub format: &'a str,
    pub paper: &'a PaperChoice,
    /// The style sheet of a text report.
    pub style: &'a StyleSheet,
    /// The options of the document generator (plain text's characters per line).
    pub doc_options: Option<&'a DocOptions>,
    /// The `css` option of a text report in HTML.
    pub css: &'a str,
    pub filename: &'a str,
}

/// Make the report of `reportclass` (`id` tells the two descendant trees apart) from `menu`, and write it as `out` says. The error is Gramps' two messages.
pub fn write_report(
    database: &DbGeneric,
    reportclass: &str,
    id: &str,
    menu: &Menu,
    out: &Output,
) -> Result<(), (String, String)> {
    match reportclass {
        "AncestorTree" | "DescendTree" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let env = saga_db::file::FileEnv::from_process();
            let image_of = |path: &str| {
                let full = saga_db::file::media_path_full(database, path, None, &env)
                    .unwrap_or_else(|_| path.to_owned());
                crate::graph::image_file(&full)
            };
            let chart = if reportclass == "AncestorTree" {
                ancestortree::run(database, menu, &name_formats, &image_of).map(|(_, chart)| chart)
            } else {
                descendtree::run(id, database, menu, &name_formats, &image_of)
                    .map(|(_, chart)| chart)
            };
            chart
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|chart| {
                    output::draw_tree(&chart, menu, out.paper, out.format, out.filename)
                })
        }
        "Calendar" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let theme = crate::drawreport::chartstyle::theme_of(menu);
            calendarreport::run(database, menu, &name_formats)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|calendar| {
                    let pages = calendarreport::pages(&calendar, &theme, out.paper.usable_cm());
                    output::draw_scenes(&pages, &theme, menu, out.paper, out.format, out.filename)
                })
        }
        "StatisticsChart" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let theme = crate::drawreport::chartstyle::theme_of(menu);
            statisticschart::run(database, menu, &name_formats)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|stats| {
                    let pages = statisticschart::pages(&stats, &theme, out.paper.usable_cm().1);
                    output::draw_scenes(&pages, &theme, menu, out.paper, out.format, out.filename)
                })
        }
        "TimeLine" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let theme = crate::drawreport::chartstyle::theme_of(menu);
            let paper = out.paper;
            timeline::run(database, menu, &name_formats)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|tl| {
                    let pages = timeline::pages(&tl, database, &theme, paper.usable_cm());
                    output::draw_scenes(&pages, &theme, menu, paper, out.format, out.filename)
                })
        }
        "FanChart" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let theme = crate::drawreport::chartstyle::theme_of(menu);
            let paper = out.paper;
            fanchart::run(database, menu, &name_formats, paper.usable_cm(), &|title| {
                paper.title_too_wide(title, &theme)
            })
            .map_err(|e| {
                let (m1, m2) = e.messages();
                (m1.to_owned(), m2.to_owned())
            })
            .and_then(|fan| {
                let chart = fanchart::chart(&fan, menu, &theme);
                output::draw_fan(&chart, &theme, menu, paper, out.format, out.filename)
            })
        }
        "FamilyLinesReport" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let mut graph = crate::graph::GraphCollector::default();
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
                    let mut chart = crate::graph::layered(
                        &graph,
                        crate::graph::direction_of(menu),
                        false,
                        &|id| crate::graph::gender_accent(database, id),
                        &crate::graph::image_file,
                    );
                    chart.note = crate::graph::note_of(menu);
                    output::draw_layered(&chart, menu, out.paper, out.format, out.filename)
                })
        }
        "RelGraphReport" => {
            let name_formats = tree_name_formats(&database.name_formats);
            let mut graph = crate::graph::GraphCollector::default();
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
                    let mut chart = crate::graph::layered(
                        &graph,
                        crate::graph::direction_of(menu),
                        false,
                        &|id| crate::graph::gender_accent(database, id),
                        &crate::graph::image_file,
                    );
                    chart.note = crate::graph::note_of(menu);
                    output::draw_layered(&chart, menu, out.paper, out.format, out.filename)
                })
        }
        "HourGlassReport" => {
            let name_formats = tree_name_formats(&database.name_formats);
            hourglass::chart(database, menu, &name_formats)
                .map_err(|e| {
                    let (m1, m2) = e.messages();
                    (m1.to_owned(), m2.to_owned())
                })
                .and_then(|chart| {
                    output::draw_graph(&chart, menu, out.paper, out.format, out.filename)
                })
        }
        reportclass => match text_writer(reportclass) {
            Some(write) => write_text_report(database, menu, out, write),
            None => Ok(()),
        },
    }
}

/// A text report's `write_report`, as the reports of `crate::textreport` take it.
pub type WriteTextReport = crate::report::book::WriteItem;

/// The `write_report` of a text report Saga makes, by its report class.
pub fn text_writer(reportclass: &str) -> Option<&'static WriteTextReport> {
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

/// The text part of `cl_report`: the document of the chosen format, with the chosen style sheet, the paper and the document options, written by the report.
fn write_text_report(
    database: &DbGeneric,
    menu: &Menu,
    out: &Output,
    write: &WriteTextReport,
) -> Result<(), (String, String)> {
    let name_formats = tree_name_formats(&database.name_formats);
    let [left, right, top, bottom] = out.paper.margins;
    let paper = PaperStyle::new(
        &out.paper.size,
        out.paper.orientation,
        left,
        right,
        top,
        bottom,
    );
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
