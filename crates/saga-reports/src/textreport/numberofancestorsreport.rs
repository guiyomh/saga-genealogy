//! Port of gramps/plugins/textreport/numberofancestorsreport.py: the number of ancestors of a person in each generation, and the share of the theoretical number they make.

use std::collections::HashMap;

use indexmap::{IndexMap, IndexSet};
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_model::baseobj::Handle;
use saga_model::person::Person;

use super::{preferences_name_format, value_of};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, report_locale};
use crate::report::stdoptions;
use crate::report::utils::pt2cm;
use crate::tr;

/// `NumberOfAncestorsReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = preferences_name_format();
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    // `run_private_data_option`; this report has no living people option.
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let pid = value_of(menu, "pid").py_str();
        let person = db.get_person_from_saga_id(&pid)?.ok_or_else(|| {
            ReportError::new(
                &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
                "",
            )
        })?;
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");

        // `"(%s%%)" % self._locale.format_string("%3.2f", …)`. Gramps writes the total line with plain `%`, always with a decimal point; Saga writes every percentage alike (`port/notes.md`, M8).
        let percentage = |value: f64| {
            locale
                .locale
                .format_string("%3.2f", value, false)
                .map(|number| format!("({number}%)"))
                .map_err(|err| ReportError::new(&format!("{err:?}"), ""))
        };

        // `thisgen` and `all_people` are Python dicts: insertion order, which only the sums read.
        let mut thisgen: IndexMap<String, i64> = IndexMap::new();
        let mut all_people: HashMap<String, i64> = HashMap::new();
        let mut total_theoretical = 0.0_f64;
        thisgen.insert(person.handle.clone().unwrap_or_default(), 1);

        let name = locale.name_display.display(&person)?;
        super::heading(
            doc,
            &|s: &str| locale.tr(s),
            "Number of Ancestors Report",
            &name,
        );
        doc.start_paragraph("NOA-Title", None);
        // feature request 2356: avoid genitive form
        let title = locale
            .tr("Number of Ancestors for %s")
            .replacen("%s", &name, 1);
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();

        let ancestors = Ancestors::of(db, &person)?;
        let mut thisgensize = 1;
        let mut gen_number = 0;
        while thisgensize > 0 {
            thisgensize = 0;
            if !thisgen.is_empty() {
                thisgensize = thisgen.len();
                gen_number += 1;
                let theoretical = 2f64.powi(gen_number - 1);
                total_theoretical += theoretical;
                let sum: i64 = thisgen.values().sum();
                let percent = percentage(sum as f64 / theoretical * 100.0)?;
                let text = locale
                    .translation
                    .ngettext(
                        "Generation {number} has {count} individual. {percent}",
                        "Generation {number} has {count} individuals. {percent}",
                        thisgensize as i64,
                    )
                    .replace("{number}", &gen_number.to_string())
                    .replace("{count}", &thisgensize.to_string())
                    .replace("{percent}", &percent);
                doc.start_paragraph("NOA-Normal", None);
                doc.write_text(&text, None, false);
                doc.end_paragraph();
            }

            let temp = std::mem::take(&mut thisgen);
            for (person_handle, person_data) in temp {
                for parent in &ancestors.parents[&person_handle] {
                    *thisgen.entry(parent.clone()).or_insert(0) += person_data;
                    *all_people.entry(parent.clone()).or_insert(0) += person_data;
                }
            }
        }

        let percent = if total_theoretical != 1.0 {
            let sum: i64 = all_people.values().sum();
            percentage(sum as f64 / (total_theoretical - 1.0) * 100.0)?
        } else {
            "0".to_owned()
        };
        let text = locale
            .tr("Total ancestors in generations %(second_generation)d to %(last_generation)d is %(count)d. %(percent)s")
            .replace("%(second_generation)d", "2")
            .replace("%(last_generation)d", &gen_number.to_string())
            .replace("%(count)d", &all_people.len().to_string())
            .replace("%(percent)s", &percent);
        doc.start_paragraph("NOA-Normal", None);
        doc.write_text(&text, None, false);
        doc.end_paragraph();

        for handle in &ancestors.own_ancestors {
            let person = db.get_person_from_handle(handle)?;
            let name = locale.name_display.display(&person)?;
            let text = format!("{} {name}", locale.tr("Relationship loop detected:"));
            doc.start_paragraph("NOA-Normal", None);
            doc.write_text(&text, None, false);
            doc.end_paragraph();
        }
        Ok(())
    })
}

