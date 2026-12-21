//! Port of gramps/gen/datehandler/_dateparser.py
//!
//! `DateParser` turns text into a [`Date`]; text it cannot read becomes a text-only date. The base class parses English; languages change its tables and regular expressions.
//!
//! The regular expressions are those of Gramps, compiled with the `regex` crate, whose leftmost-first semantics give the same matches and groups as Python's `re` for these patterns (no back-references or look-arounds). Python `re.match` anchors at the start only: each pattern is wrapped in `^(?:…)`.

use std::collections::HashMap;
use std::sync::Arc;

use regex::{Captures, Regex, RegexBuilder};
use saga_i18n::Translation;

use crate::date::{
    Calendar, Date, DateError, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs, today,
};
use crate::datestrings::{DateStrings, SWEDISH_SV};
use saga_i18n::lexeme::Lexeme;

const MAX_DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const LEAP_DAYS: [i64; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// A parsed (day, month, year, slash), as the subparsers return it. The year is `None` where Gramps keeps Python `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubDate {
    pub day: i64,
    pub month: i64,
    pub year: Option<i64>,
    pub slash: bool,
}

impl SubDate {
    /// `Date.EMPTY`.
    pub const EMPTY: SubDate = SubDate {
        day: 0,
        month: 0,
        year: Some(0),
        slash: false,
    };

    fn new(day: i64, month: i64, year: i64, slash: bool) -> Self {
        Self {
            day,
            month,
            year: Some(year),
            slash,
        }
    }

    fn is_empty(self) -> bool {
        self == Self::EMPTY
    }

    /// The `Dmy` that `Date.set` receives. Gramps passes a `None` year on, and fails later with a `TypeError`; Saga reports that as [`ParseError::Python`].
    fn dmy(self) -> Result<Dmy, ParseError> {
        let year = self
            .year
            .ok_or_else(|| ParseError::Python("TypeError: year is None".to_owned()))?;
        Ok(Dmy::new(self.day, self.month, year, self.slash))
    }

