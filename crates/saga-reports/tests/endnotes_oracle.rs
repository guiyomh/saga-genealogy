//! The bibliography (gramps/gen/plug/report/_bibliography.py), the endnotes (gramps/gen/plug/report/endnotes.py) and the legacy citation formatter (gramps/plugins/cite/legacy.py, gramps/plugins/cite/cite.gpr.py) against Gramps, on what `port/tools/oracle/endnotes_fixture.py` recorded.

mod common;

use std::sync::Arc;

use common::{example_db, fixture};
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::mediaref::MediaRef;
use saga_model::refbase::RefBase;
use saga_model::src::Source;
use saga_reports::cite::{CITE_PLUGINS, get_cite, legacy};
use saga_reports::docgen::recording::RecordingTextDoc;
use saga_reports::docgen::stylesheet::StyleSheet;
use saga_reports::report::bibliography::{Bibliography, Citation as BibCitation};
use saga_reports::report::endnotes::{add_endnote_styles, cite_source, write_endnotes};
use saga_reports::report::reportbase::{ReportBase, ReportLocale, tree_name_formats};
use serde_json::{Value, json};

/// The clock of the oracle: 2026-04-09 00:00:00 UTC (`gramps_cli.FIXED_TIME`).
const FIXED_TIME: f64 = 1_775_692_800.0;

/// As the oracle: the clock fixed, the preferences the reports read at their defaults (the user's own preferences are not the oracle's), and the tree's name formats given to the name displayer, as Gramps' XML import does.
fn setup() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    {
        let mut config = saga_calc::config::config();
        for key in [
            "preferences.date-format",
            "preferences.name-format",
            "preferences.cite-plugin",
        ] {
            let default = config.get_default(key).unwrap();
            config.set(key, default).unwrap();
        }
    }
    let formats = tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
}

/// The report locale `Report.set_locale(language)` gives.
fn report_locale(language: &str) -> ReportLocale {
    setup();
    let db = example_db();
    let mut doc = RecordingTextDoc::new(&StyleSheet::new(), None);
    let mut base = ReportBase::open(db, &mut doc, None).expect("no output");
    let name_format = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(1);
    base.set_locale(
        language,
        &mut doc,
        &tree_name_formats(&db.name_formats),
        name_format,
    );
    base.locale.take().expect("set")
}

/// The first difference between two lists, or none.
fn first_difference(what: &str, gramps: &[Value], saga: &[Value]) -> Option<String> {
    for (i, (g, s)) in gramps.iter().zip(saga).enumerate() {
        if g != s {
            return Some(format!("{what}[{i}]\n  gramps: {g}\n  saga:   {s}"));
        }
    }
    if gramps.len() != saga.len() {
        return Some(format!(
            "{what}: gramps has {} items, saga {}",
            gramps.len(),
            saga.len()
        ));
    }
    None
}

fn check(failures: Vec<String>) {
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn citation_of(id: &str) -> Citation {
    example_db()
        .get_citation_from_gramps_id(id)
        .unwrap()
        .unwrap_or_else(|| panic!("no citation {id}"))
}

/// `make_step_citation` of the oracle.
fn make_step_citation(step: &Value) -> Citation {
    let db = example_db();
    let mut citation = citation_of(step["citation"].as_str().unwrap());
    if let Some(page) = step.get("page") {
        citation.page = page.as_str().unwrap().to_owned();
    }
    if let Some(date) = step.get("date") {
        let ymd: Vec<i64> = date
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        let mut d = saga_date::date::Date::new();
        d.set_yr_mon_day(ymd[0], ymd[1], ymd[2], None).unwrap();
        citation.date = d;
    }
    if let Some(conf) = step.get("confidence") {
        citation.confidence = conf.as_i64().unwrap();
    }
    match step.get("notes").and_then(Value::as_str) {
        Some("reversed") => citation.note_list.reverse(),
        Some("first") => citation.note_list.truncate(1),
        _ => {}
    }
    if let Some(media) = step.get("media") {
        citation.media_list = media
            .as_array()
            .unwrap()
            .iter()
            .map(|gid| {
                let mut r = MediaRef::new();
                let media = db
                    .get_media_from_gramps_id(gid.as_str().unwrap())
                    .unwrap()
                    .unwrap();
                r.set_reference_handle(media.handle);
                r
            })
            .collect();
    }
    if let Some(other) = step.get("handle_of") {
        citation.handle = citation_of(other.as_str().unwrap()).handle;
    }
    citation
}

fn bib_state(bib: &Bibliography) -> Value {
    Value::Array(
        bib.get_citation_list()
            .iter()
            .map(|c| {
                json!([
                    c.get_source_handle(),
                    c.get_ref_list()
                        .iter()
                        .map(|(key, r)| json!([key, r.handle]))
                        .collect::<Vec<_>>()
                ])
            })
            .collect(),
    )
}

fn endnotes_calls(
    bib: &Bibliography,
    printnotes: bool,
    links: bool,
    elocale: &ReportLocale,
) -> Vec<Value> {
    let mut sheet = StyleSheet::new();
    add_endnote_styles(&mut sheet);
    let mut doc = RecordingTextDoc::new(&sheet, None);
    write_endnotes(bib, example_db(), &mut doc, printnotes, links, elocale).expect("endnotes");
    doc.calls
}

/// Numbers as floats, so that Python's `14` and Rust's `14.0` compare equal.
fn floats(value: &Value) -> Value {
    match value {
        Value::Number(n) => json!(n.as_f64().unwrap()),
        Value::Array(items) => Value::Array(items.iter().map(floats).collect()),
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), floats(v))).collect())
        }
        other => other.clone(),
    }
}

