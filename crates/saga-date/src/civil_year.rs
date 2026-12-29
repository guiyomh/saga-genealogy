//! The year people read: a Saga addition, for the places that show or compare a year alone.

use crate::{Calendar, Date};

/// The year of a date as it is written beside others: that of the Gregorian calendar for a date of the French Republican, Hebrew, Persian or Islamic one ("3 nivôse an XII" is of 1803), and the year of the date itself for the Julian and Swedish ones, which count from the same origin. 0 without a year; the lower one of a compound date, as [`Date::get_year`].
pub fn civil_year(date: &Date) -> i64 {
    let year = date.get_year();
    match date.get_calendar() {
        Calendar::Gregorian | Calendar::Julian | Calendar::Swedish => year,
        _ if year == 0 => 0,
        calendar => {
            // From the day written, not `Date::to_calendar`: that takes the sort value, moved by a "before" or an "after".
            let start = date.get_start_date();
            let day = calendar.to_sdn(year, start.month.max(1), start.day.max(1));
            Calendar::Gregorian.from_sdn(day).0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
