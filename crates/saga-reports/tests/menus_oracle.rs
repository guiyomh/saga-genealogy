//! The menus of every report Saga makes against Gramps (gramps/gen/plug/menu/, through each report's options class), on what `port/tools/oracle/menus_fixture.py` recorded: the menu `options_class(id, db)` builds on example.gramps, for each registration `PluginData::implemented` accepts, and a menu with one option of each type of a single value, made by hand. The trees' options are named by the report's id, as Saga names them (`port/notes.md`, M8); Saga's "Chart style" category is left out.

mod common;

use std::rc::Rc;

use common::{example_db, fixture, menu_json, report};
use saga_reports::docgen::StyleSheet;
use saga_reports::drawreport::ancestortree::AncestorTreeOptions;
use saga_reports::drawreport::calendarreport::CalendarOptions;
use saga_reports::drawreport::chartstyle;
use saga_reports::drawreport::descendtree::DescendTreeOptions;
use saga_reports::drawreport::fanchart::FanChartOptions;
use saga_reports::drawreport::statisticschart::StatisticsChartOptions;
use saga_reports::drawreport::timeline::TimeLineOptions;
use saga_reports::graph::familylines::FamilyLinesOptions;
use saga_reports::graph::hourglass::HourGlassOptions;
use saga_reports::graph::relgraph::{PersonOfId, RelGraphOptions};
use saga_reports::menu::{Menu, MenuOption};
use saga_reports::registry::{PLUGINS, PluginData};
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::report::utils::get_person_filters;
use saga_reports::textreport::alphabeticalindex::AlphabeticalIndexOptions;
use saga_reports::textreport::ancestorreport::AncestorOptions;
use saga_reports::textreport::birthdayreport::BirthdayOptions;
use saga_reports::textreport::custombooktext::CustomTextOptions;
use saga_reports::textreport::descendreport::DescendantOptions;
use saga_reports::textreport::detancestralreport::DetAncestorOptions;
use saga_reports::textreport::detdescendantreport::DetDescendantOptions;
use saga_reports::textreport::endoflinereport::EndOfLineOptions;
use saga_reports::textreport::familygroup::{FamilyGroupOptions, FamilyOfId, FamilyParents};
use saga_reports::textreport::indivcomplete::IndivCompleteOptions;
use saga_reports::textreport::kinshipreport::KinshipOptions;
use saga_reports::textreport::notelinkreport::NoteLinkOptions;
use saga_reports::textreport::numberofancestorsreport::NumberOfAncestorsOptions;
use saga_reports::textreport::placereport::PlaceOptions;
use saga_reports::textreport::recordsreport::RecordsReportOptions;
use saga_reports::textreport::simplebooktitle::SimpleBookTitleOptions;
use saga_reports::textreport::summary::SummaryOptions;
use saga_reports::textreport::tableofcontents::TableOfContentsOptions;
use saga_reports::textreport::tagreport::TagOptions;
use serde_json::{Value, json};

fn setup() {
    // As the oracle: the clock fixed (the date format's examples), the tree's name formats given to the name displayer, and no custom filter (the oracle's home has no custom_filters.xml).
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = saga_reports::report::reportbase::tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    saga_calc::filters::set_custom_filters(None);
}

fn person_of_id() -> PersonOfId {
    let db = example_db();
    Rc::new(move |gid: &str| db.get_person_from_gramps_id(gid).ok().flatten())
}

fn family_of_id() -> FamilyOfId {
    let db = example_db();
    Rc::new(move |gid: &str| {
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
    })
}

/// The options class of a registration, as `options_class` of `saga_cli::plug` makes it.
fn options_class(pdata: &PluginData) -> Box<dyn OptionsClass> {
    let db = example_db();
    match pdata.optionclass {
        "AncestorTreeOptions" => Box::new(AncestorTreeOptions {
            name: pdata.id.to_owned(),
        }),
        "DescendTreeOptions" => Box::new(DescendTreeOptions {
            name: pdata.id.to_owned(),
        }),
        "HourGlassOptions" => Box::new(HourGlassOptions),
        "FanChartOptions" => Box::new(FanChartOptions),
        "FamilyLinesOptions" => Box::new(FamilyLinesOptions),
        "RelGraphOptions" => Box::new(RelGraphOptions::new(person_of_id())),
        "TimeLineOptions" => Box::new(TimeLineOptions::new(person_of_id())),
        "CalendarOptions" => Box::new(CalendarOptions::new(person_of_id())),
        "StatisticsChartOptions" => Box::new(StatisticsChartOptions::new(person_of_id())),
        "AncestorOptions" => Box::new(AncestorOptions),
        "DescendantOptions" => Box::new(DescendantOptions),
        "DetAncestorOptions" => Box::new(DetAncestorOptions),
        "DetDescendantOptions" => Box::new(DetDescendantOptions),
        "EndOfLineOptions" => Box::new(EndOfLineOptions),
        "KinshipOptions" => Box::new(KinshipOptions),
        "FamilyGroupOptions" => Box::new(FamilyGroupOptions::new(family_of_id())),
        "IndivCompleteOptions" => Box::new(IndivCompleteOptions::new(person_of_id())),
        "NoteLinkOptions" => Box::new(NoteLinkOptions),
        "PlaceOptions" => Box::new(PlaceOptions),
        "RecordsReportOptions" => Box::new(RecordsReportOptions::new(person_of_id())),
        "SummaryOptions" => Box::new(SummaryOptions),
        "SimpleBookTitleOptions" => Box::new(SimpleBookTitleOptions::new(db)),
        "CustomTextOptions" => Box::new(CustomTextOptions),
        "TableOfContentsOptions" => Box::new(TableOfContentsOptions),
        "AlphabeticalIndexOptions" => Box::new(AlphabeticalIndexOptions),
        "TagOptions" => Box::new(TagOptions::new(db)),
        "BirthdayOptions" => Box::new(BirthdayOptions::new(person_of_id())),
        "NumberOfAncestorsOptions" => Box::new(NumberOfAncestorsOptions),
        other => panic!("no options class {other}"),
    }
}

