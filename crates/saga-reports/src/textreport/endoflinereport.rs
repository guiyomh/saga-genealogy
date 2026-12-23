//! Port of gramps/plugins/textreport/endoflinereport.py: the ancestors of a person who are missing a parent, by generation, each with the line that links them to the person.

use indexmap::IndexMap;
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_model::datebase::DateBase;
use saga_model::person::Person;

use super::{non_empty, preferences_name_format, value_of};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{
    FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet, TableCellStyle,
    TableStyle,
};
use crate::drawreport::ancestortree::report_error;
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{get_person_mark, pt2cm};
use crate::tr;

/// `eol_map[generation][person_handle][pedigree_idx][ancestor_handle_idx]`: Python dicts, in insertion order.
type EolMap = IndexMap<i64, IndexMap<String, Vec<Vec<String>>>>;

/// `EndOfLineReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = preferences_name_format();
    // `set_locale`, `run_date_format_option`, then the proxies (the living one takes the report's locale), then `run_name_format_option`.
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        stdoptions::run_date_format_option(&mut base, menu);
        let pid = value_of(menu, "pid").py_str();
        let center_person = db
            .get_person_from_gramps_id(&pid)
            .map_err(report_error)?
            .ok_or_else(|| {
                ReportError::new(
                    &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
                    "",
                )
            })?;
        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");

        let mut eol_map = EolMap::new();
        get_eol(db, &mut eol_map, &center_person, 1, &[])?;
        let report = EndOfLine { db, locale };
        report.write_report(doc, &center_person, &eol_map)
    })
}

/// `get_eol`: recursively find the end of the line for each person.
fn get_eol(
    db: &dyn ReadDb,
    eol_map: &mut EolMap,
    person: &Person,
    generation: i64,
    pedigree: &[String],
) -> Result<(), ReportError> {
    let person_handle = person.handle.clone().unwrap_or_default();
    let mut new_pedigree = pedigree.to_vec();
    new_pedigree.push(person_handle.clone());
    let mut person_is_eol = false;
    let families = person.get_parent_family_handle_list();

    if pedigree.contains(&person_handle) {
        // This is a severe error!
        // It indicates a loop in ancestry: A -> B -> A
        person_is_eol = true;
    } else if families.is_empty() {
        person_is_eol = true;
    } else {
        for family_handle in families {
            let family = db
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;
            let father_handle = non_empty(&family.father_handle);
            let mother_handle = non_empty(&family.mother_handle);
            if let Some(handle) = father_handle {
                let father = db.get_person_from_handle(handle).map_err(report_error)?;
                get_eol(db, eol_map, &father, generation + 1, &new_pedigree)?;
            }
            if let Some(handle) = mother_handle {
                let mother = db.get_person_from_handle(handle).map_err(report_error)?;
                get_eol(db, eol_map, &mother, generation + 1, &new_pedigree)?;
            }
            if father_handle.is_none() || mother_handle.is_none() {
                person_is_eol = true;
            }
        }
    }

    if person_is_eol {
        // This person is the end of a line
        eol_map
            .entry(generation)
            .or_default()
            .entry(person_handle)
            .or_default()
            .push(new_pedigree);
    }
    Ok(())
}

/// What `write_report` and its rows read: the report's database and locale.
struct EndOfLine<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
}

