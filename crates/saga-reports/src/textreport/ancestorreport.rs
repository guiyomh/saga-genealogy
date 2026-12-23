//! Port of gramps/plugins/textreport/ancestorreport.py: the Ahnentafel report, the ancestors of a person numbered by the Sosa-Stradonitz system, one generation after the other, with their births, baptisms, christenings, deaths and burials told by the narrator.

use std::collections::BTreeMap;

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_model::GrampsType;
use saga_model::childreftype::ChildRefType;

use super::{preferences_name_format, value_of};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::drawreport::ancestortree::report_error;
use crate::libs::libnarrate::{Narrator, NarratorOptions};
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, report_locale};
use crate::report::stdoptions;
use crate::report::utils::get_person_mark;
use crate::tr;
use saga_calc::pyvalue::PyValue;

/// `log2(val)`: the log base 2 of a number, as Gramps computes it, `int(math.log(val, 2))`.
fn log2(val: i64) -> i64 {
    // `math.log(x, base)` is `log(x) / log(base)`.
    ((val as f64).ln() / 2f64.ln()) as i64
}

/// `apply_filter`: walk back all the birth parents of the person, storing each in `map` under their index, until `max_generations` is hit.
fn apply_filter(
    database: &dyn ReadDb,
    map: &mut BTreeMap<i64, String>,
    max_generations: i64,
    person_handle: Option<&str>,
    index: i64,
    generation: i64,
) -> Result<(), ReportError> {
    // check for end of the current recursion level. This happens
    // if the person handle is None, or if the max_generations is hit
    let Some(person_handle) = person_handle.filter(|h| !h.is_empty()) else {
        return Ok(());
    };
    if generation > max_generations {
        return Ok(());
    }

    // store the person in the map based off their index number
    // which is passed to the routine.
    map.insert(index, person_handle.to_owned());

    // Gramps returns when the person is `None`; a proxy's `get_person_from_handle` returns `None` for a person it hides.
    let Ok(person) = database.get_person_from_handle(person_handle) else {
        return Ok(());
    };

    let mut father_handle: Option<String> = None;
    let mut mother_handle: Option<String> = None;
    for family_handle in person.get_parent_family_handle_list() {
        let family = database
            .get_family_from_handle(family_handle)
            .map_err(report_error)?;

        // filter the child_ref_list to find the reference that matches
        // the passed person. There should be exactly one, but there is
        // nothing that prevents the same child in the list multiple times.
        let reference = family
            .get_child_ref_list()
            .iter()
            .find(|c| c.r#ref.as_deref() == Some(person_handle));
        if let Some(reference) = reference {
            // If the father_handle is not defined and the relationship is
            // BIRTH, then we have found the birth father. Same applies to
            // the birth mother.
            if father_handle.as_deref().is_none_or(str::is_empty)
                && reference.get_father_relation().value() == ChildRefType::BIRTH
            {
                father_handle = family.father_handle.clone();
            }
            if mother_handle.as_deref().is_none_or(str::is_empty)
                && reference.get_mother_relation().value() == ChildRefType::BIRTH
            {
                mother_handle = family.mother_handle.clone();
            }
        }
    }

    // Recursively call the function. It is okay if the handle is None,
    // since routine handles a handle of None
    apply_filter(
        database,
        map,
        max_generations,
        father_handle.as_deref(),
        index * 2,
        generation + 1,
    )?;
    apply_filter(
        database,
        map,
        max_generations,
        mother_handle.as_deref(),
        index * 2 + 1,
        generation + 1,
    )
}

/// `AncestorReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats.
///
/// Gramps puts the database behind a `CacheProxyDb`, which changes nothing it reads; Saga reads the proxies directly.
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

        let max_generations = value_of(menu, "maxgen").as_int().unwrap_or(0);
        let pgbrk = value_of(menu, "pagebbg").truth();
        let opt_namebrk = value_of(menu, "namebrk").truth();
        let want_ids = value_of(menu, "inc_id").truth();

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

        let mut narrator = Narrator::new(
            db,
            locale,
            NarratorOptions {
                use_fulldate: true,
                ..NarratorOptions::default()
            },
        );

        // `write_report`.
        // Call apply_filter to build the self.map array of people in the
        // database that match the ancestry.
        let mut map = BTreeMap::new();
        apply_filter(
            db,
            &mut map,
            max_generations,
            center_person.handle.as_deref(),
            1,
            1,
        )?;

        // Write the title line. Set an INDEX mark so that this section will be
        // identified as a major category if this is included in a Book report.
        let name = locale
            .name_display
            .display_formal(&center_person)
            .map_err(report_error)?;
        // feature request 2356: avoid genitive form
        let title = locale
            .tr("Ahnentafel Report for %s")
            .replacen("%s", &name, 1);
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        super::heading(doc, &|s: &str| locale.tr(s), "Ahnentafel Report", &name);
        doc.start_paragraph("AHN-Title", None);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();

        // get the entries out of the map, and sort them.
        let mut generation = 0;
        for (key, handle) in &map {
            // check the index number to see if we need to start a new generation
            if generation == log2(*key) {
                // generate a page break if requested
                if pgbrk && generation > 0 {
                    doc.page_break();
                }
                generation += 1;

                // Create the Generation title, set an index marker
                let gen_text =
                    locale
                        .tr("Generation %d")
                        .replacen("%d", &generation.to_string(), 1);
                // don't need any with no page breaks
                let mark = pgbrk.then(|| IndexMark::new(&gen_text, INDEX_TYPE_TOC, 2));
                doc.start_paragraph("AHN-Generation", None);
                doc.write_text(&gen_text, mark.as_ref(), false);
                doc.end_paragraph();
            }

            // Build the entry
            doc.start_paragraph("AHN-Entry", Some(&format!("{key}.")));
            // Gramps leaves the paragraph open when the person is `None`.
            let Ok(person) = db.get_person_from_handle(handle) else {
                continue;
            };
            let name = locale.name_display.display(&person).map_err(report_error)?;
            let mark = get_person_mark(db, Some(&person)).map_err(report_error)?;

            // write the name in bold
            doc.start_bold();
            doc.write_text(name.trim(), mark.as_ref(), false);
            doc.end_bold();
            if want_ids {
                doc.write_text(
                    &format!(" ({})", person.gramps_id.as_deref().unwrap_or("")),
                    None,
                    false,
                );
            }

            // terminate with a period if it is not already terminated.
            // This can happen if the person's name ends with something 'Jr.'
            if name.ends_with('.') && !want_ids {
                doc.write_text(" ", None, false);
            } else {
                doc.write_text(". ", None, false);
            }

            // Add a line break if requested
            if opt_namebrk {
                doc.write_text("\n", None, false);
            }

            narrator.set_subject(&person);
            doc.write_text(&narrator.get_born_string()?, None, false);
            doc.write_text(&narrator.get_baptised_string()?, None, false);
            doc.write_text(&narrator.get_christened_string()?, None, false);
            doc.write_text(&narrator.get_died_string(false)?, None, false);
            doc.write_text(&narrator.get_buried_string()?, None, false);

            doc.end_paragraph();
        }
        Ok(())
    })
}

