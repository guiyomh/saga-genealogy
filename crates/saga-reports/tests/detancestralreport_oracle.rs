//! The Detailed Ancestral report (gramps/plugins/textreport/detancestralreport.py) against Gramps, on what `port/tools/oracle/detancestralreport_fixture.py` recorded: the menu, the default styles, and for each option set the calls the report makes and its plain text.

mod common;

use common::{compare_text_runs, fixture, menu_json, report};
use saga_calc::dbread::ReadDb;
use saga_reports::docgen::StyleSheet;
use saga_reports::report::ReportError;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::textreport::detancestralreport::{
    DetAncestorOptions, MediaFiles, write_report_with_media,
};
use serde_json::{Value, json};

/// The oracle's media files: those of upstream/example/gramps, named from the test's directory as the fixture records them.
fn relative_media_path(_db: &dyn ReadDb, path: &str) -> String {
    format!("../../upstream/example/gramps/{path}")
}

fn no_warning(title: &str, warning: &str) {
    panic!("unexpected warning: {title}: {warning}");
}

fn write(
    db: &dyn ReadDb,
    menu: &saga_reports::menu::Menu,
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
fn detancestralreport_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "detancestralreport.json",
        &DetAncestorOptions,
        "det_ancestor_report",
        &write,
    );
    report("detancestralreport", &failures);
}

#[test]
fn detancestralreport_menu_is_gramps_menu() {
    // As the oracle: the clock fixed (the date format's examples), the tree's name formats given to the name displayer.
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats =
        saga_reports::report::reportbase::tree_name_formats(&common::example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let record = fixture("detancestralreport.json");
    let options = ReportOptions::menu_report("det_ancestor_report", "Example", &DetAncestorOptions);
    let saga = menu_json(&options.menu);
    let gramps = &record["menu"];
    let mut failures = Vec::new();
    if *gramps != saga {
        failures.push(format!("menu\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("detancestralreport menu", &failures);
}

#[test]
fn detancestralreport_styles_are_gramps_styles() {
    let record = fixture("detancestralreport.json");
    let mut sheet = StyleSheet::new();
    DetAncestorOptions.make_default_style(&mut sheet);
    let mut para = serde_json::Map::new();
    for name in sheet.get_paragraph_style_names() {
        let p = sheet.get_paragraph_style(&name).unwrap();
        let f = p.get_font();
        let (r, g, b) = f.get_color();
        let (br, bg, bb) = p.get_background_color();
        para.insert(
            name,
            json!([
                [
                    f.get_type_face(),
                    f.get_size(),
                    f.get_bold(),
                    f.get_italic(),
                    f.get_underline(),
                    [r, g, b]
                ],
                p.get_header_level(),
                p.get_alignment(),
                [
                    p.get_top_border(),
                    p.get_left_border(),
                    p.get_bottom_border(),
                    p.get_right_border()
                ],
                [
                    p.get_left_margin(),
                    p.get_right_margin(),
                    p.get_top_margin(),
                    p.get_bottom_margin(),
                    p.get_first_indent()
                ],
                p.get_padding(),
                [br, bg, bb],
                p.get_description()
            ]),
        );
    }
    // Gramps' sizes are integers and its borders booleans: compared as numbers.
    fn numbers(v: &Value) -> Value {
        match v {
            Value::Bool(b) => json!(i64::from(*b) as f64),
            Value::Number(n) => json!(n.as_f64().unwrap()),
            Value::Array(items) => Value::Array(items.iter().map(numbers).collect()),
            Value::Object(map) => {
                Value::Object(map.iter().map(|(k, v)| (k.clone(), numbers(v))).collect())
            }
            other => other.clone(),
        }
    }
    let gramps = numbers(&record["styles"]);
    let saga = numbers(&Value::Object(para));
    let mut failures = Vec::new();
    if gramps != saga {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("detancestralreport styles", &failures);
}
