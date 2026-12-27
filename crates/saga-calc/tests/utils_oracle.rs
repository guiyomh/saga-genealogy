//! The utilities of gramps/gen/utils/ and gramps/gen/soundex.py against Gramps, on what `port/tools/oracle/utils_fixture.py` recorded on example.gramps.

mod common;

use saga_model::person::Gender;
use std::collections::BTreeMap;

use saga_calc::ReadDb;
use saga_calc::alive::{probably_alive, probably_alive_range};
use saga_calc::sagalocale::SagaLocale;
use saga_calc::symbols::Symbols;
use saga_calc::{keyword, soundex, string, utils_db};
use saga_date::date::Date;
use saga_db::generic::DbGeneric;
use saga_model::person::Person;
use serde_json::{Value, json};

/// `saga_cli.FIXED_TIME`: 2026-04-09, Gramps' `Today()` in the oracle.
const FIXED_TIME: f64 = 1775692800.0;

fn record() -> Value {
    common::fixture("utils_oracle.json")
}

/// Compare each case, and report the first differences.
fn check(section: &str, cases: Vec<(String, Value, Value)>) {
    let failures: Vec<String> = cases
        .into_iter()
        .filter(|(_, want, got)| want != got)
        .map(|(key, want, got)| format!("{key}\n  gramps: {want}\n  saga:   {got}"))
        .collect();
    assert!(
        failures.is_empty(),
        "{section}: {} differ:\n{}",
        failures.len(),
        failures
            .iter()
            .take(15)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

fn date_state(date: Option<&Date>) -> Value {
    date.map_or(Value::Null, |d| d.serialize(false))
}

#[test]
fn soundex_matches_gramps() {
    let record = record();
    let cases = record["soundex"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(word, code)| (word.clone(), code.clone(), json!(soundex::soundex(word))))
        .collect();
    check("soundex", cases);
}

#[test]
fn constants_match_gramps() {
    let record = record();
    let symbols = Symbols::new();
    let triples = |list: &[(String, String, String)]| {
        json!(
            list.iter()
                .map(|(a, b, c)| json!([a, b, c]))
                .collect::<Vec<_>>()
        )
    };
    let mut conf = string::conf_strings();
    conf.sort();
    let mut rel = string::family_rel_descriptions();
    rel.sort();
    check(
        "constants",
        vec![
            (
                "keywords".into(),
                record["keywords"].clone(),
                json!(keyword::get_keywords()),
            ),
            (
                "translations".into(),
                record["translations"].clone(),
                json!(keyword::get_translations()),
            ),
            (
                "gender".into(),
                // Gramps answers "Invalid" for -1 and 4; a `Gender` cannot hold them, so only the four are compared.
                json!(
                    record["gender"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|pair| Gender::try_from(pair[0].as_i64().unwrap()).is_ok())
                        .collect::<Vec<_>>()
                ),
                json!(
                    (0..4)
                        .map(|g| json!([g, string::format_gender(Gender::of_stored(g))]))
                        .collect::<Vec<_>>()
                ),
            ),
            (
                "conf_strings".into(),
                record["conf_strings"].clone(),
                json!(conf),
            ),
            (
                "family_rel_descriptions".into(),
                record["family_rel_descriptions"].clone(),
                json!(rel),
            ),
            (
                "symbols".into(),
                record["symbols"].clone(),
                triples(&symbols.all_symbols),
            ),
            (
                "death_symbols".into(),
                record["death_symbols"].clone(),
                triples(&symbols.death_symbols),
            ),
            (
                "how_many_symbols".into(),
                record["how_many_symbols"].clone(),
                json!(symbols.get_how_many_symbols()),
            ),
        ],
    );
}

#[test]
fn sort_key_order_matches_gramps_with_icu() {
    let record = record();
    let first = SagaLocale::from_vars(&BTreeMap::new());
    let mut cases = Vec::new();
    for (lang, want) in record["sorting"].as_object().unwrap() {
        let loc = SagaLocale::new(Some(lang), None, &first);
        let mut words: Vec<String> = want["order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap().to_owned())
            .collect();
        words.sort();
        words.sort_by_cached_key(|w| loc.sort_key(w));
        cases.push((
            format!("{lang} collation"),
            want["collation"].clone(),
            json!(loc.get_collation()),
        ));
        // The first difference only: one misplaced word shifts the rest.
        let got_order: Vec<&String> = words.iter().collect();
        let want_order: Vec<&str> = want["order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap())
            .collect();
        if let Some(ix) = (0..want_order.len()).find(|&i| got_order[i] != want_order[i]) {
            let lo = ix.saturating_sub(2);
            cases.push((
                format!("{lang} order at {ix}"),
                json!(want_order[lo..(ix + 3).min(want_order.len())]),
                json!(got_order[lo..(ix + 3).min(got_order.len())]),
            ));
        }
        for triple in want["strcoll"].as_array().unwrap() {
            let (a, b) = (triple[0].as_str().unwrap(), triple[1].as_str().unwrap());
            cases.push((
                format!("{lang} strcoll {a:?} {b:?}"),
                triple[2].clone(),
                json!(loc.strcoll(a, b)),
            ));
        }
    }
    check("sorting", cases);
}

fn fallback(found: Option<utils_db::FallbackEvent>) -> Value {
    found.map_or(Value::Null, |f| json!([f.event.handle, f.format]))
}

fn person(db: &DbGeneric, handle: &str) -> Person {
    db.get_person_from_handle(handle).expect("person")
}

#[test]
fn db_utils_match_gramps() {
    let db = common::example_db();
    let record = record();
    let mut cases = Vec::new();
    for (handle, want) in record["people"].as_object().unwrap() {
        let p = person(&db, handle);
        let fmt = Some("<i>%s</i>");
        let got = json!({
            "birth": fallback(utils_db::get_birth_or_fallback(&db, &p, fmt).unwrap()),
            "death": fallback(utils_db::get_death_or_fallback(&db, &p, fmt).unwrap()),
            "age": utils_db::get_age(&db, &p, true).unwrap(),
            "age_no_fallback": utils_db::get_age(&db, &p, false).unwrap(),
            "timeperiod": utils_db::get_timeperiod(&db, &p).unwrap(),
            "children": utils_db::find_children(&db, &p).unwrap(),
            "parents": utils_db::find_parents(&db, &p).unwrap(),
            "witnessed": utils_db::find_witnessed_people(&db, &p).unwrap(),
        });
        for key in [
            "birth",
            "death",
            "age",
            "age_no_fallback",
            "timeperiod",
            "children",
            "parents",
            "witnessed",
        ] {
            cases.push((
                format!("{handle} {key}"),
                want[key].clone(),
                got[key].clone(),
            ));
        }
    }
    for (handle, want) in record["families"].as_object().unwrap() {
        let family = db.get_family_from_handle(handle).unwrap();
        let primary: Vec<Value> = utils_db::get_primary_event_ref_list(&db, &family)
            .unwrap()
            .iter()
            .map(|r| json!(r.r#ref))
            .collect();
        let got = json!({
            "marriage": fallback(utils_db::get_marriage_or_fallback(&db, &family, Some("<i>%s</i>")).unwrap()),
            "divorce": fallback(utils_db::get_divorce_or_fallback(&db, &family, None).unwrap()),
            "primary_refs": primary,
        });
        cases.push((format!("family {handle}"), want.clone(), got));
    }
    let referents = &record["referents"];
    for (handle, want) in referents["Source"].as_object().unwrap() {
        let (lists, per_citation) = utils_db::get_source_and_citation_referents(handle, &db);
        let per: Vec<Value> = per_citation
            .iter()
            .map(|(c, refs)| json!([c, refs]))
            .collect();
        cases.push((
            format!("source {handle}"),
            want.clone(),
            json!([lists, per]),
        ));
    }
    type Getter = fn(&str, &dyn ReadDb) -> Vec<Vec<String>>;
    let getters: [(&str, Getter); 3] = [
        ("Citation", utils_db::get_citation_referents),
        ("Media", utils_db::get_media_referents),
        ("Note", utils_db::get_note_referents),
    ];
    for (table, getter) in getters {
        for (handle, want) in referents[table].as_object().unwrap() {
            cases.push((
                format!("{table} {handle}"),
                want.clone(),
                json!(getter(handle, &db)),
            ));
        }
    }
    for (handle, want) in referents["EventPerson"].as_object().unwrap() {
        cases.push((
            format!("event person {handle}"),
            want.clone(),
            json!(utils_db::get_event_person_referents(handle, &db)),
        ));
    }
    for (handle, want) in referents["EventFamily"].as_object().unwrap() {
        cases.push((
            format!("event family {handle}"),
            want.clone(),
            json!(utils_db::get_event_family_referents(handle, &db)),
        ));
    }
    for (handle, want) in record["ancestors"].as_object().unwrap() {
        let mut seen = Vec::new();
        let mut start = vec![handle.clone()];
        utils_db::for_each_ancestor(&db, &mut start, |h| {
            seen.push(h.clone());
            false
        })
        .unwrap();
        cases.push((format!("ancestors {handle}"), want.clone(), json!(seen)));
    }
    check("db utils", cases);
}

#[test]
fn probably_alive_matches_gramps() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let db = common::example_db();
    let record = record();
    let mut cases = Vec::new();
    let dates = [
        (1800, 1, 1),
        (1850, 6, 15),
        (1900, 1, 1),
        (1950, 1, 1),
        (2000, 12, 31),
    ];
    for (handle, want) in record["people"].as_object().unwrap() {
        let p = person(&db, handle);
        let rng = probably_alive_range(&p, &db, None, None, None).unwrap();
        let got_range = json!([
            date_state(rng.birth.as_ref()),
            date_state(rng.death.as_ref()),
            rng.explain,
            rng.relative.and_then(|r| r.handle),
        ]);
        cases.push((
            format!("{handle} range"),
            want["alive_range"].clone(),
            got_range,
        ));
        let alive: Vec<Value> = dates
            .iter()
            .map(|&(y, m, d)| {
                let res =
                    probably_alive(&p, &db, Some(&Date::from_ymd(y, m, d)), 0, None, None, None)
                        .unwrap();
                json!([res.alive, date_state(res.range.death.as_ref())])
            })
            .collect();
        cases.push((
            format!("{handle} alive"),
            want["alive"].clone(),
            json!(alive),
        ));
        let limit = probably_alive(
            &p,
            &db,
            Some(&Date::from_ymd(1900, 1, 1)),
            10,
            None,
            None,
            None,
        )
        .unwrap();
        cases.push((
            format!("{handle} limit"),
            want["alive_limit"].clone(),
            json!(limit.alive),
        ));
        let today = probably_alive(&p, &db, None, 0, None, None, None).unwrap();
        cases.push((
            format!("{handle} today"),
            want["alive_today"].clone(),
            json!(today.alive),
        ));
    }
    saga_db::clock::set_fixed(None);
    check("probably_alive", cases);
}
