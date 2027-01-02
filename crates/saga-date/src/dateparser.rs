//! Port of gramps/gen/datehandler/_dateparser.py
//!
//! `DateParser` turns text into a [`Date`]; text it cannot read becomes a text-only date. The base class parses English; languages change its tables and regular expressions.
//!
//! The regular expressions are those of Gramps, compiled with the `regex` crate, whose leftmost-first semantics give the same matches and groups as Python's `re` for these patterns (no back-references or look-arounds). Python `re.match` anchors at the start only: each pattern is wrapped in `^(?:…)`.

use std::borrow::Cow;
use std::sync::Arc;

use indexmap::IndexMap;
use regex::{Captures, Regex, RegexBuilder};
use saga_i18n::Translation;

use crate::date::{
    Calendar, Date, DateError, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs, today,
};
use crate::datestrings::{DateStrings, SWEDISH_SV};
use saga_i18n::lexeme::Lexeme;

/// The days of each month, in a common year.
const MONTH_DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// A day, a month and a year as read in a text, 0 for what it does not say. The year is `None` where Gramps keeps Python `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SubDate {
    day: i64,
    month: i64,
    year: Option<i64>,
    /// A year written "1721/2".
    slash: bool,
}

impl SubDate {
    /// `Date.EMPTY`.
    const EMPTY: SubDate = SubDate::new(0, 0, 0);

    const fn new(day: i64, month: i64, year: i64) -> Self {
        SubDate {
            day,
            month,
            year: Some(year),
            slash: false,
        }
    }

    /// The `Dmy` that `Date.set` receives. Gramps passes a `None` year on, and fails later with a `TypeError`; Saga reports that as [`ParseError::Python`].
    fn dmy(self) -> Result<Dmy, ParseError> {
        let year = self
            .year
            .ok_or_else(|| ParseError::Python("TypeError: year is None".to_owned()))?;
        Ok(Dmy::new(self.day, self.month, year, self.slash))
    }

    /// `invert_year`, when the text says "before Christ".
    fn before_christ(self, bce: bool) -> Self {
        SubDate {
            year: self.year.map(|year| if bce { -year } else { year }),
            ..self
        }
    }

    /// Whether the day exists in this calendar, as far as Gramps checks it: `gregorian_valid` and the others of `_dateparser.py`. Gramps raises a `TypeError` for a missing year of the Swedish and French calendars.
    fn is_valid(self, calendar: Calendar) -> Result<bool, ParseError> {
        let missing_year = |operator: &str| {
            ParseError::Python(format!("TypeError: '{operator}' with a year that is None"))
        };
        Ok(match calendar {
            Calendar::Gregorian => self.fits_month(|year| {
                year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
            }),
            Calendar::Julian => self.is_valid_julian(),
            // From 1700-03-01 to 1712-02-30, a day inserted that year and missing from the Julian calendar.
            Calendar::Swedish => {
                let year = self.year.ok_or_else(|| missing_year(">="))?;
                let day = (year, self.month, self.day);
                day == (1712, 2, 30)
                    || (day > (1700, 2, 29) && day < (1712, 3, 1) && self.is_valid_julian())
            }
            // Year 1 starts on 22 September 1792.
            Calendar::French => self.year.ok_or_else(|| missing_year("<"))? >= 1,
            Calendar::Hebrew | Calendar::Persian | Calendar::Islamic => true,
        })
    }

    fn is_valid_julian(self) -> bool {
        self.fits_month(|year| year.rem_euclid(4) == 0)
    }

    /// Whether the month has that many days; a date without a year has none.
    fn fits_month(self, is_leap: impl Fn(i64) -> bool) -> bool {
        // A date without a month has up to 31 days.
        let index = if self.month == 0 { 11 } else { self.month - 1 };
        let days = usize::try_from(index)
            .ok()
            .and_then(|index| MONTH_DAYS.get(index));
        match (self.year, days) {
            (Some(year), Some(days)) => {
                self.day <= days + i64::from(self.month == 2 && is_leap(year))
            }
            _ => false,
        }
    }
}

/// Why setting a date from text failed.
#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    /// The `DateError` of `Date.set`: `DateParser.parse` turns it into a text-only date.
    Date(DateError),
    /// Any other exception Gramps would raise from `set_date` (a `TypeError`, `KeyError`…). Gramps lets it reach the caller of `parse`; Saga makes a text-only date of it too (see `port/notes.md`, M2).
    Python(String),
}

impl From<DateError> for ParseError {
    fn from(err: DateError) -> Self {
        ParseError::Date(err)
    }
}

fn key_error(key: &str) -> ParseError {
    ParseError::Python(format!("KeyError: '{key}'"))
}

/// The words a language uses for something, such as the months, and what each means. They keep their order, like a Python `dict`.
#[derive(Debug, Clone)]
pub struct Keywords<T> {
    meanings: IndexMap<String, T>,
    /// The language gives its own list: the names of the catalogue are not added to it.
    complete: bool,
}

impl<T> Default for Keywords<T> {
    fn default() -> Self {
        Keywords {
            meanings: IndexMap::new(),
            complete: false,
        }
    }
}

impl<T: Copy> Keywords<T> {
    pub fn new(pairs: &[(&str, T)]) -> Self {
        let mut keywords = Keywords::default();
        keywords.extend(pairs);
        keywords
    }

    /// A list of the language's own, such as `calendar_to_int = {…}` in `_date_de.py`, in place of the one that receives the names of the catalogue.
    pub fn complete(pairs: &[(&str, T)]) -> Self {
        Keywords {
            complete: true,
            ..Keywords::new(pairs)
        }
    }

    pub fn extend(&mut self, pairs: &[(&str, T)]) {
        for (word, meaning) in pairs {
            self.meanings.insert((*word).to_owned(), *meaning);
        }
    }

    pub fn get(&self, word: &str) -> Option<T> {
        self.meanings.get(word).copied()
    }

