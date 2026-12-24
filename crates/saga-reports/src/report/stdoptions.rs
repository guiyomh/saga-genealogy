//! Port of gramps/gen/plug/report/stdoptions.py: the options many reports share, and what they do when the report runs.
//!
//! Deviations (`port/notes.md`, M8): `run_private_data_option` and `run_living_people_option` replace `report.database` with a proxy in Gramps; Saga's proxies borrow the database they wrap, so [`with_report_database`] applies both and gives the result to the report's code. The date format option's examples are dates of `today`, from the clock tests fix (`saga_db::clock`), or a parameter of [`add_date_format_option_at`]. `run_date_format_option` returns the warning Gramps gives to `report._user.warn`.

use std::rc::Rc;
use std::sync::Arc;

use saga_calc::alive::today;
use saga_calc::dbread::ReadDb;
use saga_calc::proxy::living::LivingProxyDb;
use saga_calc::proxy::private::PrivateProxyDb;
use saga_calc::pyvalue::PyValue;
use saga_calc::sagalocale::{SagaLocale, saga_locale};
use saga_date::date::Date;
use saga_date::datehandler;
use saga_i18n::Translation;

use super::reportbase::{
    ReportBase, locale_date_displayer, locale_date_formats, registration_locale,
};
use crate::menu::{Menu, MenuOption, Signal};
use crate::tr;

/// `SagaLocale.DEFAULT_TRANSLATION_STR`.
pub const DEFAULT_TRANSLATION_STR: &str = "default";

/// `_T_(value, context)`: a deferred translation, with its context before `\x04`.
fn t_(value: &str, context: &str) -> String {
    if context.is_empty() {
        value.to_owned()
    } else {
        format!("{context}\x04{value}")
    }
}

/// The languages of the translation options: `(code, name)` in the order of the names' sort keys.
fn languages() -> Vec<(String, String)> {
    let glocale = saga_locale();
    let mut languages: Vec<(String, String)> = glocale
        .get_language_dict()
        .into_iter()
        .map(|(name, code)| (code, name))
        .collect();
    languages.sort_by_key(|(_, name)| glocale.sort_key(name));
    languages
}

fn translation_option(label: &str, help: &str) -> MenuOption {
    let mut trans =
        MenuOption::enumerated_list(label, PyValue::Str(DEFAULT_TRANSLATION_STR.to_owned()));
    trans.add_item(
        PyValue::Str(DEFAULT_TRANSLATION_STR.to_owned()),
        &tr("Default"),
    );
    for (code, name) in languages() {
        trans.add_item(PyValue::Str(code), &name);
    }
    trans.set_help(help);
    trans
}

/// `add_localization_option(menu, category)`: the option `trans`.
pub fn add_localization_option(menu: &mut Menu, category: &str) {
    let trans = translation_option(
        &tr("Translation"),
        &tr("The translation to be used for the report."),
    );
    menu.add_option(category, "trans", trans);
}

/// `add_extra_localization_option(menu, category, name, optname)`.
pub fn add_extra_localization_option(menu: &mut Menu, category: &str, name: &str, optname: &str) {
    let trans = translation_option(
        &tr(name),
        &tr("The additional translation to be used for the report."),
    );
    menu.add_option(category, optname, trans);
}

/// `preferences.name-format`.
fn config_name_format() -> i64 {
    saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(1)
}

