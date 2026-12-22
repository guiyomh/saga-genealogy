//! `MenuReportOptions` of gramps/gen/plug/report/_options.py and the run functions of gramps/gen/plug/report/stdoptions.py.

mod common;

use common::example_db;
use saga_calc::dbread::ReadDb;
use saga_calc::proxy::living::LivingProxyDb;
use saga_calc::pyvalue::PyValue;
use saga_reports::menu::{Menu, MenuOption};
use saga_reports::options::{Flavour, GRAMPS_DOCGEN_NAMES, LastCommon, OptionListCollection};
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::report::stdoptions;

struct Options;

impl OptionsClass for Options {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category = "Report Options";
        menu.add_option(
            category,
            "maxgen",
            MenuOption::number(
                "Generations",
                PyValue::Int(10),
                PyValue::Int(1),
                PyValue::Int(100),
                PyValue::Int(1),
            ),
        );
        stdoptions::add_private_data_option(menu, category, true);
        stdoptions::add_living_people_option(
            menu,
            category,
            LivingProxyDb::MODE_INCLUDE_LAST_NAME_ONLY,
            0,
            true,
        );
    }
}

const SAVED: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<options>
<module name="ancestor_chart Example">
  <option name="maxgen" value="6"/>
  <option name="living_people" value="99"/>
  <option name="gone" value="1"/>
</module>
</options>
"#;

/// The module name is the report's and the tree's; saved values reach the menu, whose handlers then run.
#[test]
fn load_previous_values_sets_the_menu() {
    let mut options = ReportOptions::menu_report("ancestor_chart", "Example", &Options);
    assert_eq!(options.name, "ancestor_chart Example");
    assert!(options.options_dict["maxgen"].py_eq(&PyValue::Int(10)));
    assert!(
        options
            .menu
            .get_option_by_name("years_past_death")
            .unwrap()
            .get_available()
    );

    let dir = std::env::temp_dir().join(format!("saga-report-load-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("report_options.xml");
    std::fs::write(&path, SAVED).unwrap();
    let collection = OptionListCollection::new(
        &path.to_string_lossy(),
        Flavour::Report(LastCommon::new(0, "Letter")),
        &GRAMPS_DOCGEN_NAMES,
    )
    .unwrap();
    let messages = options.load_previous_values(collection);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(options.value("maxgen").unwrap().py_eq(&PyValue::Int(6)));
    assert!(
        options
            .value("living_people")
            .unwrap()
            .py_eq(&PyValue::Int(LivingProxyDb::MODE_INCLUDE_ALL))
    );
    // `living_people` includes everyone: `years_past_death` no longer applies.
    assert!(
        !options
            .menu
            .get_option_by_name("years_past_death")
            .unwrap()
            .get_available()
    );
}

fn people(menu: &Menu) -> usize {
    stdoptions::with_report_database(example_db(), menu, None, &mut |db: &dyn ReadDb| {
        db.iter_person_handles().count()
    })
}

/// `run_private_data_option` and `run_living_people_option`: the proxies apply as the options say.
#[test]
fn report_database_follows_the_options() {
    let total = example_db().get_number_of_people();
    let mut menu = Menu::new();
    stdoptions::add_private_data_option(&mut menu, "c", true);
    stdoptions::add_living_people_option(&mut menu, "c", LivingProxyDb::MODE_INCLUDE_ALL, 0, true);
    assert_eq!(people(&menu), total);
    menu.set_value(
        "living_people",
        PyValue::Int(LivingProxyDb::MODE_EXCLUDE_ALL),
    );
    let without_living = people(&menu);
    assert!(without_living < total, "{without_living} of {total}");
    menu.set_value("incl_private", PyValue::Bool(false));
    assert!(people(&menu) <= without_living);
}
