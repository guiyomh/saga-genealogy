//! The year people read: a Saga addition, for the places that show or compare a year alone.

use crate::{Calendar, Date, Dmy, Modifier, Quality};

/// The year of a date as it is written beside others: that of the Gregorian calendar for a date of the French Republican, Hebrew, Persian or Islamic one ("3 nivôse an XII" is of 1803), and the year of the date itself for the Julian and Swedish ones, which count from the same origin. 0 without a year; the lower one of a compound date, as [`Date::get_year`].
pub fn civil_year(date: &Date) -> i64 {
    civil_year_of(date.get_calendar(), date.get_start_date())
}

fn civil_year_of(calendar: Calendar, written: Dmy) -> i64 {
    let year = written.year;
    match calendar {
        Calendar::Gregorian | Calendar::Julian | Calendar::Swedish => year,
        _ if year == 0 => 0,
        calendar => {
            // From the day written, not `Date::to_calendar`: that takes the sort value, moved by a "before" or an "after".
            let day = calendar.to_sdn(year, written.month.max(1), written.day.max(1));
            Calendar::Gregorian.from_sdn(day).0
        }
    }
}

/// The space between a sign and its year, which no line break splits.
const SPACE: char = '\u{a0}';

/// The year of a date with the sign of what is not known of it: "> 1921" after, "< 1921" before, "~ 1921" about, estimated or calculated, "1918 / 1921" between two dates, "1918–1921" from one to the other, "1918–" and "–1921" when it is open. The year alone for an exact date, and for two dates of one year; empty without a year.
pub fn year_label(date: &Date) -> String {
    let year = civil_year(date);
    if year == 0 {
        return String::new();
    }
    let modifier = date.get_modifier();
    if let Modifier::Range | Modifier::Span = modifier {
        let stop = civil_year_of(date.get_calendar(), date.get_stop_date());
        if stop != 0 && stop != year {
            return match modifier {
                Modifier::Range => format!("{year}{SPACE}/{SPACE}{stop}"),
                _ => format!("{year}–{stop}"),
            };
        }
    }
    match modifier {
        Modifier::After => format!(">{SPACE}{year}"),
        Modifier::Before => format!("<{SPACE}{year}"),
        Modifier::About => format!("~{SPACE}{year}"),
        Modifier::From => format!("{year}–"),
        Modifier::To => format!("–{year}"),
        _ if date.get_quality() != Quality::None => format!("~{SPACE}{year}"),
        _ => year.to_string(),
    }
}

/// The years of a life from the labels of its birth and its death, "1842–1911", "1842–?", "?–1911"; with spaces around the dash when a year has a sign, "1842 – > 1921". Empty when neither is known.
pub fn life_label(birth: &str, death: &str) -> String {
    if birth.is_empty() && death.is_empty() {
        return String::new();
    }
    let known = |year: &str| if year.is_empty() { "?" } else { year }.to_owned();
    let signed = |year: &str| year.contains([SPACE, '–']);
    let dash = if signed(birth) || signed(death) {
        " – "
    } else {
        "–"
    };
    format!("{}{dash}{}", known(birth), known(death))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(text: &str) -> String {
        year_label(&crate::datehandler::parse(text)).replace(SPACE, " ")
    }

    #[test]
    fn a_year_says_what_is_not_known_of_it() {
        assert_eq!(label("1921-03-05"), "1921");
        assert_eq!(label("after 1921"), "> 1921");
        assert_eq!(label("before 1921-03-05"), "< 1921");
        assert_eq!(label("about 1921"), "~ 1921");
        assert_eq!(label("estimated 1921"), "~ 1921");
        assert_eq!(label("calculated 1921"), "~ 1921");
        assert_eq!(label("between 1918 and 1921"), "1918 / 1921");
        assert_eq!(label("between 1921-03 and 1921-06"), "1921");
        assert_eq!(label("from 1918 to 1921"), "1918–1921");
        assert_eq!(label("from 1918"), "1918–");
        assert_eq!(label("to 1921"), "–1921");
        assert_eq!(label(""), "");
        assert_eq!(label("a long time ago"), "");
    }

    #[test]
    fn a_range_of_another_calendar_is_in_our_years() {
        let mut between = Date::new();
        between
            .set(crate::SetArgs {
                calendar: Some(Calendar::French),
                modifier: Some(Modifier::Range),
                value: Some(crate::DateVal::compound(3, 4, 12, false, 3, 4, 13, false)),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(year_label(&between).replace(SPACE, " "), "1803 / 1804");
    }

    #[test]
    fn a_life_keeps_the_signs_of_its_years() {
        let life = |birth: &str, death: &str| life_label(&label(birth), &label(death));
        assert_eq!(life("1842", "1911"), "1842–1911");
        assert_eq!(life("1842", ""), "1842–?");
        assert_eq!(life("", "1911"), "?–1911");
        assert_eq!(life("", ""), "");
        let marked = life_label(
            "1842",
            &year_label(&crate::datehandler::parse("after 1921")),
        );
        assert_eq!(marked.replace(SPACE, " "), "1842 – > 1921");
    }

    fn date(calendar: Calendar, day: i64, month: i64, year: i64) -> Date {
        let mut date = Date::from_ymd(year, month, day);
        date.set_calendar(calendar);
        date
    }

    #[test]
    fn a_year_of_another_calendar_is_read_in_ours() {
        // 3 nivôse an XII is 25 December 1803; its year alone began in September 1803.
        assert_eq!(civil_year(&date(Calendar::French, 3, 4, 12)), 1803);
        assert_eq!(civil_year(&date(Calendar::French, 13, 4, 12)), 1804);
        assert_eq!(civil_year(&date(Calendar::French, 0, 0, 12)), 1803);
        assert_eq!(civil_year(&date(Calendar::Hebrew, 0, 0, 5564)), 1803);
    }

    #[test]
    fn a_year_of_our_era_stays_as_written() {
        assert_eq!(civil_year(&date(Calendar::Gregorian, 25, 12, 1803)), 1803);
        // 31 December 1699 in the Julian calendar is 10 January 1700.
        assert_eq!(civil_year(&date(Calendar::Julian, 31, 12, 1699)), 1699);
        assert_eq!(civil_year(&Date::default()), 0);
    }
}
