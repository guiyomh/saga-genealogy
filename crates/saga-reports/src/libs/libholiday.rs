//! Port of gramps/plugins/lib/libholiday.py
//!
//! [`HolidayTable`] gives the holidays of a country for a year, read from `holidays.xml`: [`HolidayTable::get_countries`], [`HolidayTable::load_holidays`], [`HolidayTable::get_holidays`]. `Holidays` (`_Holidays`) applies the rules of one country to a day (`check_date`): fixed dates (`*/12/25`), the n-th weekday of a month (`*/-1/mon/may`), expressions (`> easter(y)`, `> dst(y)[0]`), offsets in days or to a weekday, a workday or a weekend day (`-mon`, `sat`, `workday`), and `if` conditions.
//!
//! Deviations (`port/notes.md`, M8):
//! - Gramps reads every `holidays.xml` under its data directory and the user's plugin directory at run time. Saga embeds a copy of Gramps' `data/holidays.xml` (`crates/saga-reports/data/holidays.xml`, GPL as Gramps) with `include_str!`: Saga's crates cannot read `upstream/`, and a user's own `holidays.xml` is not read. The file is parsed by a small parser of the XML it uses (elements, attributes, comments and the five predefined entities) instead of expat.
//! - Gramps evaluates the `> expression` values and the `if` conditions with Python's `eval`. Saga evaluates the Python expressions of that grammar the file uses: integers, the names `y`, `m`, `d` and `date`, the functions of this module (`easter`, `julian_easter`, `passover`, `hanuka`, `dst`, `dow`, `cmp`), `date.weekday()`, `date.year`/`month`/`day`, indexing, unary `-`, `+ - * // %`, comparisons (chained), `and`, `or` and `not`. Another expression is a [`HolidayError`], where Python might have evaluated it.
//! - Where Gramps raises (an invalid date, an index out of range, an unknown name), Saga returns a [`HolidayError`] naming the Python exception.
//!
//! Gramps' quirks are kept: a rule's `>` value is replaced by its result the first time it is checked (`rule["value"] = eval(...)`); a value with neither two nor three `/` (`easter(y)` without `>`, in Finland and Sweden) reuses the year, month and day of the rule checked before it on the same day.

use std::sync::OnceLock;

use saga_date::gcalendar::{gregorian_sdn, gregorian_ymd, hebrew_sdn};

use crate::tr;

/// `holidays.xml` of Gramps' data directory.
pub const HOLIDAYS_XML: &str = include_str!("../../data/holidays.xml");

/// An error Gramps raises while checking the rules, with the Python exception's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolidayError(pub String);

impl std::fmt::Display for HolidayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for HolidayError {}

fn error(kind: &str, message: impl std::fmt::Display) -> HolidayError {
    HolidayError(format!("{kind}: {message}"))
}

// ------------------------------------------------------------------------
// Support functions
// ------------------------------------------------------------------------

/// `g2iso(dow)`: Gramps' day of the week (Sunday is 1) as an ISO day of the week (Monday is 1).
pub fn g2iso(dow: i64) -> i64 {
    (dow + 5).rem_euclid(7) + 1
}

fn ymd_string((year, month, day): (i64, i64, i64)) -> String {
    format!("{year}/{month}/{day}")
}

/// `easter(year)`: "year/month/day" of Easter, by Oudin's algorithm.
pub fn easter(year: i64) -> String {
    let c = year.div_euclid(100);
    let n = year - 19 * year.div_euclid(19);
    let k = (c - 17).div_euclid(25);
    let mut i = c - c.div_euclid(4) - (c - k).div_euclid(3) + 19 * n + 15;
    i -= 30 * i.div_euclid(30);
    i -= i.div_euclid(28)
        * (1 - i.div_euclid(28) * 29_i64.div_euclid(i + 1) * (21 - n).div_euclid(11));
    let mut j = year + year.div_euclid(4) + i + 2 - c + c.div_euclid(4);
    j -= 7 * j.div_euclid(7);
    let l = i - j;
    let month = 3 + (l + 40).div_euclid(44);
    let day = l + 28 - 31 * month.div_euclid(4);
    ymd_string((year, month, day))
}