    /// The meaning of a word a regular expression found, whatever its case. Gramps raises a `KeyError` for one it does not have.
    fn meaning(&self, word: &str) -> Result<T, ParseError> {
        let word = word.to_lowercase();
        self.get(&word).ok_or_else(|| key_error(&word))
    }

    fn is_empty(&self) -> bool {
        self.meanings.is_empty()
    }

    pub fn contains(&self, word: &str) -> bool {
        self.meanings.contains_key(word)
    }

    pub fn words(&self) -> impl Iterator<Item = &String> {
        self.meanings.keys()
    }

    /// `_build_prefix_table`: add each name, then each of its prefixes not already taken, longest names first.
    fn add_with_prefixes(&mut self, variants: impl IntoIterator<Item = (T, Vec<String>)>) {
        if self.complete {
            return;
        }
        let mut names: IndexMap<String, T> = IndexMap::new();
        for (meaning, variants) in variants {
            names.extend(variants.iter().map(|name| (name.to_lowercase(), meaning)));
        }
        self.meanings.extend(names.clone());
        names.sort_by_key(|name, _| std::cmp::Reverse(name.chars().count()));
        for (name, meaning) in names {
            let ends = name.char_indices().rev().map(|(end, _)| end);
            for prefix in ends.map(|end| &name[..end]).take_while(|p| !p.is_empty()) {
                if prefix.trim() != prefix {
                    continue;
                }
                if self.contains(prefix) {
                    break;
                }
                self.meanings.insert(prefix.to_owned(), meaning);
            }
        }
    }
}

/// `_generate_variants`: for each month, every variant once; a Lexeme gives its forms, a string its non-empty "|"-separated parts.
pub fn generate_variants(months: &[Vec<Lexeme>]) -> Vec<Vec<String>> {
    months
        .iter()
        .map(|alternatives| {
            let mut v: Vec<String> = Vec::new();
            for m in alternatives {
                let parts: Vec<String> = if m.has_forms() {
                    m.variants().into_iter().map(str::to_owned).collect()
                } else {
                    m.as_str()
                        .split('|')
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                };
                for p in parts {
                    if !v.contains(&p) {
                        v.push(p);
                    }
                }
            }
            v
        })
        .collect()
}

/// Python `int(text)` on a regular expression group: surrounding whitespace is allowed, and any Unicode decimal digit counts, as `\d` matches them.
fn py_int(text: &str) -> Result<i64, ParseError> {
    saga_i18n::pystr::py_int(text).ok_or_else(|| {
        ParseError::Python(format!(
            "ValueError: invalid literal for int(): '{}'",
            text.trim()
        ))
    })
}

/// `_get_int`: 0 for a group that did not take part.
fn get_int(val: Option<&str>) -> Result<i64, ParseError> {
    val.map_or(Ok(0), py_int)
}

/// `re_longest_first`: an alternation of the words, longest first, escaped.
pub fn re_longest_first<'a>(words: impl IntoIterator<Item = &'a String>) -> String {
    let mut words: Vec<&String> = words.into_iter().collect();
    words.sort_by_key(|word| std::cmp::Reverse(word.chars().count()));
    let words: Vec<String> = words.into_iter().map(|word| regex::escape(word)).collect();
    format!("({})", words.join("|"))
}

/// The `start` and `stop` groups of a span or of a range.
fn ends_of(pattern: &Regex, text: &str) -> Option<(String, String)> {
    let caps = pattern.captures(text)?;
    Some((caps["start"].to_owned(), caps["stop"].to_owned()))
}

/// "3-25" as the first day of the year, 25 March.
fn newyear_iso(text: &str) -> Result<NewYear, ParseError> {
    let (month, day) = text.split_once('-').unwrap_or((text, ""));
    Ok(NewYear::MonthDay(py_int(month)?, py_int(day)?))
}

/// The end of a year as a slash year writes it: 1723 as 3, 1730 as 30, 1800 as 800.
fn short_year(year: i64) -> i64 {
    match year {
        _ if year.rem_euclid(100) == 0 => year.rem_euclid(1000),
        _ if year.rem_euclid(10) == 0 => year.rem_euclid(100),
        _ => year.rem_euclid(10),
    }
}

/// `bce = [...] + DateParser.bce`.
pub(crate) fn prepend(bce: &mut Vec<String>, words: &[&str]) {
    bce.splice(..0, words.iter().map(|word| (*word).to_owned()));
}

/// A Python `re.compile(pattern, flags)` used with `.match`.
pub fn re_match(pattern: &str, ignore_case: bool) -> Regex {
    RegexBuilder::new(&format!("^(?:{pattern})"))
        .case_insensitive(ignore_case)
        .build()
        .unwrap_or_else(|e| panic!("Gramps date pattern {pattern:?} does not compile: {e}"))
}

fn group<'t>(caps: &Captures<'t>, i: usize) -> Option<&'t str> {
    caps.get(i).map(|m| m.as_str())
}

/// Takes a mark out of a text: what the pattern found, and the text without it, which is the first group and the last.
fn take_out<'t>(pattern: &Regex, text: &'t str) -> Option<(Captures<'t>, String)> {
    let caps = pattern.captures(text)?;
    let rest = [1, caps.len() - 1].map(|i| group(&caps, i).unwrap_or_default());
    Some((caps, rest.concat()))
}

/// How a date names its month in a calendar.
#[derive(Debug, Clone)]
pub struct MonthPatterns {
    /// "month day, year" (`_text` and the others).
    pub month_first: Regex,
    /// "day month year", or "year month day" in a language that writes so (`_text2` and the others).
    pub month_within: Regex,
}

