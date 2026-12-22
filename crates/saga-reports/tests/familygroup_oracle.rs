//! The Family Group report (gramps/plugins/textreport/familygroup.py) against Gramps, on what `port/tools/oracle/familygroup_fixture.py` recorded: the menu and what its handlers change, the default styles, and for each option set the calls the report makes and its plain text.

mod common;

use std::rc::Rc;

use common::{compare_text_runs, example_db, fixture, menu_json, option_json, report, styles_json};
use saga_calc::pyvalue::PyValue;
use saga_reports::docgen::StyleSheet;
use saga_reports::menu::Menu;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::textreport::familygroup::{self, FamilyGroupOptions, FamilyParents};
use serde_json::Value;

/// The options, reading example.gramps.
fn options_class() -> FamilyGroupOptions {
    let db = example_db();
    FamilyGroupOptions::new(Rc::new(move |gid: &str| {
        let family = db.get_family_from_gramps_id(gid).ok().flatten()?;
        let person = |handle: Option<&String>| {
            handle
                .filter(|h| !h.is_empty())
                .and_then(|h| db.get_person_from_handle(h).ok())
        };
        Some(FamilyParents {
            father: person(family.get_father_handle()),
            mother: person(family.get_mother_handle()),
            gramps_id: family.gramps_id.clone().unwrap_or_default(),
        })
    }))
}

fn setup() {
    // As the oracle: the clock fixed (the date format's examples), the tree's name formats given to the name displayer.
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = saga_reports::report::reportbase::tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
}

#[test]
fn familygroup_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "familygroup.json",
        &options_class(),
        "family_group",
        &familygroup::write_report,
    );
    report("familygroup", &failures);
}

#[test]
fn familygroup_menu_is_gramps_menu() {
    setup();
    let record = fixture("familygroup.json");
    let class = options_class();
    let mut options = ReportOptions::menu_report("family_group", "Example", &class);
    let mut failures = Vec::new();
    let initial = menu_json(&options.menu);
    if record["menu"]["initial"] != initial {
        failures.push(format!(
            "menu\n  gramps: {}\n  saga:   {initial}",
            record["menu"]["initial"]
        ));
    }

    let menu: &mut Menu = &mut options.menu;
    let state = |menu: &Menu, name: &str| option_json(name, menu.get_option_by_name(name).unwrap());
    let mut after = serde_json::Map::new();
    menu.set_value("family_id", PyValue::Str("F0017".into()));
    after.insert("filter_family_F0017".into(), state(menu, "filter"));
    menu.set_value("name_format", PyValue::Int(2));
    after.insert("filter_name_format_2".into(), state(menu, "filter"));
    menu.set_value("name_format", PyValue::Int(0));
    menu.set_value("recursive", PyValue::Bool(true));
    after.insert("generations_recursive".into(), state(menu, "generations"));
    menu.set_value("filter", PyValue::Int(2));
    after.insert("recursive_filter_2".into(), state(menu, "recursive"));
    after.insert("generations_filter_2".into(), state(menu, "generations"));
    after.insert("family_id_filter_2".into(), state(menu, "family_id"));
    menu.set_value("filter", PyValue::Int(1));
    after.insert("family_id_filter_1".into(), state(menu, "family_id"));
    menu.set_value("filter", PyValue::Int(0));
    after.insert("recursive_filter_0".into(), state(menu, "recursive"));
    menu.set_value("family_id", PyValue::Str("F9999".into()));
    after.insert("filter_family_unknown".into(), state(menu, "filter"));
    for (key, gramps) in record["menu"]["after"].as_object().unwrap() {
        let saga = after.get(key).cloned().unwrap_or(Value::Null);
        if *gramps != saga {
            failures.push(format!("{key}\n  gramps: {gramps}\n  saga:   {saga}"));
        }
    }
    report("familygroup menu", &failures);
}

#[test]
fn familygroup_styles_are_gramps_styles() {
    let record = fixture("familygroup.json");
    let mut sheet = StyleSheet::new();
    options_class().make_default_style(&mut sheet);
    let gramps = common::numbers(&record["styles"]);
    let saga = styles_json(&sheet);
    let mut failures = Vec::new();
    if gramps != saga {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("familygroup styles", &failures);
}
