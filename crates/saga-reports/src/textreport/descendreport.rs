//! Port of gramps/plugins/textreport/descendreport.py: the descendants of a person, numbered by one of six numbering systems, with their spouses.

use std::collections::HashMap;

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::utils_db::{
    FallbackEvent, get_birth_or_fallback, get_death_or_fallback, get_divorce_or_fallback,
    get_marriage_or_fallback,
};
use saga_model::datebase::DateBase;
use saga_model::family::Family;
use saga_model::person::Person;

use super::{preferences_name_format, value_of};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::drawreport::ancestortree::report_error;
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{find_spouse, get_gender_symbol, get_person_mark, pt2cm, roman};
use crate::tr;
use saga_calc::pyvalue::PyValue;

/// The numbering systems: `PrintSimple`, `PrintHenry`, `PrintDAboville`, `PrintVilliers` and `PrintMeurgey`.
#[derive(Debug, Clone)]
enum Numbering {
    /// `PrintSimple(showdups)`.
    Simple {
        showdups: bool,
        num: HashMap<i64, i64>,
    },
    /// `PrintHenry(modified)`.
    Henry { modified: bool, num: Vec<i64> },
    /// `PrintDAboville`.
    DAboville { num: Vec<i64> },
    /// `PrintVilliers`: the de Villiers/Pama numbering system.
    Villiers { num: HashMap<i64, i64> },
    /// `PrintMeurgey`: the Meurgey de Tupigny numbering system. `childnum[0]` is Gramps' `""`.
    Meurgey { childnum: Vec<i64> },
}

/// `PrintHenry.henry`.
const HENRY: &str = "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// `PrintVilliers.pama`.
const PAMA: &str = "abcdefghijklmnopqrstuvwxyz";

/// Set up the array based on the current level, then increment the current level (initialized with 0): `number` of `PrintHenry` and `PrintDAboville`.
fn step(num: &mut Vec<i64>, level: i64) {
    let level = level as usize;
    // We can go from a level 8 to level 2
    while num.len() > level {
        num.pop();
    }
    if num.len() < level {
        num.push(0);
    }
    if let Some(last) = num.last_mut() {
        *last += 1;
    }
}

impl Numbering {
    fn new(numbering: &str, showdups: bool) -> Result<Self, ReportError> {
        let map = || HashMap::from([(0, 1)]);
        Ok(match numbering {
            "Simple" => Numbering::Simple {
                showdups,
                num: map(),
            },
            "Henry" => Numbering::Henry {
                modified: false,
                num: vec![0],
            },
            "Modified Henry" => Numbering::Henry {
                modified: true,
                num: vec![0],
            },
            "d'Aboville" => Numbering::DAboville { num: vec![0] },
            "de Villiers/Pama" => Numbering::Villiers { num: map() },
            "Meurgey de Tupigny" => Numbering::Meurgey { childnum: vec![0] },
            // Gramps raises `AttributeError`.
            _ => {
                return Err(ReportError::new(
                    &format!("no such numbering: '{numbering}'"),
                    "",
                ));
            }
        })
    }