impl MonthPatterns {
    /// `dot` lets one follow the month.
    fn new<'a>(months: impl Iterator<Item = &'a String>, dot: bool) -> Self {
        let months = re_longest_first(months);
        let dot = if dot { r"\.?" } else { "" };
        let year = r"((\d+)(/\d+)?)?\s*$";
        MonthPatterns {
            month_first: re_match(&format!(r"{months}{dot}\s+(\d+)?\s*,?\s*{year}"), true),
            month_within: re_match(&format!(r"(\d+)?\s+?{months}{dot}\s*{year}"), true),
        }
    }
}

/// What a text says, once its calendar, its new year, its quality and its "before Christ" are taken out.
struct Reading {
    modifier: Modifier,
    start: SubDate,
    /// The end of a span or of a range.
    stop: Option<SubDate>,
}

impl Reading {
    fn simple(modifier: Modifier, start: SubDate) -> Self {
        Reading {
            modifier,
            start,
            stop: None,
        }
    }
}

/// The compiled regular expressions of `init_strings`.
#[derive(Debug, Clone)]
pub struct Patterns {
    pub bce_re: Regex,
    pub cal: Regex,
    pub calny: Regex,
    pub calny_iso: Regex,
    pub ny: Regex,
    pub ny_iso: Regex,
    pub qual: Regex,
    pub span: Regex,
    pub range: Regex,
    pub quarter: Regex,
    pub modifier: Regex,
    pub modifier_after: Regex,
    pub abt2: Regex,
    /// For the Julian calendar too.
    pub gregorian: MonthPatterns,
    pub hebrew: MonthPatterns,
    pub french: MonthPatterns,
    pub persian: MonthPatterns,
    pub islamic: MonthPatterns,
    pub swedish: MonthPatterns,
    pub numeric: Regex,
    pub iso: Regex,
    pub isotimestamp: Regex,
    pub rfc: Regex,
    pub today: Regex,
}

impl Patterns {
    /// Patterns that match nothing, until `init_strings` makes those of the language.
    fn none() -> Self {
        let none = Regex::new("$^").unwrap_or_else(|_| unreachable!("fixed pattern"));
        let months = MonthPatterns {
            month_first: none.clone(),
            month_within: none.clone(),
        };
        Patterns {
            bce_re: none.clone(),
            cal: none.clone(),
            calny: none.clone(),
            calny_iso: none.clone(),
            ny: none.clone(),
            ny_iso: none.clone(),
            qual: none.clone(),
            span: none.clone(),
            range: none.clone(),
            quarter: none.clone(),
            modifier: none.clone(),
            modifier_after: none.clone(),
            abt2: none.clone(),
            gregorian: months.clone(),
            hebrew: months.clone(),
            french: months.clone(),
            persian: months.clone(),
            islamic: months.clone(),
            swedish: months,
            numeric: none.clone(),
            iso: none.clone(),
            isotimestamp: none.clone(),
            rfc: none.clone(),
            today: none,
        }
    }
}

/// `DateParser`.
#[derive(Clone)]
pub struct DateParser {
    pub dhformat: String,
    pub ds: DateStrings,
    /// The months, by their number.
    pub month_to_int: Keywords<i64>,
    /// The months of the Swedish calendar, for a language whose own list is not for them; those of `month_to_int` otherwise.
    pub swedish_to_int: Option<Keywords<i64>>,
    pub hebrew_to_int: Keywords<i64>,
    pub french_to_int: Keywords<i64>,
    pub islamic_to_int: Keywords<i64>,
    pub persian_to_int: Keywords<i64>,
    pub calendar_to_int: Keywords<Calendar>,
    pub modifier_to_int: Keywords<Modifier>,
    pub modifier_after_to_int: Keywords<Modifier>,
    pub quality_to_int: Keywords<Quality>,
    pub newyear_to_int: Keywords<NewYear>,
    pub bce: Vec<String>,
    pub today: Vec<String>,
    pub dmy: bool,
    pub ymd: bool,
    pub ddmy: bool,
    /// `_dhformat_parse`: reads the order of day, month and year in `dhformat`. A language's `dhformat_changed` may replace it (Icelandic reads four fields).
    pub dhformat_parse: Regex,
    pub patterns: Patterns,
    locale: Arc<dyn ParserLocale>,
}

impl std::fmt::Debug for DateParser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DateParser")
            .field("dhformat", &self.dhformat)
            .finish_non_exhaustive()
    }
}

/// `_rfc_mons_to_int`.
const RFC_MONS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const RFC_DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// What a language subclass of Gramps `DateParser` changes. Each hook has an empty default, which is the English base class.
pub trait ParserLocale: Send + Sync {
    /// The class attributes the subclass redefines (`modifier_to_int`, `quality_to_int`, `bce`…).
    fn class_tables(&self, _parser: &mut DateParser) {}

    /// A date that names its month, in lower case, without the turns of phrase the patterns do not know. Gramps has no such step.
    fn plain<'t>(&self, text: &'t str) -> Cow<'t, str> {
        text.into()
    }

    /// `dhformat_changed`: lets the subclass change `dhformat` before the patterns are built.
    fn dhformat_changed(&self, _parser: &mut DateParser) {}

    /// `_get_int`: the integer of a regular expression group, 0 for a group that did not take part.
    fn get_int(&self, val: Option<&str>) -> Result<i64, ParseError> {
        get_int(val)
    }

    /// What the subclass's `init_strings` does before it calls `DateParser.init_strings`, such as adding month names to `month_to_int`.
    fn before_init_strings(&self, _parser: &mut DateParser) {}

    /// What the subclass's `init_strings` does after `DateParser.init_strings`, such as replacing regular expressions.
    fn after_init_strings(&self, _parser: &mut DateParser) {}

    /// `self._span.match(text)` for a span pattern the `regex` crate cannot compile, such as one with a look-ahead: `Some` of the `start` and `stop` groups, or `Some(None)` when it does not match. `None`, the default, uses `parser.patterns.span`.
    fn match_span_groups(&self, _text: &str) -> Option<Option<(String, String)>> {
        None
    }
}

/// The English base class: no change.
pub struct BaseLocale;

impl ParserLocale for BaseLocale {}

