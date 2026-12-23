//! Port of gramps/plugins/textreport/simplebooktitle.py: the Title Page of a book, a title, a subtitle, an optional image and a footer.
//!
//! Deviations (`port/notes.md`, M8): the media file is found and a missing one reported through [`MediaFiles`], as in the Complete Individual report. An image of size 0 is fitted to the page from the document's paper, as Gramps' `DrawDoc.get_usable_width` and `get_usable_height` do for the PDF the book writes; Gramps' plain text, HTML and recording documents lack `get_usable_height` and stop on an `AttributeError`. An image ID the tree lacks is a `ReportError` with Python's message, where Gramps stops on the `AttributeError`. `get_subject` serves Gramps' book dialog only and is not ported.

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::pyvalue::PyValue;

use super::value_of;
use crate::docgen::textdoc::TextDoc;
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::drawreport::ancestortree::report_error;
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::utils::MediaFiles;
use crate::{tr, trc};

/// `start_paragraph(style)`, `write_text(text)`, `end_paragraph()`.
fn paragraph(doc: &mut dyn TextDoc, style: &str, text: &str) {
    doc.start_paragraph(style, None);
    doc.write_text(text, None, false);
    doc.end_paragraph();
}

/// `SimpleBookTitle(database, options, user)` then `write_report`, into `doc`, with the media files found in the process's environment.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    write_report_with_media(database, menu, name_formats, doc, &MediaFiles::process())
}

/// [`write_report`], with the media files and the warnings of `media`.
pub fn write_report_with_media(
    database: &dyn ReadDb,
    menu: &Menu,
    _name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
    media: &MediaFiles,
) -> Result<(), ReportError> {
    let title_string = value_of(menu, "title").py_str();
    let image_size = value_of(menu, "imgsize").as_float().unwrap_or(0.0);
    let subtitle_string = value_of(menu, "subtitle").py_str();
    let footer_string = value_of(menu, "footer").py_str();
    let media_id = value_of(menu, "imgid").py_str();

    paragraph(doc, "SBT-Title", &title_string);
    paragraph(doc, "SBT-Subtitle", &subtitle_string);

    if !media_id.is_empty() {
        let the_object = database
            .get_media_from_saga_id(&media_id)
            .map_err(report_error)?
            .ok_or_else(|| ReportError::new("'NoneType' object has no attribute 'get_path'", ""))?;
        let filename = (media.path_full)(database, the_object.get_path());
        if std::path::Path::new(&filename).exists() {
            let image_size = if image_size != 0.0 {
                image_size
            } else {
                // `DrawDoc.get_usable_width` and `get_usable_height`: the paper less its margins.
                let (width, height) = doc.base().paper.as_ref().map_or((0.0, 0.0), |p| {
                    (p.get_usable_width(), p.get_usable_height())
                });
                (0.8 * width).min(0.7 * height)
            };
            doc.add_media(&filename, "center", image_size, image_size, "", None, None);
        } else {
            (media.warn)(
                &tr("Could not add photo to page"),
                &tr("File %s does not exist").replacen("%s", &filename, 1),
            );
        }
    }

    paragraph(doc, "SBT-Footer", &footer_string);
    Ok(())
}

/// The year of the clock, `time.localtime(time.time())[0]`, in UTC as the oracle runs (`port/notes.md`, M3).
fn this_year() -> i64 {
    let secs = saga_db::clock::time() as i64;
    // 2440588 is the serial day number of 1970-01-01.
    let (year, _, _) = saga_date::gcalendar::gregorian_ymd(2_440_588 + secs.div_euclid(86_400));
    year
}

/// `SimpleBookTitleOptions`. Gramps reads the researcher's name from the database in `add_menu_options`; Saga reads it when the options are made ([`SimpleBookTitleOptions::new`]).
#[derive(Debug, Clone, Default)]
pub struct SimpleBookTitleOptions {
    /// `dbase.get_researcher().get_name()`.
    pub researcher_name: String,
}

impl SimpleBookTitleOptions {
    /// `SimpleBookTitleOptions(name, dbase)`: the name of the researcher of `dbase`.
    pub fn new(dbase: &dyn ReadDb) -> Self {
        SimpleBookTitleOptions {
            researcher_name: dbase.get_researcher().get_name().to_owned(),
        }
    }
}

impl OptionsClass for SimpleBookTitleOptions {
    /// Add the options for this report.
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut title = MenuOption::string(&tr("Title"), &trc("Title of the Book", "book"));
        title.set_help(&tr("Title string for the book."));
        menu.add_option(&category_name, "title", title);

        let mut subtitle = MenuOption::string(&tr("Subtitle"), &tr("Subtitle of the Book"));
        subtitle.set_help(&tr("Subtitle string for the book."));
        menu.add_option(&category_name, "subtitle", subtitle);

        let footer_string = tr("Copyright %(year)d %(name)s")
            .replace("%(year)d", &this_year().to_string())
            .replace("%(name)s", &self.researcher_name);
        let mut footer = MenuOption::string(&tr("Footer"), &footer_string);
        footer.set_help(&tr("Footer string for the page."));
        menu.add_option(&category_name, "footer", footer);

        let mut imgid = MenuOption::media(&tr("Image"));
        imgid.set_help(&saga_i18n::own(
            "Gramps ID of the media object to use as an image.",
        ));
        menu.add_option(&category_name, "imgid", imgid);

        let mut imgsize = MenuOption::number(
            &tr("Image Size"),
            PyValue::Int(0),
            PyValue::Int(0),
            PyValue::Int(20),
            PyValue::Float(0.1),
        );
        imgsize.set_help(&tr(
            "Size of the image in cm. A value of 0 indicates that the image should be fit to the page.",
        ));
        menu.add_option(&category_name, "imgsize", imgsize);
    }

    /// Make the default output style for the Simple Book Title report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(16.0);
        font.set_bold(1);
        font.set_italic(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(1);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_padding(0.5);
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("SBT-Title", &para);

        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(14.0);
        font.set_italic(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(2);
        para.set_padding(0.5);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the subtitle."));
        default_style.add_paragraph_style("SBT-Subtitle", &para);

        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(10.0);
        font.set_italic(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(2);
        para.set_padding(0.5);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the footer."));
        default_style.add_paragraph_style("SBT-Footer", &para);
    }
}
