//! What GEDCOM does not write as Saga means it: a date of a calendar that the standard has no name for, and a date written in figures.
//!
//! The Islamic and Persian calendars go through GEDCOM as a date phrase, "(12 Khordad 1230 (Persian))", which the standard allows: another program shows the text, and Saga reads the date back. Written with the English month names and no calendar, as Gramps does, the same figures came back as a date of today's calendar, centuries away.

use std::sync::{Arc, LazyLock};

use regex::{Captures, Regex};
use saga_date::date::{Calendar, Date, Modifier};
use saga_date::datehandler::{make_displayer, make_parser};
use saga_date::dateparser::DateParser;

/// "Day Month Year", in the formats of the English dates.
const DAY_MONTH_YEAR: usize = 4;

fn has_no_escape(calendar: Calendar) -> bool {
    matches!(calendar, Calendar::Islamic | Calendar::Persian)
}

/// The date phrase of a date whose calendar GEDCOM has no name for; `None` for the others.
pub fn to_phrase(date: &Date) -> Option<String> {
    has_no_escape(date.get_calendar()).then(|| {
        let displayer = make_displayer("en", DAY_MONTH_YEAR, Arc::new(saga_i18n::English));
        format!("({})", displayer.display(date))
    })
}

thread_local! {
    static ENGLISH: DateParser = make_parser("en", Arc::new(saga_i18n::English));
}

/// The date that [`to_phrase`] wrote; `None` for any other text.
pub fn of_phrase(text: &str) -> Option<Date> {
    let phrase = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let lower = phrase.to_lowercase();
    if !lower.contains("(islamic)") && !lower.contains("(persian)") {
        return None;
    }
    let date = ENGLISH.with(|parser| parser.parse(phrase));
    (has_no_escape(date.get_calendar()) && date.get_modifier() != Modifier::TextOnly)
        .then_some(date)
}

static FIGURES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{1,2})\s*[/.]\s*(\d{1,2})\s*[/.]\s*(\d+)\b")
        .unwrap_or_else(|_| unreachable!("fixed pattern"))
});

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

/// The dates in figures of a text as the standard writes them, the day first: "12/03/1850" is "12 MAR 1850". The month comes first only where the day cannot: "03/25/1850" is "25 MAR 1850". The standard does not allow such dates, so nothing in the file says which one was meant; Gramps reads the month first (user's decision, `docs/specs/import-gedcom.md`). `None` when there is none.
pub fn day_first(text: &str) -> Option<String> {
    FIGURES.is_match(text).then(|| {
        FIGURES
            .replace_all(text, |caps: &Captures<'_>| {
                let number = |i: usize| caps[i].parse::<usize>().unwrap_or(0);
                let month = |i: usize| number(i).checked_sub(1).and_then(|n| MONTHS.get(n));
                match (month(2), month(1)) {
                    (Some(month), _) => format!("{} {month} {}", number(1), &caps[3]),
                    (None, Some(month)) => format!("{} {month} {}", number(2), &caps[3]),
                    (None, None) => caps[0].to_owned(),
                }
            })
            .into_owned()
    })
}