impl DateParser {
    /// `DateParser(plocale)`; `dhformat` is `locale_tformat` of the locale.
    pub fn new(dhformat: &str, t: Arc<dyn Translation>) -> Self {
        Self::new_with(dhformat, t, Arc::new(BaseLocale))
    }

    /// A language subclass of `DateParser`, as `locale` describes it.
    pub fn new_with(
        dhformat: &str,
        t: Arc<dyn Translation>,
        locale: Arc<dyn ParserLocale>,
    ) -> Self {
        let ds = DateStrings::new(t.as_ref());
        let mut parser = Self {
            dhformat: dhformat.to_owned(),
            month_to_int: Keywords::default(),
            swedish_to_int: None,
            hebrew_to_int: Keywords::new(&[
                ("tishri", 1),
                ("heshvan", 2),
                ("kislev", 3),
                ("tevet", 4),
                ("shevat", 5),
                ("adari", 6),
                ("adarii", 7),
                ("nisan", 8),
                ("iyyar", 9),
                ("sivan", 10),
                ("tammuz", 11),
                ("av", 12),
                ("elul", 13),
                // Alternative spelling.
                ("cheshvan", 2),
                ("adar sheni", 7),
                ("iyar", 9),
                // GEDCOM months.
                ("tsh", 1),
                ("csh", 5),
                ("ksl", 3),
                ("tvt", 4),
                ("shv", 5),
                ("adr", 6),
                ("ads", 7),
                ("nsn", 8),
                ("iyr", 9),
                ("svn", 10),
                ("tmz", 11),
                ("aav", 12),
                ("ell", 13),
            ]),
            french_to_int: Keywords::new(&[
                // GEDCOM months; the long ones come from the prefix tables.
                ("vend", 1),
                ("brum", 2),
                ("frim", 3),
                ("nivo", 4),
                ("pluv", 5),
                ("vent", 6),
                ("germ", 7),
                ("flor", 8),
                ("prai", 9),
                ("mess", 10),
                ("ther", 11),
                ("fruc", 12),
                ("comp", 13),
            ]),
            islamic_to_int: Keywords::new(&[
                ("muharram", 1),
                ("muharram ul haram", 1),
                ("safar", 2),
                ("rabi`al-awwal", 3),
                ("rabi'l", 3),
                ("rabi`ul-akhir", 4),
                ("rabi`ath-thani", 4),
                ("rabi` ath-thani", 4),
                ("rabi`al-thaany", 4),
                ("rabi` al-thaany", 4),
                ("rabi' ii", 4),
                ("jumada l-ula", 5),
                ("jumaada-ul-awwal", 5),
                ("jumaada i", 5),
                ("jumada t-tania", 6),
                ("jumaada-ul-akhir", 6),
                ("jumaada al-thaany", 6),
                ("jumaada ii", 5),
                ("rajab", 7),
                ("sha`ban", 8),
                ("sha`aban", 8),
                ("ramadan", 9),
                ("ramadhan", 9),
                ("shawwal", 10),
                ("dhu l-qa`da", 11),
                ("dhu qadah", 11),
                ("thw al-qi`dah", 11),
                ("dhu l-hijja", 12),
                ("dhu hijja", 12),
                ("thw al-hijjah", 12),
            ]),
            persian_to_int: Keywords::default(),
            calendar_to_int: Keywords::default(),
            modifier_to_int: Keywords::new(&[
                ("before", Modifier::Before),
                ("bef", Modifier::Before),
                ("bef.", Modifier::Before),
                ("after", Modifier::After),
                ("aft", Modifier::After),
                ("aft.", Modifier::After),
                ("about", Modifier::About),
                ("abt.", Modifier::About),
                ("abt", Modifier::About),
                ("circa", Modifier::About),
                ("c.", Modifier::About),
                ("around", Modifier::About),
                ("from", Modifier::From),
                ("to", Modifier::To),
            ]),
            modifier_after_to_int: Keywords::default(),
            quality_to_int: Keywords::new(&[
                ("estimated", Quality::Estimated),
                ("est.", Quality::Estimated),
                ("est", Quality::Estimated),
                ("calc.", Quality::Calculated),
                ("calc", Quality::Calculated),
                ("calculated", Quality::Calculated),
            ]),
            newyear_to_int: Keywords::new(&[
                ("jan1", NewYear::Jan1),
                ("mar1", NewYear::Mar1),
                ("mar25", NewYear::Mar25),
                ("sep1", NewYear::Sep1),
            ]),
            bce: ["B.C.E.", "B.C.E", "BCE", "B.C.", "B.C", "BC"]
                .map(str::to_owned)
                .to_vec(),
            today: vec!["$T".to_owned()],
            dmy: true,
            ymd: false,
            ddmy: false,
            dhformat_parse: Regex::new(r"^(?:.*%(\S).*%(\S).*%(\S).*)")
                .unwrap_or_else(|_| unreachable!("fixed pattern")),
            patterns: Patterns::none(),
            ds,
            locale: locale.clone(),
        };
        locale.class_tables(&mut parser);
        locale.dhformat_changed(&mut parser);
        // init_strings: the subclass's additions, the prefix tables, the base patterns, the subclass's patterns.
        locale.before_init_strings(&mut parser);
        parser.init_prefix_tables();
        parser.patterns = parser.init_strings(t.as_ref());
        locale.after_init_strings(&mut parser);

        // `_dhformat_parse`: the order of day, month and year in the numerical format.
        let lower = parser.dhformat.to_lowercase();
        if let Some(caps) = parser.dhformat_parse.captures(&lower) {
            let order: Vec<&str> = (1..caps.len()).filter_map(|i| group(&caps, i)).collect();
            // The four-item order matches only where `dhformat_changed` reads four fields (Icelandic).
            parser.ddmy = matches!(order[..], ["a", "e", "b", "y"]);
            parser.dmy =
                parser.ddmy || matches!(order[..], ["d" | "e", "m", "y"] | ["d", "b", "y"]);
            parser.ymd = matches!(order[..], ["y", "m" | "b", "d"]);
        }
        parser
    }