/// `julian_easter(year)`: "year/month/day" of the Orthodox Easter in the Gregorian calendar, by Meeus' algorithm (valid 1900–2099).
pub fn julian_easter(year: i64) -> String {
    let a = year.rem_euclid(4);
    let b = year.rem_euclid(7);
    let c = year.rem_euclid(19);
    let d = (19 * c + 15).rem_euclid(30);
    let e = (2 * a + 4 * b - d + 34).rem_euclid(7);
    let mut month = (d + e + 114).div_euclid(31);
    let mut day = (d + e + 114).rem_euclid(31) + 1;
    // The date is in the Julian calendar: add 13 days.
    day += 13;
    if month == 3 && day > 31 {
        day -= 31;
        month = 4;
    } else if month == 4 && day > 30 {
        day -= 30;
        month = 5;
    }
    ymd_string((year, month, day))
}

/// `passover(year)`: "year/month/day" of Passover (15 Nisan) in a Gregorian year.
pub fn passover(year: i64) -> String {
    ymd_string(gregorian_ymd(hebrew_sdn(year + 3760, 8, 15)))
}

/// `hanuka(year)`: "year/month/day" of the first day of Hanukkah (25 Kislev) in a Gregorian year.
pub fn hanuka(year: i64) -> String {
    ymd_string(gregorian_ymd(hebrew_sdn(year + 3761, 3, 25)))
}

/// `dst(year, area)`: the start and the end of daylight saving time, "year/month/day", in "us" (1976–2099) or "eu" (1996–2099). Python fails on another area (`UnboundLocalError`).
pub fn dst(year: i64, area: &str) -> Result<(String, String), HolidayError> {
    // `math.floor(x * 5 / 4)` of a positive or negative integer.
    let five_quarters = |x: i64| (x * 5).div_euclid(4);
    match area {
        "us" => {
            if year > 2006 {
                Ok((
                    ymd_string((year, 3, 14 - (1 + five_quarters(year)).rem_euclid(7))),
                    ymd_string((year, 11, 7 - (1 + five_quarters(year)).rem_euclid(7))),
                ))
            } else {
                Ok((
                    ymd_string((
                        year,
                        4,
                        (2 + 6 * year - year.div_euclid(4)).rem_euclid(7) + 1,
                    )),
                    ymd_string((year, 10, 31 - (five_quarters(year) + 1).rem_euclid(7))),
                ))
            }
        }
        "eu" => Ok((
            ymd_string((year, 3, 31 - (five_quarters(year) + 4).rem_euclid(7))),
            ymd_string((year, 10, 31 - (five_quarters(year) + 1).rem_euclid(7))),
        )),
        _ => Err(error(
            "UnboundLocalError",
            "cannot access local variable 'start'",
        )),
    }
}

/// `dow(y, m, d)`: the ISO day of the week (Monday is 1).
pub fn dow(y: i64, m: i64, d: i64) -> Result<i64, HolidayError> {
    Ok(PyDate::new(y, m, d)?.weekday() + 1)
}

/// `cmp(a, b)`: -1, 0 or 1.
pub fn cmp(a: i64, b: i64) -> i64 {
    i64::from(a > b) - i64::from(a < b)
}

// ------------------------------------------------------------------------
// datetime.date
// ------------------------------------------------------------------------

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if is_leap(year) => 29,
        _ => 28,
    }
}

/// A `datetime.date`, kept as its serial day number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PyDate {
    sdn: i64,
}

impl PyDate {
    /// `datetime.date(y, m, d)`: a `ValueError` out of its range.
    fn new(year: i64, month: i64, day: i64) -> Result<Self, HolidayError> {
        if !(1..=9999).contains(&year) {
            return Err(error("ValueError", format!("year {year} is out of range")));
        }
        if !(1..=12).contains(&month) {
            return Err(error("ValueError", "month must be in 1..12"));
        }
        if day < 1 || day > days_in_month(year, month) {
            return Err(error("ValueError", "day is out of range for month"));
        }
        Ok(PyDate {
            sdn: gregorian_sdn(year, month, day),
        })
    }

    fn ymd(self) -> (i64, i64, i64) {
        gregorian_ymd(self.sdn)
    }

    /// `fromordinal(toordinal() + days)`.
    fn add_days(self, days: i64) -> Self {
        PyDate {
            sdn: self.sdn + days,
        }
    }

