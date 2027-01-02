//! How a date is read, shown and sorted: the examples of `docs/specs/examples/dates.toml`, which the user reads, and dates drawn at random. The specification is `docs/specs/dates.md`.
//!
//! The language and the draw are fixed: the answers are the same on every run.

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use saga_date::civil_year::year_label;
use saga_date::date::{Date, Span};
use saga_date::datedisplay::DateDisplay;
use saga_date::datehandler::{make_displayer, make_parser};
use saga_i18n::Catalogue;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/dates.toml");
/// How many words an age is written in: years, months, days.
const WHOLE_AGE: i64 = 3;
const LANG: &str = "fr_FR";
/// "Jour Mois Année", in the list of the preferences.
const DAY_MONTH_YEAR: usize = 2;
/// How many formats the preferences offer in French.
const FORMATS: usize = 9;

fn displayer(format: usize) -> Box<dyn DateDisplay> {
    let words = Catalogue::for_language("fr").expect("the French catalogue");
    make_displayer(LANG, format, words)
}

fn read(text: &str) -> Date {
    let words = Catalogue::for_language("fr").expect("the French catalogue");
    make_parser(LANG, words).parse(text)
}

fn text<'a>(table: &'a Table, key: &str) -> &'a str {
    table[key].as_str().expect("a text")
}

/// The examples of every table `kind`, each with the name of its rule.
fn examples(kind: &str) -> Vec<(String, Vec<Value>)> {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    for key in file.keys() {
        let known = ["rule", "text", "order", "same_place", "age"];
        assert!(known.contains(&key.as_str()), "unknown kind {key}");
    }
    let rules = file[kind].as_array().expect("a list of rules");
    rules
        .iter()
        .map(|rule| {
            let rule = rule.as_table().expect("a rule");
            assert_eq!(rule.len(), 2, "a name and examples: {rule}");
            let examples = rule["examples"].as_array().expect("examples");
            assert!(!examples.is_empty(), "{}", text(rule, "name"));
            (text(rule, "name").to_owned(), examples.clone())
        })
        .collect()
}

/// The lists of texts of every table `kind`.
fn texts(kind: &str) -> Vec<(String, Vec<String>)> {
    let list = |values: Vec<Value>| {
        let text = |v: &Value| v.as_str().expect("a text").to_owned();
        values.iter().map(text).collect()
    };
    examples(kind)
        .into_iter()
        .map(|(rule, values)| (rule, list(values)))
        .collect()
}

