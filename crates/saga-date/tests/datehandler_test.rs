//! Port of gramps/gen/datehandler/test: `datestrings_test.py`, `dateparser_test.py`, `datedisplay_test.py` and `datehandler_test.py`.
//!
//! `DateHandlerTest` runs for the ported languages. Gramps' `DateParserTest` reads the Russian month and calendar names from the English parser, because the class dictionaries are shared by every parser of the process; Saga keeps the tables per parser, so the Russian assertions read the Russian parser's tables (see `port/notes.md`, M2).

use std::sync::Arc;

use saga_date::date::{Calendar, Date, DateVal, Modifier, NewYear, Quality, SetArgs};
use saga_date::datehandler::{make_displayer, make_parser};
use saga_date::datestrings::DateStrings;
use saga_i18n::{Catalogue, English, Translation};

fn ru() -> Arc<dyn Translation> {
    Catalogue::for_language("ru").expect("ru catalogue")
}

mod date_strings_test {
    use super::*;

    fn ds_en() -> DateStrings {
        DateStrings::new(&English)
    }

    #[test]
    fn test_twelfth_month_is_december() {
        let ds = ds_en();
        assert_eq!(ds.long_months[12].as_str(), "December");
        assert_eq!(ds.short_months[12].as_str(), "Dec");
    }

    /// May is 3-letter in Russian, and so its abbreviated form has inflections.
    #[test]
    fn test_russian_has_different_inflections_for_short_may() {
        let ds_ru = DateStrings::new(ru().as_ref());
        let v5 = ds_ru.short_months[5].variants();
        assert!(v5.len() > 1, "{v5:?}");
    }

    #[test]
    fn test_en_adar_i_in_adar_ii() {
        let ds = ds_en();
        assert!(ds.hebrew[7].as_str().contains(ds.hebrew[6].as_str()));
    }

    #[test]
    fn test_en_last_french_is_extra() {
        assert_eq!(
            ds_en().french.last().map(|l| l.as_str().to_owned()),
            Some("Extra".to_owned())
        );
    }

    #[test]
    fn test_en_persian_khordad_mordad() {
        let ds = ds_en();
        assert_eq!(ds.persian[3].as_str().to_lowercase(), "khordad");
        assert_eq!(ds.persian[5].as_str().to_lowercase(), "mordad");
    }

    #[test]
    fn test_en_islamic_ramadan9() {
        assert_eq!(ds_en().islamic[9].as_str(), "Ramadan");
    }

    #[test]
    fn test_first_string_empty() {
        let ds = ds_en();
        assert_eq!(ds.long_months[0].as_str(), "");
        assert_eq!(ds.short_months[0].as_str(), "");
        assert_eq!(ds.alt_long_months[0], "");
        assert_eq!(ds.long_days[0].as_str(), "");
    }

    #[test]
    fn test_calendar_index() {
        let ds = ds_en();
        assert_eq!(ds.calendar[Calendar::Gregorian as usize], "Gregorian");
        assert_eq!(ds.calendar[Calendar::Julian as usize], "Julian");
        assert_eq!(ds.calendar[Calendar::Hebrew as usize], "Hebrew");
        assert_eq!(ds.calendar[Calendar::French as usize], "French Republican");
        assert_eq!(ds.calendar[Calendar::Persian as usize], "Persian");
        assert_eq!(ds.calendar[Calendar::Islamic as usize], "Islamic");
        assert_eq!(ds.calendar[Calendar::Swedish as usize], "Swedish");
    }

    #[test]
    fn test_day_names_len_is8() {
        assert_eq!(ds_en().long_days.len(), 8);
    }
}

mod date_parser_test {
    use super::*;

    fn parser() -> saga_date::dateparser::DateParser {
        make_parser("C", Arc::new(English))
    }

    /// `self.parser_RU`; the Russian assertions read its tables, not the English parser's (see the module comment).
    fn parser_ru() -> saga_date::dateparser::DateParser {
        make_parser("ru", ru())
    }

    /// Gramps checks that the English parser has built the Russian prefix tables (`_langs`); Saga builds them in the Russian parser.
    #[test]
    fn test_prefix_table_for_ru_built() {
        assert!(parser_ru().month_to_int.contains("сент"));
    }

    #[test]
    fn test_month_to_int_septem_ru_is_9() {
        assert_eq!(parser_ru().month_to_int.get("сентяб"), Some(9));
    }

    #[test]
    fn test_month_to_int_jan_is_1() {
        assert_eq!(parser().month_to_int.get("jan"), Some(1));
    }

