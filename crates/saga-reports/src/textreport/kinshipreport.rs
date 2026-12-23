//! Port of gramps/plugins/textreport/kinshipreport.py: the kin of a person (spouses, descendants, ancestors, siblings, aunts and uncles, nephews and nieces, cousins), grouped by relationship.

use indexmap::IndexMap;
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::relationship::{RelationshipCalculator, get_relationship_calculator};
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_model::datebase::DateBase;

use super::{non_empty, preferences_name_format, value_of};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::drawreport::ancestortree::report_error;
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{get_person_mark, pt2cm};
use crate::tr;
use saga_calc::pyvalue::PyValue;

/// `kinship_map` and `spouse_map`: `map[Ga][Gb]` is a list of person handles; Python dicts, in insertion order.
type KinMap = IndexMap<i64, IndexMap<i64, Vec<String>>>;

/// `KinshipReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats.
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
        let int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
        let truth = |name: &str| value_of(menu, name).truth();
        let pid = value_of(menu, "pid").py_str();
        let person = db
            .get_person_from_saga_id(&pid)
            .map_err(report_error)?
            .ok_or_else(|| {
                ReportError::new(
                    &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
                    "",
                )
            })?;
        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");
        let rel_calc = get_relationship_calculator(true, Some(&locale.locale));

        let mut report = Kinship {
            db,
            locale,
            rel_calc,
            max_descend: int("maxdescend"),
            max_ascend: int("maxascend"),
            inc_ids: truth("incids"),
            inc_spouses: truth("incspouses"),
            inc_cousins: truth("inccousins"),
            inc_aunts: truth("incaunts"),
            kinship_map: KinMap::new(),
            spouse_map: KinMap::new(),
        };
        let handle = person.handle.clone().unwrap_or_default();
        report.write_report(doc, &person, &handle)
    })
}

/// `KinshipReport`.
struct Kinship<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    rel_calc: RelationshipCalculator,
    max_descend: i64,
    max_ascend: i64,
    inc_ids: bool,
    inc_spouses: bool,
    inc_cousins: bool,
    inc_aunts: bool,
    kinship_map: KinMap,
    spouse_map: KinMap,
}

