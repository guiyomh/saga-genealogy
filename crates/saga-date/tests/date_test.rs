//! Port of gramps/gen/lib/test/date_test.py: the test classes that need no date parser or displayer.
//!
//! `ParserDateTest`, `MatchDateTest`, `DateComparisonTest` and `AgeTest` build their dates from text and come with the port of `gramps/gen/datehandler`. `AnniversaryDateTest` changes a preference and lives in `date_anniversary_test.rs`, its own test process.

use saga_date::config;
use saga_date::date::{
    Calendar, Date, DateVal, Modifier, NewYear, Quality, SetArgs, Span, calendar_has_fixed_newyear,
};

/// `BaseDateTest.setUp`. Span limits are taken first, as Gramps takes them when `date.py` is imported, before any test changes the preferences.
fn base_date_test() {
    let _ = Span::limits();
    config::update(|c| {
        c.date_before_range = 9999;
        c.date_after_range = 9999;
        c.date_about_range = 10;
    });
}

mod arithmetic_date_test {
    use super::*;

    fn d(y: i64, m: i64, day: i64) -> Date {
        Date::from_ymd(y, m, day)
    }

    #[test]
    fn test_evaluate() {
        base_date_test();
        // Date +/- int/tuple -> Date; Gramps compares them with ==, on the sort value.
        let tests = [
            (
                "Date(2008, 1, 1) - 1",
                d(2008, 1, 1).sub(1, 0, 0),
                d(2007, 1, 1),
            ),
            (
                "Date(2008, 1, 1) + 1",
                d(2008, 1, 1).add(1, 0, 0),
                d(2009, 1, 1),
            ),
            (
                "Date(2008, 1, 1) - (0,0,1)",
                d(2008, 1, 1).sub(0, 0, 1),
                d(2007, 12, 31),
            ),
            (
                "Date(2008, 1, 1) - (0,0,2)",
                d(2008, 1, 1).sub(0, 0, 2),
                d(2007, 12, 30),
            ),
            (
                "Date(2008) - (0,0,1)",
                Date::from_year(2008).sub(0, 0, 1),
                d(2007, 12, 31),
            ),
            (
                "Date(2008) - 1",
                Date::from_year(2008).sub(1, 0, 0),
                d(2007, 1, 1),
            ),
            (
                "Date(2008, 12, 31) + (0, 0, 1)",
                d(2008, 12, 31).add(0, 0, 1),
                d(2009, 1, 1),
            ),
            (
                "Date(2000,1,1) - (0,11,0)",
                d(2000, 1, 1).sub(0, 11, 0),
                d(1999, 2, 1),
            ),
            (
                "Date(2000,1,1) - (0,1,0)",
                d(2000, 1, 1).sub(0, 1, 0),
                d(1999, 12, 1),
            ),
            (
                "Date(2008, 1, 1) + (0, 0, 32)",
                d(2008, 1, 1).add(0, 0, 32),
                d(2008, 2, 2),
            ),
            (
                "Date(2008, 2, 1) + (0, 0, 32)",
                d(2008, 2, 1).add(0, 0, 32),
                d(2008, 3, 4),
            ),
            (
                "Date(2000) - (0, 1, 0)",
                Date::from_year(2000).sub(0, 1, 0),
                d(1999, 12, 1),
            ),
            (
                "Date(2000) + (0, 1, 0)",
                Date::from_year(2000).add(0, 1, 0),
                d(2000, 1, 0),
            ),
            (
                "Date(2000, 1, 1) - (0, 1, 0)",
                d(2000, 1, 1).sub(0, 1, 0),
                d(1999, 12, 1),
            ),
            (
                "Date(2000, 1, 1) - 1",
                d(2000, 1, 1).sub(1, 0, 0),
                d(1999, 1, 1),
            ),
            (
                "Date(2000) - 1",
                Date::from_year(2000).sub(1, 0, 0),
                Date::from_year(1999),
            ),
            (
                "Date(2000) + 1",
                Date::from_year(2000).add(1, 0, 0),
                Date::from_year(2001),
            ),
        ];
        for (exp, val1, val2) in tests {
            assert!(
                val1.same_sortval(&val2),
                "'{exp}' should be '{val2}' but was '{val1}'"
            );
        }

        // Date +/- Date -> Span.
        let spans = [
            (
                "(Date(1876,5,7) - Date(1876,5,1)).tuple()",
                d(1876, 5, 7).span(&d(1876, 5, 1)),
                (0, 0, 6),
            ),
            (
                "(Date(1876,5,7) - Date(1876,4,30)).tuple()",
                d(1876, 5, 7).span(&d(1876, 4, 30)),
                (0, 0, 7),
            ),
            (
                "(Date(2000,1,1) - Date(1999,2,1)).tuple()",
                d(2000, 1, 1).span(&d(1999, 2, 1)),
                (0, 11, 0),
            ),
            (
                "(Date(2000,1,1) - Date(1999,12,1)).tuple()",
                d(2000, 1, 1).span(&d(1999, 12, 1)),
                (0, 1, 0),
            ),
            (
                "(Date(2007, 12, 23) - Date(1963, 12, 4)).tuple()",
                d(2007, 12, 23).span(&d(1963, 12, 4)),
                (44, 0, 19),
            ),
            (
                "(Date(1963, 12, 4) - Date(2007, 12, 23)).tuple()",
                d(1963, 12, 4).span(&d(2007, 12, 23)),
                (-44, 0, -19),
            ),
        ];
        for (exp, span, expected) in spans {
            assert_eq!(span.tuple(), expected, "'{exp}'");
        }
    }
}