    /// `number(level)`: the number of the next person at `level`.
    fn number(&mut self, level: i64) -> String {
        match self {
            Numbering::Simple { showdups, num } => {
                if *showdups {
                    // Just show original simple numbering
                    format!("{level}.")
                } else {
                    let mut to_return = level.to_string();
                    if level > 1 {
                        to_return += &format!("-{}", num[&(level - 1)]);
                    }
                    to_return += ".";
                    num.insert(level, 1);
                    *num.get_mut(&(level - 1)).expect("set by the parent") += 1;
                    to_return
                }
            }
            Numbering::Henry { modified, num } => {
                step(num, level);
                // `strd(inti)`: no change needed
                let strd = |inti: i64| format!("({inti})");
                num.iter()
                    .map(|&x| {
                        if !*modified {
                            if x <= HENRY.len() as i64 {
                                HENRY[(x - 1) as usize..x as usize].to_owned()
                            } else {
                                strd(x)
                            }
                        } else if x < 10 {
                            x.to_string()
                        } else {
                            strd(x)
                        }
                    })
                    .collect()
            }
            Numbering::DAboville { num } => {
                step(num, level);
                num.iter().map(i64::to_string).collect::<Vec<_>>().join(".")
            }
            Numbering::Villiers { num } => {
                let mut to_return = PAMA[(level - 1) as usize..level as usize].to_owned();
                if level > 1 {
                    to_return += &num[&(level - 1)].to_string();
                }
                to_return += ".";
                num.insert(level, 1);
                *num.get_mut(&(level - 1)).expect("set by the parent") += 1;
                to_return
            }
            Numbering::Meurgey { childnum } => {
                let dash = if level == 1 {
                    ""
                } else {
                    if (childnum.len() as i64) < level {
                        childnum.push(1);
                    }
                    "-"
                };
                let index = (level - 1) as usize;
                let child = if index == 0 {
                    String::new()
                } else {
                    childnum[index].to_string()
                };
                let to_return = format!("{}{dash}{child}.", roman(level));
                if level > 1 {
                    childnum[index] += 1;
                }
                to_return
            }
        }
    }
}

/// `Printinfo`: what prints the people of the report.
struct Printinfo<'a> {
    database: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    numbering: Numbering,
    showgender: bool,
    showmarriage: bool,
    showdivorce: bool,
    showlifespan: bool,
    want_ids: bool,
    pformat: i64,
}

