//! Who is presumed living: the examples of `docs/specs/examples/living-person.toml`, which the user reads, and birth dates drawn at random. The specification is `docs/specs/confidentialite.md`.
//!
//! The day, the language and the draw are fixed: the answers are the same on every run.

use std::sync::Arc;

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use saga_calc::alive::{Alive, probably_alive, probably_alive_range};
use saga_date::date::Date;
use saga_date::datehandler;
use saga_db::{DbGeneric, DbObject, DbTxn};
use saga_i18n::English;
use saga_model::childref::ChildRef;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/living-person.toml");

/// The keys of an example that are events of the person themselves.
const OWN: [(&str, i32); 5] = [
    ("birth", EventType::BIRTH),
    ("baptism", EventType::BAPTISM),
    ("occupation", EventType::OCCUPATION),
    ("death", EventType::DEATH),
    ("burial", EventType::BURIAL),
];

/// The keys that are a relative: the date of their birth, or a table of their own events; a list for several children or brothers.
const RELATIVES: [&str; 7] = [
    "child",
    "brother",
    "spouse",
    "father",
    "mother",
    "grandfather",
    "great_grandfather",
];

/// The date an example writes: in English, or none for "undated". "12 March, no year" is a day whose year is not known, which another program may write as such.
fn written(text: &str) -> Date {
    if text == "undated" {
        return Date::new();
    }
    if let Some(day) = text.strip_suffix(", no year") {
        let mut date = written(&format!("{day} 2000"));
        if date.is_compound() {
            let (_, month, day) = date.get_stop_ymd();
            date.set2_yr_mon_day(0, month, day).unwrap();
        } else {
            date.set_year(0);
        }
        return date;
    }
    let date = datehandler::make_parser("en_GB", Arc::new(English)).parse(text);
    // A date misread would leave the person without a clue, so presumed living, and the example could pass for a wrong reason.
    let has_year = text.chars().any(|c| c.is_ascii_digit());
    assert_eq!(date.is_valid(), has_year, "{text}: {date:?}");
    date
}

struct Builder {
    db: DbGeneric,
    txn: DbTxn,
    count: usize,
}

impl Builder {
    fn new() -> Self {
        let mut db = DbGeneric::new();
        let txn = db.transaction_begin("", true);
        Builder { db, txn, count: 0 }
    }

    fn add<T: DbObject>(&mut self, mut object: T) {
        self.db.commit(&mut object, &mut self.txn, Some(1.0));
    }

    fn id(&mut self) -> String {
        self.count += 1;
        format!("H{}", self.count)
    }

    fn event(&mut self, r#type: i32, date: Date) -> EventRef {
        let id = self.id();
        self.add(Event {
            handle: Some(id.clone()),
            saga_id: Some(id.clone()),
            r#type: EventType::from_value(r#type),
            date,
            ..Event::new()
        });
        EventRef {
            r#ref: Some(id),
            ..EventRef::default()
        }
    }

