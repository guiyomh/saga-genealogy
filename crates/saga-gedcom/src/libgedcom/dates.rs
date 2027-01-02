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

/// What a date phrase says, "(text)", when the parentheses go around the whole.
pub fn phrase(text: &str) -> Option<&str> {
    let inside = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let mut depth = 0_i32;
    let is_whole = inside.chars().all(|c| {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth >= 0
    });
    is_whole.then_some(inside)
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

/// The dates in figures of a `DATE` line as the standard writes them, the day first: "12/03/1850" is "12 MAR 1850". The month comes first only where the day cannot, "03/25/1850" being "25 MAR 1850", and then for all the dates of the line that allow it: "BET 03/25/1850 AND 04/05/1850" ends on 5 April. The standard does not allow such dates, so nothing else in the file says which one was meant; Gramps reads the month first (user's decision, `docs/specs/import-gedcom.md`). `None` when there is none.
pub fn day_first(text: &str) -> Option<String> {
    let number = |figures: &str| figures.parse::<usize>().unwrap_or(0);
    let month = |figures: &str| number(figures).checked_sub(1).and_then(|n| MONTHS.get(n));
    // The second number is no month, the first one is.
    let american = FIGURES
        .captures_iter(text)
        .any(|caps| month(&caps[2]).is_none() && month(&caps[1]).is_some());
    FIGURES.is_match(text).then(|| {
        FIGURES
            .replace_all(text, |caps: &Captures<'_>| {
                let order = if american { [1, 2] } else { [2, 1] };
                let other = |i: usize| 3 - i;
                match order.into_iter().find_map(|i| Some((month(&caps[i])?, i))) {
                    Some((month, i)) => {
                        format!("{} {month} {}", number(&caps[other(i)]), &caps[3])
                    }
                    None => caps[0].to_owned(),
                }
            })
            .into_owned()
    })
}

static EIGHT_FIGURES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{2})(\d{2})(\d{2})(\d{2})\b")
        .unwrap_or_else(|_| unreachable!("fixed pattern"))
});

/// The dates of eight figures in a row with their parts set apart, for [`day_first`] to read: "03121850" is "03/12/1850", and "18510412", whose year can come first, "1851-04-12". Gramps reads the year 3121850. `None` when there is none.
pub fn set_apart(text: &str) -> Option<String> {
    let is = |figures: &str, last| (1..=last).contains(&figures.parse().unwrap_or(0));
    EIGHT_FIGURES.is_match(text).then(|| {
        EIGHT_FIGURES
            .replace_all(text, |caps: &Captures<'_>| {
                let [a, b, c, d] = [&caps[1], &caps[2], &caps[3], &caps[4]];
                if is(c, 12) && is(d, 31) {
                    format!("{a}{b}-{c}-{d}")
                } else {
                    format!("{a}/{b}/{c}{d}")
                }
            })
            .into_owned()
    })
}