    /// `weekday()`: Monday is 0.
    fn weekday(self) -> i64 {
        self.sdn.rem_euclid(7)
    }
}

// ------------------------------------------------------------------------
// _Element and _Xml2Obj
// ------------------------------------------------------------------------

/// `_Element`: a parsed XML element.
#[derive(Debug, Clone, Default)]
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Element>,
}

impl Element {
    fn get_attribute(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// `_Xml2Obj.parse`: the root element of a document of elements, attributes and comments.
fn parse_xml(text: &str) -> Element {
    let mut stack: Vec<Element> = vec![Element::default()];
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |i| &after[i + 3..]);
        } else if let Some(after) = rest.strip_prefix("<?") {
            rest = after.find("?>").map_or("", |i| &after[i + 2..]);
        } else if let Some(after) = rest.strip_prefix("</") {
            rest = after.find('>').map_or("", |i| &after[i + 1..]);
            if stack.len() > 1 {
                let element = stack.pop().expect("checked");
                stack.last_mut().expect("root").children.push(element);
            }
        } else {
            // The first `>` outside quotes: attribute values hold `>` (`value="> easter(y)"`).
            let mut quote = None;
            let end = rest
                .char_indices()
                .find(|&(_, c)| match quote {
                    Some(q) if c == q => {
                        quote = None;
                        false
                    }
                    Some(_) => false,
                    None if c == '"' || c == '\'' => {
                        quote = Some(c);
                        false
                    }
                    None => c == '>',
                })
                .map_or(rest.len(), |(i, _)| i);
            let tag = &rest[1..end];
            rest = rest.get(end + 1..).unwrap_or("");
            let (tag, empty) = match tag.strip_suffix('/') {
                Some(tag) => (tag, true),
                None => (tag, false),
            };
            let tag = tag.trim();
            let name_end = tag.find(char::is_whitespace).unwrap_or(tag.len());
            let mut element = Element {
                name: tag[..name_end].to_owned(),
                ..Element::default()
            };
            let mut attrs = &tag[name_end..];
            while let Some(eq) = attrs.find('=') {
                let key = attrs[..eq].trim().to_owned();
                let value_part = attrs[eq + 1..].trim_start();
                let Some(quote) = value_part.chars().next() else {
                    break;
                };
                let value_part = &value_part[1..];
                let close = value_part.find(quote).unwrap_or(value_part.len());
                element
                    .attributes
                    .push((key, unescape(&value_part[..close])));
                attrs = value_part.get(close + 1..).unwrap_or("");
            }
            if empty {
                stack.last_mut().expect("root").children.push(element);
            } else {
                stack.push(element);
            }
        }
    }
    while stack.len() > 1 {
        let element = stack.pop().expect("checked");
        stack.last_mut().expect("root").children.push(element);
    }
    stack
        .pop()
        .and_then(|doc| doc.children.into_iter().next())
        .unwrap_or_default()
}

/// The root element of the embedded `holidays.xml`.
fn holidays_root() -> &'static Element {
    static ROOT: OnceLock<Element> = OnceLock::new();
    ROOT.get_or_init(|| parse_xml(HOLIDAYS_XML))
}

// ------------------------------------------------------------------------
// HolidayTable
// ------------------------------------------------------------------------

/// `HolidayTable`: the holidays of a country for a year, by month and day.
#[derive(Debug, Clone)]
pub struct HolidayTable {
    /// `__holidays[month][day]`, months and days from 1.
    holidays: Vec<Vec<Vec<String>>>,
}

impl Default for HolidayTable {
    fn default() -> Self {
        Self::new()
    }
}

impl HolidayTable {
    /// `HolidayTable()`: an empty table.
    pub fn new() -> Self {
        HolidayTable {
            holidays: vec![vec![Vec::new(); 31]; 12],
        }
    }

    /// `get_countries`: the countries that have holidays, translated, in the order of the file. Gramps returns its class's own list, which `CalendarOptions` sorts and prefixes with "" in place; Saga returns a new list each time.
    pub fn get_countries(&self) -> Vec<String> {
        let mut countries: Vec<String> = Vec::new();
        for country_element in &holidays_root().children {
            if country_element.name == "country" {
                let country_name = country_element.get_attribute("name").unwrap_or_default();
                // Gramps tests the untranslated name against the translated list.
                if !countries.iter().any(|c| c == country_name) {
                    countries.push(tr(country_name));
                }
            }
        }
        countries
    }