/// `AncestorOptions`.
#[derive(Debug, Clone, Default)]
pub struct AncestorOptions;

impl OptionsClass for AncestorOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category_name, "pid", pid);

        let mut maxgen = MenuOption::number(
            &tr("Generations"),
            PyValue::Int(10),
            PyValue::Int(1),
            PyValue::Int(100),
            PyValue::Int(1),
        );
        maxgen.set_help(&tr("The number of generations to include in the report"));
        menu.add_option(&category_name, "maxgen", maxgen);

        stdoptions::add_gramps_id_option(menu, &category_name, false);

        let mut pagebbg = MenuOption::boolean(&tr("Page break between generations"), false);
        pagebbg.set_help(&tr("Whether to start a new page after each generation."));
        menu.add_option(&category_name, "pagebbg", pagebbg);

        let mut namebrk = MenuOption::boolean(&tr("Add linebreak after each name"), false);
        namebrk.set_help(&tr("Whether a line break should follow the name."));
        menu.add_option(&category_name, "namebrk", namebrk);

        let category_name = tr("Report Options (2)");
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

    /// Make the default output style for the Ahnentafel report: `AHN-Title`, `AHN-Generation` and `AHN-Entry`.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        // AHN-Title
        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(16.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(1);
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("AHN-Title", &para);

        // AHN-Generation
        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(14.0);
        font.set_italic(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(2);
        para.set_top_margin(0.125);
        para.set_bottom_margin(0.125);
        para.set_description(&tr("The style used for the generation header."));
        default_style.add_paragraph_style("AHN-Generation", &para);

        // AHN-Entry
        let mut para = ParagraphStyle::new();
        para.set_first_indent(-1.0);
        para.set_left_margin(1.0);
        para.set_top_margin(0.125);
        para.set_bottom_margin(0.125);
        para.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("AHN-Entry", &para);
    }
}

#[cfg(test)]
mod tests {
    use super::log2;

    /// `log2` truncates Python's floating point `math.log(val, 2)`.
    #[test]
    fn log2_truncates_the_floating_point_logarithm() {
        assert_eq!(log2(1), 0);
        assert_eq!(log2(2), 1);
        assert_eq!(log2(3), 1);
        assert_eq!(log2(4), 2);
        assert_eq!(log2(7), 2);
        assert_eq!(log2(8), 3);
        assert_eq!(log2(1 << 20), 20);
    }
}
