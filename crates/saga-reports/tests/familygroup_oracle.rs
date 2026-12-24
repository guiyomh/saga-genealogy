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
        let family = db.get_family_from_saga_id(gid).ok().flatten()?;
        let person = |handle: Option<&String>| {
            handle
                .filter(|h| !h.is_empty())
                .and_then(|h| db.get_person_from_handle(h).ok())
        };
        Some(FamilyParents {
            father: person(family.get_father_handle()),
            mother: person(family.get_mother_handle()),
            saga_id: family.saga_id.clone().unwrap_or_default(),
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

/// The words of each page of the family sheet in the PDF, on the report's default styles.
fn pdf_pages(changes: &Value) -> Option<Vec<Vec<String>>> {
    use saga_chart::scene::Item;
    use saga_reports::docgen::pdfdoc::PdfDoc;

    setup();
    let class = options_class();
    let mut options = ReportOptions::menu_report("family_group", "Example", &class);
    for (option, value) in changes.as_object().unwrap() {
        options.menu.set_value(option, common::py_value(value));
    }
    let mut sheet = StyleSheet::new();
    class.make_default_style(&mut sheet);
    let formats = saga_reports::report::reportbase::tree_name_formats(&example_db().name_formats);
    let mut doc = PdfDoc::new(&sheet, None);
    familygroup::write_report(example_db(), &options.menu, &formats, &mut doc).ok()?;
    let words = |page: &saga_chart::page::Page| {
        let items = page.layers.iter().flat_map(|layer| layer.items.iter());
        items
            .filter_map(|item| match item {
                Item::Text(run) => Some(run.shaped.text.clone()),
                _ => None,
            })
            .flat_map(|t| t.split_whitespace().map(str::to_owned).collect::<Vec<_>>())
            .collect()
    };
    Some(doc.pages().iter().map(words).collect())
}

/// Saga composes the sheet anew: every word Gramps writes is still there, but the sex of the children, written as a symbol, the labels of the parents, written as a sentence, and the label of the notes, which have a title.
#[test]
fn the_pdf_holds_every_word_of_gramps_sheet() {
    let record = fixture("familygroup.json");
    let mut failures = Vec::new();
    for run in record["runs"].as_array().unwrap() {
        let Some(pages) = pdf_pages(&run["changes"]) else {
            assert!(!run["error"].is_null(), "{}", run["name"]);
            continue;
        };
        // Run together, since a word wider than its column is cut.
        let written: String = pages.concat().concat();
        let mut style = "";
        for call in run["calls"].as_array().unwrap() {
            match call[0].as_str().unwrap() {
                "start_paragraph" => style = call[1].as_str().unwrap(),
                "write_text" => {
                    let text = call[1].as_str().unwrap();
                    let sex =
                        style == "FGR-ChildText" && text.starts_with(|c: char| c.is_ascii_digit());
                    if sex
                        || [
                            "Father", "Mother", "Père", "Mère", "Vater", "Mutter", "Note", "Notiz",
                        ]
                        .contains(&text)
                    {
                        continue;
                    }
                    for word in text.split_whitespace() {
                        if !written.contains(word) {
                            failures.push(format!("{}: {word:?} of {text:?}", run["name"]));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    report("familygroup pdf", &failures);
}

/// The user's choice of words, and where they are.
#[test]
fn the_pdf_names_the_spouses_and_their_parents() {
    let text = |changes: Value| {
        let pages = pdf_pages(&changes).unwrap();
        pages
            .iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let french = text(serde_json::json!({"family_id": "F0017", "trans": "fr"}));
    for words in [
        "Fiche familiale Garner von Zieliński, Lewis Anderson Sr et Martel, Luella Jacques Époux Garner",
        "Fils de Garner, Robert W. et Zieliński, Phoebe Emily Épouse Martel,",
        "Fille de Martel, Henry et Hébert, Ruth Ann Relation : Mariés",
    ] {
        assert!(french.contains(words), "{words}\n{french}");
    }
    let english = text(serde_json::json!({"family_id": "F0017"}));
    assert!(english.contains("Husband Garner"), "{english}");
    assert!(
        english.contains("Son of Garner, Robert W. and"),
        "{english}"
    );
    // The mother is not known: her frame is there for what is missing.
    let no_mother = text(serde_json::json!({"family_id": "F0701"}));
    assert!(
        no_mother.contains("Partner Birth Death Father Mother"),
        "{no_mother}"
    );
}

/// The pictures of the sheet of a family in the PDF, and the warnings, its media files taken from `folder`.
fn pdf_photos(family: &str, photos: bool, folder: &str) -> (usize, usize) {
    use saga_chart::scene::Item;
    use saga_reports::report::utils::MediaFiles;

    fn images(items: &[Item]) -> usize {
        let count = |item: &Item| match item {
            Item::Image { .. } => 1,
            Item::Clip { items, .. } => images(items),
            _ => 0,
        };
        items.iter().map(count).sum()
    }

    setup();
    let class = options_class();
    let mut options = ReportOptions::menu_report("family_group", "Example", &class);
    options
        .menu
        .set_value("family_id", PyValue::Str(family.into()));
    options
        .menu
        .set_value(familygroup::PHOTOS, PyValue::Bool(photos));
    let mut sheet = StyleSheet::new();
    class.make_default_style(&mut sheet);
    let mut doc = saga_reports::docgen::pdfdoc::PdfDoc::new(&sheet, None);
    let warnings = std::cell::Cell::new(0);
    let media = MediaFiles {
        path_full: &|_, path| format!("{folder}/{path}"),
        warn: &|_, _| warnings.set(warnings.get() + 1),
    };
    familygroup::write_report_with_media(example_db(), &options.menu, &[], &mut doc, &media)
        .unwrap();
    let pages = doc.pages();
    let layers = pages.iter().flat_map(|page| &page.layers);
    (
        layers.map(|layer| images(&layer.items)).sum(),
        warnings.get(),
    )
}

/// The user's option, off as long as it is not asked for.
#[test]
fn the_pdf_shows_photographs_when_asked() {
    let folder = "../../upstream/example/gramps";
    assert_eq!(pdf_photos("F0017", false, folder), (0, 0));
    assert_eq!(pdf_photos("F0017", true, folder), (4, 0));
    // Every missing file is reported (one of the four has two), and the sheet written without them.
    assert_eq!(pdf_photos("F0017", true, "nowhere"), (0, 5));
}

/// A child is on one page: their name and what is written of them.
#[test]
fn the_pdf_does_not_cut_a_child() {
    let pages = pdf_pages(&serde_json::json!({"family_id": "F0017"})).unwrap();
    assert!(pages.len() > 1);
    for page in &pages[1..] {
        let page = page.join(" ");
        // The first thing on a page that follows is a child's number and symbol.
        let first = page.split(' ').next().unwrap();
        assert!(first.parse::<u32>().is_ok(), "{page}");
    }
}