    /// `load_holidays(year, country)`: the table of the holidays of `country` (a translated name, as [`Self::get_countries`] gives it) in `year`.
    pub fn load_holidays(&mut self, year: i64, country: &str) -> Result<(), HolidayError> {
        self.holidays = vec![vec![Vec::new(); 31]; 12];
        let mut calendar = Holidays::new(country);
        let mut date = PyDate::new(year, 1, 1)?;
        while date.ymd().0 == year {
            let (_, month, day) = date.ymd();
            for text in calendar.check_date(date)? {
                self.holidays[(month - 1) as usize][(day - 1) as usize].push(tr(&text));
            }
            date = date.add_days(1);
        }
        Ok(())
    }

    /// `get_holidays(month, day)`: the names of the day's holidays, empty for a day out of the table.
    pub fn get_holidays(&self, month: u32, day: u32) -> &[String] {
        self.holidays
            .get((month as usize).wrapping_sub(1))
            .and_then(|days| days.get((day as usize).wrapping_sub(1)))
            .map_or(&[], Vec::as_slice)
    }
}

// ------------------------------------------------------------------------
// _Holidays
// ------------------------------------------------------------------------

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// A `<date>` rule: its attributes, "" by default.
#[derive(Debug, Clone, Default)]
struct Rule {
    value: String,
    name: String,
    offset: String,
    condition: String,
}

/// `_Holidays`: the rules of one country.
#[derive(Debug, Clone)]
struct Holidays {
    dates: Vec<Rule>,
}

/// An offset: a number of days, or a direction and a day name, "workday" or "weekend".
enum Offset {
    Days(i64),
    Named(String),
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

fn parse_int(s: &str) -> Result<i64, HolidayError> {
    s.trim().parse::<i64>().map_err(|_| {
        error(
            "ValueError",
            format!("invalid literal for int() with base 10: '{s}'"),
        )
    })
}

impl Holidays {
    /// `_Holidays(elements, country)`: the rules of `country`, a translated name.
    fn new(country: &str) -> Self {
        let mut dates = Vec::new();
        for country_set in &holidays_root().children {
            if country_set.name == "country"
                && tr(country_set.get_attribute("name").unwrap_or_default()) == country
            {
                for date in &country_set.children {
                    if date.name == "date" {
                        let attr = |key: &str| date.get_attribute(key).unwrap_or("").to_owned();
                        dates.push(Rule {
                            value: attr("value"),
                            name: attr("name"),
                            offset: attr("offset"),
                            condition: attr("if"),
                        });
                    }
                }
            }
        }
        Holidays { dates }
    }

    /// `get_daynames(year, month, dayname)`: `[0]` then the days of the month that are `dayname`.
    fn get_daynames(year: i64, month: i64, dayname: &str) -> Result<Vec<i64>, HolidayError> {
        let day_of_week = DAYS
            .iter()
            .position(|d| *d == dayname)
            .ok_or_else(|| error("ValueError", format!("'{dayname}' is not in list")))?
            as i64;
        let mut retval = vec![0];
        for day in 1..32 {
            let Ok(date) = PyDate::new(year, month, day) else {
                continue;
            };
            if date.weekday() == day_of_week {
                retval.push(day);
            }
        }
        Ok(retval)
    }