/// `preferences.date-format`.
pub(crate) fn config_date_format() -> i64 {
    saga_calc::config::config()
        .get("preferences.date-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0)
}

/// `add_name_format_option(menu, category)`: the option `name_format`, set to the preference.
pub fn add_name_format_option(menu: &mut Menu, category: &str) {
    let mut name_format = MenuOption::enumerated_list(&tr("Name format"), PyValue::Int(0));
    name_format.add_item(PyValue::Int(0), &tr("Default"));
    let formats = saga_calc::display_name::displayer().get_name_format(false, false, true);
    for (number, name, _format_string, _active) in formats {
        name_format.add_item(PyValue::Int(number), &name);
    }
    name_format.set_help(&tr("Select the format to display names"));
    name_format.set_value(PyValue::Int(config_name_format()));
    menu.add_option(category, "name_format", name_format);
}

/// `run_name_format_option(report, menu)`: the report's name displayer takes the option's format when it is not the preference's.
pub fn run_name_format_option(report: &mut ReportBase, menu: &Menu) -> i64 {
    let current_format = config_name_format();
    let name_format = menu
        .get_option_by_name("name_format")
        .and_then(|o| o.get_value().as_int())
        .unwrap_or(0);
    if name_format != current_format {
        if let Some(locale) = report.locale.as_mut() {
            locale.name_display.set_default_format(name_format);
        }
    }
    name_format
}

/// `add_private_data_option(menu, category, default=True)`: the option `incl_private`.
pub fn add_private_data_option(menu: &mut Menu, category: &str, default: bool) {
    let mut incl_private = MenuOption::boolean(&tr("Include data marked private"), default);
    incl_private.set_help(&tr("Whether to include private data"));
    menu.add_option(category, "incl_private", incl_private);
}

/// `add_living_people_option(menu, category, mode, after_death_years, process_names)`: the options `living_people` and `years_past_death`, the second available only when living people are not all included.
pub fn add_living_people_option(
    menu: &mut Menu,
    category: &str,
    mode: i64,
    after_death_years: i64,
    process_names: bool,
) {
    let mut living_people = MenuOption::enumerated_list(&tr("Living People"), PyValue::Int(mode));
    let mut items = vec![(
        PyValue::Int(LivingProxyDb::MODE_INCLUDE_ALL),
        t_("Included, and all data", "'living people'"),
    )];
    if process_names {
        items.push((
            PyValue::Int(LivingProxyDb::MODE_INCLUDE_FULL_NAME_ONLY),
            t_("Full names, but data removed", "'living people'"),
        ));
        items.push((
            PyValue::Int(LivingProxyDb::MODE_INCLUDE_LAST_NAME_ONLY),
            t_("Given names replaced, and data removed", "'living people'"),
        ));
        items.push((
            PyValue::Int(LivingProxyDb::MODE_REPLACE_COMPLETE_NAME),
            t_(
                "Complete names replaced, and data removed",
                "'living people'",
            ),
        ));
    }
    items.push((
        PyValue::Int(LivingProxyDb::MODE_EXCLUDE_ALL),
        t_("Not included", "'living people'"),
    ));
    living_people.set_items(items, true);
    living_people.set_help(&tr("How to handle living people"));
    menu.add_option(category, "living_people", living_people);
    let living_people_changed: Rc<dyn Fn(&mut Menu)> = Rc::new(|menu: &mut Menu| {
        let all = menu.get_option_by_name("living_people").is_some_and(|o| {
            o.get_value()
                .py_eq(&PyValue::Int(LivingProxyDb::MODE_INCLUDE_ALL))
        });
        menu.set_available("years_past_death", !all);
    });
    menu.connect(
        "living_people",
        Signal::ValueChanged,
        living_people_changed.clone(),
    );
    let mut years_past_death = MenuOption::number(
        &tr("Years from death to consider living"),
        PyValue::Int(after_death_years),
        PyValue::Int(0),
        PyValue::Int(100),
        PyValue::Int(1),
    );
    years_past_death.set_help(&tr("Whether to restrict data on recently-dead people"));
    menu.add_option(category, "years_past_death", years_past_death);
    living_people_changed(menu);
}

/// `run_private_data_option` and `run_living_people_option`, in that order: the database the report reads, behind the privacy proxy when private data is not included, then the living proxy when living people are not all included, given to `f`.
pub fn with_report_database<R>(
    db: &dyn ReadDb,
    menu: &Menu,
    llocale: Option<&SagaLocale>,
    f: &mut dyn FnMut(&dyn ReadDb) -> R,
) -> R {
    let private = menu
        .get_option_by_name("incl_private")
        .is_some_and(|o| !o.get_value().truth());
    if private {
        let proxy = PrivateProxyDb::new(db);
        return with_living(&proxy, menu, llocale, f);
    }
    with_living(db, menu, llocale, f)
}

fn with_living<R>(
    db: &dyn ReadDb,
    menu: &Menu,
    llocale: Option<&SagaLocale>,
    f: &mut dyn FnMut(&dyn ReadDb) -> R,
) -> R {
    let living_value = menu
        .get_option_by_name("living_people")
        .and_then(|o| o.get_value().as_int());
    let years_past_death = menu
        .get_option_by_name("years_past_death")
        .and_then(|o| o.get_value().as_int())
        .unwrap_or(0);
    match living_value {
        Some(mode) if mode != LivingProxyDb::MODE_INCLUDE_ALL => {
            let proxy = LivingProxyDb::new(db, mode, None, years_past_death, llocale);
            f(&proxy)
        }
        _ => f(db),
    }
}

/// The locale of a translation option's value, as `on_trans_value_changed` chooses it.
fn locale_of(lang: &str) -> SagaLocale {
    let glocale = saga_locale();
    if lang == DEFAULT_TRANSLATION_STR {
        return glocale.clone();
    }
    if datehandler::display_class(lang).is_some() {
        // `LANG_TO_DISPLAY[lang]._locale`.
        return SagaLocale::new(Some(&registration_locale(lang)), None, glocale);
    }
    let main = datehandler::main_locale(lang).unwrap_or(lang);
    SagaLocale::new(Some(main), None, glocale)
}

/// The items of the date format option for a locale: "Default (format) (example)", then each format with an example of `today`.
fn date_format_items(lang: &str, today: &Date) -> Vec<(PyValue, String)> {
    let vlocale = locale_of(lang);
    let translation: Arc<dyn Translation> = vlocale.translation.clone();
    let global_date_format = config_date_format();
    let mut ldd = locale_date_displayer(&vlocale, global_date_format.max(0) as usize);
    let target_format_list = locale_date_formats(&vlocale);
    let mut items = Vec::new();
    let default = translation.sgettext("Default", "");
    match usize::try_from(global_date_format) {
        Ok(global) if global < target_format_list.len() => {
            ldd.set_format(global);
            let example = ldd.display(today);
            items.push((
                PyValue::Int(0),
                format!("{default} ({}) ({example})", target_format_list[global]),
            ));
        }
        _ => items.push((PyValue::Int(0), default)),
    }
    for (index, fmt) in target_format_list.iter().enumerate() {
        ldd.set_format(index);
        let example = ldd.display(today);
        items.push((PyValue::Int(index as i64 + 1), format!("{fmt} ({example})")));
    }
    items
}

/// `add_date_format_option(menu, category, localization_option)`: the option `date_format`, its items following the translation option `trans_name`.
pub fn add_date_format_option(menu: &mut Menu, category: &str, trans_name: &str) {
    add_date_format_option_at(menu, category, trans_name, today());
}

/// `add_date_format_option` with the examples dated `today`.
pub fn add_date_format_option_at(menu: &mut Menu, category: &str, trans_name: &str, today: Date) {
    let lang = |menu: &Menu, trans_name: &str| {
        menu.get_option_by_name(trans_name)
            .and_then(|o| o.get_value().as_str().map(str::to_owned))
            .unwrap_or_else(|| DEFAULT_TRANSLATION_STR.to_owned())
    };
    let mut date_option = MenuOption::enumerated_list(&tr("Date format"), PyValue::Int(0));
    date_option.set_items(date_format_items(&lang(menu, trans_name), &today), false);
    date_option.set_help(&tr("The format and language for dates, with examples"));
    date_option.set_value(PyValue::Int(config_date_format() + 1));
    menu.add_option(category, "date_format", date_option);
    let trans = trans_name.to_owned();
    menu.connect(
        trans_name,
        Signal::ValueChanged,
        Rc::new(move |menu: &mut Menu| {
            let items = date_format_items(&lang(menu, &trans), &today);
            menu.set_items("date_format", items, false);
        }),
    );
}

/// `run_date_format_option(report, menu)`: the report's date displayer takes the option's format (0 is the preference's); an unknown one gives ISO and Gramps' warning.
pub fn run_date_format_option(report: &mut ReportBase, menu: &Menu) -> Option<(String, String)> {
    let locale = report.locale.as_mut()?;
    let target_format_list = locale_date_formats(&locale.locale);
    let date_option = menu.get_option_by_name("date_format")?;
    let date_opt_value = date_option.get_value().as_int().unwrap_or(0);
    let mut warning = None;
    let warn = |value: i64| {
        let choices: Vec<PyValue> = date_option
            .get_items(false)
            .iter()
            .map(|(v, d)| PyValue::Tuple(vec![v.clone(), PyValue::Str(d.clone())]))
            .collect();
        (
            tr("Ignoring unknown option: %s").replacen("%s", &value.to_string(), 1),
            tr("Valid values: ")
                + &PyValue::List(choices).repr()
                + "\n\n"
                + &tr("Using options string: %s").replacen(
                    "%s",
                    target_format_list.first().map_or("", String::as_str),
                    1,
                ),
        )
    };
    let len = target_format_list.len() as i64;
    let mut format_to_be = if date_opt_value == 0 {
        config_date_format()
    } else if date_opt_value <= len {
        date_opt_value - 1
    } else {
        warning = Some(warn(date_opt_value));
        0
    };
    if format_to_be + 1 > len {
        warning = Some(warn(format_to_be + 1));
        format_to_be = 0;
    }
    locale.ldd.set_format(format_to_be.max(0) as usize);
    warning
}

/// `add_tags_option(menu, category)`: the option `inc_tags`.
pub fn add_tags_option(menu: &mut Menu, category: &str) {
    let mut include_tags = MenuOption::enumerated_list(&tr("Tags"), PyValue::Int(0));
    include_tags.add_item(PyValue::Int(0), &tr("Do not include"));
    include_tags.add_item(PyValue::Int(1), &tr("Include"));
    include_tags.set_help(&tr("Whether to include tags"));
    menu.add_option(category, "inc_tags", include_tags);
}

/// `add_saga_id_option(menu, category, ownline=False)`: the option `inc_id`.
pub fn add_saga_id_option(menu: &mut Menu, category: &str, ownline: bool) {
    let mut include_id = MenuOption::enumerated_list(&saga_i18n::own("Gramps ID"), PyValue::Int(0));
    include_id.add_item(PyValue::Int(0), &tr("Do not include"));
    if ownline {
        include_id.add_item(PyValue::Int(1), &tr("Share an existing line"));
        include_id.add_item(PyValue::Int(2), &tr("On a line of its own"));
        include_id.set_help(&saga_i18n::own("Whether (and where) to include Gramps IDs"));
    } else {
        include_id.add_item(PyValue::Int(1), &tr("Include"));
        include_id.set_help(&saga_i18n::own("Whether to include Gramps IDs"));
    }
    menu.add_option(category, "inc_id", include_id);
}

/// `add_place_format_option(menu, category)`: the option `place_format`.
pub fn add_place_format_option(menu: &mut Menu, category: &str) {
    let mut place_format = MenuOption::enumerated_list(&tr("Place format"), PyValue::Int(-1));
    place_format.add_item(PyValue::Int(-1), &tr("Default"));
    let formats: Vec<String> = saga_calc::display_place::displayer()
        .get_formats()
        .iter()
        .map(|f| f.name.clone())
        .collect();
    for (number, name) in formats.iter().enumerate() {
        place_format.add_item(PyValue::Int(number as i64), name);
    }
    place_format.set_help(&tr("Select the format to display places"));
    menu.add_option(category, "place_format", place_format);
}

/// `coord_formats` of gramps/gen/utils/place.py.
pub const COORD_FORMATS: [&str; 5] = ["DEG", "DEG-:", "D.D4", "D.D8", "RT90"];

/// `coord_formats_desc` of gramps/gen/utils/place.py, translated.
pub fn coord_formats_desc() -> [String; 5] {
    [
        tr("Degree, minutes, seconds notation"),
        tr("Degree, minutes, seconds notation with :"),
        tr("Degree notation, 4 decimals"),
        tr("Degree notation, 8 decimals (precision like ISO-DMS)"),
        tr("Output format for the Swedish coordinate system RT90"),
    ]
}

/// `add_coordinates_format_option(menu, category)`: the option `coord_format`.
pub fn add_coordinates_format_option(menu: &mut Menu, category: &str) {
    let mut coord_format = MenuOption::enumerated_list(&tr("Coordinates format"), PyValue::Int(0));
    let desc = coord_formats_desc();
    for (number, fmt) in COORD_FORMATS.iter().enumerate() {
        coord_format.add_item(
            PyValue::Int(number as i64),
            &format!("{fmt}\t{}", desc[number]),
        );
    }
    coord_format.set_help(&tr("Select the format to display coordinates"));
    menu.add_option(category, "coord_format", coord_format);
}