#[test]
fn citation_keys_match_gramps() {
    let record = fixture("endnotes.json");
    let gramps: Vec<Value> = record["keys"]
        .as_str()
        .unwrap()
        .split(' ')
        .map(|k| json!(k))
        .collect();
    let mut citation = BibCitation::new();
    let saga: Vec<Value> = (0..gramps.len())
        .map(|_| json!(citation.add_reference(Arc::new(Citation::new()))))
        .collect();
    check(
        first_difference("keys", &gramps, &saga)
            .into_iter()
            .collect(),
    );
}

#[test]
fn bibliography_matches_gramps() {
    setup();
    let record = fixture("endnotes.json");
    let steps = record["steps"].as_array().unwrap();
    let locale = report_locale("default");
    let mut failures = Vec::new();
    for case in record["bibliography"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let mut bib = Bibliography::new(case["mode"].as_u64().unwrap() as u32);
        let mut objects: Vec<Arc<Citation>> = Vec::new();
        let mut saga = Vec::new();
        for step in steps {
            let obj = match step.get("reuse") {
                Some(i) => objects[i.as_u64().unwrap() as usize].clone(),
                None => Arc::new(make_step_citation(step)),
            };
            objects.push(obj.clone());
            let (cindex, key) = bib.add_reference(obj);
            saga.push(json!({"result": [cindex, key], "state": bib_state(&bib)}));
        }
        failures.extend(first_difference(
            &format!("{name}: records"),
            case["records"].as_array().unwrap(),
            &saga,
        ));
        failures.extend(first_difference(
            &format!("{name}: endnotes"),
            case["endnotes"].as_array().unwrap(),
            &endnotes_calls(&bib, true, false, &locale),
        ));
    }
    check(failures);
}

fn with_target<T>(target: &Value, f: impl FnOnce(&dyn CitationBase) -> T) -> T {
    let db = example_db();
    let kind = target[0].as_str().unwrap();
    let gid = target[1].as_str().unwrap();
    let child = target[2].as_i64().unwrap();
    macro_rules! run {
        ($obj:expr) => {{
            let obj = $obj;
            if child < 0 {
                f(&obj)
            } else {
                f(obj.get_citation_child_list()[child as usize])
            }
        }};
    }
    match kind {
        "person" => run!(db.get_person_from_gramps_id(gid).unwrap().unwrap()),
        "family" => run!(db.get_family_from_gramps_id(gid).unwrap().unwrap()),
        "event" => run!(db.get_event_from_gramps_id(gid).unwrap().unwrap()),
        _ => panic!("unknown kind {kind}"),
    }
}

#[test]
fn cite_source_and_endnotes_match_gramps() {
    setup();
    let record = fixture("endnotes.json");
    let targets = record["cite"]["targets"].as_array().unwrap();
    let db = example_db();
    let mut failures = Vec::new();
    for run in record["cite"]["runs"].as_array().unwrap() {
        let name = run["locale"].as_str().unwrap();
        let locale = report_locale(name);
        let mut bib = Bibliography::default();
        let strings: Vec<Value> = targets
            .iter()
            .map(|t| {
                with_target(t, |obj| {
                    json!(cite_source(&mut bib, db, obj, &locale).expect("cite"))
                })
            })
            .collect();
        failures.extend(first_difference(
            &format!("{name}: cite_source"),
            run["strings"].as_array().unwrap(),
            &strings,
        ));
        for endnotes in run["endnotes"].as_array().unwrap() {
            let printnotes = endnotes["printnotes"].as_bool().unwrap();
            let links = endnotes["links"].as_bool().unwrap();
            failures.extend(first_difference(
                &format!("{name}: endnotes printnotes={printnotes} links={links}"),
                endnotes["calls"].as_array().unwrap(),
                &endnotes_calls(&bib, printnotes, links, &locale),
            ));
        }
        failures.extend(first_difference(
            &format!("{name}: empty bibliography"),
            run["empty"].as_array().unwrap(),
            &endnotes_calls(&Bibliography::default(), true, true, &locale),
        ));
    }
    check(failures);
}

