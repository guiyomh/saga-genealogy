//! Trees drawn at random, in the words of the examples (`invented`). The draw is fixed: the trees are the same on every run.

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use toml::{Table, Value};

/// A draw of this many cases, always the same.
pub(crate) fn runner(cases: u32) -> TestRunner {
    let config = Config {
        cases,
        failure_persistence: None,
        ..Config::default()
    };
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    TestRunner::new_with_rng(config, rng)
}

/// Nothing, one or several of these texts, in their order.
fn some(texts: &'static [&'static str]) -> impl Strategy<Value = Vec<&'static str>> {
    prop::sample::subsequence(texts, 0..=texts.len())
}

/// The facts of someone.
fn facts() -> impl Strategy<Value = Table> {
    let lists = [
        ("birth", &["12 March 1850, Laon", "about 1851"][..]),
        ("baptism", &["14 March 1850, Laon"]),
        ("occupation", &["1880, Laon", "from 1890 to 1895"]),
        ("death", &["after 1911", "3 May 1911, Soissons"]),
        ("burial", &[", Soissons"]),
        ("note", &["A note", "Another"]),
        ("source", &["Census", "Register"]),
        ("birth_source", &["Register"]),
        ("private", &["yes"]),
    ];
    let (keys, lists): (Vec<_>, Vec<_>) = lists.map(|(k, l)| (k, some(l))).into_iter().unzip();
    lists.prop_map(move |lists| {
        let mut about = Table::new();
        for (key, mut texts) in keys.iter().zip(lists) {
            // One birth and one death.
            if ["birth", "death"].contains(key) {
                texts.truncate(1);
            }
            let texts: Vec<Value> = texts.into_iter().map(Value::from).collect();
            if !texts.is_empty() {
                about.insert((*key).to_owned(), Value::Array(texts));
            }
        }
        if !about.contains_key("birth") {
            about.remove("birth_source");
        }
        about
    })
}

/// Two to seven people, men and women in turn, "Martin, A" to "Martin, G", and couples among them with their children, who may be anyone after them.
pub(crate) fn people() -> impl Strategy<Value = Vec<Table>> {
    let couple = (
        0usize..7,
        0usize..7,
        prop::sample::subsequence((0..7).collect::<Vec<usize>>(), 0..4),
        any::<bool>(),
    );
    (
        prop::collection::vec(facts(), 2..8),
        prop::collection::vec(couple, 0..4),
    )
        .prop_map(|(mut people, couples)| {
            let name = |n: usize| format!("Martin, {}", char::from(b'A' + n as u8));
            for (n, about) in people.iter_mut().enumerate() {
                about.insert("name".to_owned(), name(n).into());
                if n % 2 == 1 {
                    about.insert("sex".to_owned(), "woman".into());
                }
            }
            let count = people.len();
            for (father, mother, children, married) in couples {
                let (father, mother) = (father % count / 2 * 2, mother % count / 2 * 2 + 1);
                // One union for each man: the wedding of a list is that of all his unions.
                if mother >= count || people[father].contains_key("spouse") {
                    continue;
                }
                let eldest = father.max(mother);
                let children = children.into_iter().filter(|c| *c > eldest && *c < count);
                let children: Vec<Value> = children.map(|c| name(c).into()).collect();
                let about = &mut people[father];
                about.insert("spouse".to_owned(), name(mother).into());
                about.insert("children".to_owned(), Value::Array(children));
                if married {
                    about.insert("marriage".to_owned(), "1875, Laon".into());
                }
            }
            people
        })
}
