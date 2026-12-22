//! The report framework of gramps/gen/plug/ (menu options, `stdoptions`, `utils`, the option and style sheet files, paper sizes, `TextDoc.write_text_citation`) against Gramps, on what `port/tools/oracle/report_fixture.py` recorded.

mod common;

use common::{example_db, fixture, py_json, report};
use saga_calc::proxy::living::LivingProxyDb;
use saga_calc::pyvalue::PyValue;
use saga_date::date::Date;
use saga_reports::docgen::recording::RecordingTextDoc;
use saga_reports::docgen::textdoc::TextDoc;
use saga_reports::docgen::*;
use saga_reports::menu::{Menu, MenuOption, OptionKind};
use saga_reports::options::{
    Flavour, GRAMPS_DOCGEN_NAMES, LastCommon, OptionHandler, OptionListCollection,
};
use saga_reports::report::{paper, stdoptions, utils};
use serde_json::{Value, json};

fn record() -> Value {
    fixture("report_framework.json")
}

fn items_json(items: &[(PyValue, String)]) -> Value {
    Value::Array(items.iter().map(|(v, d)| json!([py_json(v), d])).collect())
}

/// `option_json` of the oracle.
fn option_json(name: &str, option: &MenuOption) -> Value {
    let mut out = json!({
        "name": name,
        "class": option.kind.class_name(),
        "label": option.get_label(),
        "value": py_json(option.get_value()),
        "help": option.get_help(),
        "available": option.get_available(),
    });
    let map = out.as_object_mut().unwrap();
    if option.enum_items().is_some() {
        map.insert("items".into(), items_json(option.get_items(false)));
        map.insert("xml_items".into(), items_json(option.get_items(true)));
    }
    if let OptionKind::Number { .. } = option.kind {
        map.insert(
            "bounds".into(),
            json!([
                py_json(option.get_min().unwrap()),
                py_json(option.get_max().unwrap()),
                py_json(option.get_step().unwrap())
            ]),
        );
    }
    if let OptionKind::BooleanList { .. } = option.kind {
        map.insert("descriptions".into(), json!(option.get_descriptions()));
        map.insert("selected".into(), json!(option.get_selected()));
    }
    if let OptionKind::Destination { .. } = option.kind {
        map.insert("directory".into(), json!(option.get_directory_entry()));
        map.insert("extension".into(), json!(option.get_extension()));
    }
    out
}