    /// `self._get_int`, which a language may override.
    pub fn get_int(&self, val: Option<&str>) -> Result<i64, ParseError> {
        self.locale.get_int(val)
    }

    /// `__init_prefix_tables`.
    ///
    /// Gramps keeps these tables on the class, shared by every parser and every language built in the process; Saga gives each parser its own (see `port/notes.md`, M2).
    fn init_prefix_tables(&mut self) {
        let ds = &self.ds;
        let gregorian: Vec<Vec<Lexeme>> = (0..13)
            .map(|i| {
                vec![
                    ds.long_months[i].clone(),
                    ds.short_months[i].clone(),
                    Lexeme::plain(SWEDISH_SV[i]),
                    Lexeme::plain(ds.alt_long_months[i].clone()),
                ]
            })
            .collect();
        let months = |names: &[Vec<Lexeme>]| (0..).zip(generate_variants(names));
        let single = |names: &[Lexeme]| -> Vec<Vec<Lexeme>> {
            names.iter().map(|name| vec![name.clone()]).collect()
        };
        let calendars: Vec<Lexeme> = ds.calendar.iter().cloned().map(Lexeme::plain).collect();
        let calendars = generate_variants(&single(&calendars));
        self.month_to_int.add_with_prefixes(months(&gregorian));
        if let Some(swedish) = &mut self.swedish_to_int {
            swedish.add_with_prefixes(months(&gregorian));
        }
        self.hebrew_to_int
            .add_with_prefixes(months(&single(&ds.hebrew)));
        self.french_to_int
            .add_with_prefixes(months(&single(&ds.french)));
        self.islamic_to_int
            .add_with_prefixes(months(&single(&ds.islamic)));
        self.persian_to_int
            .add_with_prefixes(months(&single(&ds.persian)));
        self.calendar_to_int
            .add_with_prefixes(Calendar::ALL.into_iter().zip(calendars));
    }

    /// `init_strings`: compile the regular expressions from the tables.
    pub fn init_strings(&self, t: &dyn Translation) -> Patterns {
        let rfc_mon_str = format!("({})", RFC_MONS.join("|"));
        let rfc_day_str = format!("({})", RFC_DAYS.join("|"));
        let bce_str = re_longest_first(&self.bce);
        let qual_str = re_longest_first(self.quality_to_int.words());
        let mod_str = re_longest_first(self.modifier_to_int.words());
        let mod_after_str = re_longest_first(self.modifier_after_to_int.words());
        let mon_str = re_longest_first(self.month_to_int.words());
        let cal_str = re_longest_first(self.calendar_to_int.words());
        let ny_str = re_longest_first(self.newyear_to_int.words());
        let mut today = self.today.clone();
        today.push(t.gettext("today", ""));
        let today_str = re_longest_first(&today);

        let i = true;
        Patterns {
            bce_re: re_match(&format!(r"(.*)\s+{bce_str}( ?.*)"), false),
            cal: re_match(&format!(r"(.*)\s+\({cal_str}\)( ?.*)"), i),
            calny: re_match(&format!(r"(.*)\s+\({cal_str},\s*{ny_str}\)( ?.*)"), i),
            calny_iso: re_match(
                &format!(r"(.*)\s+\({cal_str},\s*(\d{{1,2}}-\d{{1,2}})\)( ?.*)"),
                i,
            ),
            ny: re_match(&format!(r"(.*)\s+\({ny_str}\)( ?.*)"), i),
            ny_iso: re_match(r"(.*)\s+\((\d{1,2}-\d{1,2})\)( ?.*)", false),
            qual: re_match(&format!(r"(.* ?){qual_str}\s+(.+)"), i),
            span: re_match(r"(from)\s+(?P<start>.+)\s+to\s+(?P<stop>.+)", i),
            range: re_match(
                r"(bet|bet.|between)\s+(?P<start>.+)\s+and\s+(?P<stop>.+)",
                i,
            ),
            quarter: re_match(r"[qQ](?P<quarter>[1-4])\s+(?P<year>.+)", i),
            modifier: re_match(&format!(r"{mod_str}\s+(.*)"), i),
            modifier_after: re_match(&format!(r"(.*)\s+{mod_after_str}"), i),
            abt2: re_match("<(.*)>", i),
            gregorian: MonthPatterns {
                month_first: re_match(
                    &format!(r"{mon_str}\.?(\s+\d+)?\s*,?\s+((\d+)(/\d+)?)?\s*$"),
                    i,
                ),
                ..MonthPatterns::new(self.month_to_int.words(), true)
            },
            hebrew: MonthPatterns::new(self.hebrew_to_int.words(), false),
            french: MonthPatterns::new(self.french_to_int.words(), false),
            persian: MonthPatterns::new(self.persian_to_int.words(), false),
            islamic: MonthPatterns::new(self.islamic_to_int.words(), false),
            swedish: MonthPatterns::new(self.swedish_months().words(), true),
            numeric: re_match(r"((\d+)[/\.]\s*)?((\d+)[/\.]\s*)?(\d+)\s*$", false),
            iso: re_match(r"(\d+)(/(\d+))?-(\d+)(-(\d+))?\s*$", false),
            isotimestamp: re_match(
                r"^\s*?(\d{4})([01]\d)([0123]\d)(?:(?:[012]\d[0-5]\d[0-5]\d)|(?:\s+[012]\d:[0-5]\d(?::[0-5]\d)?))?\s*?$",
                false,
            ),
            rfc: re_match(
                &format!(
                    r"({rfc_day_str},)?\s+(\d|\d\d)\s+{rfc_mon_str}\s+(\d+)\s+\d\d:\d\d(:\d\d)?\s+(\+|-)\d\d\d\d"
                ),
                false,
            ),
            today: re_match(&format!(r"^\s*{today_str}\s*$"), i),
        }
    }