#[test]
fn endnote_styles_match_gramps() {
    let record = fixture("endnotes.json");
    let mut sheet = StyleSheet::new();
    add_endnote_styles(&mut sheet);
    let mut saga = serde_json::Map::new();
    for name in sheet.get_paragraph_style_names() {
        let p = sheet.get_paragraph_style(&name).unwrap();
        let f = p.get_font();
        let color = |c: (u8, u8, u8)| json!([c.0, c.1, c.2]);
        saga.insert(
            name.clone(),
            json!({
                "font": [f.get_type_face(), f.get_size(), f.get_italic(), f.get_bold(), color(f.get_color()), f.get_underline()],
                "margins": [p.get_right_margin(), p.get_left_margin(), p.get_first_indent(), p.get_top_margin(), p.get_bottom_margin()],
                "align": p.get_alignment(),
                "level": p.get_header_level(),
                "borders": [p.get_top_border(), p.get_bottom_border(), p.get_right_border(), p.get_left_border()],
                "pad": p.get_padding(),
                "bgcolor": color(p.get_background_color()),
                "description": p.get_description(),
                "tabs": p.get_tabs(),
            }),
        );
    }
    assert_eq!(floats(&record["styles"]), floats(&Value::Object(saga)));
}

#[test]
fn legacy_formatter_matches_gramps() {
    setup();
    let record = fixture("endnotes.json");
    let db = example_db();
    let steps: Vec<&Value> = record["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s.get("reuse").is_none())
        .collect();
    let mut failures = Vec::new();
    for case in record["legacy"].as_array().unwrap() {
        let name = case["locale"].as_str().unwrap();
        let locale = report_locale(name);
        let mut sources: Vec<Source> = db.iter_sources().map(|s| s.unwrap()).collect();
        sources.sort_by(|a, b| a.gramps_id.cmp(&b.gramps_id));
        let saga: Vec<Value> = sources
            .iter()
            .map(|s| json!([s.gramps_id, legacy::format_source_text(Some(s), &locale)]))
            .collect();
        failures.extend(first_difference(
            &format!("{name}: sources"),
            case["sources"].as_array().unwrap(),
            &saga,
        ));
        let saga: Vec<Value> = record["synthetic_sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|fields| {
                let field = |i: usize| fields[i].as_str().unwrap().to_owned();
                let mut s = Source::new();
                s.author = field(0);
                s.title = field(1);
                s.pubinfo = field(2);
                s.abbrev = field(3);
                json!(legacy::format_source_text(Some(&s), &locale))
            })
            .collect();
        failures.extend(first_difference(
            &format!("{name}: synthetic sources"),
            case["synthetic_sources"].as_array().unwrap(),
            &saga,
        ));
        let none = json!([
            legacy::format_source_text(None, &locale),
            legacy::format_ref_text(None, "a", &locale)
        ]);
        if case["none"] != none {
            failures.push(format!(
                "{name}: none\n  gramps: {}\n  saga:   {none}",
                case["none"]
            ));
        }
        let mut citations: Vec<Citation> = db.iter_citations().map(|c| c.unwrap()).collect();
        citations.sort_by(|a, b| a.gramps_id.cmp(&b.gramps_id));
        let saga: Vec<Value> = citations
            .iter()
            .map(|c| json!([c.gramps_id, legacy::format_ref_text(Some(c), "a", &locale)]))
            .collect();
        failures.extend(first_difference(
            &format!("{name}: refs"),
            case["refs"].as_array().unwrap(),
            &saga,
        ));
        let saga: Vec<Value> = steps
            .iter()
            .map(|s| {
                json!(legacy::format_ref_text(
                    Some(&make_step_citation(s)),
                    "a",
                    &locale
                ))
            })
            .collect();
        failures.extend(first_difference(
            &format!("{name}: step refs"),
            case["step_refs"].as_array().unwrap(),
            &saga,
        ));
    }
    check(failures);
}

#[test]
fn cite_plugins_match_gramps() {
    setup();
    let record = fixture("endnotes.json");
    let saga: Vec<Value> = CITE_PLUGINS
        .iter()
        .map(|p| json!([p.id, p.name(), p.description(), p.version, p.fname]))
        .collect();
    assert_eq!(record["cite_plugins"]["registrations"], json!(saga));
    // `get_cite()` with the default preference gives the legacy formatter.
    assert_eq!(record["cite_plugins"]["get_cite"], "legacy");
    assert!(get_cite().is_some());
}
