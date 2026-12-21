//! Hand-picked texts parsed by the Gramps handlers of the languages written in other scripts (`gramps/gen/datehandler/_date_ar.py`, `_date_he.py`, `_date_ja.py`, `_date_zh_CN.py`, `_date_zh_TW.py`), as `port/tools/oracle/date_lang_cases.py` records them: non-ASCII digits, formats without spaces, modifiers after the date and the names some handlers add too late for their regular expressions. The random cases of `date_language_oracle.rs` cover the rest.

use std::sync::Arc;

use saga_date::datehandler::make_parser;
use saga_i18n::{Catalogue, Translation};

type Half = (i64, i64, i64, bool);

/// (catalogue, locale, text, calendar, modifier, quality, date value), recorded from Gramps.
type Case = (
    &'static str,
    &'static str,
    &'static str,
    i64,
    i64,
    i64,
    &'static [Half],
);

const CASES: &[Case] = &[
    ("ar", "ar", "١٢ شباط ١٧٨٩", 0, 0, 0, &[(12, 2, 1789, false)]),
    ("ar", "ar", "١٧٨٩-٠٢-١٢", 0, 0, 0, &[(12, 2, 1789, false)]),
    ("ar", "ar", "١٢/٢/١٧٨٩", 0, 0, 0, &[(12, 2, 1789, false)]),
    ("ar", "ar", "قبل ١٧٨٩", 0, 1, 0, &[(0, 0, 1789, false)]),
    ("ar", "ar", "۱۷۸۹", 0, 0, 0, &[(0, 0, 1789, false)]),
    (
        "ar",
        "ar",
        "بين ١٧٨٩ و ١٧٩٠",
        0,
        4,
        0,
        &[(0, 0, 1789, false), (0, 0, 1790, false)],
    ),
    (
        "ar",
        "ar",
        "من ١٧٨٩ إلى ١٧٩٠",
        0,
        5,
        0,
        &[(0, 0, 1789, false), (0, 0, 1790, false)],
    ),
    ("ar", "ar", "متوقع ١٧٨٩", 0, 0, 1, &[(0, 0, 1789, false)]),
    (
        "ar",
        "ar",
        "١٧٨٩ قبل الميلاد",
        0,
        0,
        0,
        &[(0, 0, -1789, false)],
    ),
    (
        "ar",
        "ar",
        "1 محرّم 1400 (إسلامي)",
        5,
        0,
        0,
        &[(1, 1, 1400, false)],
    ),
    ("he", "he", "ב־1789", 0, 0, 0, &[(0, 0, 1789, false)]),
    (
        "he",
        "he",
        "בין 1789 ל־1790",
        0,
        4,
        0,
        &[(0, 0, 1789, false), (0, 0, 1790, false)],
    ),
    (
        "he",
        "he",
        "מ־1789 עד 1790",
        0,
        5,
        0,
        &[(0, 0, 1789, false), (0, 0, 1790, false)],
    ),
    ("he", "he", "לפני 1789", 0, 1, 0, &[(0, 0, 1789, false)]),
    ("he", "he", "לפני1789", 0, 1, 0, &[(0, 0, 1789, false)]),
    (
        "he",
        "he",
        "5 בפברואר 1789",
        0,
        0,
        0,
        &[(5, 2, 1789, false)],
    ),
    ("he", "he", "מוערך 1789", 0, 0, 1, &[(0, 0, 1789, false)]),
    (
        "he",
        "he",
        "1789 לפני הספירה",
        0,
        0,
        0,
        &[(0, 0, -1789, false)],
    ),
    (
        "he",
        "he",
        "12 תשרי 5780 (עברי)",
        2,
        0,
        0,
        &[(12, 1, 5780, false)],
    ),
    (
        "ja",
        "ja",
        "１７８９年２月１２日",
        0,
        0,
        0,
        &[(12, 2, 1789, false)],
    ),
    (
        "ja",
        "ja",
        "1789年2月12日 以前",
        0,
        1,
        0,
        &[(12, 2, 1789, false)],
    ),
    (
        "ja",
        "ja",
        "1789年2月12日以前",
        0,
        6,
        0,
        &[(0, 0, 0, false)],
    ),
    (
        "ja",
        "ja",
        "1789年2月から1790年まで",
        0,
        5,
        0,
        &[(0, 2, 1789, false), (0, 0, 1790, false)],
    ),
    (
        "ja",
        "ja",
        "1789年から1790年までの間",
        0,
        5,
        0,
        &[(0, 0, 1789, false), (0, 0, 1790, false)],
    ),
    (
        "ja",
        "ja",
        "1789年2月12日 (ユリウス暦)",
        1,
        0,
        0,
        &[(12, 2, 1789, false)],
    ),
    ("ja", "ja", "1789 (j)", 0, 6, 0, &[(0, 0, 0, false)]),
    ("ja", "ja", "一月 1789", 0, 6, 0, &[(0, 0, 0, false)]),
    ("ja", "ja", "紀元前 1789", 0, 6, 0, &[(0, 0, 0, false)]),
    ("ja", "ja", "およそ1789年", 0, 0, 1, &[(0, 0, 1789, false)]),
    (
        "zh_CN",
        "zh_CN",
        "１７８９年２月１２日",
        0,
        0,
        0,
        &[(12, 2, 1789, false)],
    ),
    (
        "zh_CN",
        "zh_CN",
        "介于1789年与1790年之间",
        0,
        4,
        0,
        &[(0, 0, 1789, false), (0, 0, 1790, false)],
    ),
    (
        "zh_CN",
        "zh_CN",
        "自1789年至1790年",
        0,
        5,
        0,
        &[(0, 0, 1789, false), (0, 0, 1790, false)],
    ),
    (
        "zh_CN",
        "zh_CN",
        "十 1789",
        0,
        0,
        0,
        &[(0, 10, 1789, false)],
    ),
    ("zh_CN", "zh_CN", "假閏 1789", 0, 6, 0, &[(0, 0, 0, false)]),
    (
        "zh_CN",
        "zh_CN",
        "以前 1789年",
        0,
        1,
        0,
        &[(0, 0, 1789, false)],
    ),
    (
        "zh_CN",
        "zh_CN",
        "据估计 1789年",
        0,
        0,
        1,
        &[(0, 0, 1789, false)],
    ),
    (
        "zh_TW",
        "zh_TW",
        "從1789年到1790年",
        0,
        5,
        0,
        &[(0, 0, 1789, false), (0, 0, 1790, false)],
    ),
    (
        "zh_TW",
        "zh_TW",
        "介於1789年與1790年之間",
        0,
        4,
        0,
        &[(0, 0, 1789, false), (0, 0, 1790, false)],
    ),
    (
        "zh_TW",
        "zh_TW",
        "西元1789年2月5日",
        0,
        6,
        0,
        &[(0, 0, 0, false)],
    ),
    (
        "zh_TW",
        "zh_TW",
        "1789 (儒略曆)",
        1,
        0,
        0,
        &[(0, 0, 1789, false)],
    ),
];

#[test]
fn date_language_cases_match_gramps() {
    let mut mismatches = Vec::new();
    for (code, locale, text, calendar, modifier, quality, value) in CASES {
        let t: Arc<dyn Translation> = Catalogue::for_language(code).expect("catalogue");
        let date = make_parser(locale, t).parse(text);
        let v = date.dateval;
        let mut ours: Vec<Half> = vec![(v.start.day, v.start.month, v.start.year, v.start.slash)];
        if let Some(s) = v.stop {
            ours.push((s.day, s.month, s.year, s.slash));
        }
        let got = (
            date.calendar.code(),
            date.modifier.code(),
            date.quality.code(),
            ours,
        );
        let expected = (*calendar, *modifier, *quality, value.to_vec());
        if got != expected {
            mismatches.push(format!(
                "{locale} {text:?}: Gramps {expected:?}, Saga {got:?}"
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