    fn person(&mut self, events: Vec<(i32, Date)>) -> Person {
        let id = self.id();
        let mut person = Person {
            handle: Some(id.clone()),
            saga_id: Some(id),
            ..Person::new()
        };
        for (index, (r#type, date)) in (0..).zip(events) {
            let reference = self.event(r#type, date);
            person.event_ref_list.push(reference);
            match r#type {
                EventType::BIRTH => person.birth_ref_index = index,
                EventType::DEATH => person.death_ref_index = index,
                _ => {}
            }
        }
        person
    }

    /// A family, written on its members, which are to be added afterwards.
    fn family(
        &mut self,
        father: &mut Person,
        mother: Option<&mut Person>,
        children: &mut [&mut Person],
        events: Vec<EventRef>,
    ) {
        let id = self.id();
        father.family_list.push(id.clone());
        let mother_handle = mother.and_then(|mother| {
            mother.family_list.push(id.clone());
            mother.handle.clone()
        });
        let child_ref_list = children
            .iter_mut()
            .map(|child| {
                child.parent_family_list.push(id.clone());
                ChildRef {
                    r#ref: child.handle.clone(),
                    ..ChildRef::default()
                }
            })
            .collect();
        self.add(Family {
            handle: Some(id.clone()),
            saga_id: Some(id),
            father_handle: father.handle.clone(),
            mother_handle,
            child_ref_list,
            event_ref_list: events,
            ..Family::new()
        });
    }

    fn done(self) -> DbGeneric {
        let Builder {
            mut db, mut txn, ..
        } = self;
        db.transaction_commit(&mut txn).unwrap();
        db
    }
}

/// The events a table gives a person.
fn own_events(table: &Table) -> Vec<(i32, Date)> {
    OWN.iter()
        .filter_map(|(key, r#type)| Some((*r#type, written(table.get(*key)?.as_str()?))))
        .collect()
}

/// The relatives an example gives under a key.
fn relatives(b: &mut Builder, example: &Table, key: &str) -> Vec<Person> {
    let mut person = |value: &Value| match value {
        Value::String(birth) => b.person(vec![(EventType::BIRTH, written(birth))]),
        Value::Table(table) => {
            let events = own_events(table);
            assert_eq!(events.len(), table.len(), "unknown key: {table}");
            b.person(events)
        }
        other => panic!("{key} is neither a date nor a table: {other}"),
    };
    match example.get(key) {
        None => Vec::new(),
        Some(Value::Array(several)) => several.iter().map(person).collect(),
        Some(one) => vec![person(one)],
    }
}

/// The one relative an example may give under a key.
fn relative(b: &mut Builder, example: &Table, key: &str) -> Option<Person> {
    let mut found = relatives(b, example, key);
    assert!(found.len() <= 1, "more than one {key}: {example}");
    found.pop()
}

/// Whether Saga takes for living, on `day`, the person that `example` describes, and the birth and the death it reckons.
fn judged(example: &Table, day: &Date) -> Alive {
    let mut b = Builder::new();
    let mut person = b.person(own_events(example));
    let mut others = Vec::new();

    for mut child in relatives(&mut b, example, "child") {
        b.family(&mut person, None, &mut [&mut child], Vec::new());
        others.push(child);
    }
    let mut spouse = relative(&mut b, example, "spouse");
    let marriage = example.get("marriage").and_then(Value::as_str);
    let marriage = marriage.map(|date| b.event(EventType::MARRIAGE, written(date)));
    if spouse.is_some() || marriage.is_some() {
        let events = marriage.into_iter().collect();
        b.family(&mut person, spouse.as_mut(), &mut [], events);
        others.extend(spouse);
    }
    // One family of parents, or one line of undated ancestors up to a dated one.
    let lines = ["grandfather", "great_grandfather"];
    let given = lines.iter().filter(|key| example.contains_key(**key));
    let close = ["brother", "father", "mother"];
    let given = given.count() + usize::from(close.iter().any(|key| example.contains_key(*key)));
    assert!(given <= 1, "more than one family of parents: {example}");
    let mut brothers = relatives(&mut b, example, "brother");
    let father = relative(&mut b, example, "father");
    let mut mother = relative(&mut b, example, "mother");
    if !brothers.is_empty() || father.is_some() || mother.is_some() {
        let mut father = father.unwrap_or_else(|| b.person(Vec::new()));
        let mut children = vec![&mut person];
        children.extend(&mut brothers);
        b.family(&mut father, mother.as_mut(), &mut children, vec![]);
        others.push(father);
        others.extend(mother);
        others.append(&mut brothers);
    }
    for (key, between) in [("grandfather", 1), ("great_grandfather", 2)] {
        let Some(eldest) = relative(&mut b, example, key) else {
            continue;
        };
        let mut line = vec![eldest];
        line.extend((0..between).map(|_| b.person(Vec::new())));
        for i in 1..line.len() {
            let (fathers, children) = line.split_at_mut(i);
            b.family(&mut fathers[i - 1], None, &mut [&mut children[0]], vec![]);
        }
        let father = line.last_mut().unwrap();
        b.family(father, None, &mut [&mut person], vec![]);
        others.append(&mut line);
    }

    let handle = person.handle.clone().unwrap();
    b.add(person);
    for other in others {
        b.add(other);
    }
    let db = b.done();
    let person = db.get_person_from_handle(&handle).unwrap();
    probably_alive(&person, &db, Some(day), 0, None, None, None).unwrap()
}

/// A misspelt key would be ignored, and its example would check something else.
fn check_keys(rule: &str, example: &Table, expected: &[&str]) {
    for key in example.keys() {
        assert!(
            key == "marriage"
                || expected.contains(&key.as_str())
                || RELATIVES.contains(&key.as_str())
                || OWN.iter().any(|(own, _)| own == key),
            "{rule}: unknown key {key}"
        );
    }
}

/// The day on which the examples are judged. The estimate of an undated death reads the clock, whatever day is asked about: it is set too.
fn day_of(file: &Table) -> Date {
    let day = file["today"].as_str().unwrap();
    let ymd: Vec<i64> = day.split('-').map(|n| n.parse().unwrap()).collect();
    let day = Date::from_ymd(ymd[0], ymd[1], ymd[2]);
    saga_db::clock::set_fixed(Some(day_seconds(&day)));
    assert!(saga_calc::alive::today().is_equal(&day));
    day
}

/// The start of `day`, as the clock counts it; 2440588 is the serial day number of 1970-01-01.
fn day_seconds(day: &Date) -> f64 {
    ((day.get_sort_value() - 2_440_588) * 86_400) as f64
}

#[test]
fn the_examples_of_the_specification() {
    let file: Table = EXAMPLES.parse().unwrap();
    let day = day_of(&file);
    let mut wrong = Vec::new();
    let mut read = 0;
    for rule in file["rule"].as_array().unwrap() {
        let name = rule["name"].as_str().unwrap();
        for example in rule["examples"].as_array().unwrap() {
            let example = example.as_table().unwrap();
            check_keys(name, example, &["expected"]);
            let expected = match example["expected"].as_str().unwrap() {
                "living" => true,
                "deceased" => false,
                other => panic!("{name}: neither \"living\" nor \"deceased\": {other}"),
            };
            if judged(example, &day).alive != expected {
                wrong.push(format!("{name}: {example}"));
            }
            read += 1;
        }
    }
    assert!(read > 0, "no example read");
    assert!(wrong.is_empty(), "not as expected:\n{}", wrong.join("\n"));
}

/// The birth and the death Saga reckons, and the reason it gives.
#[test]
fn the_estimates_of_the_specification() {
    let file: Table = EXAMPLES.parse().unwrap();
    let day = day_of(&file);
    let english = datehandler::make_displayer("en_GB", 4, Arc::new(English));
    let shown = |date: &Option<Date>| match date {
        Some(date) => english.display(date),
        None => "unknown".to_owned(),
    };
    let mut wrong = Vec::new();
    for rule in file["estimate"].as_array().unwrap() {
        let name = rule["name"].as_str().unwrap();
        for example in rule["examples"].as_array().unwrap() {
            let example = example.as_table().unwrap();
            check_keys(name, example, &["born", "died", "because"]);
            let range = judged(example, &day).range;
            let found = [
                ("born", shown(&range.birth)),
                ("died", shown(&range.death)),
                ("because", range.explain),
            ];
            for (key, found) in found {
                if example[key].as_str() != Some(&found) {
                    wrong.push(format!("{name}: {example}\n  {key}: {found}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "not as expected:\n{}", wrong.join("\n"));
}

/// A runner that draws the same cases on every run, and writes no file when it fails: a case it finds becomes an example.
fn runner() -> TestRunner {
    TestRunner::new_with_rng(
        Config {
            cases: 200,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::deterministic_rng(RngAlgorithm::ChaCha),
    )
}

/// A person born and perhaps dead on given days.
fn alive_on(birth: &Date, death: Option<Date>, day: &Date) -> bool {
    let mut b = Builder::new();
    let mut events = vec![(EventType::BIRTH, birth.clone())];
    events.extend(death.map(|date| (EventType::DEATH, date)));
    let person = b.person(events);
    b.add(person.clone());
    probably_alive(&person, &b.done(), Some(day), 0, None, None, None)
        .unwrap()
        .alive
}

#[test]
fn any_known_birth_gives_110_years_unless_a_death_is_recorded() {
    let day_of_birth = (1600i64..2010, 1i64..=12, 1i64..=28);
    runner()
        .run(&(day_of_birth, 0i64..110), |((year, month, day), age)| {
            let birth = Date::from_ymd(year, month, day);
            let birthday = Date::from_ymd(year + 110, month, day);
            let eve = birthday.copy_offset_ymd(0, 0, -1);
            prop_assert!(alive_on(&birth, None, &birth), "at birth");
            prop_assert!(alive_on(&birth, None, &eve), "the day before 110 years");
            prop_assert!(!alive_on(&birth, None, &birthday), "at 110 years");

            let death = Date::from_ymd(year + age, month, day);
            let after = Date::from_ymd(year + age + 1, month, day);
            prop_assert!(!alive_on(&birth, Some(death), &after), "after the death");
            Ok(())
        })
        .unwrap();
}

#[test]
fn a_death_without_a_date_is_a_death_when_the_birth_is_known() {
    // 2026-12-31: an estimated death is set before today, which the clock gives.
    saga_db::clock::set_fixed(Some(1_798_675_200.0));
    let today = saga_calc::alive::today();
    runner()
        .run(&(1600i64..2026, 1i64..=12, 1i64..=28), |(y, m, d)| {
            let birth = Date::from_ymd(y, m, d);
            prop_assert!(!alive_on(&birth, Some(Date::new()), &today));
            Ok(())
        })
        .unwrap();
}

/// A person without a date, the parent of the next one, and so on up to the last one, whom these events date.
fn line(b: &mut Builder, length: usize, events: Vec<(i32, Date)>) -> Vec<Person> {
    let mut line: Vec<Person> = (1..length).map(|_| b.person(Vec::new())).collect();
    line.push(b.person(events));
    for i in 1..line.len() {
        let (parents, children) = line.split_at_mut(i);
        b.family(&mut parents[i - 1], None, &mut [&mut children[0]], vec![]);
    }
    line
}

/// The birth Saga reckons for a person, and the relative it names.
fn reckoned(b: Builder, people: Vec<Person>, of: usize) -> (Option<i64>, Option<String>) {
    let person = people[of].clone();
    let mut b = b;
    for other in people {
        b.add(other);
    }
    let range = probably_alive_range(&person, &b.done(), None, None, None).unwrap();
    let birth = range.birth.map(|date| date.get_year());
    (birth, range.relative.and_then(|person| person.handle))
}

#[test]
fn the_branch_with_the_earliest_birth_is_named() {
    let mut b = Builder::new();
    let birth = |year| vec![(EventType::BIRTH, Date::from_year(year))];
    let mut people = vec![b.person(Vec::new())];
    for year in [1890, 1870] {
        let mut branch = line(&mut b, 2, birth(year));
        b.family(&mut people[0], None, &mut [&mut branch[0]], vec![]);
        people.append(&mut branch);
    }
    let second = people[3].handle.clone();
    // Between the two grandchildren, 40 years before.
    assert_eq!(reckoned(b, people, 0), (Some(1840), second));
}

#[test]
fn the_side_of_the_mother_is_preferred_when_both_are_as_close() {
    let mut b = Builder::new();
    let birth = |year| vec![(EventType::BIRTH, Date::from_year(year))];
    let mut person = b.person(Vec::new());
    let (mut father, mut mother) = (b.person(Vec::new()), b.person(Vec::new()));
    let (mut his, mut hers) = (b.person(birth(1800)), b.person(birth(1830)));
    b.family(&mut his, None, &mut [&mut father], vec![]);
    b.family(&mut hers, None, &mut [&mut mother], vec![]);
    b.family(&mut father, Some(&mut mother), &mut [&mut person], vec![]);
    let named = hers.handle.clone();
    let people = vec![person, father, mother, his, hers];
    assert_eq!(reckoned(b, people, 0), (Some(1870), named));
}

#[test]
fn a_loop_among_the_ancestors_gives_no_clue() {
    let mut b = Builder::new();
    let mut people = line(&mut b, 3, Vec::new());
    let (first, last) = people.split_at_mut(2);
    b.family(&mut last[0], None, &mut [&mut first[0]], vec![]);
    assert_eq!(reckoned(b, people, 0), (None, None));
}

/// On the stack a thread has by default, 2 MiB.
#[test]
fn a_very_long_line_without_a_date_is_followed_to_its_end() {
    std::thread::spawn(|| {
        for of in [0, 899] {
            let mut b = Builder::new();
            let mut people = line(&mut b, 900, Vec::new());
            let dated = b.event(EventType::BIRTH, Date::from_year(1800));
            let other = &mut people[899 - of];
            other.event_ref_list.push(dated);
            other.birth_ref_index = 0;
            let (birth, _) = reckoned(b, people, of);
            // 20 years for each of the 899 generations.
            let years = 899 * 20;
            let expected = if of == 0 { 1800 - years } else { 1800 + years };
            assert_eq!(birth, Some(expected));
        }
    })
    .join()
    .unwrap();
}

#[test]
fn the_deaths_of_the_grandparents_frame_the_birth() {
    let mut b = Builder::new();
    let death = |year| vec![(EventType::DEATH, Date::from_year(year))];
    let (mut person, mut father) = (b.person(Vec::new()), b.person(Vec::new()));
    let (mut his, mut hers) = (b.person(death(1900)), b.person(death(1880)));
    b.family(&mut his, Some(&mut hers), &mut [&mut father], vec![]);
    b.family(&mut father, None, &mut [&mut person], vec![]);
    let named = his.handle.clone();
    // 40 years after the birth of the last to die, 110 years old at most, and 40 years after the first death at the latest.
    let people = vec![person, father, his, hers];
    assert_eq!(reckoned(b, people, 0), (Some(1830), named));
}