/// The ancestors of a person by the main parents, without the links that would go round for ever. Gramps follows them, and never ends.
struct Ancestors {
    /// The parents of each, less those who are also below them in the lineage.
    parents: HashMap<Handle, Vec<Handle>>,
    /// Who is among their own ancestors, by a mistake in the tree.
    own_ancestors: IndexSet<Handle>,
}

impl Ancestors {
    fn of(db: &dyn ReadDb, person: &Person) -> Result<Self, ReportError> {
        let mut found = Ancestors {
            parents: HashMap::new(),
            own_ancestors: IndexSet::new(),
        };
        // Everyone met with all their parents, and where each loop closes.
        let mut all_parents = HashMap::new();
        let mut loops = IndexSet::new();
        // The lineage from the person to the one visited, each with the parents left to visit.
        let start = person.handle.clone().unwrap_or_default();
        let parents = main_parents(db, person)?;
        all_parents.insert(start.clone(), parents.clone());
        let mut lineage = IndexMap::from([(start, parents)]);
        while let Some((child, to_visit)) = lineage.last_mut() {
            let child = child.clone();
            let Some(parent) = to_visit.pop() else {
                lineage.pop();
                found.parents.entry(child).or_default().reverse();
                continue;
            };
            if lineage.contains_key(&parent) {
                loops.insert(parent);
                continue;
            }
            let known = found.parents.contains_key(&parent);
            (found.parents.entry(child).or_default()).push(parent.clone());
            if !known {
                let parents = main_parents(db, &db.get_person_from_handle(&parent)?)?;
                all_parents.insert(parent.clone(), parents.clone());
                lineage.insert(parent, parents);
            }
        }
        // Each is their own ancestor who is both above and below where a loop closes.
        let mut all_children: HashMap<Handle, Vec<Handle>> = HashMap::new();
        for (child, parents) in &all_parents {
            for parent in parents {
                let children = all_children.entry(parent.clone()).or_default();
                children.push(child.clone());
            }
        }
        for person in &loops {
            let below = reached(person, &all_children);
            let above = reached(person, &all_parents);
            let both = above.into_iter().filter(|one| below.contains(one));
            found.own_ancestors.extend(both);
        }
        Ok(found)
    }
}

/// Everyone met from a person by these links, the nearest first; the person too when the links come back to them.
fn reached(person: &Handle, links: &HashMap<Handle, Vec<Handle>>) -> IndexSet<Handle> {
    let of = |one: &Handle| links.get(one).into_iter().flatten().cloned();
    let mut met: IndexSet<Handle> = of(person).collect();
    let mut at = 0;
    while let Some(one) = met.get_index(at).cloned() {
        met.extend(of(&one));
        at += 1;
    }
    met
}

/// The father, then the mother, of the main family of parents.
fn main_parents(db: &dyn ReadDb, person: &Person) -> Result<Vec<Handle>, ReportError> {
    let Some(family) = person.get_main_parents_family_handle() else {
        return Ok(Vec::new());
    };
    let family = db.get_family_from_handle(family)?;
    let parents = [family.father_handle, family.mother_handle];
    Ok(parents.into_iter().flatten().collect())
}

/// `NumberOfAncestorsOptions`.
#[derive(Debug, Clone, Default)]
pub struct NumberOfAncestorsOptions;

impl OptionsClass for NumberOfAncestorsOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");
        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category_name, "pid", pid);
        stdoptions::add_name_format_option(menu, &category_name);
        stdoptions::add_private_data_option(menu, &category_name, true);
        stdoptions::add_localization_option(menu, &category_name);
    }

    /// Make the default output style for the Number of Ancestors Report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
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
        default_style.add_paragraph_style("NOA-Title", &para);

        let mut font = FontStyle::new();
        font.set_size(12.0);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("NOA-Normal", &para);
    }
}
