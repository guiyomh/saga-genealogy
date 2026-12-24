//! The Birthday and Anniversary Report (gramps/plugins/textreport/birthdayreport.py) against Gramps, on what `port/tools/oracle/birthdayreport_fixture.py` recorded: the menu and what its handlers change, the default styles, and for each option set the calls the report makes and its plain text.

mod common;

use std::rc::Rc;

use common::{
    compare_text_runs_on, example_db, fixture, menu_json, numbers, option_json,
    paragraph_styles_json, py_value, report,
};
use saga_reports::docgen::StyleSheet;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::report::reportbase::tree_name_formats;
use saga_reports::textreport::birthdayreport::{BirthdayOptions, write_report};
use serde_json::{Value, json};

fn class() -> BirthdayOptions {
    let db = example_db();
    BirthdayOptions::new(Rc::new(move |gid: &str| {
        db.get_person_from_saga_id(gid).ok().flatten()
    }))
}

/// A run of Gramps with living people only, without the death anniversaries Gramps leaves in, and without the days that had nothing else (`port/notes.md`, M8).
fn without_deaths(run: &mut Value) {
    // The paragraphs, each a start, a text and an end.
    let mut paragraphs: Vec<Vec<Value>> = run["calls"]
        .as_array()
        .unwrap()
        .chunks(3)
        .map(<[Value]>::to_vec)
        .collect();
    paragraphs
        .retain(|p| p[0][1] != "BIR-Datastyle" || !p[1][1].as_str().unwrap().starts_with('✝'));
    let kept = |i: usize| {
        paragraphs[i][0][1] != "BIR-Daystyle"
            || paragraphs
                .get(i + 1)
                .is_some_and(|p| p[0][1] == "BIR-Datastyle")
    };
    let calls: Vec<Value> = (0..paragraphs.len())
        .filter(|&i| kept(i))
        .flat_map(|i| paragraphs[i].clone())
        .collect();
    let text = run["txt"].as_str().unwrap().to_owned();
    let mut blocks: Vec<&str> = text.split("\n\n").collect();
    blocks.retain(|b| !b.trim_start().starts_with('✝'));
    let day = |b: &str| b.trim().parse::<u32>().is_ok();
    let blocks: Vec<&str> = (0..blocks.len())
        .filter(|&i| {
            !day(blocks[i])
                || blocks
                    .get(i + 1)
                    .is_some_and(|b| b.starts_with("    ") && !day(b))
        })
        .map(|i| blocks[i])
        .collect();
    let mut text = blocks.join("\n\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    run["txt"] = Value::String(text);
    run["calls"] = Value::Array(calls);
}

#[test]
fn birthdayreport_writes_what_gramps_writes() {
    let mut record = fixture("birthdayreport.json");
    for run in record["runs"].as_array_mut().unwrap() {
        if run["changes"]["alive"].is_null() && !run["calls"].is_null() {
            without_deaths(run);
        }
    }
    let failures = compare_text_runs_on(
        example_db(),
        &record["runs"],
        &class(),
        "birthday_report",
        &write_report,
    );
    report("birthdayreport", &failures);
}

/// The lines of the report in the PDF, on its default styles: the texts of each line, left to right.
fn pdf_lines(changes: &[(&str, saga_calc::pyvalue::PyValue)]) -> Vec<String> {
    use saga_chart::scene::Item;

    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let class = class();
    let mut options = ReportOptions::menu_report("birthday_report", "Example", &class);
    for (option, value) in changes {
        options.menu.set_value(option, value.clone());
    }
    let mut sheet = StyleSheet::new();
    class.make_default_style(&mut sheet);
    let formats = tree_name_formats(&example_db().name_formats);
    let mut doc = saga_reports::docgen::pdfdoc::PdfDoc::new(&sheet, None);
    write_report(example_db(), &options.menu, &formats, &mut doc).unwrap();
    let mut lines = Vec::new();
    for page in doc.pages() {
        let mut words: Vec<(f32, f32, String)> = page.layers[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text(run) => Some((run.origin.y, run.bounds().x, run.shaped.text.clone())),
                _ => None,
            })
            .collect();
        words.sort_by(|a, b| a.0.total_cmp(&b.0));
        for line in words.chunk_by(|a, b| b.0 - a.0 < 0.5) {
            let mut line = line.to_vec();
            line.sort_by(|a, b| a.1.total_cmp(&b.1));
            let texts: Vec<String> = line.into_iter().map(|w| w.2).collect();
            lines.push(texts.join(" "));
        }
    }
    lines
}

/// Saga's page, with the options as they are first: the births of the dead are in it. A line for each event, in columns, the oldest of a day first, without the lines nobody has written.
#[test]
fn the_pdf_sets_the_events_in_columns() {
    use saga_calc::pyvalue::PyValue;

    let lines = pdf_lines(&[
        ("trans", PyValue::Str("fr".into())),
        ("pid", PyValue::Str("I0044".into())),
        ("filter", PyValue::Int(0)),
    ]);
    let text = lines.join("\n");
    for line in [
        "° Naissance · × Mariage · † Décès",
        "3 ° Nichols, Elizabeth † 1711 315 ans",
        "× Garner, Eugene Stanley † et Reed, Frances Lucille (Babe) † 1921 105 ans",
        "† Jankowski, Robert 1943 83 ans",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line}\n{text}");
    }
    assert!(!text.contains("---"), "{text}");
    // Living people only: no one dead, not even their deaths.
    let living = pdf_lines(&[
        ("trans", PyValue::Str("fr".into())),
        ("pid", PyValue::Str("I0044".into())),
        ("filter", PyValue::Int(0)),
        ("alive", PyValue::Bool(true)),
    ]);
    assert!(living.iter().all(|l| !l.contains('†')), "{living:?}");
    assert!(
        living
            .iter()
            .any(|l| l.ends_with("Garner, Francis William 1945 81 ans"))
    );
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
    common::gramps_letters(&mut options.menu);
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