fn menu_json(menu: &Menu) -> Value {
    Value::Array(
        menu.get_categories()
            .iter()
            .map(|category| {
                json!({
                    "category": category,
                    "options": menu.get_option_names(category).iter()
                        .map(|n| option_json(n, menu.get_option(category, n).unwrap()))
                        .collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

fn compare(section: &str, gramps: &Value, saga: &Value, failures: &mut Vec<String>) {
    if gramps != saga {
        failures.push(format!("{section}\n  gramps: {gramps}\n  saga:   {saga}"));
    }
}

/// The menu of the oracle: the standard options as a report adds them, then a few of each kind.
#[test]
fn stdoptions_menus_match_gramps() {
    let record = record();
    let menus = &record["menus"];
    // Gramps' XML import gives the tree's name formats to the name displayer.
    let formats = saga_reports::report::reportbase::tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let mut menu = Menu::new();
    let category = "Report Options";
    stdoptions::add_name_format_option(&mut menu, category);
    stdoptions::add_private_data_option(&mut menu, category, true);
    stdoptions::add_living_people_option(
        &mut menu,
        category,
        LivingProxyDb::MODE_INCLUDE_ALL,
        0,
        true,
    );
    stdoptions::add_localization_option(&mut menu, category);
    stdoptions::add_date_format_option_at(&mut menu, category, "trans", Date::from_ymd(2026, 4, 9));
    stdoptions::add_tags_option(&mut menu, category);
    stdoptions::add_gramps_id_option(&mut menu, category, false);
    stdoptions::add_gramps_id_option(&mut menu, "Other", true);
    stdoptions::add_place_format_option(&mut menu, category);
    stdoptions::add_coordinates_format_option(&mut menu, category);
    stdoptions::add_living_people_option(
        &mut menu,
        "Living",
        LivingProxyDb::MODE_EXCLUDE_ALL,
        10,
        false,
    );
    let mut blist = MenuOption::boolean_list("Buttons");
    blist.add_button("First", true);
    blist.add_button("Second", false);
    blist.add_button("Third", true);
    menu.add_option("Other", "buttons", blist);
    let mut dest = MenuOption::destination("Destination", "out.txt");
    dest.set_extension(".txt");
    menu.add_option("Other", "dest", dest);
    menu.set_directory_entry("dest", true);
    menu.add_option(
        "Other",
        "number",
        MenuOption::number(
            "Number",
            PyValue::Float(2.5),
            PyValue::Float(0.5),
            PyValue::Float(10.0),
            PyValue::Float(0.5),
        ),
    );
    menu.add_option("Other", "text", MenuOption::text("Text", &["one", "two"]));
    let mut failures = Vec::new();
    let gramps = menus["initial"].as_array().unwrap();
    let saga = menu_json(&menu);
    let saga = saga.as_array().unwrap();
    compare(
        "categories",
        &json!(gramps.iter().map(|c| &c["category"]).collect::<Vec<_>>()),
        &json!(saga.iter().map(|c| &c["category"]).collect::<Vec<_>>()),
        &mut failures,
    );
    for (g, s) in gramps.iter().zip(saga) {
        for (go, so) in g["options"]
            .as_array()
            .unwrap()
            .iter()
            .zip(s["options"].as_array().unwrap())
        {
            compare(
                &format!("{} {}", g["category"], go["name"]),
                go,
                so,
                &mut failures,
            );
        }
    }

    // An unknown value is refused, with Gramps' warning.
    let refused = menu.set_value("inc_tags", PyValue::Int(7));
    assert!(
        matches!(refused, Some(saga_reports::menu::SetValue::Unknown(..))),
        "{refused:?}"
    );
    menu.set_value("inc_tags", PyValue::Int(0));
    // `years_past_death` follows `living_people`.
    menu.set_value(
        "living_people",
        PyValue::Int(LivingProxyDb::MODE_EXCLUDE_ALL),
    );
    let after_exclude = option_json(
        "years_past_death",
        menu.get_option(category, "years_past_death").unwrap(),
    );
    compare(
        "years after exclude",
        &menus["years_after_exclude"],
        &after_exclude,
        &mut failures,
    );
    menu.set_value(
        "living_people",
        PyValue::Int(LivingProxyDb::MODE_INCLUDE_ALL),
    );
    let after_include = option_json(
        "years_past_death",
        menu.get_option(category, "years_past_death").unwrap(),
    );
    compare(
        "years after include",
        &menus["years_after_include"],
        &after_include,
        &mut failures,
    );
    // The date formats follow the translation.
    menu.set_value("trans", PyValue::Str("fr".into()));
    let after_french = option_json(
        "date_format",
        menu.get_option_by_name("date_format").unwrap(),
    );
    compare(
        "date format after French",
        &menus["date_format_after_french"],
        &after_french,
        &mut failures,
    );
    report("menus", &failures);
}

#[test]
fn roman_matches_gramps() {
    let record = record();
    let mut failures = Vec::new();
    for (n, expected) in record["utils"]["roman"].as_object().unwrap() {
        let got = utils::roman(n.parse().unwrap());
        compare(n, expected, &json!(got), &mut failures);
    }
    report("roman", &failures);
}

#[test]
fn person_marks_match_gramps() {
    let record = record();
    let db = example_db();
    let mut failures = Vec::new();
    for (gid, expected) in record["utils"]["person_mark"].as_object().unwrap() {
        let person = db.get_person_from_gramps_id(gid).unwrap().unwrap();
        let mark = utils::get_person_mark(db, Some(&person)).unwrap().unwrap();
        compare(
            gid,
            expected,
            &json!([mark.key, mark.r#type, mark.level]),
            &mut failures,
        );
    }
    report("person marks", &failures);
}

#[test]
fn spouses_and_marriages_match_gramps() {
    let record = record();
    let db = example_db();
    let gid_of = |handle: &str| db.get_person_from_handle(handle).unwrap().gramps_id;
    let mut failures = Vec::new();
    for (fid, expected) in record["utils"]["families"].as_object().unwrap() {
        let family = db.get_family_from_gramps_id(fid).unwrap().unwrap();
        let marriage = utils::find_marriage(db, &family).unwrap();
        let mut spouses = serde_json::Map::new();
        for handle in [&family.father_handle, &family.mother_handle]
            .into_iter()
            .flatten()
        {
            if handle.is_empty() {
                continue;
            }
            let person = db.get_person_from_handle(handle).unwrap();
            let spouse = utils::find_spouse(&person, Some(&family));
            spouses.insert(
                person.gramps_id.clone().unwrap_or_default(),
                json!(spouse.map(|h| gid_of(&h))),
            );
        }
        let got = json!({"marriage": marriage.map(|e| e.gramps_id), "spouses": spouses});
        compare(fid, expected, &got, &mut failures);
    }
    report("families", &failures);
}

#[test]
fn place_names_match_gramps() {
    let record = record();
    let db = example_db();
    let mut failures = Vec::new();
    for (pid, expected) in record["utils"]["place_name"].as_object().unwrap() {
        let place = db.get_place_from_gramps_id(pid).unwrap().unwrap();
        let got = utils::place_name(db, place.handle.as_deref().unwrap()).unwrap();
        compare(pid, expected, &json!(got), &mut failures);
    }
    report("place names", &failures);
}

#[test]
fn address_strings_match_gramps() {
    let record = record();
    let db = example_db();
    let mut got = Vec::new();
    for person in db.iter_people() {
        let person = person.unwrap();
        for addr in &person.address_list {
            got.push(json!([person.gramps_id, utils::get_address_str(addr)]));
        }
    }
    for repo in db.iter_repositories() {
        let repo = repo.unwrap();
        for addr in &repo.address_list {
            got.push(json!([repo.gramps_id, utils::get_address_str(addr)]));
        }
    }
    let mut failures = Vec::new();
    compare(
        "addresses",
        &record["utils"]["address_str"],
        &json!(got),
        &mut failures,
    );
    report("addresses", &failures);
}

#[test]
fn filter_lists_match_gramps() {
    let record = record();
    let pf = &record["utils"]["person_filters"];
    let name = pf["person"][1].as_str().unwrap();
    let gid = pf["person"][0].as_str().unwrap();
    let names = |filters: Vec<saga_calc::filters::GenericFilter>| {
        json!(filters.iter().map(|f| f.get_name()).collect::<Vec<_>>())
    };
    let mut failures = Vec::new();
    compare(
        "person",
        &pf["names"],
        &names(utils::get_person_filters(Some((name, gid)), true)),
        &mut failures,
    );
    compare(
        "person no single",
        &pf["names_no_single"],
        &names(utils::get_person_filters(Some((name, gid)), false)),
        &mut failures,
    );
    compare(
        "no person",
        &pf["names_none"],
        &names(utils::get_person_filters(None, true)),
        &mut failures,
    );
    let ff = &record["utils"]["family_filters"];
    compare(
        "family",
        &ff["names"],
        &names(utils::get_family_filters(
            Some((
                "Garner von Zieliński, Lewis Anderson Sr",
                "Martel, Luella Jacques",
                "F0017",
            )),
            true,
        )),
        &mut failures,
    );
    compare(
        "no family",
        &ff["names_none"],
        &names(utils::get_family_filters(None, true)),
        &mut failures,
    );
    report("filters", &failures);
}

fn floats(values: &[f64]) -> Value {
    json!(values)
}

#[test]
fn report_options_file_matches_gramps() {
    let record = record();
    let ox = &record["options_xml"];
    let dir = std::env::temp_dir().join(format!("saga-report-options-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("report_options.xml");
    std::fs::write(&path, ox["saved"].as_str().unwrap()).unwrap();
    let path = path.to_string_lossy().into_owned();
    let collection = || {
        OptionListCollection::new(
            &path,
            Flavour::Report(LastCommon::new(0, "Letter")),
            &GRAMPS_DOCGEN_NAMES,
        )
        .unwrap()
    };
    let read = collection();
    let mut failures = Vec::new();
    let Flavour::Report(last) = &read.flavour else {
        unreachable!()
    };
    compare(
        "last common",
        &ox["read"]["last"],
        &json!({
            "metric": last.last_paper_metric, "paper": last.last_paper_name, "format": last.last_format_name,
            "orientation": last.last_orientation, "size": floats(&last.last_custom_paper_size),
            "margins": floats(&last.last_margins), "css": last.last_css_filename,
        }),
        &mut failures,
    );
    for (name, expected) in ox["read"]["modules"].as_object().unwrap() {
        let ol = read.get_option_list(name).unwrap();
        let options: serde_json::Map<String, Value> = ol
            .options
            .iter()
            .map(|(k, v)| (k.clone(), py_json(v)))
            .collect();
        let got = json!({
            "options": options, "style": ol.style_name, "paper": ol.paper_name, "metric": ol.paper_metric,
            "orientation": ol.orientation, "size": floats(&ol.custom_paper_size), "margins": floats(&ol.margins),
            "format": ol.format_name, "css": ol.css_filename, "output": ol.output,
        });
        compare(name, expected, &got, &mut failures);
    }
    let defaults: indexmap::IndexMap<String, PyValue> = [
        ("maxgen", PyValue::Int(4)),
        ("pid", PyValue::Str(String::new())),
        ("replace_list", PyValue::List(vec![])),
        ("fill_out", PyValue::Bool(true)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let (mut handler, _) =
        OptionHandler::new("ancestor_chart Example", defaults, None, collection());
    let options: serde_json::Map<String, Value> = handler
        .options_dict
        .iter()
        .map(|(k, v)| (k.clone(), py_json(v)))
        .collect();
    compare(
        "handler",
        &ox["handler"],
        &json!({
            "options": options, "style": handler.style_name, "paper": handler.paper_name,
            "orientation": handler.orientation, "margins": floats(&handler.margins),
            "format": handler.format_name, "output": handler.output,
        }),
        &mut failures,
    );
    handler
        .options_dict
        .insert("maxgen".into(), PyValue::Int(6));
    handler.save_options().unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    compare("written", &ox["written"], &json!(written), &mut failures);
    let _ = std::fs::remove_dir_all(&dir);
    report("report options", &failures);
}

#[test]
fn style_sheet_file_matches_gramps() {
    let record = record();
    let sx = &record["stylesheet_xml"];
    let mut default = StyleSheet::new();
    let mut font = FontStyle::default();
    font.set(
        Some(FONT_SANS_SERIF),
        Some(16.0),
        None,
        Some(1),
        None,
        Some((15, 106, 98)),
    );
    let mut para = ParagraphStyle::default();
    para.set(ParaSet {
        font: Some(font),
        align: Some(PARA_ALIGN_CENTER),
        tmargin: Some(0.25),
        bmargin: Some(0.125),
        pad: Some(0.1),
        bgcolor: Some((250, 240, 230)),
        lborder: Some(1),
        ..ParaSet::default()
    });
    para.set_header_level(1);
    para.set_description("The <title> & \"style\"");
    default.add_paragraph_style("AR-Title", &para);
    default.add_paragraph_style("AR-Normal", &ParagraphStyle::default());
    let mut table = TableStyle::default();
    table.set_width(100);
    table.set_column_widths(&[20, 30, 50]);
    table.set_description("A table");
    default.add_table_style("AR-Table", &table);
    let mut cell = TableCellStyle::default();
    cell.set_borders(1);
    cell.set_padding(0.05);
    default.add_cell_style("AR-Cell", &cell);
    let mut graph = GraphicsStyle::default();
    graph.set_paragraph_style("AR-Title");
    graph.set_line_width(1.25);
    graph.set_line_style(DASHED);
    graph.set_color((1, 2, 3));
    graph.set_fill_color((200, 210, 220));
    graph.set_shadow(1, 0.3);
    default.add_draw_style("AR-Box", &graph);

    let dir = std::env::temp_dir().join(format!("saga-styles-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir
        .join("ancestor_report.xml")
        .to_string_lossy()
        .into_owned();
    let mut sheets = StyleSheetList::new(&path, &default).unwrap();
    let mut custom = StyleSheet::copy_of(&default);
    custom.add_paragraph_style("AR-Extra", &para);
    sheets.set_style_sheet("Custom", custom);
    sheets.set_style_sheet("Another", StyleSheet::copy_of(&default));
    sheets.save().unwrap();
    let mut failures = Vec::new();
    compare(
        "written",
        &sx["written"],
        &json!(std::fs::read_to_string(&path).unwrap()),
        &mut failures,
    );

    let reread = StyleSheetList::new(&path, &StyleSheet::new()).unwrap();
    for name in reread.get_style_names() {
        let sheet = reread.get_style_sheet(&name).unwrap();
        let mut para_json = serde_json::Map::new();
        for n in sheet.get_paragraph_style_names() {
            let p = sheet.get_paragraph_style(&n).unwrap();
            let f = p.get_font();
            para_json.insert(n, json!({
                // Gramps reads the size as an `int`.
                "face": f.get_type_face(), "size": f.get_size() as i64, "bold": f.get_bold(),
                "color": [f.get_color().0, f.get_color().1, f.get_color().2], "align": p.get_alignment(),
                "tmargin": p.get_top_margin(), "bmargin": p.get_bottom_margin(), "pad": p.get_padding(),
                "bgcolor": [p.get_background_color().0, p.get_background_color().1, p.get_background_color().2],
                "level": p.get_header_level(), "lborder": p.get_left_border(), "description": p.get_description(),
            }));
        }
        let mut table_json = serde_json::Map::new();
        for n in sheet.get_table_style_names() {
            let t = sheet.get_table_style(&n).unwrap();
            let widths: Vec<i64> = (0..t.get_columns())
                .map(|i| t.get_column_width(i))
                .collect();
            table_json.insert(n, json!([t.get_width(), t.get_columns(), widths]));
        }
        let mut cell_json = serde_json::Map::new();
        for n in sheet.get_cell_style_names() {
            let c = sheet.get_cell_style(&n).unwrap();
            cell_json.insert(n, json!([c.get_left_border(), c.get_padding()]));
        }
        let mut draw_json = serde_json::Map::new();
        for n in sheet.get_draw_style_names() {
            let g = sheet.get_draw_style(&n).unwrap();
            let (c, fc) = (g.get_color(), g.get_fill_color());
            draw_json.insert(
                n,
                json!([
                    g.get_paragraph_style(),
                    g.get_line_width(),
                    g.get_line_style(),
                    [c.0, c.1, c.2],
                    [fc.0, fc.1, fc.2],
                    g.get_shadow(),
                    g.get_shadow_space()
                ]),
            );
        }
        let got =
            json!({"para": para_json, "table": table_json, "cell": cell_json, "draw": draw_json});
        compare(&name, &sx["reread"][&name], &got, &mut failures);
    }
    compare(
        "sheet names",
        &json!(sx["reread"].as_object().unwrap().keys().collect::<Vec<_>>()),
        &json!(reread.get_style_names()),
        &mut failures,
    );
    let _ = std::fs::remove_dir_all(&dir);
    report("style sheets", &failures);
}

#[test]
fn paper_sizes_match_gramps() {
    let record = record();
    let got: Vec<Value> = paper::paper_sizes()
        .iter()
        .map(|p| json!([p.get_name(), p.get_height(), p.get_width(), p.trans_pname]))
        .collect();
    // Gramps gives "Custom Size" the `int` -1.
    let gramps: Vec<Value> = record["paper_sizes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| json!([p[0], p[1].as_f64(), p[2].as_f64(), p[3]]))
        .collect();
    let mut failures = Vec::new();
    compare("paper sizes", &json!(gramps), &json!(got), &mut failures);
    report("paper sizes", &failures);
}

#[test]
fn text_citation_matches_gramps() {
    let record = record();
    let mark = IndexMark::new("Key", 0, 2);
    let mut failures = Vec::new();
    for case in record["text_citation"].as_array().unwrap() {
        let text = case[0].as_str().unwrap();
        let mut doc = RecordingTextDoc::new(&StyleSheet::new(), None);
        doc.write_text_citation(text, Some(&mark), true);
        compare(text, &case[1], &json!(doc.calls), &mut failures);
    }
    report("text citation", &failures);
}