    fn swedish_months(&self) -> &Keywords<i64> {
        self.swedish_to_int.as_ref().unwrap_or(&self.month_to_int)
    }

    /// `_parse_calendar`: a date that names its month, in this calendar.
    fn parse_named_month(
        &self,
        text: &str,
        calendar: Calendar,
    ) -> Result<Option<SubDate>, ParseError> {
        let p = &self.patterns;
        let (patterns, months) = match calendar {
            Calendar::Gregorian | Calendar::Julian => (&p.gregorian, &self.month_to_int),
            Calendar::Swedish => (&p.swedish, self.swedish_months()),
            Calendar::Hebrew => (&p.hebrew, &self.hebrew_to_int),
            Calendar::French => (&p.french, &self.french_to_int),
            Calendar::Persian => (&p.persian, &self.persian_to_int),
            Calendar::Islamic => (&p.islamic, &self.islamic_to_int),
        };
        let month = |name: Option<&str>| name.map_or(Ok(0), |name| months.meaning(name));
        // The year is in three groups: all of it, its digits, and the end of a slash year, which is the year after.
        let year = |caps: &Captures, at: usize| -> Result<(Option<i64>, bool), ParseError> {
            let slash = group(caps, at + 2).is_some();
            let year = group(caps, at).and(group(caps, at + 1)).map(py_int);
            Ok((year.transpose()?.map(|year| year + i64::from(slash)), slash))
        };
        let lower = text.to_lowercase();
        let lower = self.locale.plain(&lower);

        if let Some(caps) = patterns.month_first.captures(&lower) {
            let g = |i| group(&caps, i);
            let month = month(g(1))?;
            let number = self.get_int(g(2))?;
            let date = match year(&caps, 3)? {
                (Some(year), slash) => SubDate {
                    slash,
                    ..SubDate::new(number, month, year)
                },
                // "month year": what reads as a day is the year.
                (None, _) => SubDate::new(0, month, number),
            };
            let valid = (date.slash && date.is_valid_julian()) || date.is_valid(calendar)?;
            return Ok(valid.then_some(date));
        }

        if let Some(caps) = patterns.month_within.captures(&lower) {
            let g = |i| group(&caps, i);
            let (day_at, month_at, year_at) = if self.ymd { (5, 4, 1) } else { (1, 2, 3) };
            let month = month(g(month_at))?;
            let day = self.get_int(g(day_at))?;
            let (year, slash) = year(&caps, year_at)?;
            let date = SubDate {
                day,
                month,
                year,
                slash,
            };
            return Ok(date.is_valid(calendar)?.then_some(date));
        }
        Ok(None)
    }

    /// `_parse_subdate`: a date alone, in this calendar; `None` for a text that is none, or for a day that does not exist. "Today" is given in the calendar `today_in`.
    fn parse_subdate(
        &self,
        text: &str,
        calendar: Calendar,
        today_in: Calendar,
    ) -> Result<Option<SubDate>, ParseError> {
        let named = self.parse_named_month(text, calendar)?;
        let date = match named.filter(|date| *date != SubDate::EMPTY) {
            Some(date) => Some(date),
            None => self.parse_digits(text, calendar, today_in)?,
        };
        Ok(date.filter(|date| *date != SubDate::EMPTY))
    }

    /// The forms of `_parse_subdate` that name no month of the language.
    fn parse_digits(
        &self,
        text: &str,
        calendar: Calendar,
        today_in: Calendar,
    ) -> Result<Option<SubDate>, ParseError> {
        let p = &self.patterns;
        let date = if let Some(caps) = p.iso.captures(text) {
            let number = |i| self.get_int(group(&caps, i));
            let date = SubDate::new(number(6)?, number(4)?, number(1)?);
            if group(&caps, 3).is_some() {
                let slash = SubDate {
                    slash: true,
                    ..SubDate::new(date.day, date.month, number(1)? + 1)
                };
                if slash.is_valid_julian() {
                    return Ok(Some(slash));
                }
            }
            date
        } else if let Some(caps) = p.isotimestamp.captures(text) {
            // Database datetime format, as in MSSQL: YYYYMMDD HH:MM:SS, YYYYMMDD or YYYYMMDDHHMMSS.
            if let Calendar::Hebrew | Calendar::Persian | Calendar::Islamic = calendar {
                // Gramps checks the day here whatever the calendar, and has no check for these.
                return Err(ParseError::Python(
                    "TypeError: 'NoneType' object is not callable".to_owned(),
                ));
            }
            let number = |i| self.get_int(group(&caps, i));
            SubDate::new(number(3)?, number(2)?, number(1)?)
        } else if let Some(caps) = p.rfc.captures(text) {
            let number = |i| self.get_int(group(&caps, i));
            let month = (1..)
                .zip(RFC_MONS)
                .find(|(_, name)| group(&caps, 4) == Some(name));
            let month = month.map_or(0, |(month, _)| month);
            SubDate::new(number(3)?, month, number(5)?)
        } else if let Some(caps) = p.numeric.captures(text) {
            self.numeric(&caps)?
        } else if p.today.is_match(text) {
            let mut today = today();
            today.convert_calendar(today_in, true);
            let (day, month, year, slash) = today.get_dmy_slash();
            return Ok(Some(SubDate {
                slash,
                ..SubDate::new(day, month, year)
            }));
        } else {
            return Ok(None);
        };
        // A slash year needs no check: it has neither day nor month.
        let valid = date.slash || date.is_valid(calendar)?;
        Ok(valid.then_some(date))
    }

