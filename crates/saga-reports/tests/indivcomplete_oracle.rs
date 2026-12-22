//! The Complete Individual report (gramps/plugins/textreport/indivcomplete.py) against Gramps, on what `port/tools/oracle/indivcomplete_fixture.py` recorded: the menu and what its handlers change, the default styles, and for each option set the calls the report makes and its plain text.

mod common;

use std::rc::Rc;

use common::{compare_text_runs, example_db, fixture, menu_json, option_json, report, styles_json};
use saga_calc::dbread::ReadDb;
use saga_calc::pyvalue::PyValue;
use saga_reports::docgen::StyleSheet;
use saga_reports::menu::Menu;
use saga_reports::report::ReportError;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::textreport::indivcomplete::{
    IndivCompleteOptions, MediaFiles, write_report_with_media,
};
use serde_json::Value;

/// The options, reading example.gramps.
fn options_class() -> IndivCompleteOptions {
    let db = example_db();
    IndivCompleteOptions::new(Rc::new(move |gid: &str| {
        db.get_person_from_gramps_id(gid).ok().flatten()
    }))
}

/// The oracle's media files: those of upstream/example/gramps, named from the test's directory as the fixture records them.
fn relative_media_path(_db: &dyn ReadDb, path: &str) -> String {
    format!("../../upstream/example/gramps/{path}")
}

fn no_warning(title: &str, warning: &str) {
    panic!("unexpected warning: {title}: {warning}");
}

fn write(
    db: &dyn ReadDb,
    menu: &Menu,
    formats: &[saga_calc::display_name::NameFormat],
    doc: &mut dyn saga_reports::docgen::TextDoc,
) -> Result<(), ReportError> {
    let media = MediaFiles {
        path_full: &relative_media_path,
        warn: &no_warning,
    };
    write_report_with_media(db, menu, formats, doc, &media)
}

#[test]
fn indivcomplete_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "indivcomplete.json",
        &options_class(),
        "indiv_complete",
        &write,
    );
    report("indivcomplete", &failures);
}

#[test]
fn indivcomplete_menu_is_gramps_menu() {
    // As the oracle: the clock fixed (the date format's examples), the tree's name formats given to the name displayer.
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = saga_reports::report::reportbase::tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let record = fixture("indivcomplete.json");
    let class = options_class();
    let mut options = ReportOptions::menu_report("indiv_complete", "Example", &class);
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
    menu.set_value("pid", PyValue::Str("I0044".into()));
    after.insert("filter_pid_I0044".into(), state(menu, "filter"));
    menu.set_value("name_format", PyValue::Int(2));
    after.insert("filter_name_format_2".into(), state(menu, "filter"));
    menu.set_value("name_format", PyValue::Int(0));
    menu.set_value("filter", PyValue::Int(1));
    after.insert("pid_filter_1".into(), state(menu, "pid"));
    menu.set_value("filter", PyValue::Int(3));
    after.insert("pid_filter_3".into(), state(menu, "pid"));
    menu.set_value("cites", PyValue::Bool(false));
    after.insert("incsrcnotes_no_cites".into(), state(menu, "incsrcnotes"));
    menu.set_value("cites", PyValue::Bool(true));
    after.insert("incsrcnotes_cites".into(), state(menu, "incsrcnotes"));
    menu.set_value("pid", PyValue::Str("I9999".into()));
    after.insert("filter_pid_unknown".into(), state(menu, "filter"));
    for (key, gramps) in record["menu"]["after"].as_object().unwrap() {
        let saga = after.get(key).cloned().unwrap_or(Value::Null);
        if *gramps != saga {
            failures.push(format!("{key}\n  gramps: {gramps}\n  saga:   {saga}"));
        }
    }
    report("indivcomplete menu", &failures);
}

#[test]
fn indivcomplete_styles_are_gramps_styles() {
    let record = fixture("indivcomplete.json");
    let mut sheet = StyleSheet::new();
    options_class().make_default_style(&mut sheet);
    let gramps = common::numbers(&record["styles"]);
    let saga = styles_json(&sheet);
    let mut failures = Vec::new();
    if gramps != saga {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("indivcomplete styles", &failures);
}
