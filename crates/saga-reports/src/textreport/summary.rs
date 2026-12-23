//! Port of gramps/plugins/textreport/summary.py: the Database Summary report, counts of the objects of the tree, of the people by gender, with incomplete names, without birth dates or families, and the size of the media files.
//!
//! The media files are found through [`MediaFiles`] as in the Detailed Ancestral report (`port/notes.md`, M8). Gramps' `CacheProxyDb` changes nothing the report reads and is left out. The people are read by handle, so that excluded private data is not counted: a deviation (`port/notes.md`, M9).

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_model::datebase::get_date;
use saga_model::mediabase::MediaBase;
use saga_model::person::Person;
use saga_model::surnamebase::SurnameBase;

use super::value_of;
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::drawreport::ancestortree::report_error;
use crate::menu::Menu;
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::MediaFiles;
use crate::report::utils::pt2cm;
use crate::tr;

/// `start_paragraph(style)`, `write_text(text)`, `end_paragraph()`.
fn paragraph(doc: &mut dyn TextDoc, style: &str, text: &str) {
    doc.start_paragraph(style, None);
    doc.write_text(text, None, false);
    doc.end_paragraph();
}

/// `self._(msgid) % number`.
fn count(locale: &ReportLocale, msgid: &str, number: usize) -> String {
    locale.tr(msgid).replacen("%d", &number.to_string(), 1)
}

/// `SummaryReport(database, options, user)` then `write_report`, into `doc`, with the media files found in the process's environment.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    write_report_with_media(database, menu, name_formats, doc, &MediaFiles::process())
}

/// [`write_report`], with the media files of `media` (its warnings are not used).
pub fn write_report_with_media(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
    media: &MediaFiles,
) -> Result<(), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = super::preferences_name_format();
    // `set_locale`, then the proxies (the living one takes the report's locale).
    let locale = report_locale(&trans, name_formats, name_format);
    stdoptions::with_report_database(database, menu, Some(&locale.locale), &mut |db| {
        super::heading(doc, &|s: &str| locale.tr(s), "Database Summary Report", "");
        doc.start_paragraph("SR-Title", None);
        let title = locale.tr("Database Summary Report");
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();

        summarize_people(db, &locale, doc)?;
        for (heading, msgid, number) in [
            (
                "Family Information",
                "Number of families: %d",
                db.get_number_of_families(),
            ),
            (
                "Event Information",
                "Number of events: %d",
                db.get_number_of_events(),
            ),
            (
                "Place Information",
                "Number of places: %d",
                db.get_number_of_places(),
            ),
            (
                "Source Information",
                "Number of sources: %d",
                db.get_number_of_sources(),
            ),
            (
                "Citation Information",
                "Number of citations: %d",
                db.get_number_of_citations(),
            ),
            (
                "Repository Information",
                "Number of repositories: %d",
                db.get_number_of_repositories(),
            ),
        ] {
            paragraph(doc, "SR-Heading", &locale.tr(heading));
            paragraph(doc, "SR-Normal", &count(&locale, msgid, number));
        }
        summarize_media(db, &locale, doc, media)?;
        paragraph(doc, "SR-Heading", &locale.tr("Note Information"));
        paragraph(
            doc,
            "SR-Normal",
            &count(&locale, "Number of notes: %d", db.get_number_of_notes()),
        );
        Ok(())
    })
}