    #[test]
    fn test_hebrew_to_int_av_is_12() {
        assert_eq!(parser().hebrew_to_int.get("av"), Some(12));
        assert_eq!(parser_ru().hebrew_to_int.get("ав"), Some(12));
    }

    #[test]
    fn test_french_to_int_thermidor_is_11() {
        assert_eq!(parser().french_to_int.get("thermidor"), Some(11));
        assert_eq!(parser_ru().french_to_int.get("термидор"), Some(11));
    }

    #[test]
    fn test_islamic_to_int_ramadan_is_9() {
        assert_eq!(parser().islamic_to_int.get("ramadan"), Some(9));
        assert_eq!(parser_ru().islamic_to_int.get("рамадан"), Some(9));
    }

    #[test]
    fn test_persian_to_int_tir_is_4() {
        assert_eq!(parser().persian_to_int.get("tir"), Some(4));
        assert_eq!(parser_ru().persian_to_int.get("тир"), Some(4));
    }

    #[test]
    fn test_calendar_to_int_gregorian() {
        let p = parser();
        assert_eq!(
            p.calendar_to_int.get("gregorian"),
            Some(Calendar::Gregorian.code())
        );
        assert_eq!(p.calendar_to_int.get("g"), Some(Calendar::Gregorian.code()));
        let p_ru = parser_ru();
        assert_eq!(
            p_ru.calendar_to_int.get("григорианский"),
            Some(Calendar::Gregorian.code())
        );
        assert_eq!(
            p_ru.calendar_to_int.get("г"),
            Some(Calendar::Gregorian.code())
        );
    }

    #[test]
    fn test_calendar_to_int_julian() {
        let p = parser();
        assert_eq!(
            p.calendar_to_int.get("julian"),
            Some(Calendar::Julian.code())
        );
        assert_eq!(p.calendar_to_int.get("j"), Some(Calendar::Julian.code()));
        let p_ru = parser_ru();
        assert_eq!(
            p_ru.calendar_to_int.get("юлианский"),
            Some(Calendar::Julian.code())
        );
        assert_eq!(p_ru.calendar_to_int.get("ю"), Some(Calendar::Julian.code()));
    }

    fn quarter(text: &str, start: (i64, i64, i64), stop: (i64, i64, i64)) {
        let p = parser();
        let date = p.parse(&text.to_lowercase());
        assert!(date.is_equal(&p.parse(&text.to_uppercase())));
        assert_eq!(date.get_ymd(), start);
        assert_eq!(date.get_stop_ymd(), stop);
        assert_eq!(date.get_modifier(), Modifier::Range);
    }

    #[test]
    fn test_quarter_1() {
        quarter("q1 1900", (1900, 1, 1), (1900, 3, 31));
    }

    #[test]
    fn test_quarter_2() {
        quarter("q2 1900", (1900, 4, 1), (1900, 6, 30));
    }

    #[test]
    fn test_quarter_3() {
        quarter("q3 1900", (1900, 7, 1), (1900, 9, 30));
    }

    #[test]
    fn test_quarter_4() {
        quarter("q4 1900", (1900, 10, 1), (1900, 12, 31));
    }

    #[test]
    fn test_quarter_quality_calendar() {
        let date = parser().parse("calc q1 1900 (julian)");
        assert_eq!(date.get_quality(), Quality::Calculated);
        assert_eq!(date.get_calendar(), Calendar::Julian);
    }
}

mod date_display_calendar_test {
    use super::*;

    #[test]
    fn test_calendar_gregorian_is_empty() {
        let display = make_displayer("C", 0, Arc::new(English));
        assert_eq!(display.base().calendar[Calendar::Gregorian as usize], "");
    }

    #[test]
    fn test_calendar_julian_ru() {
        let display_ru = make_displayer("ru", 0, ru());
        assert_eq!(
            display_ru.base().calendar[Calendar::Julian as usize],
            "Юлианский"
        );
    }
}

mod test_generate_variants {
    use super::*;
    use saga_date::dateparser::generate_variants;
    use saga_date::datestrings::SWEDISH_SV;
    use saga_i18n::lexeme::Lexeme;

    /// `_generate_variants(zip(ds.long_months, ds.short_months, ds.swedish_SV, ds.alt_long_months))` for Russian.
    fn setup() -> (DateStrings, Vec<Vec<String>>) {
        let ds = DateStrings::new(ru().as_ref());
        let zipped: Vec<Vec<Lexeme>> = (0..ds.long_months.len())
            .map(|i| {
                vec![
                    ds.long_months[i].clone(),
                    ds.short_months[i].clone(),
                    Lexeme::plain(SWEDISH_SV[i]),
                    Lexeme::plain(ds.alt_long_months[i].clone()),
                ]
            })
            .collect();
        let variants = generate_variants(&zipped);
        (ds, variants)
    }

