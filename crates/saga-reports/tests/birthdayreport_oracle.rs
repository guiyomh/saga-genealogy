//! The Birthday and Anniversary Report (gramps/plugins/textreport/birthdayreport.py) against Gramps, on what `port/tools/oracle/birthdayreport_fixture.py` recorded: the menu and what its handlers change, the default styles, and for each option set the calls the report makes and its plain text.

mod common;

use std::rc::Rc;

use common::{
    compare_text_runs, example_db, fixture, menu_json, numbers, option_json, paragraph_styles_json,
    py_value, report,
};
use saga_reports::docgen::StyleSheet;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::report::reportbase::tree_name_formats;
use saga_reports::textreport::birthdayreport::{BirthdayOptions, write_report};
use serde_json::{Value, json};

fn class() -> BirthdayOptions {
    let db = example_db();
    BirthdayOptions::new(Rc::new(move |gid: &str| {
        db.get_person_from_gramps_id(gid).ok().flatten()
    }))
}

#[test]
fn birthdayreport_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "birthdayreport.json",
        &class(),
        "birthday_report",
        &write_report,
    );
    report("birthdayreport", &failures);
}

#[test]
fn birthdayreport_menu_is_gramps_menu() {
    // As the oracle: the clock fixed (the year of the report, the date format's examples), the tree's name formats given to the name displayer.
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let record = fixture("birthdayreport.json");
    let mut failures = Vec::new();
    let mut options = ReportOptions::menu_report("birthday_report", "Example", &class());
    let saga = menu_json(&options.menu);
    let gramps = &record["menu"]["initial"];
    if *gramps != saga {
        failures.push(format!("initial\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    let menu = &mut options.menu;
    let mut after = serde_json::Map::new();
    menu.set_value("filter", py_value(&json!(1)));
    after.insert(
        "pid_available_filter_1".into(),
        json!(menu.get_option_by_name("pid").unwrap().get_available()),
    );
    menu.set_value("filter", py_value(&json!(0)));
    after.insert(
        "pid_available_filter_0".into(),
        json!(menu.get_option_by_name("pid").unwrap().get_available()),
    );
    let filter_json = |menu: &saga_reports::menu::Menu| {
        option_json("filter", menu.get_option_by_name("filter").unwrap())
    };
    menu.set_value("pid", py_value(&json!("I0044")));
    after.insert("filter_pid_I0044".into(), filter_json(menu));
    menu.set_value("name_format", py_value(&json!(2)));
    after.insert("filter_name_format_2".into(), filter_json(menu));
    menu.set_value("pid", py_value(&json!("I9999")));
    after.insert("filter_pid_unknown".into(), filter_json(menu));
    for (key, saga) in after {
        let gramps = &record["menu"]["after"][&key];
        if *gramps != saga {
            failures.push(format!("{key}\n  gramps: {gramps}\n  saga:   {saga}"));
        }
    }
    report("birthdayreport menu", &failures);
}

#[test]
fn birthdayreport_styles_are_gramps_styles() {
    let record = fixture("birthdayreport.json");
    let mut sheet = StyleSheet::new();
    class().make_default_style(&mut sheet);
    let mut draw = serde_json::Map::new();
    for name in sheet.get_draw_style_names() {
        let g = sheet.get_draw_style(&name).unwrap();
        let (r, gr, b) = g.get_fill_color();
        draw.insert(
            name,
            json!([
                g.get_paragraph_style(),
                g.get_line_width(),
                [r, gr, b],
                g.get_shadow(),
                g.get_shadow_space()
            ]),
        );
    }
    let mut failures = Vec::new();
    for (key, saga) in [
        ("styles", paragraph_styles_json(&sheet)),
        ("draw", Value::Object(draw)),
    ] {
        let (gramps, saga) = (numbers(&record[key]), numbers(&saga));
        if gramps != saga {
            failures.push(format!("{key}\n  gramps: {gramps}\n  saga:   {saga}"));
        }
    }
    report("birthdayreport styles", &failures);
}