impl Kinship<'_> {
    /// `write_report`.
    fn write_report(
        &mut self,
        doc: &mut dyn TextDoc,
        person: &saga_model::person::Person,
        person_handle: &str,
    ) -> Result<(), ReportError> {
        let pname = self
            .locale
            .name_display
            .display(person)
            .map_err(report_error)?;

        super::heading(doc, &|s: &str| self.locale.tr(s), "Kinship Report", &pname);
        doc.start_paragraph("KIN-Title", None);
        // feature request 2356: avoid genitive form
        let title = self
            .locale
            .tr("Kinship Report for %s")
            .replacen("%s", &pname, 1);
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();

        if self.inc_spouses {
            let spouse_handles = self.get_spouse_handles(person_handle)?;
            if !spouse_handles.is_empty() {
                self.write_people(doc, &self.locale.tr("Spouses"), &spouse_handles)?;
            }
        }

        // Collect all descendants of the person
        self.traverse_down(person_handle, 0, 1, None)?;

        // Collect all ancestors/aunts/uncles/nephews/cousins of the person
        self.traverse_up(person_handle, 1, 0)?;

        // Write Kin
        for (ga, gbs) in &self.kinship_map {
            let (ga, ga_ref) = (*ga, ga);
            for (gb, people) in gbs {
                let gb = *gb;
                // To understand these calculations, see:
                // http://en.wikipedia.org/wiki/Cousin#Mathematical_definitions
                let x = ga.min(gb);
                let y = (ga - gb).abs();
                // Skip unrequested people
                if (x == 1 && y > 0 && !self.inc_aunts) || (x > 1 && !self.inc_cousins) {
                    continue;
                }

                let title = self.get_rel_str(ga, gb, false)?;
                self.write_people(doc, &self.locale.tr(&title), people)?;

                if self.inc_spouses
                    && let Some(spouses) = self.spouse_map.get(ga_ref).and_then(|m| m.get(&gb))
                {
                    let title = self.get_rel_str(ga, gb, true)?;
                    self.write_people(doc, &self.locale.tr(&title), spouses)?;
                }
            }
        }
        Ok(())
    }

    /// `rel_calc.get_plural_relationship_string(Ga, Gb, in_law_b=...)`.
    fn get_rel_str(&self, ga: i64, gb: i64, in_law_b: bool) -> Result<String, ReportError> {
        self.rel_calc
            .language
            .get_plural_relationship_string(ga, gb, "", "", true, false, in_law_b)
            .map_err(report_error)
    }

    /// `traverse_down`: the descendants of the person, down to `max_descend`. `ga` is the number of generations from the main person to the common ancestor, `gb` from this person to the common ancestor; `skip_handle` is the descendant that brought us to this generation.
    fn traverse_down(
        &mut self,
        person_handle: &str,
        ga: i64,
        gb: i64,
        skip_handle: Option<&str>,
    ) -> Result<(), ReportError> {
        for child_handle in self.get_children_handles(person_handle)? {
            if Some(child_handle.as_str()) != skip_handle {
                add_to(&mut self.kinship_map, &child_handle, ga, gb);

                if self.inc_spouses {
                    for spouse_handle in self.get_spouse_handles(&child_handle)? {
                        add_to(&mut self.spouse_map, &spouse_handle, ga, gb);
                    }
                }

                if gb < self.max_descend {
                    self.traverse_down(&child_handle, ga, gb + 1, None)?;
                }
            }
        }
        Ok(())
    }

    /// `traverse_up`: the ancestors of the person, up to `max_ascend`, and their other descendants.
    fn traverse_up(&mut self, person_handle: &str, ga: i64, gb: i64) -> Result<(), ReportError> {
        for parent_handle in self.get_parent_handles(person_handle)? {
            add_to(&mut self.kinship_map, &parent_handle, ga, gb);
            self.traverse_down(&parent_handle, ga, gb + 1, Some(person_handle))?;
            if ga < self.max_ascend {
                self.traverse_up(&parent_handle, ga + 1, 0)?;
            }
        }
        Ok(())
    }

    /// `get_parent_handles`: the parents of the person's main family.
    fn get_parent_handles(&self, person_handle: &str) -> Result<Vec<String>, ReportError> {
        let mut parent_handles = Vec::new();
        let person = self
            .db
            .get_person_from_handle(person_handle)
            .map_err(report_error)?;
        if let Some(family_handle) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
        {
            let family = self
                .db
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;
            if let Some(father_handle) = non_empty(&family.father_handle) {
                parent_handles.push(father_handle.clone());
            }
            if let Some(mother_handle) = non_empty(&family.mother_handle) {
                parent_handles.push(mother_handle.clone());
            }
        }
        Ok(parent_handles)
    }

    /// `get_spouse_handles`: the spouses of the person, once each.
    fn get_spouse_handles(&self, person_handle: &str) -> Result<Vec<String>, ReportError> {
        let mut spouses: Vec<String> = Vec::new();
        let person = self
            .db
            .get_person_from_handle(person_handle)
            .map_err(report_error)?;
        for family_handle in person.get_family_handle_list() {
            let family = self
                .db
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;
            let father_handle = non_empty(&family.father_handle);
            let mother_handle = non_empty(&family.mother_handle);
            let mut spouse_handle = None;
            if mother_handle.is_some() && family.father_handle.as_deref() == Some(person_handle) {
                spouse_handle = mother_handle;
            } else if father_handle.is_some()
                && family.mother_handle.as_deref() == Some(person_handle)
            {
                spouse_handle = father_handle;
            }

            if let Some(spouse_handle) = spouse_handle
                && !spouses.contains(spouse_handle)
            {
                spouses.push(spouse_handle.clone());
            }
        }
        Ok(spouses)
    }

    /// `get_children_handles`: the children of all the person's families.
    fn get_children_handles(&self, person_handle: &str) -> Result<Vec<String>, ReportError> {
        let mut children = Vec::new();
        let person = self
            .db
            .get_person_from_handle(person_handle)
            .map_err(report_error)?;
        for family_handle in person.get_family_handle_list() {
            let family = self
                .db
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;
            for child_ref in family.get_child_ref_list() {
                children.push(child_ref.r#ref.clone().unwrap_or_default());
            }
        }
        Ok(children)
    }

    /// `write_people`: a group of people, under its title.
    fn write_people(
        &self,
        doc: &mut dyn TextDoc,
        title: &str,
        people_handles: &[String],
    ) -> Result<(), ReportError> {
        // `title[0].upper() + title[1:]`: Rust's full uppercase mapping is Python's.
        let mut chars = title.chars();
        let cap_title = match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        };
        let subtitle = format!("{cap_title} ({})", people_handles.len());
        doc.start_paragraph("KIN-Subtitle", None);
        let mark = IndexMark::new(&cap_title, INDEX_TYPE_TOC, 2);
        doc.write_text(&subtitle, Some(&mark), false);
        doc.end_paragraph();
        for person_handle in people_handles {
            self.write_person(doc, person_handle)?;
        }
        Ok(())
    }

    /// `write_person`: the name of the person, with the dates of birth and death.
    fn write_person(&self, doc: &mut dyn TextDoc, person_handle: &str) -> Result<(), ReportError> {
        let person = self
            .db
            .get_person_from_handle(person_handle)
            .map_err(report_error)?;

        let mut name = self
            .locale
            .name_display
            .display(&person)
            .map_err(report_error)?;
        if self.inc_ids {
            name = format!("{}: {name}", person.saga_id.as_deref().unwrap_or(""));
        }
        let mark = get_person_mark(self.db, Some(&person)).map_err(report_error)?;
        let mut birth_date = String::new();
        if let Some(birth) = get_birth_or_fallback(self.db, &person, None).map_err(report_error)? {
            birth_date = self.locale.get_date(birth.event.get_date_object());
        }

        let mut death_date = String::new();
        if let Some(death) = get_death_or_fallback(self.db, &person, None).map_err(report_error)? {
            death_date = self.locale.get_date(death.event.get_date_object());
        }
        let mut dates = String::new();
        if !birth_date.is_empty() || !death_date.is_empty() {
            dates = format!(" ({birth_date} - {death_date})");
        }

        doc.start_paragraph("KIN-Normal", None);
        doc.write_text(&name, mark.as_ref(), false);
        doc.write_text(&dates, None, false);
        doc.end_paragraph();
        Ok(())
    }
}