    /// `check_date(date)`: the names of the rules that fall on `date`, in the order of the file.
    fn check_date(&mut self, date: PyDate) -> Result<Vec<String>, HolidayError> {
        let (date_year, date_month, date_day) = date.ymd();
        let mut retval = Vec::new();
        // Python's locals `y`, `m` and `d`: unbound at first, then kept from one rule to the next.
        let (mut y, mut m, mut d): (Option<i64>, Option<i64>, Option<i64>) = (None, None, None);
        for rule in &mut self.dates {
            let mut offset = Offset::Days(0);
            if !rule.offset.is_empty() {
                let o = rule.offset.as_str();
                if is_digits(o) || (o.starts_with(['-', '+']) && is_digits(&o[1..])) {
                    offset = Offset::Days(parse_int(o)?);
                } else {
                    // Must be a day name or "workday".
                    offset = Offset::Named(o.to_owned());
                }
            }

            if let Some(expression) = rule.value.strip_prefix('>') {
                // Eval exp -> year/num[/day[/month]].
                y = Some(date_year);
                m = Some(date_month);
                d = Some(date_day);
                let env = Env { y, m, d, date };
                rule.value = match eval_str(expression, &env)? {
                    Value::Str(s) => s,
                    other => {
                        return Err(error(
                            "AttributeError",
                            format!("'{}' object has no attribute 'count'", other.type_name()),
                        ));
                    }
                };
            }

            let parts: Vec<&str> = rule.value.split('/').collect();
            if parts.len() == 4 {
                // year/num/day/month, "3rd wednesday in april".
                let (ys, num, dayname, mon) = (parts[0], parts[1], parts[2], parts[3]);
                y = Some(if ys == "*" { date_year } else { parse_int(ys)? });
                if is_digits(mon) {
                    m = Some(parse_int(mon)?);
                } else if mon == "*" {
                    m = Some(date_month);
                } else if let Some(i) = MONTHS.iter().position(|x| *x == mon) {
                    m = Some(i as i64 + 1);
                }
                let dates_of_dayname =
                    Self::get_daynames(y.expect("set"), m.ok_or_else(|| unbound("m"))?, dayname)?;
                let index = parse_int(num)?;
                let len = dates_of_dayname.len() as i64;
                let i = if index < 0 { index + len } else { index };
                d = Some(
                    *usize::try_from(i)
                        .ok()
                        .and_then(|i| dates_of_dayname.get(i))
                        .ok_or_else(|| error("IndexError", "list index out of range"))?,
                );
            } else if parts.len() == 3 {
                // year/month/day.
                let (ys, ms, ds) = (parts[0], parts[1], parts[2]);
                y = Some(if ys == "*" { date_year } else { parse_int(ys)? });
                m = Some(if ms == "*" {
                    date_month
                } else if let Some(i) = MONTHS.iter().position(|x| *x == ms) {
                    i as i64 + 1
                } else {
                    parse_int(ms)?
                });
                d = Some(if ds == "*" { date_day } else { parse_int(ds)? });
            }
            let mut ndate = PyDate::new(
                y.ok_or_else(|| unbound("y"))?,
                m.ok_or_else(|| unbound("m"))?,
                d.ok_or_else(|| unbound("d"))?,
            )?;

            match offset {
                Offset::Days(days) => {
                    if days != 0 {
                        ndate = ndate.add_days(days);
                    }
                }
                Offset::Named(name) => {
                    let (direction, name) = if let Some(rest) = name.strip_prefix('-') {
                        (-1, rest)
                    } else if let Some(rest) = name.strip_prefix('+') {
                        (1, rest)
                    } else {
                        (1, name.as_str())
                    };
                    let wanted: Option<Vec<i64>> = match name {
                        // The next workday you come to, including this one.
                        "workday" => Some((0..5).collect()),
                        // The next weekend day you come to, including this one.
                        "weekend" => Some(vec![5, 6]),
                        // The next tuesday you come to, including this one.
                        _ => DAYS.iter().position(|x| *x == name).map(|i| vec![i as i64]),
                    };
                    if let Some(wanted) = wanted {
                        while !wanted.contains(&ndate.weekday()) {
                            ndate = ndate.add_days(direction);
                        }
                    }
                }
            }

            if ndate == date {
                if !rule.condition.is_empty() {
                    let env = Env { y, m, d, date };
                    if !eval_str(&rule.condition, &env)?.truth() {
                        continue;
                    }
                }
                retval.push(rule.name.clone());
            }
        }
        Ok(retval)
    }
}

fn unbound(name: &str) -> HolidayError {
    error(
        "UnboundLocalError",
        format!("cannot access local variable '{name}'"),
    )
}

// ------------------------------------------------------------------------
// The Python expressions of holidays.xml
// ------------------------------------------------------------------------

/// What an expression can name: `y`, `m`, `d` and `date`.
struct Env {
    y: Option<i64>,
    m: Option<i64>,
    d: Option<i64>,
    date: PyDate,
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Int(i64),
    Bool(bool),
    Str(String),
    Tuple(Vec<Value>),
    Date(PyDate),
}

impl Value {
    fn truth(&self) -> bool {
        match self {
            Value::Int(i) => *i != 0,
            Value::Bool(b) => *b,
            Value::Str(s) => !s.is_empty(),
            Value::Tuple(t) => !t.is_empty(),
            Value::Date(_) => true,
        }
    }

    fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "int",
            Value::Bool(_) => "bool",
            Value::Str(_) => "str",
            Value::Tuple(_) => "tuple",
            Value::Date(_) => "datetime.date",
        }
    }

    fn int(&self) -> Result<i64, HolidayError> {
        match self {
            Value::Int(i) => Ok(*i),
            Value::Bool(b) => Ok(i64::from(*b)),
            other => Err(error(
                "TypeError",
                format!("unsupported operand type: '{}'", other.type_name()),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Int(i64),
    Name(String),
    Op(&'static str),
}

fn tokenize(text: &str) -> Result<Vec<Token>, HolidayError> {
    const OPS: [&str; 17] = [
        ">=", "<=", "==", "!=", "//", ">", "<", "+", "-", "*", "%", "(", ")", "[", "]", ",", ".",
    ];
    let mut tokens = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let digits: String = chars[start..i].iter().collect();
            tokens.push(Token::Int(parse_int(&digits)?));
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            tokens.push(Token::Name(chars[start..i].iter().collect()));
        } else {
            let rest: String = chars[i..].iter().take(2).collect();
            let op = OPS
                .iter()
                .find(|op| rest.starts_with(**op))
                .ok_or_else(|| error("SyntaxError", format!("invalid syntax: {text}")))?;
            tokens.push(Token::Op(op));
            i += op.len();
        }
    }
    Ok(tokens)
}

/// A recursive descent evaluator of Python's expression grammar, for the subset `holidays.xml` uses.
struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    env: &'a Env,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_op(&self, op: &str) -> bool {
        matches!(self.peek(), Some(Token::Op(o)) if *o == op)
    }

    fn peek_name(&self, name: &str) -> bool {
        matches!(self.peek(), Some(Token::Name(n)) if n == name)
    }

    fn expect_op(&mut self, op: &str) -> Result<(), HolidayError> {
        if self.peek_op(op) {
            self.pos += 1;
            Ok(())
        } else {
            Err(error("SyntaxError", format!("expected '{op}'")))
        }
    }

    fn or_test(&mut self) -> Result<Value, HolidayError> {
        let mut left = self.and_test()?;
        while self.peek_name("or") {
            self.pos += 1;
            let right = self.and_test()?;
            if !left.truth() {
                left = right;
            }
        }
        Ok(left)
    }

    fn and_test(&mut self) -> Result<Value, HolidayError> {
        let mut left = self.not_test()?;
        while self.peek_name("and") {
            self.pos += 1;
            let right = self.not_test()?;
            if left.truth() {
                left = right;
            }
        }
        Ok(left)
    }

    fn not_test(&mut self) -> Result<Value, HolidayError> {
        if self.peek_name("not") {
            self.pos += 1;
            return Ok(Value::Bool(!self.not_test()?.truth()));
        }
        self.comparison()
    }

    fn comparison(&mut self) -> Result<Value, HolidayError> {
        let mut left = self.arith()?;
        let mut result: Option<bool> = None;
        loop {
            let op = match self.peek() {
                Some(Token::Op(op)) if ["<", ">", "<=", ">=", "==", "!="].contains(op) => *op,
                _ => break,
            };
            self.pos += 1;
            let right = self.arith()?;
            let equal = match (left.int(), right.int()) {
                (Ok(a), Ok(b)) => a == b,
                _ => left == right,
            };
            let holds = match op {
                "==" => equal,
                "!=" => !equal,
                _ => {
                    let (a, b) = (left.int()?, right.int()?);
                    match op {
                        "<" => a < b,
                        ">" => a > b,
                        "<=" => a <= b,
                        _ => a >= b,
                    }
                }
            };
            result = Some(result.unwrap_or(true) && holds);
            left = right;
        }
        Ok(match result {
            Some(b) => Value::Bool(b),
            None => left,
        })
    }

    fn arith(&mut self) -> Result<Value, HolidayError> {
        let mut left = self.term()?;
        while self.peek_op("+") || self.peek_op("-") {
            let plus = self.peek_op("+");
            self.pos += 1;
            let right = self.term()?;
            left = Value::Int(if plus {
                left.int()? + right.int()?
            } else {
                left.int()? - right.int()?
            });
        }
        Ok(left)
    }

    fn term(&mut self) -> Result<Value, HolidayError> {
        let mut left = self.factor()?;
        loop {
            let op = match self.peek() {
                Some(Token::Op(op)) if ["*", "//", "%"].contains(op) => *op,
                _ => break,
            };
            self.pos += 1;
            let right = self.factor()?;
            let (a, b) = (left.int()?, right.int()?);
            if op != "*" && b == 0 {
                return Err(error(
                    "ZeroDivisionError",
                    "integer division or modulo by zero",
                ));
            }
            left = Value::Int(match op {
                "*" => a * b,
                "//" => a.div_euclid(b) - i64::from(b < 0 && a.rem_euclid(b) != 0),
                _ => a - b * (a.div_euclid(b) - i64::from(b < 0 && a.rem_euclid(b) != 0)),
            });
        }
        Ok(left)
    }

    fn factor(&mut self) -> Result<Value, HolidayError> {
        if self.peek_op("-") {
            self.pos += 1;
            return Ok(Value::Int(-self.factor()?.int()?));
        }
        if self.peek_op("+") {
            self.pos += 1;
            return Ok(Value::Int(self.factor()?.int()?));
        }
        self.postfix()
    }

    fn arguments(&mut self) -> Result<Vec<Value>, HolidayError> {
        self.expect_op("(")?;
        let mut args = Vec::new();
        while !self.peek_op(")") {
            args.push(self.or_test()?);
            if !self.peek_op(",") {
                break;
            }
            self.pos += 1;
        }
        self.expect_op(")")?;
        Ok(args)
    }

    fn postfix(&mut self) -> Result<Value, HolidayError> {
        let mut value = match self.peek().cloned() {
            Some(Token::Int(i)) => {
                self.pos += 1;
                Value::Int(i)
            }
            Some(Token::Op("(")) => {
                self.pos += 1;
                let value = self.or_test()?;
                self.expect_op(")")?;
                value
            }
            Some(Token::Name(name)) => {
                self.pos += 1;
                if self.peek_op("(") {
                    let args = self.arguments()?;
                    call(&name, &args)?
                } else {
                    match name.as_str() {
                        "y" => Value::Int(self.env.y.ok_or_else(|| unbound("y"))?),
                        "m" => Value::Int(self.env.m.ok_or_else(|| unbound("m"))?),
                        "d" => Value::Int(self.env.d.ok_or_else(|| unbound("d"))?),
                        "date" => Value::Date(self.env.date),
                        "True" => Value::Bool(true),
                        "False" => Value::Bool(false),
                        _ => {
                            return Err(error(
                                "NameError",
                                format!("name '{name}' is not defined"),
                            ));
                        }
                    }
                }
            }
            _ => return Err(error("SyntaxError", "invalid syntax")),
        };
        loop {
            if self.peek_op("[") {
                self.pos += 1;
                let index = self.or_test()?.int()?;
                self.expect_op("]")?;
                value = match value {
                    Value::Tuple(items) => {
                        let len = items.len() as i64;
                        let i = if index < 0 { index + len } else { index };
                        usize::try_from(i)
                            .ok()
                            .and_then(|i| items.get(i).cloned())
                            .ok_or_else(|| error("IndexError", "tuple index out of range"))?
                    }
                    other => {
                        return Err(error(
                            "TypeError",
                            format!("'{}' object is not subscriptable", other.type_name()),
                        ));
                    }
                };
            } else if self.peek_op(".") {
                self.pos += 1;
                let Some(Token::Name(attr)) = self.peek().cloned() else {
                    return Err(error("SyntaxError", "invalid syntax"));
                };
                self.pos += 1;
                let Value::Date(date) = value else {
                    return Err(error(
                        "AttributeError",
                        format!("'{}' object has no attribute '{attr}'", value.type_name()),
                    ));
                };
                let (year, month, day) = date.ymd();
                value = match attr.as_str() {
                    "weekday" => {
                        self.arguments()?;
                        Value::Int(date.weekday())
                    }
                    "isoweekday" => {
                        self.arguments()?;
                        Value::Int(date.weekday() + 1)
                    }
                    "year" => Value::Int(year),
                    "month" => Value::Int(month),
                    "day" => Value::Int(day),
                    _ => {
                        return Err(error(
                            "AttributeError",
                            format!("'datetime.date' object has no attribute '{attr}'"),
                        ));
                    }
                };
            } else {
                break;
            }
        }
        Ok(value)
    }
}

