//! The base classes of documents and reports: gramps/gen/plug/docgen/basedoc.py, gramps/gen/plug/docgen/drawdoc.py, gramps/gen/plug/report/_reportbase.py and gramps/gen/plug/report/_constants.py. Gramps has no tests for them; these check each method against the Gramps code.

mod common;

use saga_reports::docgen::recording::RecordingTextDoc;
use saga_reports::docgen::textdoc::IndexMark;
use saga_reports::docgen::{
    BaseDoc, Doc, DrawDoc, FontStyle, PAPER_LANDSCAPE, PAPER_PORTRAIT, PaperSize, PaperStyle,
    ParagraphStyle, StyleSheet,
};
use saga_reports::report::constants::{
    CATEGORY_BOOK, CATEGORY_CODE, CATEGORY_DRAW, CATEGORY_GRAPHVIZ, CATEGORY_TEXT, CATEGORY_TREE,
    CATEGORY_WEB, book_categories, standalone_categories,
};
use saga_reports::report::reportbase::ReportBase;
use serde_json::json;

/// A drawing document whose strings are as wide as they have characters, as Gramps' abstract `DrawDoc` leaves the drawing to each document.
struct CountingDoc {
    base: BaseDoc,
}

impl Doc for CountingDoc {
    fn base(&self) -> &BaseDoc {
        &self.base
    }
    fn base_mut(&mut self) -> &mut BaseDoc {
        &mut self.base
    }
    fn open(&mut self, _filename: &str) -> std::io::Result<()> {
        Ok(())
    }
    fn close(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl DrawDoc for CountingDoc {
    fn start_page(&mut self) {}
    fn end_page(&mut self) {}
    fn string_width(&self, _fontstyle: &FontStyle, text: &str) -> f64 {
        text.chars().count() as f64
    }
    fn draw_path(&mut self, _style: &str, _path: &[(f64, f64)]) {}
    fn draw_box(
        &mut self,
        _style: &str,
        _text: &str,
        _x: f64,
        _y: f64,
        _w: f64,
        _h: f64,
        _mark: Option<&IndexMark>,
    ) {
    }
    fn draw_text(&mut self, _: &str, _: &str, _: f64, _: f64, _: Option<&IndexMark>) {}
    fn center_text(&mut self, _: &str, _: &str, _: f64, _: f64, _: Option<&IndexMark>) {}
    fn rotate_text(
        &mut self,
        _: &str,
        _: &[String],
        _: f64,
        _: f64,
        _: f64,
        _: Option<&IndexMark>,
    ) {
    }
    fn draw_line(&mut self, _: &str, _: f64, _: f64, _: f64, _: f64) {}
}

fn paper(orientation: i64) -> PaperStyle {
    PaperStyle::new(
        &PaperSize::new("A4", 29.7, 21.0),
        orientation,
        1.0,
        2.0,
        3.0,
        4.0,
    )
}

fn sheet() -> StyleSheet {
    let mut sheet = StyleSheet::new();
    sheet.add_paragraph_style("A", &ParagraphStyle::new());
    sheet
}

#[test]
fn basedoc_keeps_creator_direction_and_init() {
    let mut doc = CountingDoc {
        base: BaseDoc::new(&sheet(), Some(paper(PAPER_PORTRAIT))),
    };
    assert_eq!(doc.get_creator(), "");
    assert!(!doc.get_rtl_doc());
    assert!(!doc.base().init_called);
    doc.set_creator("Researcher");
    doc.set_rtl_doc(true);
    doc.init();
    assert_eq!(doc.get_creator(), "Researcher");
    assert!(doc.get_rtl_doc());
    assert!(doc.base().init_called);
}

#[test]
fn basedoc_style_sheet_is_a_copy_both_ways() {
    let mut given = sheet();
    let mut doc = CountingDoc {
        base: BaseDoc::new(&given, None),
    };
    // `set_style_sheet` keeps a copy: changing the sheet given does not change the document's.
    given.add_paragraph_style("B", &ParagraphStyle::new());
    doc.set_style_sheet(&given);
    given.add_paragraph_style("C", &ParagraphStyle::new());
    // `get_style_sheet` gives a copy: changing it does not change the document's.
    let mut got = doc.get_style_sheet();
    got.add_paragraph_style("D", &ParagraphStyle::new());
    let mut names = doc.get_style_sheet().get_paragraph_style_names();
    names.sort();
    assert_eq!(names, ["A", "B"]);
}

#[test]
fn drawdoc_usable_area_is_the_paper_less_its_margins() {
    let doc = CountingDoc {
        base: BaseDoc::new(&sheet(), Some(paper(PAPER_PORTRAIT))),
    };
    assert_eq!(doc.get_usable_width(), 21.0 - (2.0 + 1.0));
    assert_eq!(doc.get_usable_height(), 29.7 - (3.0 + 4.0));
    let doc = CountingDoc {
        base: BaseDoc::new(&sheet(), Some(paper(PAPER_LANDSCAPE))),
    };
    assert_eq!(doc.get_usable_width(), 29.7 - (2.0 + 1.0));
    assert_eq!(doc.get_usable_height(), 21.0 - (3.0 + 4.0));
}

#[test]
fn drawdoc_multiline_width_cuts_lines_as_python_splitlines() {
    let doc = CountingDoc {
        base: BaseDoc::new(&sheet(), None),
    };
    let font = FontStyle::new();
    assert_eq!(doc.string_multiline_width(&font, ""), 0.0);
    assert_eq!(doc.string_multiline_width(&font, "ab\nabcd\nabc"), 4.0);
    assert_eq!(doc.string_multiline_width(&font, "abc\r\nab"), 3.0);
    // A lone carriage return, a form feed and the Unicode line separator end lines in Python.
    assert_eq!(doc.string_multiline_width(&font, "abc\rabcd"), 4.0);
    assert_eq!(doc.string_multiline_width(&font, "ab\u{0c}abc"), 3.0);
    assert_eq!(doc.string_multiline_width(&font, "a\u{2028}ab"), 2.0);
}

#[test]
fn report_init_sets_the_creator_and_opens_only_with_an_output() {
    let db = common::example_db();
    let researcher = saga_calc::dbread::ReadDb::get_researcher(db)
        .get_name()
        .to_owned();
    assert!(!researcher.is_empty());

    let mut doc = RecordingTextDoc::new(&sheet(), None);
    let report = ReportBase::open(db, &mut doc, Some("out.txt")).unwrap();
    assert!(report.standalone);
    assert_eq!(doc.get_creator(), researcher);
    report.end_report(&mut doc).unwrap();
    assert_eq!(doc.calls, [json!(["open", "out.txt"]), json!(["close"])]);

    for output in [None, Some("")] {
        let mut doc = RecordingTextDoc::new(&sheet(), None);
        let report = ReportBase::open(db, &mut doc, output).unwrap();
        assert!(!report.standalone);
        report.end_report(&mut doc).unwrap();
        assert!(doc.calls.is_empty(), "{output:?}: {:?}", doc.calls);
    }
}

#[test]
fn report_set_locale_gives_the_document_its_direction() {
    let db = common::example_db();
    for (language, rtl, contents) in [("he", true, "תוכן"), ("fr", false, "Contenus")] {
        let mut doc = RecordingTextDoc::new(&sheet(), None);
        let mut report = ReportBase::open(db, &mut doc, None).unwrap();
        let locale = report.set_locale(language, &mut doc, &[], 0);
        assert_eq!(locale.tr("Contents"), contents, "{language}");
        assert_eq!(doc.get_rtl_doc(), rtl, "{language}");
    }
}

#[test]
fn categories_are_gramps_ones() {
    assert_eq!(
        standalone_categories(),
        [
            (CATEGORY_TEXT, "RepText", "Text Reports".to_owned()),
            (CATEGORY_DRAW, "RepGraph", "Graphical Reports".to_owned()),
            (CATEGORY_CODE, "RepCode", "Code Generators".to_owned()),
            (CATEGORY_WEB, "RepWeb", "Web Pages".to_owned()),
            (CATEGORY_BOOK, "RepBook", "Books".to_owned()),
            (CATEGORY_GRAPHVIZ, "Graphs", "Graphs".to_owned()),
            (CATEGORY_TREE, "Trees", "Trees".to_owned()),
        ]
    );
    // `gramps/gen/plug/_pluginreg.py`.
    assert_eq!(
        [
            CATEGORY_TEXT,
            CATEGORY_DRAW,
            CATEGORY_CODE,
            CATEGORY_WEB,
            CATEGORY_BOOK,
            CATEGORY_GRAPHVIZ,
            CATEGORY_TREE
        ],
        [0, 1, 2, 3, 4, 5, 6]
    );
    assert_eq!(
        book_categories(),
        [
            (CATEGORY_TEXT, "Text".to_owned()),
            (CATEGORY_DRAW, "Graphics".to_owned())
        ]
    );
}