    #[test]
    fn test_variants_same_length_as_long_months() {
        let (ds, mv) = setup();
        assert_eq!(ds.long_months.len(), mv.len());
    }

    #[test]
    fn test_russian_has_different_variants_for_each_month() {
        let (_, mv) = setup();
        for mvi in &mv[1..13] {
            assert!(mvi.len() > 1, "{mvi:?}");
        }
    }

    #[test]
    fn test_no_empty_string_in_variants() {
        let (_, mv) = setup();
        for mvi in &mv[1..13] {
            assert!(!mvi.contains(&String::new()));
        }
    }

    #[test]
    fn test_long_months_appear_in_variants() {
        let (ds, mv) = setup();
        for i in 1..13 {
            assert!(
                mv[i].contains(&ds.long_months[i].to_string()),
                "{:?}",
                mv[i]
            );
        }
    }

    #[test]
    fn test_short_months_appear_in_variants() {
        let (ds, mv) = setup();
        for i in 1..13 {
            assert!(
                mv[i].contains(&ds.short_months[i].to_string()),
                "{:?}",
                mv[i]
            );
        }
    }

    #[test]
    fn test_long_month_variants_unique() {
        let (_, mv) = setup();
        for mvi in &mv[1..13] {
            let unique: std::collections::HashSet<&String> = mvi.iter().collect();
            assert_eq!(mvi.len(), unique.len(), "{mvi:?}");
        }
    }

    #[test]
    fn test_ru_may_variants_contain_sv_maj() {
        let (_, mv) = setup();
        assert!(mv[5].contains(&"Maj".to_owned()));
    }
}

/// Tests common functionality of `DateDisplay` as applied to Russian, so coupled to the translated strings and inflection names of ru.po.
mod date_display_inflections_test_ru {
    use super::*;
    use saga_date::datedisplay::DateDisplay;

    /// `setUp`: the Russian displayer in format 4 (day month_name year).
    fn dd() -> Box<dyn DateDisplay> {
        make_displayer("ru", 4, ru())
    }

    fn ymd(year: i64, month: i64, day: i64) -> Date {
        // `Date(year, month, day)`.
        Date::from_ymd(year, month, day)
    }

    fn assert_inflection_in_date(inflection: &str, date: &Date) {
        let dd = dd();
        let month =
            dd.base().ds.long_months[usize::try_from(date.get_month()).expect("month")].clone();
        let form = month.form(inflection).expect("form").to_owned();
        let shown = dd.display(date);
        assert!(shown.contains(&form), "{form:?} not in {shown:?}");
    }

    #[test]
    fn test_month_only_date_nominative_quality_none() {
        let mut d1945may = ymd(1945, 5, 0);
        d1945may.set_quality(Quality::None);
        assert_inflection_in_date("И", &d1945may);
    }

    #[test]
    fn test_month_only_date_nominative_quality_estimated() {
        let mut d1945may = ymd(1945, 5, 0);
        d1945may.set_quality(Quality::Estimated);
        assert_inflection_in_date("Т", &d1945may);
    }

    #[test]
    fn test_month_only_date_nominative_quality_calculated() {
        let mut d1945may = ymd(1945, 5, 0);
        d1945may.set_quality(Quality::Calculated);
        assert_inflection_in_date("И", &d1945may);
    }

    #[test]
    fn test_day_month_date_genitive() {
        assert_inflection_in_date("Р", &ymd(1945, 5, 9));
    }

    #[test]
    fn test_day_month_date_genitiive_quality_estimated() {
        let mut d1945may9 = ymd(1945, 5, 9);
        d1945may9.set_quality(Quality::Estimated);
        assert_inflection_in_date("Р", &d1945may9);
    }

    /// Formats 3 and 4 inflect; this depends on the short and long forms of May being the same in Russian.
    fn assert_in_formats(date: &Date, expected: &[&str]) {
        let mut dd = dd();
        for inflecting_format in [3, 4] {
            dd.set_format(inflecting_format);
            let shown = dd.display(date);
            for e in expected {
                assert!(shown.contains(e), "{e:?} not in {shown:?}");
            }
        }
    }

    fn month_only(modifier: Modifier) -> Date {
        let mut d = ymd(1945, 5, 0);
        d.set_modifier(modifier);
        d
    }