    /// A date all in figures, in the order of the language.
    fn numeric(&self, caps: &Captures) -> Result<SubDate, ParseError> {
        // Icelandic has the day of the week at the start, which says nothing.
        let first = usize::from(self.ddmy);
        let given = |i: usize| group(caps, first + i).is_some();
        let number = |i: usize| self.get_int(group(caps, first + i));
        // The numbers are the groups 2, 4 and 5; a date that stops early has the last one, except in Japanese and Chinese, which name each.
        let (day, month, year) = if self.ymd {
            match (given(2), given(4)) {
                (false, _) => (0, 0, number(5)?),
                (true, false) => (0, number(5)?, number(2)?),
                (true, true) => (number(5)?, number(4)?, number(2)?),
            }
        } else if !self.dmy {
            (number(4)?, number(2)?, number(5)?)
        } else if given(4) {
            (number(2)?, number(4)?, number(5)?)
        } else {
            (0, number(2)?, number(5)?)
        };
        // Maybe a slash year, not a month (1722/3 is March).
        let (long, short) = if self.ymd {
            (year, month)
        } else {
            (month, year)
        };
        if month > 12 && short == short_year(long + 1) {
            return Ok(SubDate {
                slash: true,
                ..SubDate::new(0, 0, long + 1)
            });
        }
        Ok(SubDate::new(day, month, year))
    }

    /// `match_calendar_newyear`, `match_newyear` and `match_calendar`: "(calendar, new year)", or one of them, taken out of the text.
    fn take_calendar(&self, text: &str) -> Result<(String, Calendar, NewYear), ParseError> {
        let p = &self.patterns;
        let mut text = text.to_owned();
        let (mut calendar, mut newyear) = (Calendar::Gregorian, NewYear::Jan1);
        let word = |caps: &Captures, i| group(caps, i).unwrap_or_default().to_owned();
        if let Some((caps, rest)) = take_out(&p.calny, &text) {
            calendar = self.calendar_to_int.meaning(&word(&caps, 2))?;
            newyear = self.newyear_to_int.meaning(&word(&caps, 3))?;
            text = rest;
        } else if let Some((caps, rest)) = take_out(&p.calny_iso, &text) {
            calendar = self.calendar_to_int.meaning(&word(&caps, 2))?;
            newyear = newyear_iso(&word(&caps, 3))?;
            text = rest;
        }
        if let Some((caps, rest)) = take_out(&p.ny, &text) {
            newyear = self.newyear_to_int.meaning(&word(&caps, 2))?;
            text = rest;
        } else if let Some((caps, rest)) = take_out(&p.ny_iso, &text) {
            newyear = newyear_iso(&word(&caps, 2))?;
            text = rest;
        }
        if let Some((caps, rest)) = take_out(&p.cal, &text) {
            calendar = self.calendar_to_int.meaning(&word(&caps, 2))?;
            text = rest;
        }
        Ok((text, calendar, newyear))
    }

    /// `match_quality`: the quality taken out of the text.
    fn take_quality(&self, text: String) -> Result<(String, Quality), ParseError> {
        match take_out(&self.patterns.qual, &text) {
            Some((caps, rest)) => {
                let word = group(&caps, 2).unwrap_or_default();
                Ok((rest, self.quality_to_int.meaning(word)?))
            }
            None => Ok((text, Quality::None)),
        }
    }

    /// `match_bce`: the text without its BCE mark, and whether it had one.
    fn take_bce(&self, text: &str) -> (String, bool) {
        match take_out(&self.patterns.bce_re, text) {
            Some((_, rest)) => (rest, true),
            None => (text.to_owned(), false),
        }
    }

    /// An end of a span or of a range, or the year of a quarter, which has its own BCE mark.
    fn parse_end(&self, text: &str, calendar: Calendar) -> Result<Option<SubDate>, ParseError> {
        let (text, bce) = self.take_bce(text);
        let date = self.parse_subdate(&text, calendar, calendar)?;
        // A mark without a date leaves an empty date.
        let date = date.or(text.is_empty().then_some(SubDate::EMPTY));
        Ok(date.map(|date| date.before_christ(bce)))
    }

    fn parse_ends(
        &self,
        modifier: Modifier,
        (start, stop): (&str, &str),
        calendar: Calendar,
    ) -> Result<Option<Reading>, ParseError> {
        let Some(start) = self.parse_end(start, calendar)? else {
            return Ok(None);
        };
        let stop = self.parse_end(stop, calendar)?;
        Ok(stop.map(|stop| Reading {
            modifier,
            start,
            stop: Some(stop),
        }))
    }

    /// `match_span`: "from … to …".
    fn match_span(&self, text: &str, calendar: Calendar) -> Result<Option<Reading>, ParseError> {
        let ends = match self.locale.match_span_groups(text) {
            Some(ends) => ends,
            None => ends_of(&self.patterns.span, text),
        };
        match ends {
            Some((start, stop)) => self.parse_ends(Modifier::Span, (&start, &stop), calendar),
            None => Ok(None),
        }
    }

    /// `match_range`: "between … and …".
    fn match_range(&self, text: &str, calendar: Calendar) -> Result<Option<Reading>, ParseError> {
        match ends_of(&self.patterns.range, text) {
            Some((start, stop)) => self.parse_ends(Modifier::Range, (&start, &stop), calendar),
            None => Ok(None),
        }
    }

    /// `match_quarter`: "Q1 1900" as a range of three months.
    fn match_quarter(&self, text: &str, calendar: Calendar) -> Result<Option<Reading>, ParseError> {
        let Some(caps) = self.patterns.quarter.captures(text) else {
            return Ok(None);
        };
        let quarter = self.get_int(Some(&caps["quarter"]))?;
        let year = self.parse_end(&caps["year"], calendar)?;
        // A day or a month is no year.
        let Some(year) = year.filter(|date| date.day == 0 && date.month == 0) else {
            return Ok(None);
        };
        // No quarter ends in February, so leap years do not matter.
        let last_day = if matches!(quarter, 1 | 4) { 31 } else { 30 };
        let day = |day, month| SubDate { day, month, ..year };
        Ok(Some(Reading {
            modifier: Modifier::Range,
            start: day(1, quarter * 3 - 2),
            stop: Some(day(last_day, quarter * 3)),
        }))
    }