    /// `invert_year`.
    fn invert_year(self) -> Self {
        Self {
            year: self.year.map(|y| -y),
            ..self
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

/// Python `calendar.isleap`.
fn isleap(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

/// `_max_days[month - 1]` with Python indexing: month 0 reads the last item, negative months count from the end, other months fail.
fn month_table(table: &[i64; 12], month: i64) -> Option<i64> {
    let index = month - 1;
    let index = if index < 0 { index + 12 } else { index };
    usize::try_from(index)
        .ok()
        .and_then(|i| table.get(i).copied())
}

/// `gregorian_valid`: a missing year (Python `None`) is invalid, as the `except` of Gramps makes it.
pub fn gregorian_valid(day: i64, month: i64, year: Option<i64>) -> bool {
    let Some(year) = year else { return false };
    if month > 12 {
        return false;
    }
    let table = if isleap(year) { &LEAP_DAYS } else { &MAX_DAYS };
    month_table(table, month).is_some_and(|max| day <= max)
}

/// `julian_valid`: a leap year every 4 years.
pub fn julian_valid(day: i64, month: i64, year: Option<i64>) -> bool {
    let Some(year) = year else { return false };
    if month > 12 {
        return false;
    }
    let table = if year.rem_euclid(4) == 0 {
        &LEAP_DAYS
    } else {
        &MAX_DAYS
    };
    month_table(table, month).is_some_and(|max| day <= max)
}

/// `swedish_valid`: the Swedish calendar ran from 1700-03-01 to 1712-02-30 (Julian). Gramps compares a missing year (Python `None`) with a tuple, which raises a `TypeError`.
pub fn swedish_valid(day: i64, month: i64, year: Option<i64>) -> Result<bool, ParseError> {
    let valid_j = julian_valid(day, month, year);
    let Some(year) = year else {
        return Err(ParseError::Python(
            "TypeError: '>=' not supported between instances of 'tuple' and 'tuple'".to_owned(),
        ));
    };
    let t = (year, month, day);
    if ((1700, 2, 29)..(1712, 3, 1)).contains(&t) {
        if t == (1712, 2, 30) {
            // The extra day inserted in 1712, not a valid Julian date.
            return Ok(true);
        }
        // The leap day of 1700 was skipped.
        return Ok(valid_j && t != (1700, 2, 29));
    }
    Ok(false)
}

/// `french_valid`: year 1 starts on 22 September 1792. Gramps compares a missing year (Python `None`) with 1, which raises a `TypeError`.
pub fn french_valid(_day: i64, _month: i64, year: Option<i64>) -> Result<bool, ParseError> {
    match year {
        Some(y) => Ok(y >= 1),
        None => Err(ParseError::Python(
            "TypeError: '<' not supported between instances of 'NoneType' and 'int'".to_owned(),
        )),
    }
}

/// A calendar check of `_dateparser.py`; an error stands for the Python exception it raises.
type Check = fn(i64, i64, Option<i64>) -> Result<bool, ParseError>;

fn gregorian_check(day: i64, month: i64, year: Option<i64>) -> Result<bool, ParseError> {
    Ok(gregorian_valid(day, month, year))
}

fn julian_check(day: i64, month: i64, year: Option<i64>) -> Result<bool, ParseError> {
    Ok(julian_valid(day, month, year))
}

/// A table of names to numbers that keeps insertion order, like a Python `dict`.
#[derive(Debug, Clone, Default)]
pub struct OrderedTable {
    keys: Vec<String>,
    map: HashMap<String, i64>,
}

impl OrderedTable {
    pub fn from_pairs(pairs: &[(&str, i64)]) -> Self {
        let mut table = Self::default();
        for (k, v) in pairs {
            table.insert((*k).to_owned(), *v);
        }
        table
    }

    pub fn insert(&mut self, key: String, value: i64) {
        if !self.map.contains_key(&key) {
            self.keys.push(key.clone());
        }
        self.map.insert(key, value);
    }

    pub fn get(&self, key: &str) -> Option<i64> {
        self.map.get(key).copied()
    }

    pub fn contains(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    pub fn keys(&self) -> &[String] {
        &self.keys
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

/// `_build_prefix_table`: add each month name, then each of its prefixes not already taken, longest names first.
fn build_prefix_table(month_to_int: &mut OrderedTable, month_variants: &[Vec<String>]) {
    // Full names first, without prefixes.
    let mut new = OrderedTable::default();
    for (i, variants) in month_variants.iter().enumerate() {
        for month in variants {
            new.insert(month.to_lowercase(), i64::try_from(i).unwrap_or(0));
        }
    }
    for key in new.keys() {
        month_to_int.insert(key.clone(), new.get(key).unwrap_or(0));
    }
    let mut months_sorted: Vec<String> = new.keys().to_vec();
    // Python sort(key=len, reverse=True) is stable and counts code points.
    months_sorted.sort_by_key(|m| std::cmp::Reverse(m.chars().count()));
    for m in months_sorted {
        let chars: Vec<char> = m.chars().collect();
        for prefixlen in (1..chars.len()).rev() {
            let mp: String = chars[..prefixlen].iter().collect();
            if mp.trim() != mp {
                continue;
            }
            if month_to_int.contains(&mp) {
                break;
            }
            let i = month_to_int.get(&m).unwrap_or(0);
            month_to_int.insert(mp, i);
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
    let text = text.trim();
    let mut value: i64 = 0;
    let mut any = false;
    for c in text.chars() {
        let digit = decimal_value(c).ok_or_else(|| {
            ParseError::Python(format!("ValueError: invalid literal for int(): '{text}'"))
        })?;
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(digit))
            .ok_or_else(|| ParseError::Python("OverflowError".to_owned()))?;
        any = true;
    }
    if !any {
        return Err(ParseError::Python(format!(
            "ValueError: invalid literal for int(): '{text}'"
        )));
    }
    Ok(value)
}

/// The value of a Unicode decimal digit (general category Nd), for the scripts whose digits form a block starting at zero.
fn decimal_value(c: char) -> Option<i64> {
    const ZEROS: [u32; 37] = [
        0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
        0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
        0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xAA50, 0xABF0, 0xFF10,
        0x104A0,
    ];
    let code = c as u32;
    ZEROS
        .iter()
        .find(|z| (**z..**z + 10).contains(&code))
        .map(|z| i64::from(code - z))
}

/// `_get_int`: 0 for a group that did not take part.
fn get_int(val: Option<&str>) -> Result<i64, ParseError> {
    val.map_or(Ok(0), py_int)
}

/// `re_longest_first`: an alternation of the keys, longest first, escaped.
pub fn re_longest_first(keys: &[String]) -> String {
    let mut keys: Vec<&String> = keys.iter().collect();
    keys.sort_by_key(|k| std::cmp::Reverse(k.chars().count()));
    format!(
        "({})",
        keys.iter()
            .map(|k| regex::escape(k))
            .collect::<Vec<_>>()
            .join("|")
    )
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
    pub text: Regex,
    pub text2: Regex,
    pub jtext: Regex,
    pub jtext2: Regex,
    pub ftext: Regex,
    pub ftext2: Regex,
    pub ptext: Regex,
    pub ptext2: Regex,
    pub itext: Regex,
    pub itext2: Regex,
    pub stext: Regex,
    pub stext2: Regex,
    pub numeric: Regex,
    pub iso: Regex,
    pub isotimestamp: Regex,
    pub rfc: Regex,
    pub today: Regex,
}

/// `DateParser`.
#[derive(Clone)]
pub struct DateParser {
    pub dhformat: String,
    pub ds: DateStrings,
    /// `DateParser.month_to_int`, the dictionary of the base class: the prefix tables are built in it. Gramps binds `swedish_to_int` to the same dictionary. A language that defines its own `month_to_int` puts it in `own`.
    pub month_to_int: OrderedTable,
    /// `DateParser.hebrew_to_int`, and so on: the base class dictionaries, which receive the prefix tables.
    pub hebrew_to_int: OrderedTable,
    pub french_to_int: OrderedTable,
    pub islamic_to_int: OrderedTable,
    pub persian_to_int: OrderedTable,
    pub calendar_to_int: OrderedTable,
    pub modifier_to_int: OrderedTable,
    pub modifier_after_to_int: OrderedTable,
    pub quality_to_int: OrderedTable,
    pub newyear_to_int: OrderedTable,
    pub bce: Vec<String>,
    pub today: Vec<String>,
    pub dmy: bool,
    pub ymd: bool,
    pub ddmy: bool,
    /// `_dhformat_parse`: reads the order of day, month and year in `dhformat`. A language's `dhformat_changed` may replace it (Icelandic reads four fields).
    pub dhformat_parse: Regex,
    pub patterns: Patterns,
    /// The tables a language subclass defines as its own class attributes, which `self.<table>` then reads instead of the base class dictionary.
    pub own: OwnTables,
    locale: Arc<dyn ParserLocale>,
}

impl std::fmt::Debug for DateParser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DateParser")
            .field("dhformat", &self.dhformat)
            .finish_non_exhaustive()
    }
}

/// Tables a language subclass of `DateParser` defines as class attributes of its own (`month_to_int = {…}` in `_date_de.py`, for instance). Python then reads them through `self`, while `__init_prefix_tables` keeps writing to the base class dictionaries.
#[derive(Debug, Clone, Default)]
pub struct OwnTables {
    pub month_to_int: Option<OrderedTable>,
    pub hebrew_to_int: Option<OrderedTable>,
    pub french_to_int: Option<OrderedTable>,
    pub islamic_to_int: Option<OrderedTable>,
    pub persian_to_int: Option<OrderedTable>,
    pub calendar_to_int: Option<OrderedTable>,
}

/// `_rfc_mons_to_int`.
const RFC_MONS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const RFC_DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// Which month table a calendar parser reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MonthMap {
    Gregorian,
    /// `swedish_to_int`, the base class `month_to_int`.
    Swedish,
    Hebrew,
    French,
    Islamic,
    Persian,
}

/// What a language subclass of Gramps `DateParser` changes. Each hook has an empty default, which is the English base class.
pub trait ParserLocale: Send + Sync {
    /// The class attributes the subclass redefines (`modifier_to_int`, `quality_to_int`, `bce`…). Tables that shadow a base class dictionary go in `parser.own`.
    fn class_tables(&self, _parser: &mut DateParser) {}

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
            month_to_int: OrderedTable::default(),
            hebrew_to_int: OrderedTable::from_pairs(&[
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
            french_to_int: OrderedTable::from_pairs(&[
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
            islamic_to_int: OrderedTable::from_pairs(&[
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
            persian_to_int: OrderedTable::default(),
            calendar_to_int: OrderedTable::default(),
            modifier_to_int: OrderedTable::from_pairs(&[
                ("before", Modifier::Before as i64),
                ("bef", Modifier::Before as i64),
                ("bef.", Modifier::Before as i64),
                ("after", Modifier::After as i64),
                ("aft", Modifier::After as i64),
                ("aft.", Modifier::After as i64),
                ("about", Modifier::About as i64),
                ("abt.", Modifier::About as i64),
                ("abt", Modifier::About as i64),
                ("circa", Modifier::About as i64),
                ("c.", Modifier::About as i64),
                ("around", Modifier::About as i64),
                ("from", Modifier::From as i64),
                ("to", Modifier::To as i64),
            ]),
            modifier_after_to_int: OrderedTable::default(),
            quality_to_int: OrderedTable::from_pairs(&[
                ("estimated", Quality::Estimated as i64),
                ("est.", Quality::Estimated as i64),
                ("est", Quality::Estimated as i64),
                ("calc.", Quality::Calculated as i64),
                ("calc", Quality::Calculated as i64),
                ("calculated", Quality::Calculated as i64),
            ]),
            newyear_to_int: OrderedTable::from_pairs(&[
                ("jan1", 0),
                ("mar1", 1),
                ("mar25", 2),
                ("sep1", 3),
            ]),
            bce: ["B.C.E.", "B.C.E", "BCE", "B.C.", "B.C", "BC"]
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            today: vec!["$T".to_owned()],
            dmy: true,
            ymd: false,
            ddmy: false,
            dhformat_parse: Regex::new(r"^(?:.*%(\S).*%(\S).*%(\S).*)")
                .unwrap_or_else(|_| unreachable!("fixed pattern")),
            patterns: Self::placeholder_patterns(),
            ds,
            own: OwnTables::default(),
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
            let g: Vec<&str> = (1..caps.len()).filter_map(|i| group(&caps, i)).collect();
            // The four-item tuples match only where `dhformat_changed` reads four fields (Icelandic).
            parser.ddmy = g == ["a", "e", "b", "y"];
            parser.dmy = g == ["d", "m", "y"]
                || g == ["e", "m", "y"]
                || g == ["d", "b", "y"]
                || g == ["a", "e", "b", "y"];
            parser.ymd = g == ["y", "m", "d"] || g == ["y", "b", "d"];
        } else {
            parser.dmy = true;
            parser.ymd = false;
            parser.ddmy = false;
        }
        parser
    }

    /// `self.month_to_int`: the language's own table, or the base class dictionary.
    pub fn month_to_int_view(&self) -> &OrderedTable {
        self.own.month_to_int.as_ref().unwrap_or(&self.month_to_int)
    }

    /// `self.hebrew_to_int`.
    pub fn hebrew_to_int_view(&self) -> &OrderedTable {
        self.own
            .hebrew_to_int
            .as_ref()
            .unwrap_or(&self.hebrew_to_int)
    }

    /// `self.french_to_int`.
    pub fn french_to_int_view(&self) -> &OrderedTable {
        self.own
            .french_to_int
            .as_ref()
            .unwrap_or(&self.french_to_int)
    }

    /// `self.islamic_to_int`.
    pub fn islamic_to_int_view(&self) -> &OrderedTable {
        self.own
            .islamic_to_int
            .as_ref()
            .unwrap_or(&self.islamic_to_int)
    }

    /// `self.persian_to_int`.
    pub fn persian_to_int_view(&self) -> &OrderedTable {
        self.own
            .persian_to_int
            .as_ref()
            .unwrap_or(&self.persian_to_int)
    }

    /// `self.calendar_to_int`.
    pub fn calendar_to_int_view(&self) -> &OrderedTable {
        self.own
            .calendar_to_int
            .as_ref()
            .unwrap_or(&self.calendar_to_int)
    }

    /// `self._get_int`, which a language may override.
    pub fn get_int(&self, val: Option<&str>) -> Result<i64, ParseError> {
        self.locale.get_int(val)
    }

    fn placeholder_patterns() -> Patterns {
        let r = || Regex::new("$^").unwrap_or_else(|_| unreachable!("fixed pattern"));
        Patterns {
            bce_re: r(),
            cal: r(),
            calny: r(),
            calny_iso: r(),
            ny: r(),
            ny_iso: r(),
            qual: r(),
            span: r(),
            range: r(),
            quarter: r(),
            modifier: r(),
            modifier_after: r(),
            abt2: r(),
            text: r(),
            text2: r(),
            jtext: r(),
            jtext2: r(),
            ftext: r(),
            ftext2: r(),
            ptext: r(),
            ptext2: r(),
            itext: r(),
            itext2: r(),
            stext: r(),
            stext2: r(),
            numeric: r(),
            iso: r(),
            isotimestamp: r(),
            rfc: r(),
            today: r(),
        }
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
        let single = |table: &[Lexeme]| -> Vec<Vec<Lexeme>> {
            table.iter().map(|l| vec![l.clone()]).collect()
        };
        let calendars: Vec<Vec<Lexeme>> = ds
            .calendar
            .iter()
            .map(|c| vec![Lexeme::plain(c.clone())])
            .collect();
        build_prefix_table(&mut self.month_to_int, &generate_variants(&gregorian));
        build_prefix_table(
            &mut self.hebrew_to_int,
            &generate_variants(&single(&ds.hebrew)),
        );
        build_prefix_table(
            &mut self.french_to_int,
            &generate_variants(&single(&ds.french)),
        );
        build_prefix_table(
            &mut self.islamic_to_int,
            &generate_variants(&single(&ds.islamic)),
        );
        build_prefix_table(
            &mut self.persian_to_int,
            &generate_variants(&single(&ds.persian)),
        );
        build_prefix_table(&mut self.calendar_to_int, &generate_variants(&calendars));
    }

    /// `init_strings`: compile the regular expressions from the tables.
    pub fn init_strings(&self, t: &dyn Translation) -> Patterns {
        let rfc_mon_str = format!("({})", RFC_MONS.join("|"));
        let rfc_day_str = format!("({})", RFC_DAYS.join("|"));
        let bce_str = re_longest_first(&self.bce);
        let qual_str = re_longest_first(self.quality_to_int.keys());
        let mod_str = re_longest_first(self.modifier_to_int.keys());
        let mod_after_str = re_longest_first(self.modifier_after_to_int.keys());
        let mon_str = re_longest_first(self.month_to_int_view().keys());
        let jmon_str = re_longest_first(self.hebrew_to_int_view().keys());
        let fmon_str = re_longest_first(self.french_to_int_view().keys());
        let pmon_str = re_longest_first(self.persian_to_int_view().keys());
        let imon_str = re_longest_first(self.islamic_to_int_view().keys());
        // `swedish_to_int` is the base class `month_to_int`; no language redefines it.
        let smon_str = re_longest_first(self.month_to_int.keys());
        let cal_str = re_longest_first(self.calendar_to_int_view().keys());
        let ny_str = re_longest_first(self.newyear_to_int.keys());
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
            text: re_match(
                &format!(r"{mon_str}\.?(\s+\d+)?\s*,?\s+((\d+)(/\d+)?)?\s*$"),
                i,
            ),
            // This one has the (possibly slashed) year at the end of the string.
            text2: re_match(&format!(r"(\d+)?\s+?{mon_str}\.?\s*((\d+)(/\d+)?)?\s*$"), i),
            jtext: re_match(
                &format!(r"{jmon_str}\s+(\d+)?\s*,?\s*((\d+)(/\d+)?)?\s*$"),
                i,
            ),
            jtext2: re_match(&format!(r"(\d+)?\s+?{jmon_str}\s*((\d+)(/\d+)?)?\s*$"), i),
            ftext: re_match(
                &format!(r"{fmon_str}\s+(\d+)?\s*,?\s*((\d+)(/\d+)?)?\s*$"),
                i,
            ),
            ftext2: re_match(&format!(r"(\d+)?\s+?{fmon_str}\s*((\d+)(/\d+)?)?\s*$"), i),
            ptext: re_match(
                &format!(r"{pmon_str}\s+(\d+)?\s*,?\s*((\d+)(/\d+)?)?\s*$"),
                i,
            ),
            ptext2: re_match(&format!(r"(\d+)?\s+?{pmon_str}\s*((\d+)(/\d+)?)?\s*$"), i),
            itext: re_match(
                &format!(r"{imon_str}\s+(\d+)?\s*,?\s*((\d+)(/\d+)?)?\s*$"),
                i,
            ),
            itext2: re_match(&format!(r"(\d+)?\s+?{imon_str}\s*((\d+)(/\d+)?)?\s*$"), i),
            stext: re_match(
                &format!(r"{smon_str}\.?\s+(\d+)?\s*,?\s*((\d+)(/\d+)?)?\s*$"),
                i,
            ),
            stext2: re_match(
                &format!(r"(\d+)?\s+?{smon_str}\.?\s*((\d+)(/\d+)?)?\s*$"),
                i,
            ),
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

    fn map(&self, which: MonthMap) -> &OrderedTable {
        match which {
            MonthMap::Gregorian => self.month_to_int_view(),
            MonthMap::Swedish => &self.month_to_int,
            MonthMap::Hebrew => self.hebrew_to_int_view(),
            MonthMap::French => self.french_to_int_view(),
            MonthMap::Islamic => self.islamic_to_int_view(),
            MonthMap::Persian => self.persian_to_int_view(),
        }
    }

    /// `self.parser[cal](text)`.
    fn parse_for(&self, cal: Calendar, text: &str) -> Result<SubDate, ParseError> {
        let p = &self.patterns;
        match cal {
            Calendar::Gregorian => self.parse_calendar(
                text,
                &p.text,
                &p.text2,
                MonthMap::Gregorian,
                Some(gregorian_check),
            ),
            Calendar::Julian => self.parse_calendar(
                text,
                &p.text,
                &p.text2,
                MonthMap::Gregorian,
                Some(julian_check),
            ),
            Calendar::Hebrew => {
                self.parse_calendar(text, &p.jtext, &p.jtext2, MonthMap::Hebrew, None)
            }
            Calendar::French => self.parse_calendar(
                text,
                &p.ftext,
                &p.ftext2,
                MonthMap::French,
                Some(french_valid),
            ),
            Calendar::Persian => {
                self.parse_calendar(text, &p.ptext, &p.ptext2, MonthMap::Persian, None)
            }
            Calendar::Islamic => {
                self.parse_calendar(text, &p.itext, &p.itext2, MonthMap::Islamic, None)
            }
            Calendar::Swedish => self.parse_calendar(
                text,
                &p.stext,
                &p.stext2,
                MonthMap::Swedish,
                Some(swedish_valid),
            ),
        }
    }

    fn month_of(&self, which: MonthMap, name: Option<&str>) -> Result<i64, ParseError> {
        match name {
            None => Ok(0),
            Some(name) => {
                let key = name.to_lowercase();
                self.map(which)
                    .get(&key)
                    .ok_or_else(|| ParseError::Python(format!("KeyError: '{key}'")))
            }
        }
    }

    /// `_parse_calendar`.
    fn parse_calendar(
        &self,
        text: &str,
        regex1: &Regex,
        regex2: &Regex,
        mmap: MonthMap,
        check: Option<Check>,
    ) -> Result<SubDate, ParseError> {
        let lower = text.to_lowercase();
        if let Some(caps) = regex1.captures(&lower) {
            // 'month-name day year' or 'month-name year'.
            let g = |i| group(&caps, i);
            let m = self.month_of(mmap, g(1))?;
            let (d, y, s) = if g(3).is_none() {
                (0, self.get_int(g(2))?, false)
            } else if g(5).is_some() {
                // Full year + 1: a slash year.
                (
                    self.get_int(g(2))?,
                    py_int(g(4).unwrap_or_default())? + 1,
                    true,
                )
            } else {
                (
                    self.get_int(g(2))?,
                    py_int(g(4).unwrap_or_default())?,
                    false,
                )
            };
            let value = SubDate::new(d, m, y, s);
            if s && julian_valid(d, m, Some(y)) {
                // A slash year.
            } else if let Some(check) = check {
                if !check(d, m, Some(y))? {
                    return Ok(SubDate::EMPTY);
                }
            }
            return Ok(value);
        }

        if let Some(caps) = regex2.captures(&lower) {
            // 'day month-name year' or 'year month-name day'.
            let g = |i| group(&caps, i);
            let (d, m, y, s);
            if self.ymd {
                m = self.month_of(mmap, g(4))?;
                d = self.get_int(g(5))?;
                if g(1).is_none() {
                    y = None;
                    s = false;
                } else if g(3).is_some() {
                    y = Some(py_int(g(2).unwrap_or_default())? + 1);
                    s = true;
                } else {
                    y = Some(py_int(g(2).unwrap_or_default())?);
                    s = false;
                }
            } else {
                m = self.month_of(mmap, g(2))?;
                d = self.get_int(g(1))?;
                if g(3).is_none() {
                    y = None;
                    s = false;
                } else if g(5).is_some() {
                    y = Some(py_int(g(4).unwrap_or_default())? + 1);
                    s = true;
                } else {
                    y = Some(py_int(g(4).unwrap_or_default())?);
                    s = false;
                }
            }
            let value = SubDate {
                day: d,
                month: m,
                year: y,
                slash: s,
            };
            if let Some(check) = check {
                if !check(d, m, y)? {
                    return Ok(SubDate::EMPTY);
                }
            }
            return Ok(value);
        }
        Ok(SubDate::EMPTY)
    }

    /// `_parse_subdate`: only the date part. `subparser` is the calendar whose parser to use, Gregorian by default; `cal` is the calendar for "today".
    fn parse_subdate(
        &self,
        text: &str,
        subparser: Option<Calendar>,
        cal: Option<Calendar>,
    ) -> Result<SubDate, ParseError> {
        let subparser = subparser.unwrap_or(Calendar::Gregorian);
        let check: Option<Check> = match subparser {
            Calendar::Gregorian => Some(gregorian_check),
            Calendar::Julian => Some(julian_check),
            Calendar::Swedish => Some(swedish_valid),
            Calendar::French => Some(french_valid),
            _ => None,
        };

        let value = self.parse_for(subparser, text)?;
        if !value.is_empty() {
            return Ok(value);
        }
        let p = &self.patterns;

        if let Some(caps) = p.iso.captures(text) {
            let g = |i| group(&caps, i);
            let y = self.get_int(g(1))?;
            let m = self.get_int(g(4))?;
            let d = self.get_int(g(6))?;
            if g(3).is_some_and(|s| !s.is_empty()) && julian_valid(d, m, Some(y + 1)) {
                // A slash year.
                return Ok(SubDate::new(d, m, y + 1, true));
            }
            if check.map_or(Ok(true), |c| c(d, m, Some(y)))? {
                return Ok(SubDate::new(d, m, y, false));
            }
            return Ok(SubDate::EMPTY);
        }

        // Database datetime format, as in MSSQL: YYYYMMDD HH:MM:SS, YYYYMMDD or YYYYMMDDHHMMSS.
        if let Some(caps) = p.isotimestamp.captures(text) {
            let g = |i| group(&caps, i);
            let y = self.get_int(g(1))?;
            let m = self.get_int(g(2))?;
            let d = self.get_int(g(3))?;
            let Some(check) = check else {
                // Gramps calls `check` unconditionally here, which fails when it is None.
                return Err(ParseError::Python(
                    "TypeError: 'NoneType' object is not callable".to_owned(),
                ));
            };
            return Ok(if check(d, m, Some(y))? {
                SubDate::new(d, m, y, false)
            } else {
                SubDate::EMPTY
            });
        }

        if let Some(caps) = p.rfc.captures(text) {
            let g = |i| group(&caps, i);
            let d = self.get_int(g(3))?;
            let m = g(4)
                .and_then(|mon| RFC_MONS.iter().position(|x| *x == mon))
                .map_or(0, |i| i64::try_from(i + 1).unwrap_or(0));
            let y = self.get_int(g(5))?;
            if let Some(check) = check {
                if !check(d, m, Some(y))? {
                    return Ok(SubDate::EMPTY);
                }
            }
            return Ok(SubDate::new(d, m, y, false));
        }

        if let Some(caps) = p.numeric.captures(text) {
            let mut groups: Vec<Option<&str>> = (1..caps.len()).map(|i| group(&caps, i)).collect();
            // Gramps compares with five Nones: a pattern with more groups (Icelandic) never returns here.
            if groups.len() == 5 && groups.iter().all(Option::is_none) {
                return Ok(SubDate::EMPTY);
            }
            if self.ddmy {
                // Icelandic: ignore the day of the week at the start.
                groups.remove(0);
            }
            // Python would raise an IndexError on a shorter tuple; no Gramps pattern has fewer than five groups.
            groups.resize(groups.len().max(5), None);
            let (d, m, y);
            if self.ymd {
                // '1789' and ymd: an incomplete date.
                if groups[1].is_none() {
                    y = self.get_int(groups[4])?;
                    m = 0;
                    d = 0;
                } else if groups[3].is_none() {
                    y = self.get_int(groups[1])?;
                    m = self.get_int(groups[4])?;
                    d = 0;
                } else {
                    y = self.get_int(groups[1])?;
                    m = self.get_int(groups[3])?;
                    d = self.get_int(groups[4])?;
                }
                if m > 12 {
                    // Maybe a slash year, not a month (1722/3 is March).
                    let modyear = if y.rem_euclid(100) == 99 {
                        (y + 1).rem_euclid(1000)
                    } else if y.rem_euclid(10) == 9 {
                        (y + 1).rem_euclid(100)
                    } else {
                        (y + 1).rem_euclid(10)
                    };
                    if m == modyear {
                        return Ok(SubDate::new(0, 0, y + 1, true));
                    }
                }
            } else {
                y = self.get_int(groups[4])?;
                if self.dmy {
                    if groups[3].is_none() {
                        m = self.get_int(groups[1])?;
                        d = 0;
                    } else {
                        m = self.get_int(groups[3])?;
                        d = self.get_int(groups[1])?;
                    }
                } else {
                    m = self.get_int(groups[1])?;
                    d = self.get_int(groups[3])?;
                }
                if m > 12 {
                    // Maybe a slash year, not a month.
                    let modyear = if m.rem_euclid(100) == 99 {
                        (m + 1).rem_euclid(1000)
                    } else if m.rem_euclid(10) == 9 {
                        (m + 1).rem_euclid(100)
                    } else {
                        (m + 1).rem_euclid(10)
                    };
                    if y == modyear {
                        return Ok(SubDate::new(0, 0, m + 1, true));
                    }
                }
            }
            if let Some(check) = check {
                if !check(d, m, Some(y))? {
                    return Ok(SubDate::EMPTY);
                }
            }
            return Ok(SubDate::new(d, m, y, false));
        }

        if p.today.is_match(text) {
            let mut today = today();
            if let Some(cal) = cal {
                today.convert_calendar(cal, true);
            }
            let (d, m, y, s) = today.get_dmy_slash();
            return Ok(SubDate::new(d, m, y, s));
        }

        Ok(SubDate::EMPTY)
    }

    /// `match_calendar`: the calendar in parentheses, removed from the text.
    fn match_calendar(
        &self,
        text: String,
        cal: Calendar,
    ) -> Result<(String, Calendar), ParseError> {
        if let Some(caps) = self.patterns.cal.captures(&text) {
            let code = self.calendar_code(group(&caps, 2))?;
            let rest = format!(
                "{}{}",
                group(&caps, 1).unwrap_or_default(),
                group(&caps, 3).unwrap_or_default()
            );
            return Ok((rest, code));
        }
        Ok((text, cal))
    }

    fn calendar_code(&self, name: Option<&str>) -> Result<Calendar, ParseError> {
        let key = name.unwrap_or_default().to_lowercase();
        let code = self
            .calendar_to_int_view()
            .get(&key)
            .ok_or_else(|| ParseError::Python(format!("KeyError: '{key}'")))?;
        Calendar::from_code(code).map_err(ParseError::Date)
    }

    fn newyear_code(&self, name: Option<&str>) -> Result<NewYear, ParseError> {
        let key = name.unwrap_or_default().to_lowercase();
        let code = self
            .newyear_to_int
            .get(&key)
            .ok_or_else(|| ParseError::Python(format!("KeyError: '{key}'")))?;
        Ok(NewYear::from_code(code))
    }

    fn newyear_iso(text: Option<&str>) -> Result<NewYear, ParseError> {
        let parts: Vec<&str> = text.unwrap_or_default().split('-').collect();
        Ok(NewYear::MonthDay(
            py_int(parts[0])?,
            py_int(parts.get(1).copied().unwrap_or_default())?,
        ))
    }

    /// `match_calendar_newyear`: "(calendar, new year)" removed from the text.
    fn match_calendar_newyear(
        &self,
        text: String,
        cal: Calendar,
        newyear: NewYear,
    ) -> Result<(String, Calendar, NewYear), ParseError> {
        let p = &self.patterns;
        if let Some(caps) = p.calny.captures(&text) {
            let cal = self.calendar_code(group(&caps, 2))?;
            let ny = self.newyear_code(group(&caps, 3))?;
            let rest = format!(
                "{}{}",
                group(&caps, 1).unwrap_or_default(),
                group(&caps, 4).unwrap_or_default()
            );
            return Ok((rest, cal, ny));
        }
        if let Some(caps) = p.calny_iso.captures(&text) {
            let cal = self.calendar_code(group(&caps, 2))?;
            let ny = Self::newyear_iso(group(&caps, 3))?;
            let rest = format!(
                "{}{}",
                group(&caps, 1).unwrap_or_default(),
                group(&caps, 4).unwrap_or_default()
            );
            return Ok((rest, cal, ny));
        }
        Ok((text, cal, newyear))
    }

    /// `match_newyear`: "(new year)" removed from the text.
    fn match_newyear(
        &self,
        text: String,
        newyear: NewYear,
    ) -> Result<(String, NewYear), ParseError> {
        let p = &self.patterns;
        if let Some(caps) = p.ny.captures(&text) {
            let ny = self.newyear_code(group(&caps, 2))?;
            let rest = format!(
                "{}{}",
                group(&caps, 1).unwrap_or_default(),
                group(&caps, 3).unwrap_or_default()
            );
            return Ok((rest, ny));
        }
        if let Some(caps) = p.ny_iso.captures(&text) {
            let ny = Self::newyear_iso(group(&caps, 2))?;
            let rest = format!(
                "{}{}",
                group(&caps, 1).unwrap_or_default(),
                group(&caps, 3).unwrap_or_default()
            );
            return Ok((rest, ny));
        }
        Ok((text, newyear))
    }

    /// `match_quality`: the quality removed from the text.
    fn match_quality(&self, text: String, qual: Quality) -> Result<(String, Quality), ParseError> {
        if let Some(caps) = self.patterns.qual.captures(&text) {
            let key = group(&caps, 2).unwrap_or_default().to_lowercase();
            let code = self
                .quality_to_int
                .get(&key)
                .ok_or_else(|| ParseError::Python(format!("KeyError: '{key}'")))?;
            let rest = format!(
                "{}{}",
                group(&caps, 1).unwrap_or_default(),
                group(&caps, 3).unwrap_or_default()
            );
            return Ok((rest, Quality::from_code(code)?));
        }
        Ok((text, qual))
    }

    #[allow(clippy::too_many_arguments)]
    fn set_compound(
        &self,
        date: &mut Date,
        qual: Quality,
        modifier: Modifier,
        cal: Calendar,
        start: SubDate,
        stop: SubDate,
        ny: NewYear,
    ) -> Result<(), ParseError> {
        let start = start.dmy()?;
        let stop = stop.dmy()?;
        date.set(SetArgs {
            quality: Some(qual),
            modifier: Some(modifier),
            calendar: Some(cal),
            value: Some(DateVal {
                start,
                stop: Some(stop),
            }),
            text: None,
            newyear: ny,
        })?;
        Ok(())
    }

    fn set_simple(
        &self,
        date: &mut Date,
        qual: Quality,
        modifier: Modifier,
        cal: Calendar,
        value: SubDate,
        ny: NewYear,
    ) -> Result<(), ParseError> {
        let start = value.dmy()?;
        date.set(SetArgs {
            quality: Some(qual),
            modifier: Some(modifier),
            calendar: Some(cal),
            value: Some(DateVal { start, stop: None }),
            text: None,
            newyear: ny,
        })?;
        Ok(())
    }

    /// The two halves of a span or range: each parsed after its BCE mark is removed; `None` when one does not parse.
    fn compound_halves(
        &self,
        start_text: &str,
        stop_text: &str,
        cal: Calendar,
    ) -> Result<Option<(SubDate, SubDate)>, ParseError> {
        let (text1, bc1) = self.match_bce(start_text.to_owned());
        let mut start = self.parse_subdate(&text1, Some(cal), Some(cal))?;
        if start.is_empty() && !text1.is_empty() {
            return Ok(None);
        }
        if bc1 {
            start = start.invert_year();
        }
        let (text2, bc2) = self.match_bce(stop_text.to_owned());
        let mut stop = self.parse_subdate(&text2, Some(cal), Some(cal))?;
        if stop.is_empty() && !text2.is_empty() {
            return Ok(None);
        }
        if bc2 {
            stop = stop.invert_year();
        }
        Ok(Some((start, stop)))
    }

    /// `match_span`: "from … to …".
    fn match_span(
        &self,
        text: &str,
        cal: Calendar,
        ny: NewYear,
        qual: Quality,
        date: &mut Date,
    ) -> Result<bool, ParseError> {
        let (start_text, stop_text) = match self.locale.match_span_groups(text) {
            Some(Some(groups)) => groups,
            Some(None) => return Ok(false),
            None => {
                let Some(caps) = self.patterns.span.captures(text) else {
                    return Ok(false);
                };
                (
                    caps.name("start").map_or("", |m| m.as_str()).to_owned(),
                    caps.name("stop").map_or("", |m| m.as_str()).to_owned(),
                )
            }
        };
        let Some((start, stop)) = self.compound_halves(&start_text, &stop_text, cal)? else {
            return Ok(false);
        };
        self.set_compound(date, qual, Modifier::Span, cal, start, stop, ny)?;
        Ok(true)
    }

    /// `match_range`: "between … and …".
    fn match_range(
        &self,
        text: &str,
        cal: Calendar,
        ny: NewYear,
        qual: Quality,
        date: &mut Date,
    ) -> Result<bool, ParseError> {
        let Some(caps) = self.patterns.range.captures(text) else {
            return Ok(false);
        };
        let start_text = caps.name("start").map_or("", |m| m.as_str());
        let stop_text = caps.name("stop").map_or("", |m| m.as_str());
        let Some((start, stop)) = self.compound_halves(start_text, stop_text, cal)? else {
            return Ok(false);
        };
        self.set_compound(date, qual, Modifier::Range, cal, start, stop, ny)?;
        Ok(true)
    }

    /// `match_quarter`: "Q1 1900" as a range of three months.
    fn match_quarter(
        &self,
        text: &str,
        cal: Calendar,
        ny: NewYear,
        qual: Quality,
        date: &mut Date,
    ) -> Result<bool, ParseError> {
        let Some(caps) = self.patterns.quarter.captures(text) else {
            return Ok(false);
        };
        let quarter = self.get_int(caps.name("quarter").map(|m| m.as_str()))?;
        let (year_text, bc) =
            self.match_bce(caps.name("year").map_or("", |m| m.as_str()).to_owned());
        let mut start = self.parse_subdate(&year_text, Some(cal), Some(cal))?;
        // Reject dates where the day or month is set.
        if (start.is_empty() && !year_text.is_empty()) || start.day != 0 || start.month != 0 {
            return Ok(false);
        }
        if bc {
            start = start.invert_year();
        }
        let stop_month = quarter * 3;
        // No quarter ends in February, so leap years do not matter.
        let stop_day = month_table(&MAX_DAYS, stop_month).unwrap_or(31);
        let first = SubDate {
            day: 1,
            month: stop_month - 2,
            ..start
        };
        let last = SubDate {
            day: stop_day,
            month: stop_month,
            ..start
        };
        self.set_compound(date, qual, Modifier::Range, cal, first, last, ny)?;
        Ok(true)
    }

    /// `match_bce`: the text without its BCE mark, and whether it had one.
    fn match_bce(&self, text: String) -> (String, bool) {
        if let Some(caps) = self.patterns.bce_re.captures(&text) {
            let rest = format!(
                "{}{}",
                group(&caps, 1).unwrap_or_default(),
                group(&caps, 3).unwrap_or_default()
            );
            return (rest, true);
        }
        (text, false)
    }

    /// `match_modifier`: a date with a modifier before it, after it, or in angle brackets ("about").
    #[allow(clippy::too_many_arguments)]
    fn match_modifier(
        &self,
        text: &str,
        cal: Calendar,
        ny: NewYear,
        qual: Quality,
        bc: bool,
        date: &mut Date,
    ) -> Result<bool, ParseError> {
        let p = &self.patterns;
        let apply =
            |date: &mut Date, start: SubDate, modifier: Modifier| -> Result<(), ParseError> {
                if start.is_empty() {
                    date.set_modifier(Modifier::TextOnly);
                    date.set_text_value(text);
                    Ok(())
                } else if bc {
                    self.set_simple(date, qual, modifier, cal, start.invert_year(), ny)
                } else {
                    self.set_simple(date, qual, modifier, cal, start, ny)
                }
            };
        // Modifiers before the date.
        if let Some(caps) = p.modifier.captures(text) {
            let start =
                self.parse_subdate(group(&caps, 2).unwrap_or_default(), Some(cal), Some(cal))?;
            let key = group(&caps, 1).unwrap_or_default().to_lowercase();
            let modifier = Modifier::from_code(self.modifier_to_int.get(&key).unwrap_or(0))?;
            apply(date, start, modifier)?;
            return Ok(true);
        }
        // Modifiers after the date.
        if !self.modifier_after_to_int.is_empty() {
            if let Some(caps) = p.modifier_after.captures(text) {
                let start =
                    self.parse_subdate(group(&caps, 1).unwrap_or_default(), Some(cal), Some(cal))?;
                let key = group(&caps, 2).unwrap_or_default().to_lowercase();
                let modifier =
                    Modifier::from_code(self.modifier_after_to_int.get(&key).unwrap_or(0))?;
                apply(date, start, modifier)?;
                return Ok(true);
            }
        }
        if let Some(caps) = p.abt2.captures(text) {
            // Gramps parses "<…>" with the Gregorian parser, whatever the calendar.
            let start = self.parse_subdate(group(&caps, 1).unwrap_or_default(), None, Some(cal))?;
            apply(date, start, Modifier::About)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// `set_date`: parse the text and set the date from it. Errors are those Gramps raises from `set_date`.
    pub fn set_date(&self, date: &mut Date, text: &str) -> Result<(), ParseError> {
        // Otherwise spaces can make it a bad date.
        let text = text.trim().to_owned();
        date.set_text_value(text.clone());
        let qual = Quality::None;
        let cal = Calendar::Gregorian;
        let newyear = NewYear::Jan1;

        let (text, cal, newyear) = self.match_calendar_newyear(text, cal, newyear)?;
        let (text, newyear) = self.match_newyear(text, newyear)?;
        let (text, cal) = self.match_calendar(text, cal)?;
        let (text, qual) = self.match_quality(text, qual)?;

        if self.match_span(&text, cal, newyear, qual, date)? {
            return Ok(());
        }
        if self.match_range(&text, cal, newyear, qual, date)? {
            return Ok(());
        }
        if self.match_quarter(&text, cal, newyear, qual, date)? {
            return Ok(());
        }

        let (text, bc) = self.match_bce(text);
        if self.match_modifier(&text, cal, newyear, qual, bc, date)? {
            return Ok(());
        }

        // Gramps catches any exception here and keeps the text.
        let subdate = match self.parse_subdate(&text, Some(cal), Some(cal)) {
            Ok(subdate) if !(subdate.is_empty() && !text.is_empty()) => subdate,
            _ => {
                date.set_as_text(text);
                return Ok(());
            }
        };
        let subdate = if bc { subdate.invert_year() } else { subdate };
        self.set_simple(date, qual, Modifier::None, cal, subdate, newyear)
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

    #[test]
    fn python_int() {
        assert_eq!(py_int(" 12"), Ok(12));
        assert_eq!(py_int("١٢"), Ok(12));
        assert!(py_int("").is_err());
    }
}