/// `add_kin` and `add_spouse`: a person handle added to the map, once.
fn add_to(map: &mut KinMap, person_handle: &str, ga: i64, gb: i64) {
    let people = map.entry(ga).or_default().entry(gb).or_default();
    if !people.iter().any(|h| h == person_handle) {
        people.push(person_handle.to_owned());
    }
}

/// `KinshipOptions`.
#[derive(Debug, Clone, Default)]
pub struct KinshipOptions;

impl OptionsClass for KinshipOptions {
    /// Add options to the menu for the kinship report.
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category_name, "pid", pid);

        let number = |label: &str, value: i64, min: i64, max: i64| {
            MenuOption::number(
                &tr(label),
                PyValue::Int(value),
                PyValue::Int(min),
                PyValue::Int(max),
                PyValue::Int(1),
            )
        };
        let mut maxdescend = number("Max Descendant Generations", 2, 1, 50);
        maxdescend.set_help(&tr("The maximum number of descendant generations"));
        menu.add_option(&category_name, "maxdescend", maxdescend);

        let mut maxascend = number("Max Ancestor Generations", 2, 1, 50);
        maxascend.set_help(&tr("The maximum number of ancestor generations"));
        menu.add_option(&category_name, "maxascend", maxascend);

        let mut incids = MenuOption::boolean(&saga_i18n::own("Show Gramps ID"), false);
        incids.set_help(&saga_i18n::own("Whether to show Gramps ID"));
        menu.add_option(&category_name, "incids", incids);

        let mut incspouses = MenuOption::boolean(&tr("Include spouses"), true);
        incspouses.set_help(&tr("Whether to include spouses"));
        menu.add_option(&category_name, "incspouses", incspouses);

        let mut inccousins = MenuOption::boolean(&tr("Include cousins"), true);
        inccousins.set_help(&tr("Whether to include cousins"));
        menu.add_option(&category_name, "inccousins", inccousins);

        let mut incaunts = MenuOption::boolean(&tr("Include aunts/uncles/nephews/nieces"), true);
        incaunts.set_help(&tr("Whether to include aunts/uncles/nephews/nieces"));
        menu.add_option(&category_name, "incaunts", incaunts);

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

    /// Make the default output style for the Kinship Report.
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
        default_style.add_paragraph_style("KIN-Title", &para);

        let mut font = FontStyle::new();
        font.set_size(12.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_header_level(3);
        para.set_font(&font);
        para.set_top_margin(pt2cm(6.0));
        para.set_description(&tr("The style used for second level headings."));
        default_style.add_paragraph_style("KIN-Subtitle", &para);

        let mut font = FontStyle::new();
        font.set_size(10.0);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_left_margin(0.5);
        para.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("KIN-Normal", &para);
    }
}