    /// `match_modifier`: the modifier before the date, after it, or "about" for a date in angle brackets, and the date.
    fn match_modifier(
        &self,
        text: &str,
        calendar: Calendar,
    ) -> Result<Option<(Modifier, Option<SubDate>)>, ParseError> {
        let p = &self.patterns;
        let (words, word, date) = if let Some(caps) = p.modifier.captures(text) {
            (&self.modifier_to_int, group(&caps, 1), group(&caps, 2))
        } else if let Some(caps) =
            (p.modifier_after.captures(text)).filter(|_| !self.modifier_after_to_int.is_empty())
        {
            (
                &self.modifier_after_to_int,
                group(&caps, 2),
                group(&caps, 1),
            )
        } else if let Some(caps) = p.abt2.captures(text) {
            // Gramps parses "<…>" with the Gregorian parser, whatever the calendar.
            let date = group(&caps, 1).unwrap_or_default();
            let date = self.parse_subdate(date, Calendar::Gregorian, calendar)?;
            return Ok(Some((Modifier::About, date)));
        } else {
            return Ok(None);
        };
        let date = self.parse_subdate(date.unwrap_or_default(), calendar, calendar)?;
        let modifier = words.get(&word.unwrap_or_default().to_lowercase());
        Ok(Some((modifier.unwrap_or_default(), date)))
    }

    /// What the text says, or `None` when it is no date.
    fn read(&self, text: &str, calendar: Calendar) -> Result<Option<Reading>, ParseError> {
        if let Some((modifier, date)) = self.match_modifier(text, calendar)? {
            return Ok(date.map(|date| Reading::simple(modifier, date)));
        }
        // Gramps catches any exception here and keeps the text.
        let date = self.parse_subdate(text, calendar, calendar);
        let date = date
            .ok()
            .flatten()
            .or(text.is_empty().then_some(SubDate::EMPTY));
        Ok(date.map(|date| Reading::simple(Modifier::None, date)))
    }

    /// `set_date`: parse the text and set the date from it. Errors are those Gramps raises from `set_date`.
    pub fn set_date(&self, date: &mut Date, text: &str) -> Result<(), ParseError> {
        // Otherwise spaces can make it a bad date.
        let text = text.trim();
        date.set_text_value(text);
        let (text, calendar, newyear) = self.take_calendar(text)?;
        let (text, quality) = self.take_quality(text)?;

        let mut reading = None;
        for read in [Self::match_span, Self::match_range, Self::match_quarter] {
            if reading.is_none() {
                reading = read(self, &text, calendar)?;
            }
        }
        if reading.is_none() {
            let (text, bce) = self.take_bce(&text);
            reading = self.read(&text, calendar)?;
            match &mut reading {
                Some(reading) => reading.start = reading.start.before_christ(bce),
                None => date.set_as_text(text),
            }
        }
        if let Some(reading) = reading {
            date.set(SetArgs {
                quality: Some(quality),
                modifier: Some(reading.modifier),
                calendar: Some(calendar),
                value: Some(DateVal {
                    start: reading.start.dmy()?,
                    stop: reading.stop.map(SubDate::dmy).transpose()?,
                }),
                text: None,
                newyear,
            })?;
        }
        Ok(())
    }

    /// `set_date` as `_dateutils.set_date` calls it: a failure leaves the date as Gramps left it.
    pub fn set_date_or_text(&self, date: &mut Date, text: &str) {
        let _ = self.set_date(date, text);
    }

    /// `parse`: the date of the text; a text-only date when it cannot be read.
    pub fn parse(&self, text: &str) -> Date {
        let mut new_date = Date::new();
        if self.set_date(&mut new_date, text).is_err() {
            new_date.set_as_text(text);
        }
        new_date
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use saga_i18n::English;

    #[test]
    fn prefix_table_prefers_longer_names() {
        let p = DateParser::new("%m/%d/%Y", Arc::new(English));
        assert_eq!(p.month_to_int.get("ma"), Some(3));
        assert_eq!(p.month_to_int.get("mar"), Some(3));
        assert_eq!(p.month_to_int.get("may"), Some(5));
        assert_eq!(p.month_to_int.get("j"), Some(1));
        // Swedish names are mapped too.
        assert_eq!(p.month_to_int.get("mars"), Some(3));
        assert!(!p.ymd && !p.dmy);
    }

    /// Its months without a day count up to the month of the day added in 1712.
    #[test]
    fn the_swedish_calendar_ran_from_march_1700_to_february_1712() {
        let p = DateParser::new("%d/%m/%Y", Arc::new(English));
        for (text, exists) in [
            ("29 feb 1700 (swedish)", false),
            ("1 mar 1700 (swedish)", true),
            ("30 feb 1711 (swedish)", false),
            ("30 feb 1712 (swedish)", true),
            ("mar 1712 (swedish)", true),
            ("1 mar 1712 (swedish)", false),
        ] {
            let read = p.parse(text).get_modifier() != Modifier::TextOnly;
            assert_eq!(read, exists, "{text}");
        }
    }

    /// Nothing is left of the date that was there, not even where it sorted.
    #[test]
    fn a_text_that_is_no_date_replaces_the_date_before() {
        let p = DateParser::new("%d/%m/%Y", Arc::new(English));
        for text in ["nonsense", "before nonsense", "about 31 feb 1850"] {
            let mut date = Date::from_ymd(1850, 3, 12);
            p.set_date(&mut date, text).unwrap();
            assert_eq!(date.get_modifier(), Modifier::TextOnly, "{text}");
            assert_eq!(date.get_sort_value(), 0, "{text}");
        }
    }

    #[test]
    fn python_int() {
        assert_eq!(py_int(" 12"), Ok(12));
        assert_eq!(py_int("١٢"), Ok(12));
        assert!(py_int("").is_err());
    }
}