mod span_test {
    use super::*;

    fn get_date(value: (i64, i64, i64, Option<Calendar>)) -> Date {
        let mut date = Date::new();
        if let Some(cal) = value.3 {
            date.set_calendar(cal);
        }
        date.set_yr_mon_day(value.0, value.1, value.2, None)
            .expect("not compound");
        date
    }

    #[test]
    fn test_evaluate() {
        base_date_test();
        let french = Some(Calendar::French);
        let tests = [
            ((2000, 1, 31, None), (2000, 1, 1, None), 30),
            ((1799, 11, 19, None), (8, 2, 18, french), 10),
            ((8, 2, 18, french), (1799, 11, 4, None), 5),
            ((8, 2, 18, french), (3, 2, 9, french), 1836),
        ];
        for (value1, value2, duration) in tests {
            let date1 = get_date(value1);
            let date2 = get_date(value2);
            assert_eq!(Span::new(&date1, &date2).as_int(), duration);
            assert_eq!(Span::new(&date2, &date1).as_int(), -duration);
        }
    }
}

mod swedish_date_test {
    use super::*;

    #[test]
    fn test_swedish() {
        base_date_test();
        // swedish_dates of date_test.py: quality and modifier keep the last values of the loops before, QUAL_NONE and MOD_NONE.
        for year in 1701..1712 {
            for month in 1..13 {
                let mut date = Date::new();
                date.set(SetArgs {
                    quality: Some(Quality::None),
                    modifier: Some(Modifier::None),
                    calendar: Some(Calendar::Swedish),
                    value: Some(DateVal::single(4, month, year, false)),
                    text: Some("Text comment".to_owned()),
                    newyear: NewYear::Jan1,
                })
                .expect("valid Swedish date");
                assert_eq!(
                    date.sortval,
                    date.to_calendar("gregorian")
                        .expect("known calendar")
                        .sortval
                );
            }
        }
    }
}

mod test_set2 {
    use super::*;

    fn set_up() -> Date {
        base_date_test();
        let mut d = Date::new();
        d.set(SetArgs {
            modifier: Some(Modifier::Range),
            value: Some(DateVal::compound(1, 1, 2000, false, 1, 1, 2010, false)),
            ..SetArgs::default()
        })
        .expect("valid range");
        d
    }

    fn assert_start_stop_sanity(date: &Date) {
        let (start, stop) = date.get_start_stop_range();
        assert_eq!(start, (2000, 1, 1));
        assert_eq!(stop, (2010, 1, 1));
    }

    #[test]
    fn test_start_stop_sanity() {
        assert_start_stop_sanity(&set_up());
    }

    #[test]
    fn test_set2_ymd_overrides_stop_date() {
        let mut date = set_up();
        date.set2_yr_mon_day(2013, 2, 2).expect("compound");
        let (start, stop) = date.get_start_stop_range();
        assert_eq!(start, (2000, 1, 1));
        assert_eq!(stop, (2013, 2, 2));
    }

    #[test]
    fn test_set_ymd_overrides_both_dates() {
        let mut date = set_up();
        date.set_yr_mon_day(2013, 2, 2, Some(true))
            .expect("remove_stop_date set");
        let (start, stop) = date.get_start_stop_range();
        assert_eq!(start, stop);
        assert_eq!(stop, (2013, 2, 2));
    }