    #[test]
    fn test_before_month_only_date_genitive() {
        assert_in_formats(&month_only(Modifier::Before), &["до мая"]);
    }

    #[test]
    fn test_after_month_only_date_genitive() {
        assert_in_formats(&month_only(Modifier::After), &["после мая"]);
    }

    #[test]
    fn test_about_month_only_date_genitive() {
        assert_in_formats(&month_only(Modifier::About), &["около мая"]);
    }

    fn may_to_may(modifier: Modifier) -> Date {
        let mut d = Date::new();
        d.set(SetArgs {
            modifier: Some(modifier),
            value: Some(DateVal::compound(0, 5, 1945, false, 0, 5, 1946, false)),
            ..SetArgs::default()
        })
        .expect("valid compound date");
        d
    }

    #[test]
    fn test_between_month_only_dates_ablative() {
        assert_in_formats(&may_to_may(Modifier::Range), &["между маем", "и маем"]);
    }

    #[test]
    fn test_month_only_date_span_from_genitive_to_accusative() {
        assert_in_formats(&may_to_may(Modifier::Span), &["с мая", "по май"]);
    }
}

mod date_handler_test {
    use super::*;

    /// The ported languages, as `LANG_TO_PARSER` keys that are in `_LOCALE_NAMES`, with their catalogue (English is untranslated).
    ///
    /// Serbian in Latin script is not one of them: Gramps does not run this test for it (and it would fail: its catalogue leaves the calendar names in English, which the Serbian parser does not read).
    ///
    /// nn is left out: Gramps fails this test for it too, as the Nynorsk catalogue shows words ("berekna", and "from" left untranslated) that are not in the Bokmål tables of `DateParserNb`; `date_language_oracle.rs` checks that Saga reads them as Gramps does.
    const LANGUAGES: &[(&str, Option<&str>)] = &[
        ("ar", Some("ar")),
        ("bg_BG", Some("bg")),
        ("ca", Some("ca")),
        ("cs_CZ", Some("cs")),
        ("da", Some("da")),
        ("de", Some("de")),
        ("de_AT", Some("de_AT")),
        ("el", Some("el")),
        ("en", None),
        ("en_GB", None),
        ("en_US", None),
        ("es", Some("es")),
        ("fi", Some("fi")),
        ("fr_FR", Some("fr")),
        ("he", Some("he")),
        ("hr_HR", Some("hr")),
        ("hu", Some("hu")),
        ("is", Some("is")),
        ("it", Some("it")),
        ("ja", Some("ja")),
        ("lt", Some("lt")),
        ("nb", Some("nb")),
        ("nl", Some("nl")),
        ("pl_PL", Some("pl")),
        ("pt_PT", Some("pt_PT")),
        ("ru_RU", Some("ru")),
        ("sk_SK", Some("sk")),
        ("sl_SI", Some("sl")),
        ("sr_RS", Some("sr")),
        ("sv", Some("sv")),
        ("uk_UA", Some("uk")),
        ("zh_CN", Some("zh_CN")),
        ("zh_HK", Some("zh_HK")),
        ("zh_TW", Some("zh_TW")),
    ];

    fn set(
        date: &mut Date,
        quality: Quality,
        modifier: Modifier,
        value: DateVal,
        text: &str,
        newyear: NewYear,
    ) -> Result<(), saga_date::DateError> {
        date.set(SetArgs {
            quality: Some(quality),
            modifier: Some(modifier),
            calendar: Some(Calendar::Gregorian),
            value: Some(value),
            text: Some(text.to_owned()),
            newyear,
        })
    }

    /// `__base_test_all_languages`: each date, displayed and parsed back in each language, is the same date.
    fn base_test_all_languages(dates: &[Date]) {
        for &(language, catalogue) in LANGUAGES {
            let t: Arc<dyn Translation> = match catalogue {
                Some(code) => Catalogue::for_language(code).expect("catalogue"),
                None => Arc::new(English),
            };
            // `setUp`: config.set("preferences.date-format", 0).
            let displayer = make_displayer(language, 0, t.clone());
            let parser = make_parser(language, t);
            for test_date in dates {
                let datestr = displayer.display(test_date);
                let new_date = parser.parse(&datestr);
                assert!(
                    test_date.is_equal(&new_date),
                    "{language}: {test_date} -> {new_date}\n{test_date:?} -> {new_date:?}"
                );
            }
        }
    }