/// A call of one of the module's functions.
fn call(name: &str, args: &[Value]) -> Result<Value, HolidayError> {
    let int = |i: usize| -> Result<i64, HolidayError> {
        args.get(i)
            .ok_or_else(|| error("TypeError", format!("{name}() missing a required argument")))?
            .int()
    };
    Ok(match name {
        "easter" => Value::Str(easter(int(0)?)),
        "julian_easter" => Value::Str(julian_easter(int(0)?)),
        "passover" => Value::Str(passover(int(0)?)),
        "hanuka" => Value::Str(hanuka(int(0)?)),
        "dst" => {
            let area = match args.get(1) {
                None => "us".to_owned(),
                Some(Value::Str(s)) => s.clone(),
                Some(_) => String::new(),
            };
            let (start, stop) = dst(int(0)?, &area)?;
            Value::Tuple(vec![Value::Str(start), Value::Str(stop)])
        }
        "dow" => Value::Int(dow(int(0)?, int(1)?, int(2)?)?),
        "cmp" => Value::Int(cmp(int(0)?, int(1)?)),
        "int" => Value::Int(int(0)?),
        _ => return Err(error("NameError", format!("name '{name}' is not defined"))),
    })
}

/// `eval(text)` with the names of `env`.
fn eval_str(text: &str, env: &Env) -> Result<Value, HolidayError> {
    let mut parser = Parser {
        tokens: tokenize(text)?,
        pos: 0,
        env,
    };
    let value = parser.or_test()?;
    if parser.pos != parser.tokens.len() {
        return Err(error("SyntaxError", format!("invalid syntax: {text}")));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env {
            y: Some(2026),
            m: Some(1),
            d: Some(1),
            date: PyDate::new(2026, 1, 1).unwrap(),
        }
    }

    #[test]
    fn expressions_follow_python() {
        let e = env();
        assert_eq!(
            eval_str("easter(y)", &e).unwrap(),
            Value::Str("2026/4/5".into())
        );
        assert_eq!(
            eval_str(" dst(y)[0]", &e).unwrap(),
            Value::Str("2026/3/8".into())
        );
        assert_eq!(
            eval_str("dst(y)[-1]", &e).unwrap(),
            Value::Str("2026/11/1".into())
        );
        // 2026-01-01 is a Thursday.
        assert_eq!(
            eval_str("date.weekday() == 3", &e).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            eval_str("dow(y, m, d) > 5", &e).unwrap(),
            Value::Bool(false)
        );
        assert!(eval_str("cmp(date.weekday(),4)-1", &e).unwrap().truth());
        assert!(!eval_str("(y>=1973) and not(y>=1992)", &e).unwrap().truth());
        assert!(eval_str("(y - 1980) % 4 == 2", &e).unwrap().truth());
        assert_eq!(eval_str("-7 // 2", &e).unwrap(), Value::Int(-4));
        assert_eq!(eval_str("-7 % 3", &e).unwrap(), Value::Int(2));
        assert_eq!(eval_str("7 % -3", &e).unwrap(), Value::Int(-2));
        assert!(eval_str("1 < 2 < 3", &e).unwrap().truth());
        assert!(!eval_str("3 > 2 > 2", &e).unwrap().truth());
        assert!(eval_str("x", &e).unwrap_err().0.starts_with("NameError"));
    }

    #[test]
    fn g2iso_maps_sunday_to_seven() {
        assert_eq!(g2iso(1), 7);
        assert_eq!(g2iso(2), 1);
        assert_eq!(g2iso(7), 6);
    }

    #[test]
    fn parser_reads_the_holidays() {
        let root = holidays_root();
        assert_eq!(root.name, "calendar");
        assert_eq!(root.children.len(), 23);
        let dates: usize = root.children.iter().map(|c| c.children.len()).sum();
        assert_eq!(dates, 551);
    }
}