    #[test]
    fn test_set_ymd_offset_updates_both_ends() {
        let mut date = set_up();
        date.set_yr_mon_day_offset(2, 2, 2);
        let (start, stop) = date.get_start_stop_range();
        assert_eq!(start, (2002, 3, 3));
        assert_eq!(stop, (2012, 3, 3));
    }

    #[test]
    fn test_set2_ymd_offset_updates_stop_date() {
        let mut date = set_up();
        date.set2_yr_mon_day_offset(7, 5, 5).expect("compound");
        let (start, stop) = date.get_start_stop_range();
        assert_eq!(start, (2000, 1, 1));
        assert_eq!(stop, (2017, 6, 6));
    }

    #[test]
    fn test_copy_offset_ymd_preserves_orig() {
        let date = set_up();
        let copied = date.copy_offset_ymd(-1, 0, 0);
        assert_start_stop_sanity(&date);
        let (start, stop) = copied.get_start_stop_range();
        assert_eq!(start, (1999, 1, 1));
        assert_eq!(stop, (2009, 1, 1));
    }

    #[test]
    fn test_copy_ymd_preserves_orig() {
        let date = set_up();
        let copied = date
            .copy_ymd(1000, 10, 10, Some(true))
            .expect("remove_stop_date set");
        assert_start_stop_sanity(&date);
        let (start, stop) = copied.get_start_stop_range();
        assert_eq!(start, (1000, 10, 10));
        assert_eq!(stop, (1000, 10, 10));
    }

    fn assert_set2_function_raises_error_unless_compound(
        function: fn(&mut Date) -> Result<(), saga_date::DateError>,
    ) {
        let mut date = set_up();
        for modifier in [
            Modifier::None,
            Modifier::Before,
            Modifier::After,
            Modifier::About,
            Modifier::TextOnly,
        ] {
            date.set_modifier(modifier);
            assert!(
                function(&mut date).is_err(),
                "Modifier: {modifier:?}, dateval: {:?} - exception expected!",
                date.dateval
            );
        }
    }

    #[test]
    fn test_set2_ymd_raises_error_unless_compound() {
        assert_set2_function_raises_error_unless_compound(|date| date.set2_yr_mon_day(2013, 2, 2));
    }

    #[test]
    fn test_set2_ymd_offset_raises_error_unless_compound() {
        assert_set2_function_raises_error_unless_compound(|date| {
            date.set2_yr_mon_day_offset(-1, 0, 0)
        });
    }
}

mod test_set_newyear {
    use super::*;

    #[test]
    fn test_raises_error_iff_calendar_has_fixed_newyear() {
        base_date_test();
        for cal in Calendar::ALL {
            let mut d = Date::from_ymd(1111, 2, 3);
            let should_raise = calendar_has_fixed_newyear(cal);
            let message = format!("{} {}", cal.name(), cal.code());
            let result = d.set(SetArgs {
                calendar: Some(cal),
                newyear: NewYear::Mar25,
                ..SetArgs::default()
            });
            assert_eq!(result.is_err(), should_raise, "{message}");
        }
    }
}

mod empty_date_test {
    use super::*;

    #[test]
    fn test_empty() {
        base_date_test();
        assert!(Date::new().is_empty());
    }

    #[test]
    fn test_text_only_empty() {
        base_date_test();
        let mut d = Date::new();
        d.set(SetArgs {
            text: Some("First of Jan".to_owned()),
            modifier: Some(Modifier::TextOnly),
            ..SetArgs::default()
        })
        .expect("text only");
        assert!(!d.is_empty());
    }

    #[test]
    fn test_single_empty() {
        base_date_test();
        let mut d = Date::new();
        d.set(SetArgs {
            value: Some(DateVal::single(1, 1, 1900, false)),
            modifier: Some(Modifier::None),
            ..SetArgs::default()
        })
        .expect("valid date");
        assert!(!d.is_empty());
    }

    #[test]
    fn test_range_empty() {
        base_date_test();
        let mut d = Date::new();
        d.set(SetArgs {
            value: Some(DateVal::compound(1, 1, 1900, false, 1, 1, 1910, false)),
            modifier: Some(Modifier::Range),
            ..SetArgs::default()
        })
        .expect("valid range");
        assert!(!d.is_empty());
    }

    #[test]
    fn test_span_empty() {
        base_date_test();
        let mut d = Date::new();
        d.set(SetArgs {
            value: Some(DateVal::compound(1, 1, 1900, false, 1, 1, 1910, false)),
            modifier: Some(Modifier::Span),
            ..SetArgs::default()
        })
        .expect("valid span");
        assert!(!d.is_empty());
    }
}
