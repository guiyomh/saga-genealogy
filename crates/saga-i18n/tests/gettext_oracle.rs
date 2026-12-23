//! Compares `saga_i18n::Catalogue` with Gramps on the table that `port/tools/oracle/gettext_fixture.py` produced: each copied `.po` file compiled by GNU `msgfmt` and read by `GrampsTranslations` (gramps/gen/utils/grampstranslation.py), that is Python's `gettext` module. It covers the plural index of every language, `sgettext` of every copied entry and `ngettext` of every plural entry.

use std::sync::Arc;

use saga_i18n::{Catalogue, LANGUAGES, Translation};

const FIXTURE: &str = include_str!("data/gettext.tsv");

fn unescape(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    let mut chars = cell.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('4') => out.push('\x04'),
            other => panic!("bad escape {other:?} in {cell:?}"),
        }
    }
    out
}

#[test]
fn catalogues_match_python_gettext() {
    let mut checked = [0usize; 3];
    let mut failures = Vec::new();
    for line in FIXTURE.lines().skip(1) {
        let cells: Vec<&str> = line.split('\t').collect();
        let [lang, kind, context, msgid, msgid_plural, n, expected] = cells[..] else {
            panic!("bad row {line:?}");
        };
        let catalogue = Catalogue::for_language(lang).expect("embedded language");
        let (got, want) = match kind {
            "p" => {
                checked[0] += 1;
                let n: i64 = n.parse().expect("n");
                let want = (expected != "-").then(|| expected.parse::<usize>().expect("index"));
                (
                    format!("{:?}", catalogue.plural_index(n)),
                    format!("{want:?}"),
                )
            }
            "g" => {
                checked[1] += 1;
                (
                    catalogue.sgettext(&unescape(msgid), &unescape(context)),
                    unescape(expected),
                )
            }
            "n" => {
                checked[2] += 1;
                let n: i64 = n.parse().expect("n");
                (
                    catalogue.ngettext(&unescape(msgid), &unescape(msgid_plural), n),
                    unescape(expected),
                )
            }
            _ => panic!("bad kind in {line:?}"),
        };
        if got != want {
            failures.push(format!("{line}\n  got {got:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
    // Every language, every kind of row.
    assert!(checked.iter().all(|&c| c > 1000), "{checked:?}");
    for lang in LANGUAGES {
        assert!(FIXTURE.contains(&format!("\n{lang}\tp\t")), "{lang}");
    }
}

/// Catalogues chained with `add_fallback` (Python's `NullTranslations.add_fallback`): each message comes from the first that has it, with that catalogue's own plural rule.
#[test]
fn fallbacks_match_python_gettext() {
    const ROWS: &str = include_str!("data/gettext_fallback.tsv");
    let catalogue = |name: &str| {
        let text = match name {
            "one" => include_str!("data/fallback_one.po"),
            "two" => include_str!("data/fallback_two.po"),
            "three" => include_str!("data/fallback_three.po"),
            _ => panic!("unknown catalogue {name}"),
        };
        Catalogue::parse(name, text).expect("valid catalogue")
    };
    let mut failures = Vec::new();
    for line in ROWS.lines().skip(1) {
        let cells: Vec<&str> = line.split('\t').collect();
        let [chain, kind, context, msgid, msgid_plural, n, expected] = cells[..] else {
            panic!("bad row {line:?}");
        };
        let mut names = chain.split(',');
        let mut first = catalogue(names.next().expect("a catalogue"));
        for name in names {
            first.add_fallback(Arc::new(catalogue(name)));
        }
        let got = match kind {
            "g" => first.gettext(msgid, context),
            "n" => first.ngettext(msgid, msgid_plural, n.parse().expect("n")),
            _ => panic!("bad kind in {line:?}"),
        };
        if got != unescape(expected) {
            failures.push(format!("{line}\n  got {got:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