impl EndOfLine<'_> {
    fn name_of(&self, person: &Person) -> Result<String, ReportError> {
        self.locale
            .name_display
            .display(person)
            .map_err(report_error)
    }

    /// `write_report`.
    fn write_report(
        &self,
        doc: &mut dyn TextDoc,
        center_person: &Person,
        eol_map: &EolMap,
    ) -> Result<(), ReportError> {
        let pname = self.name_of(center_person)?;

        super::heading(
            doc,
            &|s: &str| self.locale.tr(s),
            "End of Line Report",
            &pname,
        );
        doc.start_paragraph("EOL-Title", None);
        // feature request 2356: avoid genitive form
        let title = self
            .locale
            .tr("End of Line Report for %s")
            .replacen("%s", &pname, 1);
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();

        doc.start_paragraph("EOL-Subtitle", None);
        // feature request 2356: avoid genitive form
        let title = self
            .locale
            .tr("All the ancestors of %s who are missing a parent")
            .replacen("%s", &pname, 1);
        doc.write_text(&title, None, false);
        doc.end_paragraph();

        doc.start_table("EolTable", "EOL-Table");
        let mut generations: Vec<_> = eol_map.iter().collect();
        generations.sort_by_key(|(generation, _)| **generation);
        for (generation, handles) in generations {
            self.write_generation_row(doc, *generation);
            for (person_handle, pedigrees) in handles {
                self.write_person_row(doc, person_handle)?;
                for pedigree in pedigrees {
                    self.write_pedigree_row(doc, pedigree)?;
                }
            }
        }
        doc.end_table();
        Ok(())
    }

    /// `write_generation_row`: a row in the table showing the generation.
    fn write_generation_row(&self, doc: &mut dyn TextDoc, generation: i64) {
        doc.start_row();
        doc.start_cell("EOL_GenerationCell", 2);
        doc.start_paragraph("EOL-Generation", None);
        let text = self
            .locale
            .tr("Generation %d")
            .replacen("%d", &generation.to_string(), 1);
        doc.write_text(&text, None, false);
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();
    }

    /// `write_person_row`: a row in the table with information about the given person.
    fn write_person_row(
        &self,
        doc: &mut dyn TextDoc,
        person_handle: &str,
    ) -> Result<(), ReportError> {
        let person = self
            .db
            .get_person_from_handle(person_handle)
            .map_err(report_error)?;

        let name = self.name_of(&person)?;
        let mark = get_person_mark(self.db, Some(&person)).map_err(report_error)?;
        let mut birth_date = String::new();
        if let Some(birth_ref) = person.get_birth_ref() {
            let event = self
                .db
                .get_event_from_handle(birth_ref.r#ref.as_deref().unwrap_or(""))
                .map_err(report_error)?;
            birth_date = self.locale.get_date(event.get_date_object());
        }
        let mut death_date = String::new();
        if let Some(death_ref) = person.get_death_ref() {
            let event = self
                .db
                .get_event_from_handle(death_ref.r#ref.as_deref().unwrap_or(""))
                .map_err(report_error)?;
            death_date = self.locale.get_date(event.get_date_object());
        }
        let mut dates = String::new();
        if !birth_date.is_empty() || !death_date.is_empty() {
            dates = format!(" ({birth_date} - {death_date})");
        }

        doc.start_row();
        doc.start_cell("EOL-TableCell", 2);
        doc.start_paragraph("EOL-Normal", None);
        doc.write_text(&name, mark.as_ref(), false);
        doc.write_text(&dates, None, false);
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();
        Ok(())
    }

    /// `write_pedigree_row`: a row in the table with the person's family line.
    fn write_pedigree_row(
        &self,
        doc: &mut dyn TextDoc,
        pedigree: &[String],
    ) -> Result<(), ReportError> {
        let mut names = Vec::new();
        for person_handle in pedigree {
            let person = self
                .db
                .get_person_from_handle(person_handle)
                .map_err(report_error)?;
            names.push(self.name_of(&person)?);
        }
        let text = names.join(" -- ");
        doc.start_row();
        doc.start_cell("EOL-TableCell", 1);
        doc.end_cell();
        doc.start_cell("EOL-TableCell", 1);
        doc.start_paragraph("EOL-Pedigree", None);
        doc.write_text(&text, None, false);
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();
        Ok(())
    }
}

/// `EndOfLineOptions`.
#[derive(Debug, Clone, Default)]
pub struct EndOfLineOptions;

impl OptionsClass for EndOfLineOptions {
    /// Add options to the menu for the End of Line report.
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");
        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category_name, "pid", pid);
        stdoptions::add_name_format_option(menu, &category_name);
        stdoptions::add_private_data_option(menu, &category_name, true);
        stdoptions::add_living_people_option(
            menu,
            &category_name,
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_localization_option(menu, &category_name);
        stdoptions::add_date_format_option(menu, &category_name, "trans");
    }

    /// Make the default output style for the End of Line Report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        // Paragraph Styles
        let mut font = FontStyle::new();
        font.set_size(16.0);
        font.set_type_face(FONT_SANS_SERIF);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_header_level(1);
        para.set_bottom_border(1);
        para.set_bottom_margin(pt2cm(8.0));
        para.set_font(&font);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("EOL-Title", &para);

        // `font.set(face=FONT_SANS_SERIF, size=12, italic=1)`.
        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(12.0);
        font.set_italic(1);
        let mut para = ParagraphStyle::new();
        para.set_bottom_margin(pt2cm(6.0));
        para.set_font(&font);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the subtitle."));
        default_style.add_paragraph_style("EOL-Subtitle", &para);

        let mut font = FontStyle::new();
        font.set_size(10.0);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_top_margin(pt2cm(6.0));
        para.set_bottom_margin(pt2cm(6.0));
        para.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("EOL-Normal", &para);

        let mut font = FontStyle::new();
        font.set_size(12.0);
        font.set_italic(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_top_margin(pt2cm(6.0));
        para.set_description(&tr("The style used for the generation header."));
        default_style.add_paragraph_style("EOL-Generation", &para);

        let mut font = FontStyle::new();
        font.set_size(8.0);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_top_margin(0.0);
        para.set_bottom_margin(pt2cm(6.0));
        para.set_description(&tr("The style used for details."));
        default_style.add_paragraph_style("EOL-Pedigree", &para);

        // Table Styles
        let cell = TableCellStyle::new();
        default_style.add_cell_style("EOL-TableCell", &cell);

        let mut cell = TableCellStyle::new();
        cell.set_bottom_border(1);
        default_style.add_cell_style("EOL_GenerationCell", &cell);

        let mut table = TableStyle::new();
        table.set_width(100);
        table.set_columns(2);
        table.set_column_width(0, 10);
        table.set_column_width(1, 90);
        default_style.add_table_style("EOL-Table", &table);
    }
}