/// `summarize_people`: a summary of all the people in the database.
fn summarize_people(
    db: &dyn ReadDb,
    locale: &ReportLocale,
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    let mut with_media = 0;
    let mut incomp_names = 0;
    let mut disconnected = 0;
    let mut missing_bday = 0;
    let mut males = 0;
    let mut females = 0;
    let mut others = 0;
    let mut unknowns = 0;
    let mut namelist: Vec<String> = Vec::new();

    paragraph(doc, "SR-Heading", &locale.tr("Individuals"));

    let mut num_people = 0;
    // By handle, where Gramps uses `iter_people`, whose people keep their private parts (`port/notes.md`, M9).
    for handle in db.iter_person_handles() {
        let person = db.get_person_from_handle(&handle).map_err(report_error)?;
        num_people += 1;
        let names: Vec<_> = std::iter::once(person.get_primary_name())
            .chain(person.get_alternate_names())
            .collect();

        // Count people with media.
        if !person.get_media_list().is_empty() {
            with_media += 1;
        }

        // Count people with incomplete names.
        for name in &names {
            if name.get_first_name().trim().is_empty() {
                incomp_names += 1;
            } else if !name.get_surname_list().is_empty() {
                for surname in name.get_surname_list() {
                    if surname.get_surname().trim().is_empty() {
                        incomp_names += 1;
                    }
                }
            } else {
                incomp_names += 1;
            }
        }

        // Count people without families.
        if person
            .get_main_parents_family_handle()
            .is_none_or(|h| h.is_empty())
            && person.get_family_handle_list().is_empty()
        {
            disconnected += 1;
        }

        // Count missing birthdays.
        match person.get_birth_ref() {
            Some(birth_ref) => {
                let birth = db
                    .get_event_from_handle(birth_ref.r#ref.as_deref().unwrap_or(""))
                    .map_err(report_error)?;
                if get_date(&birth).is_empty() {
                    missing_bday += 1;
                }
            }
            None => missing_bday += 1,
        }

        // Count genders.
        match person.get_gender() {
            Person::FEMALE => females += 1,
            Person::MALE => males += 1,
            Person::OTHER => others += 1,
            _ => unknowns += 1,
        }

        // Count unique surnames
        for name in &names {
            let surname = name.get_surname();
            let surname = surname.trim();
            if !surname.is_empty() && !namelist.iter().any(|n| n == surname) {
                namelist.push(surname.to_owned());
            }
        }
    }

    for (msgid, number) in [
        ("Number of individuals: %d", num_people),
        ("Males: %d", males),
        ("Females: %d", females),
        ("Individuals with other gender: %d", others),
        ("Individuals with unknown gender: %d", unknowns),
        ("Incomplete names: %d", incomp_names),
        ("Individuals missing birth dates: %d", missing_bday),
        ("Disconnected individuals: %d", disconnected),
        ("Unique surnames: %d", namelist.len()),
        ("Individuals with media objects: %d", with_media),
    ] {
        paragraph(doc, "SR-Normal", &count(locale, msgid, number));
    }
    Ok(())
}

/// `summarize_media`: the number of media objects, the total size of their files in megabytes, and the files not found.
fn summarize_media(
    db: &dyn ReadDb,
    locale: &ReportLocale,
    doc: &mut dyn TextDoc,
    media: &MediaFiles,
) -> Result<(), ReportError> {
    let mut size_in_bytes: u64 = 0;
    let mut notfound = Vec::new();

    paragraph(doc, "SR-Heading", &locale.tr("Media Objects"));

    let handles = db.get_media_handles();
    let total_media = handles.len();
    let mut mbytes = "0".to_owned();
    for media_id in &handles {
        let object = db.get_media_from_handle(media_id).map_err(report_error)?;
        let path = object.get_path();
        match std::fs::metadata((media.path_full)(db, path)) {
            Ok(metadata) => {
                size_in_bytes += metadata.len();
                let digits = size_in_bytes.to_string();
                mbytes = if size_in_bytes <= 999_999 {
                    locale.tr("less than 1")
                } else {
                    digits[..digits.len() - 6].to_owned()
                };
            }
            Err(_) => notfound.push(path.clone()),
        }
    }

    paragraph(
        doc,
        "SR-Normal",
        &count(locale, "Number of unique media objects: %d", total_media),
    );
    paragraph(
        doc,
        "SR-Normal",
        &locale
            .tr("Total size of media objects: %s MB")
            .replacen("%s", &mbytes, 1),
    );

    if !notfound.is_empty() {
        paragraph(doc, "SR-Heading", &locale.tr("Missing Media Objects"));
        for media_path in &notfound {
            paragraph(doc, "SR-Normal", media_path);
        }
    }
    Ok(())
}

/// `SummaryOptions`.
#[derive(Debug, Clone, Default)]
pub struct SummaryOptions;

impl OptionsClass for SummaryOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        stdoptions::add_private_data_option(menu, &category_name, true);
        if let Some(include_private_data) = menu.get_option_by_name_mut("incl_private") {
            include_private_data.set_help(&tr("Whether to count private data"));
        }

        stdoptions::add_living_people_option(
            menu,
            &category_name,
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            false,
        );

        stdoptions::add_localization_option(menu, &category_name);
    }

    /// Make the default output style for the Summary Report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let mut font = FontStyle::new();
        font.set_size(16.0);
        font.set_type_face(FONT_SANS_SERIF);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_header_level(1);
        para.set_bottom_border(1);
        para.set_top_margin(pt2cm(3.0));
        para.set_bottom_margin(pt2cm(3.0));
        para.set_font(&font);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("SR-Title", &para);

        let mut font = FontStyle::new();
        font.set_size(12.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_top_margin(0.0);
        para.set_description(&tr("The style used for second level headings."));
        default_style.add_paragraph_style("SR-Heading", &para);

        let mut font = FontStyle::new();
        font.set_size(12.0);
        let mut para = ParagraphStyle::new();
        para.set_first_indent(-0.75);
        para.set_left_margin(0.75);
        para.set_font(&font);
        para.set_top_margin(pt2cm(3.0));
        para.set_bottom_margin(pt2cm(3.0));
        para.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("SR-Normal", &para);
    }
}