    #[test]
    fn test_simple() {
        let mut dates = Vec::new();
        for calendar in [Calendar::Gregorian, Calendar::Julian] {
            for newyear in [NewYear::Jan1, NewYear::Mar25, NewYear::MonthDay(5, 5)] {
                for quality in Quality::ALL {
                    for modifier in [
                        Modifier::None,
                        Modifier::Before,
                        Modifier::After,
                        Modifier::About,
                        Modifier::From,
                        Modifier::To,
                    ] {
                        for slash1 in [false, true] {
                            for month in [2, 6, 12] {
                                for day in [5, 27] {
                                    let mut d = Date::new();
                                    d.set(SetArgs {
                                        quality: Some(quality),
                                        modifier: Some(modifier),
                                        calendar: Some(calendar),
                                        value: Some(DateVal::single(day, month, 1789, slash1)),
                                        text: Some("Text comment".to_owned()),
                                        newyear,
                                    })
                                    .expect("valid date");
                                    dates.push(d);
                                }
                            }
                        }
                    }
                }
            }
        }
        base_test_all_languages(&dates);
    }

    #[test]
    fn test_span() {
        let mut dates = Vec::new();
        for quality in Quality::ALL {
            for modifier in [Modifier::Range, Modifier::Span] {
                for slash1 in [false, true] {
                    for slash2 in [false, true] {
                        for month in [2, 6, 12] {
                            for day in [5, 27] {
                                for (day2, month2) in [
                                    (day, month),
                                    (day, 13 - month),
                                    (32 - day, month),
                                    (32 - day, 13 - month),
                                ] {
                                    let mut d = Date::new();
                                    set(
                                        &mut d,
                                        quality,
                                        modifier,
                                        DateVal::compound(
                                            day, month, 1789, slash1, day2, month2, 1876, slash2,
                                        ),
                                        "Text comment",
                                        NewYear::Jan1,
                                    )
                                    .expect("valid span");
                                    dates.push(d);
                                }
                            }
                        }
                    }
                }
            }
        }
        base_test_all_languages(&dates);
    }

    #[test]
    fn test_textual() {
        let mut dates = Vec::new();
        for quality in Quality::ALL {
            let mut test_date = Date::new();
            set(
                &mut test_date,
                quality,
                Modifier::TextOnly,
                DateVal::default(),
                "This is a textual date",
                NewYear::Jan1,
            )
            .expect("text only");
            dates.push(test_date);
        }
        base_test_all_languages(&dates);
    }

    /// Gramps passes value tuples of 1 to 3 items too; a Saga `DateVal` always has the 4 items of the start, so only the missing second half of a span can be tested.
    #[test]
    fn test_too_few_span_arguments() {
        let mut d = Date::new();
        assert!(
            set(
                &mut d,
                Quality::None,
                Modifier::Span,
                DateVal::single(4, 7, 1789, false),
                "Text comment",
                NewYear::Jan1
            )
            .is_err()
        );
    }

    #[test]
    fn test_invalid_day() {
        let mut d = Date::new();
        assert!(
            set(
                &mut d,
                Quality::None,
                Modifier::None,
                DateVal::single(44, 7, 1789, false),
                "Text comment",
                NewYear::Jan1
            )
            .is_err()
        );
    }

    #[test]
    fn test_invalid_month() {
        let mut d = Date::new();
        assert!(
            set(
                &mut d,
                Quality::None,
                Modifier::None,
                DateVal::single(4, 77, 1789, false),
                "Text comment",
                NewYear::Jan1
            )
            .is_err()
        );
    }

    #[test]
    fn test_invalid_month_with_ny() {
        let mut d = Date::new();
        assert!(
            set(
                &mut d,
                Quality::None,
                Modifier::None,
                DateVal::single(4, 77, 1789, false),
                "Text comment",
                NewYear::Mar25
            )
            .is_err()
        );
    }

    #[test]
    fn test_invalid_span_day() {
        let mut d = Date::new();
        let value = DateVal::compound(4, 7, 1789, false, 55, 8, 1876, false);
        assert!(
            set(
                &mut d,
                Quality::None,
                Modifier::Span,
                value,
                "Text comment",
                NewYear::Jan1
            )
            .is_err()
        );
    }

    #[test]
    fn test_invalid_span_month() {
        let mut d = Date::new();
        let value = DateVal::compound(4, 7, 1789, false, 5, 88, 1876, false);
        assert!(
            set(
                &mut d,
                Quality::None,
                Modifier::Span,
                value,
                "Text comment",
                NewYear::Jan1
            )
            .is_err()
        );
    }
}