impl Printinfo<'_> {
    fn name_of(&self, person: &Person) -> Result<String, ReportError> {
        self.locale
            .name_display
            .display(person)
            .map_err(report_error)
    }

    /// `__date_place`: the date and/or place an event happened.
    fn date_place(&self, event: Option<FallbackEvent>) -> Result<String, ReportError> {
        let Some(FallbackEvent { event, .. }) = event else {
            return Ok(String::new());
        };
        let date = self.locale.get_date(event.get_date_object());
        let abbrev = event
            .r#type
            .get_abbreviation_with(self.locale.translation.as_ref());
        if !event.place.is_empty() {
            let place = saga_calc::display_place::displayer()
                .display_event(self.database, Some(&event), self.pformat)
                .map_err(report_error)?;
            Ok(format!("{abbrev} {date} - {place}"))
        } else {
            Ok(format!("{abbrev} {date}"))
        }
    }

    /// `dump_string`: a descriptive string for a person.
    fn dump_string(
        &self,
        doc: &mut dyn TextDoc,
        person: &Person,
        family: Option<&Family>,
    ) -> Result<(), ReportError> {
        let db = self.database;
        let mut string = String::new();

        if self.showlifespan {
            string +=
                &self.date_place(get_birth_or_fallback(db, person, None).map_err(report_error)?)?;
            let tmp =
                self.date_place(get_death_or_fallback(db, person, None).map_err(report_error)?)?;
            if !string.is_empty() && !tmp.is_empty() {
                string += &self.locale.tr(", "); // Arabic OK
            }
            string += &tmp;

            if !string.is_empty() {
                string = format!(" ({string})");
            }
        }

        if let Some(family) = family {
            if self.showmarriage {
                let tmp = self.date_place(
                    get_marriage_or_fallback(db, family, None).map_err(report_error)?,
                )?;
                if !tmp.is_empty() {
                    string += &(self.locale.tr(", ") + &tmp); // Arabic OK
                }
            }

            if self.showdivorce {
                let tmp = self
                    .date_place(get_divorce_or_fallback(db, family, None).map_err(report_error)?)?;
                if !tmp.is_empty() {
                    string += &(self.locale.tr(", ") + &tmp); // Arabic OK
                }
            }

            if self.want_ids {
                string += &format!(" ({})", family.gramps_id.as_deref().unwrap_or(""));
            }
        }

        doc.write_text(&string, None, false);
        Ok(())
    }

    /// `print_person`: the person, with their number as the paragraph's leader.
    fn print_person(
        &mut self,
        doc: &mut dyn TextDoc,
        level: i64,
        person: &Person,
    ) -> Result<String, ReportError> {
        let display_num = self.numbering.number(level);
        doc.start_paragraph(&format!("DR-Level{}", level.min(32)), Some(&display_num));
        let mark = get_person_mark(self.database, Some(person)).map_err(report_error)?;
        if self.showgender {
            doc.write_text(&format!("{} ", get_gender_symbol(person)), None, false);
        }
        doc.write_text(&self.name_of(person)?, mark.as_ref(), false);
        if self.want_ids {
            doc.write_text(
                &format!(" ({})", person.gramps_id.as_deref().unwrap_or("")),
                None,
                false,
            );
        }
        self.dump_string(doc, person, None)?;
        doc.end_paragraph();
        Ok(display_num)
    }

    /// `print_spouse`: the spouse of a family, "Unknown" without one.
    fn print_spouse(
        &self,
        doc: &mut dyn TextDoc,
        level: i64,
        spouse_handle: Option<&str>,
        family: &Family,
    ) -> Result<(), ReportError> {
        // Currently print_spouses is the same for all numbering systems.
        let style = format!("DR-Spouse{}", level.min(32));
        if let Some(spouse_handle) = spouse_handle {
            let spouse = self
                .database
                .get_person_from_handle(spouse_handle)
                .map_err(report_error)?;
            let mark = get_person_mark(self.database, Some(&spouse)).map_err(report_error)?;
            doc.start_paragraph(&style, None);
            let mut name = self.name_of(&spouse)?;
            if self.showgender {
                name = format!("{} {name}", get_gender_symbol(&spouse));
            }
            let text = self
                .locale
                .tr("sp. %(spouse)s")
                .replace("%(spouse)s", &name);
            doc.write_text(&text, mark.as_ref(), false);
            if self.want_ids {
                doc.write_text(
                    &format!(" ({})", spouse.gramps_id.as_deref().unwrap_or("")),
                    None,
                    false,
                );
            }
            self.dump_string(doc, &spouse, Some(family))?;
            doc.end_paragraph();
        } else {
            doc.start_paragraph(&style, None);
            let text = self
                .locale
                .tr("sp. %(spouse)s")
                .replace("%(spouse)s", &self.locale.tr("Unknown"));
            doc.write_text(&text, None, false);
            doc.end_paragraph();
        }
        Ok(())
    }

    /// `print_reference`: the person and their family have already been printed, so print a reference here.
    fn print_reference(
        &self,
        doc: &mut dyn TextDoc,
        level: i64,
        person: &Person,
        display_num: &str,
    ) -> Result<(), ReportError> {
        let mark = get_person_mark(self.database, Some(person)).map_err(report_error)?;
        doc.start_paragraph(&format!("DR-Spouse{}", level.min(32)), None);
        let mut name = self.name_of(person)?;
        if self.showgender {
            name = format!("{} {name}", get_gender_symbol(person));
        }
        let text = self
            .locale
            .tr("sp. see %(reference)s: %(spouse)s")
            .replace("%(reference)s", display_num)
            .replace("%(spouse)s", &name);
        doc.write_text(&text, mark.as_ref(), false);
        doc.end_paragraph();
        Ok(())
    }
}

/// `RecurseDown`: recurse from a person down through their descendants.
struct RecurseDown<'a> {
    max_generations: i64,
    database: &'a dyn ReadDb,
    obj_print: Printinfo<'a>,
    showdups: bool,
    person_printed: HashMap<String, String>,
}