#[test]
fn each_date_is_read_and_shown_as_expected() {
    let shown = displayer(DAY_MONTH_YEAR);
    let mut wrong = Vec::new();
    for (rule, examples) in examples("rule") {
        for example in examples {
            let example = example.as_table().expect("an example");
            assert_eq!(example.len(), 3, "typed, shown and year: {example}");
            let date = read(text(example, "typed"));
            // Without a year, the text is one that Saga does not understand.
            let has_year = !text(example, "year").is_empty();
            assert_eq!(date.is_valid(), has_year, "{rule}: {example}");
            let found = (
                shown.display(&date),
                // The space that no line break splits, as the file cannot show it.
                year_label(&date).replace('\u{a0}', " "),
            );
            if (found.0.as_str(), found.1.as_str())
                != (text(example, "shown"), text(example, "year"))
            {
                wrong.push(format!("{rule}\n  {example}  found {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn what_is_not_a_date_stays_as_written_without_a_year() {
    for (rule, texts) in texts("text") {
        for written in texts {
            let date = read(&written);
            assert!(!date.is_valid(), "{rule}: {written} is read as {date:?}");
            assert_eq!(displayer(DAY_MONTH_YEAR).display(&date), written, "{rule}");
            assert_eq!(year_label(&date), "", "{rule}: {written}");
        }
    }
}

#[test]
fn dates_are_sorted_from_the_oldest() {
    for (rule, texts) in texts("order") {
        let places: Vec<i64> = texts.iter().map(|t| read(t).get_sort_value()).collect();
        for (i, pair) in places.windows(2).enumerate() {
            assert!(
                pair[0] < pair[1],
                "{rule}: {} then {}",
                texts[i],
                texts[i + 1]
            );
        }
    }
    let first = read(&texts("order")[0].1[0]).get_sort_value();
    for (rule, texts) in texts("same_place") {
        let place = read(&texts[0]).get_sort_value();
        for written in &texts {
            let date = read(written);
            assert_eq!(date.get_sort_value(), place, "{rule}: {written}");
            assert!(
                date.is_valid() || date.get_sort_value() < first,
                "{rule}: {written}"
            );
        }
    }
}

/// The time between two dates, as the reports write an age.
#[test]
fn an_age_goes_from_one_date_to_the_other() {
    let words = Catalogue::for_language("fr").expect("the French catalogue");
    for (rule, examples) in examples("age") {
        for example in &examples {
            let example = example.as_table().expect("an example");
            let [born, then] = ["born", "then"].map(|key| read(text(example, key)));
            let age = Span::new(&then, &born).format(WHOLE_AGE, true, &*words);
            assert_eq!(age, text(example, "age"), "{rule}: {example}");
        }
    }
}

/// A day, a month or a year alone, as someone may type it.
fn simple() -> impl Strategy<Value = String> {
    let months = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    let month = prop::sample::select(months.to_vec());
    let year = 100..2200i32;
    prop_oneof![
        (1..=28, month.clone(), year.clone()).prop_map(|(d, m, y)| format!("{d} {m} {y}")),
        (month, year.clone()).prop_map(|(m, y)| format!("{m} {y}")),
        year.prop_map(|y| y.to_string()),
    ]
}

/// A date with its uncertainty, or of the Republican calendar.
fn any_date() -> impl Strategy<Value = String> {
    let before = [
        "",
        "vers ",
        "avant ",
        "après ",
        "de ",
        "à ",
        "estimée ",
        "calculée ",
        "estimée vers ",
    ];
    let months = [
        "vendémiaire",
        "brumaire",
        "frimaire",
        "nivôse",
        "pluviôse",
        "ventôse",
        "germinal",
        "floréal",
        "prairial",
        "messidor",
        "thermidor",
        "fructidor",
    ];
    prop_oneof![
        (prop::sample::select(before.to_vec()), simple()).prop_map(|(b, d)| format!("{b}{d}")),
        (simple(), simple()).prop_map(|(a, b)| format!("entre {a} et {b}")),
        (simple(), simple()).prop_map(|(a, b)| format!("de {a} à {b}")),
        (1..=30, prop::sample::select(months.to_vec()), 1..=14)
            .prop_map(|(d, m, y)| format!("{d} {m} {y} (Républicain)")),
    ]
}

/// What Saga shows in a field can be saved again: in each format of the preferences, it reads its own dates back.
#[test]
fn a_date_shown_in_any_format_reads_back_the_same() {
    let config = Config {
        cases: 300,
        failure_persistence: None,
        ..Config::default()
    };
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let words = Catalogue::for_language("fr").expect("the French catalogue");
    let parser = make_parser(LANG, words);
    let displayers: Vec<_> = (0..FORMATS).map(displayer).collect();
    assert_eq!(displayers[0].formats().len(), FORMATS);
    TestRunner::new_with_rng(config, rng)
        .run(&any_date(), |written| {
            let date = parser.parse(&written);
            prop_assert!(date.is_valid(), "{written} is not read");
            for displayer in &displayers {
                let shown = displayer.display(&date);
                let again = parser.parse(&shown);
                prop_assert!(again.is_equal(&date), "{written}, shown as {shown}");
                prop_assert_eq!(again.get_quality(), date.get_quality(), "{}", shown);
                prop_assert_eq!(again.get_sort_value(), date.get_sort_value(), "{}", shown);
            }
            Ok(())
        })
        .unwrap();
}
