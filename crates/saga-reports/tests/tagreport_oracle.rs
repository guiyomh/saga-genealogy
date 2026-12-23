//! The Tag Report (gramps/plugins/textreport/tagreport.py) against Gramps, on what `port/tools/oracle/tagreport_fixture.py` recorded: the menu with and without tags, the default styles, and for each option set the calls the report makes and its plain text, on example.gramps changed as the oracle changes it and on an empty tree.

mod common;

use common::{compare_text_runs_on, example_db, fixture, menu_json, report};
use saga_calc::dbread::ReadDb;
use saga_db::generic::DbGeneric;
use saga_model::GrampsType;
use saga_model::notetype::NoteType;
use saga_model::tag::Tag;
use saga_model::url::Url;
use saga_model::urltype::UrlType;
use saga_reports::docgen::StyleSheet;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::textreport::tagreport::{TagOptions, write_report};
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::{Value, json};

/// The ID lists of a kind in the fixture's `tagged` or `private`.
fn ids(record: &Value, key: &str, kind: &str) -> Vec<String> {
    record[key][kind]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
        .unwrap_or_default()
}

/// `change` of the oracle: the tag `Saga` on the objects of `tagged`, those of `private` made private, the "Html code" note and the e-mail address.
fn change(db: &mut DbGeneric, record: &Value) {
    let mut trans = db.transaction_begin("tag", false);
    let mut tag = Tag::new();
    tag.name = "Saga".into();
    tag.priority = 2;
    let tag_handle = db.add_tag(&mut tag, &mut trans);
    let html_note = record["html_note"].as_str().unwrap();
    let email = &record["email_repository"];
    macro_rules! tag_kind {
        ($kind:literal, $get:ident, $commit:ident, |$obj:ident, $gid:ident| $extra:block) => {
            let private = ids(record, "private", $kind);
            for $gid in ids(record, "tagged", $kind) {
                let mut $obj = db.$get(&$gid).unwrap().expect($kind);
                if !$obj.tag_list.contains(&tag_handle) {
                    $obj.tag_list.push(tag_handle.clone());
                }
                if private.contains(&$gid) {
                    $obj.private = true;
                }
                $extra
                db.$commit(&mut $obj, &mut trans, None);
            }
        };
    }
    tag_kind!(
        "person",
        get_person_from_gramps_id,
        commit_person,
        |o, g| {}
    );
    tag_kind!(
        "family",
        get_family_from_gramps_id,
        commit_family,
        |o, g| {}
    );
    tag_kind!("event", get_event_from_gramps_id, commit_event, |o, g| {});
    tag_kind!("place", get_place_from_gramps_id, commit_place, |o, g| {});
    tag_kind!("note", get_note_from_gramps_id, commit_note, |o, g| {
        if g == html_note {
            o.r#type = NoteType::from_value(NoteType::HTML_CODE);
        }
    });
    tag_kind!("media", get_media_from_gramps_id, commit_media, |o, g| {});
    tag_kind!(
        "repository",
        get_repository_from_gramps_id,
        commit_repository,
        |o, g| {
            if g == email[0].as_str().unwrap() {
                let mut url = Url::new();
                url.r#type = UrlType::from_value(UrlType::EMAIL);
                url.path = email[1].as_str().unwrap().to_owned();
                o.urls.push(url);
            }
        }
    );
    tag_kind!(
        "source",
        get_source_from_gramps_id,
        commit_source,
        |o, g| {}
    );
    tag_kind!(
        "citation",
        get_citation_from_gramps_id,
        commit_citation,
        |o, g| {}
    );
    db.transaction_commit(&mut trans).unwrap();
}

/// example.gramps, changed as the oracle changes it.
fn changed_db(record: &Value) -> DbGeneric {
    let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/data/tests/example.gramps");
    let mut db = DbGeneric::new();
    import_data(
        &mut db,
        &example.to_string_lossy(),
        &ImportOptions::default(),
    )
    .expect("import example.gramps");
    change(&mut db, record);
    db
}

#[test]
fn tagreport_writes_what_gramps_writes() {
    let record = fixture("tagreport.json");
    let db = changed_db(&record);
    let mut failures = compare_text_runs_on(
        &db,
        &record["runs"],
        &TagOptions::new(&db),
        "tag_report",
        &write_report,
    );
    let empty = DbGeneric::new();
    failures.extend(compare_text_runs_on(
        &empty,
        &record["runs_no_tags"],
        &TagOptions::new(&empty),
        "tag_report",
        &write_report,
    ));
    report("tagreport", &failures);
}

#[test]
fn tagreport_menu_is_gramps_menu() {
    // As the oracle: the clock fixed (the date format's examples), the tree's name formats given to the name displayer.
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = saga_reports::report::reportbase::tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let record = fixture("tagreport.json");
    let mut failures = Vec::new();
    let empty = DbGeneric::new();
    for (key, db) in [
        ("menu", example_db() as &dyn ReadDb),
        ("menu_no_tags", &empty as &dyn ReadDb),
    ] {
        let options = ReportOptions::menu_report("tag_report", "Example", &TagOptions::new(db));
        let saga = menu_json(&options.menu);
        if record[key] != saga {
            failures.push(format!(
                "{key}\n  gramps: {}\n  saga:   {saga}",
                record[key]
            ));
        }
    }
    report("tagreport menu", &failures);
}

#[test]
fn tagreport_styles_are_gramps_styles() {
    let record = fixture("tagreport.json");
    let mut sheet = StyleSheet::new();
    TagOptions::default().make_default_style(&mut sheet);
    let mut failures = Vec::new();
    let saga = common::paragraph_styles_json(&sheet);
    let gramps = common::numbers(&record["styles"]);
    if gramps != common::numbers(&saga) {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    let mut tables = serde_json::Map::new();
    for name in sheet.get_table_style_names() {
        let t = sheet.get_table_style(&name).unwrap();
        let columns = t.get_columns();
        tables.insert(
            name,
            json!([
                t.get_width(),
                columns,
                (0..columns)
                    .map(|i| t.get_column_width(i))
                    .collect::<Vec<_>>()
            ]),
        );
    }
    let saga_tables = common::numbers(&Value::Object(tables));
    if common::numbers(&record["tables"]) != saga_tables {
        failures.push(format!(
            "tables\n  gramps: {}\n  saga:   {saga_tables}",
            record["tables"]
        ));
    }
    let mut cells = sheet.get_cell_style_names();
    cells.sort();
    if record["cells"] != json!(cells) {
        failures.push(format!(
            "cells\n  gramps: {}\n  saga:   {cells:?}",
            record["cells"]
        ));
    }
    report("tagreport styles", &failures);
}