impl RecurseDown<'_> {
    /// `recurse`.
    fn recurse(
        &mut self,
        doc: &mut dyn TextDoc,
        level: i64,
        person: &Person,
        curdepth: Option<&str>,
    ) -> Result<(), ReportError> {
        let person_handle = person.handle.clone().unwrap_or_default();
        let display_num = self.obj_print.print_person(doc, level, person)?;

        let ref_str = match curdepth {
            None => display_num,
            Some(curdepth) => format!("{curdepth} {display_num}"),
        };

        self.person_printed
            .entry(person_handle)
            .or_insert_with(|| ref_str.clone());

        for family_handle in person.get_family_handle_list() {
            let family = self
                .database
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;

            let spouse_handle = find_spouse(person, Some(&family));

            let printed = spouse_handle
                .as_ref()
                .and_then(|h| self.person_printed.get(h).cloned());
            if let (false, Some(reference), Some(spouse_handle)) =
                (self.showdups, printed, spouse_handle.as_deref())
            {
                // Just print a reference
                let spouse = self
                    .database
                    .get_person_from_handle(spouse_handle)
                    .map_err(report_error)?;
                self.obj_print
                    .print_reference(doc, level, &spouse, &reference)?;
            } else {
                self.obj_print
                    .print_spouse(doc, level, spouse_handle.as_deref(), &family)?;

                if let Some(spouse_handle) = spouse_handle {
                    let spouse_num = self
                        .obj_print
                        .locale
                        .tr("%s sp.")
                        .replacen("%s", &ref_str, 1);
                    self.person_printed.insert(spouse_handle, spouse_num);
                }

                if level >= self.max_generations {
                    continue;
                }

                for child_ref in family.get_child_ref_list() {
                    let child = self
                        .database
                        .get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or(""))
                        .map_err(report_error)?;
                    self.recurse(doc, level + 1, &child, Some(&ref_str))?;
                }
            }
        }
        Ok(())
    }
}

/// `DescendantReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats.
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

        let max_generations = value_of(menu, "gen").as_int().unwrap_or(0);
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

        // Initialize the Printinfo class
        let showdups = value_of(menu, "dups").truth();
        let numbering = Numbering::new(&value_of(menu, "numbering").py_str(), showdups)?;

        let showgender = value_of(menu, "showgender").truth();
        let marrs = value_of(menu, "marrs").truth();
        let divs = value_of(menu, "divs").truth();
        let lifespan = value_of(menu, "lifespan").truth();

        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");

        let pformat = value_of(menu, "place_format").as_int().unwrap_or(-1);

        let obj_print = Printinfo {
            database: db,
            locale,
            numbering,
            showgender,
            showmarriage: marrs,
            showdivorce: divs,
            showlifespan: lifespan,
            want_ids,
            pformat,
        };

        // `write_report`.
        let name = locale
            .name_display
            .display(&center_person)
            .map_err(report_error)?;
        super::heading(doc, &|s: &str| locale.tr(s), "Descendant Report", &name);
        doc.start_paragraph("DR-Title", None);
        // feature request 2356: avoid genitive form
        let title = locale.tr("Descendants of %s").replacen("%s", &name, 1);
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();

        let mut recurse = RecurseDown {
            max_generations,
            database: db,
            obj_print,
            showdups,
            person_printed: HashMap::new(),
        };
        recurse.recurse(doc, 1, &center_person, None)
    })
}

/// `DescendantOptions`.
#[derive(Debug, Clone, Default)]
pub struct DescendantOptions;