/// The menu of a report as the fixture records it: each category with its options, taken from the table of distinct options.
fn gramps_menu(record: &Value, id: &str) -> Value {
    let options = record["options"].as_array().expect("options");
    Value::Array(
        record["menus"][id]
            .as_array()
            .unwrap_or_else(|| panic!("no menu for {id}"))
            .iter()
            .map(|category| {
                json!({
                    "category": category["category"],
                    "options": category["options"].as_array().unwrap().iter()
                        .map(|i| options[i.as_u64().unwrap() as usize].clone())
                        .collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// The first option that differs between two menus, to read the failure.
fn first_difference(gramps: &Value, saga: &Value) -> String {
    let flat = |menu: &Value| -> Vec<Value> {
        menu.as_array()
            .into_iter()
            .flatten()
            .flat_map(|c| {
                let category = c["category"].clone();
                c["options"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |o| json!([category, o]))
            })
            .collect()
    };
    let (g, s) = (flat(gramps), flat(saga));
    let i = (0..g.len().max(s.len()))
        .find(|&i| g.get(i) != s.get(i))
        .unwrap_or(0);
    format!(
        "option {i} of {}/{}\n  gramps: {}\n  saga:   {}",
        g.len(),
        s.len(),
        g.get(i).map(Value::to_string).unwrap_or_default(),
        s.get(i).map(Value::to_string).unwrap_or_default()
    )
}

#[test]
fn menus_are_those_of_the_implemented_reports() {
    let record = fixture("menus.json");
    let gramps: Vec<&str> = record["reports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let mut saga: Vec<&str> = PLUGINS
        .iter()
        .filter(|p| p.implemented())
        .map(|p| p.id)
        .collect();
    let mut gramps_sorted = gramps.clone();
    gramps_sorted.sort_unstable();
    saga.sort_unstable();
    assert_eq!(gramps_sorted, saga);
}

#[test]
fn every_report_menu_is_gramps_menu() {
    setup();
    let record = fixture("menus.json");
    let mut failures = Vec::new();
    for pdata in PLUGINS.iter().filter(|p| p.implemented()) {
        let class = options_class(pdata);
        let mut options = ReportOptions::menu_report(pdata.id, "Example", class.as_ref());
        common::gramps_letters(&mut options.menu);
        let mut saga = menu_json(&options.menu);
        // Saga's own chart style options (`port/notes.md`, M8, batch 3).
        saga.as_array_mut()
            .unwrap()
            .retain(|c| c["category"] != chartstyle::CATEGORY);
        let gramps = gramps_menu(&record, pdata.id);
        if gramps != saga {
            failures.push(format!(
                "{}: {}",
                pdata.id,
                first_difference(&gramps, &saga)
            ));
        }
    }
    report("menus", &failures);
}

/// The user's choice, in every language (`port/notes.md`, M8).
#[test]
fn trees_mark_births_deaths_and_marriages_with_symbols() {
    setup();
    let person = "['$n', '° $b', '-{† $d}']";
    let mother = "['$n', '° $b', '× $m', '-{† $d}']";
    for (id, option, format) in [
        ("ancestor_chart", "father_disp", person),
        ("ancestor_chart", "mother_disp", mother),
        ("ancestor_chart", "marr_disp", "'× $m'"),
        ("descend_chart", "descend_disp", person),
        ("descend_chart", "spouse_disp", person),
        ("descend_chart", "marr_disp", "'× $m'"),
        ("family_descend_chart", "descend_disp", person),
    ] {
        let pdata = PLUGINS.iter().find(|p| p.id == id).unwrap();
        let options = ReportOptions::menu_report(id, "Example", options_class(pdata).as_ref());
        let value = options.menu.get_option_by_name(option).unwrap().get_value();
        assert_eq!(value.repr(), format, "{id} {option}");
    }
}

/// The menu `kinds` of the oracle.
fn kinds() -> Menu {
    let mut menu = Menu::new();
    let category = "Kinds";
    let mut color = MenuOption::color("Males", "#e0e0ff");
    color.set_help("The color for males");
    menu.add_option(category, "color", color);
    menu.add_option(category, "family", MenuOption::family("Center Family"));
    menu.add_option(category, "filter", MenuOption::filter("Filter", 0));
    menu.set_filters("filter", get_person_filters(None, true));
    menu.add_option(category, "media", MenuOption::media("Image"));
    menu.add_option(category, "note", MenuOption::note("Title Note"));
    menu.add_option(category, "person", MenuOption::person("Center Person"));
    menu.add_option(
        category,
        "personlist",
        MenuOption::person_list("People of interest"),
    );
    menu.add_option(category, "placelist", MenuOption::place_list("Places"));
    menu.add_option(
        category,
        "string",
        MenuOption::string("Page header", "Generated by Gramps"),
    );
    let style = MenuOption::style("Style", &StyleSheet::new(), "saga-menus-fixture-none")
        .expect("no style file");
    menu.add_option(category, "style", style);
    menu.add_option(
        category,
        "surnamecolor",
        MenuOption::surname_color("Family lines"),
    );
    menu
}

#[test]
fn option_kinds_are_gramps_kinds() {
    setup();
    let record = fixture("menus.json");
    let gramps = &record["kinds"];
    let saga = menu_json(&kinds());
    let mut failures = Vec::new();
    if *gramps != saga {
        failures.push(first_difference(gramps, &saga));
    }
    report("kinds", &failures);
}