impl OptionsClass for DescendantOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category_name, "pid", pid);

        let mut numbering =
            MenuOption::enumerated_list(&tr("Numbering system"), PyValue::Str("Simple".into()));
        numbering.set_items(
            [
                ("Simple", "Simple numbering"),
                ("d'Aboville", "d'Aboville numbering"),
                ("Henry", "Henry numbering"),
                ("Modified Henry", "Modified Henry numbering"),
                ("de Villiers/Pama", "de Villiers/Pama numbering"),
                ("Meurgey de Tupigny", "Meurgey de Tupigny numbering"),
            ]
            .into_iter()
            .map(|(value, description)| (PyValue::Str(value.into()), tr(description)))
            .collect(),
            false,
        );
        numbering.set_help(&tr("The numbering system to be used"));
        menu.add_option(&category_name, "numbering", numbering);

        let mut generations = MenuOption::number(
            &tr("Generations"),
            PyValue::Int(10),
            PyValue::Int(1),
            PyValue::Int(15),
            PyValue::Int(1),
        );
        generations.set_help(&tr("The number of generations to include in the report"));
        menu.add_option(&category_name, "gen", generations);

        stdoptions::add_gramps_id_option(menu, &category_name, false);

        let mut showgender = MenuOption::boolean(&tr("Show gender symbol in front of name"), true);
        showgender.set_help(&tr(
            "Whether to show gender symbol in front of name in the report.",
        ));
        menu.add_option(&category_name, "showgender", showgender);

        let mut marrs = MenuOption::boolean(&tr("Show marriage info"), false);
        marrs.set_help(&tr("Whether to show marriage information in the report."));
        menu.add_option(&category_name, "marrs", marrs);

        let mut divs = MenuOption::boolean(&tr("Show divorce info"), false);
        divs.set_help(&tr("Whether to show divorce information in the report."));
        menu.add_option(&category_name, "divs", divs);

        let mut lifespan = MenuOption::boolean(&tr("Show birth and death info"), true);
        lifespan.set_help(&tr(
            "Whether to show birth and death information in the report.",
        ));
        menu.add_option(&category_name, "lifespan", lifespan);

        let mut dups = MenuOption::boolean(&tr("Show duplicate trees"), true);
        dups.set_help(&tr("Whether to show duplicate Family Trees in the report."));
        menu.add_option(&category_name, "dups", dups);

        let category_name = tr("Report Options (2)");
        stdoptions::add_name_format_option(menu, &category_name);
        stdoptions::add_place_format_option(menu, &category_name);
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

    /// Make the default output style for the Descendant Report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let mut fstyle = FontStyle::new();
        fstyle.set_size(12.0);
        fstyle.set_type_face(FONT_SANS_SERIF);
        fstyle.set_bold(1);
        let mut pstyle = ParagraphStyle::new();
        pstyle.set_header_level(1);
        pstyle.set_bottom_border(1);
        pstyle.set_top_margin(pt2cm(3.0));
        pstyle.set_bottom_margin(pt2cm(3.0));
        pstyle.set_font(&fstyle);
        pstyle.set_alignment(PARA_ALIGN_CENTER);
        pstyle.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("DR-Title", &pstyle);

        let mut fstyle = FontStyle::new();
        fstyle.set_size(10.0);
        for i in 1..33_i64 {
            let mut pstyle = ParagraphStyle::new();
            pstyle.set_font(&fstyle);
            pstyle.set_top_margin(pt2cm(fstyle.get_size() * 0.125));
            pstyle.set_bottom_margin(pt2cm(fstyle.get_size() * 0.125));
            pstyle.set_first_indent(-0.5);
            pstyle.set_left_margin(f64::min(10.0, i as f64 - 0.5));
            pstyle.set_description(&tr("The style used for the level %d display.").replacen(
                "%d",
                &i.to_string(),
                1,
            ));
            default_style.add_paragraph_style(&format!("DR-Level{}", i.min(32)), &pstyle);

            let mut pstyle = ParagraphStyle::new();
            pstyle.set_font(&fstyle);
            pstyle.set_top_margin(pt2cm(fstyle.get_size() * 0.125));
            pstyle.set_bottom_margin(pt2cm(fstyle.get_size() * 0.125));
            pstyle.set_left_margin(f64::min(10.0, i as f64 - 0.5));
            pstyle.set_description(
                &tr("The style used for the spouse level %d display.").replacen(
                    "%d",
                    &i.to_string(),
                    1,
                ),
            );
            default_style.add_paragraph_style(&format!("DR-Spouse{}", i.min(32)), &pstyle);
        }
    }
}
