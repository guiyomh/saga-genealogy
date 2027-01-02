//! Port of `GedcomDateParser`, `Lexer` and `GedLine` of gramps/plugins/lib/libgedcom.py.

use saga_model::person::Gender;
use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use regex::Regex;
use saga_date::date::{Calendar, Date, Dmy, Modifier, Quality, SetArgs};
use saga_date::dateparser::{DateParser, Keywords, ParserLocale};
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use super::dates;
use super::privacy::is_private_word;
use super::readers::{MsgSink, Reader, ljust_cut};
use super::tables::*;

/// `GedcomDateParser`: the English date parser with GEDCOM's three-letter months.
#[derive(Debug, Clone, Copy, Default)]
pub struct GedcomDateLocale;

impl ParserLocale for GedcomDateLocale {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.month_to_int = Keywords::complete(&[
            ("jan", 1),
            ("feb", 2),
            ("mar", 3),
            ("apr", 4),
            ("may", 5),
            ("jun", 6),
            ("jul", 7),
            ("aug", 8),
            ("sep", 9),
            ("oct", 10),
            ("nov", 11),
            ("dec", 12),
        ]);
        // A Swedish date may name its month in full.
        parser.swedish_to_int = Some(Keywords::default());
    }

    fn dhformat_changed(&self, parser: &mut DateParser) {
        parser.dhformat = "%m/%d/%y".to_owned();
    }
}

/// A new `GedcomDateParser()`, with the `en_US` locale.
pub fn gedcom_date_parser() -> DateParser {
    DateParser::new_with(
        "%m/%d/%y",
        Arc::new(saga_i18n::English),
        Arc::new(GedcomDateLocale),
    )
}

thread_local! {
    /// `GedLine.__DATE_CNV`.
    static DATE_CNV: DateParser = gedcom_date_parser();
}

fn date_cnv_parse(text: &str) -> Date {
    DATE_CNV.with(|p| p.parse(text))
}

/// A Python pattern, matched at the start of the text (`re.match`); `$` also matches before a final newline.
fn py_re(pattern: &str) -> Regex {
    let pattern = format!("^(?:{})", pattern.replace('$', r"\n?$"));
    Regex::new(&pattern).unwrap_or_else(|e| panic!("bad pattern {pattern}: {e}"))
}

macro_rules! pattern {
    ($name:ident, $re:literal) => {
        pub static $name: LazyLock<Regex> = LazyLock::new(|| py_re($re));
    };
}

pattern!(NOTE_RE, r"\s*\d+\s+@(\S+)@\s+NOTE(.*)$");
pattern!(CONT_RE, r"\s*\d+\s+CONT\s?(.*)$");
pattern!(CONC_RE, r"\s*\d+\s+CONC\s?(.*)$");
pattern!(PERSON_RE, r"\s*\d+\s+@(\S+)@\s+INDI(.*)$");
pattern!(MOD, r"\s*(INT|EST|CAL)\s+(.*)$");
pattern!(CAL, r"\s*(ABT|BEF|AFT|FROM|TO)?\s*@#D?([^@]+)@\s*(.*)$");
pattern!(
    RANGE,
    r"\s*BET\s+@#D?([^@]+)@\s*(.*)\s+AND\s+@#D?([^@]+)@\s*(.*)$"
);
pattern!(RANGE1, r"\s*BET\s+\s*(.*)\s+AND\s+@#D?([^@]+)@\s*(.*)$");
pattern!(RANGE2, r"\s*BET\s+@#D?([^@]+)@\s*(.*)\s+AND\s+\s*(.*)$");
pattern!(
    SPAN,
    r"\s*FROM\s+@#D?([^@]+)@\s*(.*)\s+TO\s+@#D?([^@]+)@\s*(.*)$"
);
pattern!(SPAN1, r"\s*FROM\s+\s*(.*)\s+TO\s+@#D?([^@]+)@\s*(.*)$");
pattern!(SPAN2, r"\s*FROM\s+@#D?([^@]+)@\s*(.*)\s+TO\s+\s*(.*)$");
pattern!(NAME_RE, r"/?([^/]*)(/([^/]*)(/([^/]*))?)?");
pattern!(SURNAME_RE, r"/([^/]*)/([^/]*)");

/// The groups of a match, `None` for a group that did not take part.
pub fn groups(re: &Regex, text: &str) -> Option<Vec<Option<String>>> {
    re.captures(text).map(|caps| {
        caps.iter()
            .skip(1)
            .map(|m| m.map(|m| m.as_str().to_owned()))
            .collect()
    })
}

/// A dictionary lookup in a table of pairs.
pub fn get<K: PartialEq + ?Sized, V: Copy>(table: &[(&K, V)], key: &K) -> Option<V> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// A calendar of a GEDCOM escape, or its Gregorian default: `CALENDAR_MAP_GEDCOM2XML.get(cal, Date.CAL_GREGORIAN)`. `None` is a calendar the regular expression did not give (Gregorian already).
fn gedcom_calendar(cal: Option<&str>) -> i64 {
    cal.and_then(|c| get(CALENDAR_MAP_GEDCOM2XML, c))
        .unwrap_or(0)
}

fn int_table(table: &[(i64, &'static str)], key: i64) -> &'static str {
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, v)| *v)
}

/// The error of a date that `Date.set` refuses: Gramps' `GedLine()` raises, and the lexer returns no line.
#[derive(Debug, Clone, PartialEq)]
pub struct LineError(pub String);

/// The date of a `DATE` line: what Saga itself wrote for a calendar without a name in GEDCOM, a date in figures with the day first, or `GedLine.__extract_date`. A date in figures that is not one of the calendar stays as written.
pub fn extract_date(text: &str) -> Result<Date, LineError> {
    if let Some(date) = dates::of_phrase(text) {
        return Ok(date);
    }
    if let Some(apart) = dates::set_apart(text) {
        // A range with calendars keeps an end that it does not understand as an empty one.
        let is_read = |date: &Date| {
            let ends = [date.get_start_date(), date.get_stop_date()];
            date.get_modifier() != Modifier::TextOnly
                && !(date.is_compound() && ends.contains(&Date::EMPTY))
        };
        let date = extract_date(&apart)?;
        if is_read(&date) {
            return Ok(date);
        }
        // A day and its time of day, perhaps; eight figures are no year.
        let mut date = extract_standard_date(text)?;
        let is_year = date.get_year().max(date.get_stop_year()) <= 9999;
        if !is_read(&date) || !is_year {
            date.set_as_text(dates::phrase(text).unwrap_or(text));
        }
        return Ok(date);
    }
    if let Some(day_first) = dates::day_first(text) {
        let date = extract_standard_date(&day_first)?;
        if date.get_modifier() != Modifier::TextOnly {
            return Ok(date);
        }
    }
    let mut date = extract_standard_date(text)?;
    // The parentheses say that what they hold is a text, and are not part of it.
    if date.get_modifier() == Modifier::TextOnly
        && let Some(phrase) = dates::phrase(text)
    {
        date.set_as_text(phrase);
    }
    Ok(date)
}

/// `GedLine.__extract_date`.
fn extract_standard_date(text: &str) -> Result<Date, LineError> {
    let mut dateobj = Date::new();
    let mut text = text.replace("BET ABT", "EST BET");
    let mut mod_ = String::new();
    let qual;
    if let Some(g) = groups(&MOD, &text) {
        mod_ = g[0].clone().unwrap_or_default();
        text = g[1].clone().unwrap_or_default();
        qual = get(QUALITY_MAP, mod_.as_str()).unwrap_or(0);
        mod_.push(' ');
    } else {
        qual = 0;
    }
    let quality = Quality::from_code(qual).map_err(|e| LineError(e.to_string()))?;

    for (kind, re0, re1, re2, word1, word2) in [
        (
            Modifier::Range,
            &*RANGE,
            &*RANGE1,
            &*RANGE2,
            "between",
            "and",
        ),
        (Modifier::Span, &*SPAN, &*SPAN1, &*SPAN2, "from", "to"),
    ] {
        let m = groups(re0, &text);
        let m1 = groups(re1, &text);
        let m2 = groups(re2, &text);
        if m.is_none() && m1.is_none() && m2.is_none() {
            continue;
        }
        let (cal1, data1, cal2, data2) = if let Some(g) = m {
            (
                gedcom_calendar(g[0].as_deref()),
                g[1].clone().unwrap_or_default(),
                gedcom_calendar(g[2].as_deref()),
                g[3].clone().unwrap_or_default(),
            )
        } else if let Some(g) = m1 {
            (
                0,
                g[0].clone().unwrap_or_default(),
                gedcom_calendar(g[1].as_deref()),
                g[2].clone().unwrap_or_default(),
            )
        } else if let Some(g) = m2 {
            (
                gedcom_calendar(g[0].as_deref()),
                g[1].clone().unwrap_or_default(),
                0,
                g[2].clone().unwrap_or_default(),
            )
        } else {
            unreachable!()
        };
        if cal1 != cal2 {
            return Ok(date_cnv_parse(&format!(
                "{mod_}{word1} {data1}{} {word2} {}{data2}",
                int_table(CALENDAR_MAP_WRONGSTRING, cal1),
                int_table(CALENDAR_MAP_WRONGSTRING, cal2),
            )));
        }
        let data1 = data1 + int_table(CALENDAR_MAP_PARSESTRING, cal1);
        let data2 = data2 + int_table(CALENDAR_MAP_PARSESTRING, cal2);
        let start = date_cnv_parse(&data1);
        let stop = date_cnv_parse(&data2);
        let a: Dmy = start.get_start_date();
        let b: Dmy = stop.get_start_date();
        dateobj
            .set(SetArgs {
                quality: Some(Quality::None),
                modifier: Some(kind),
                calendar: Some(Calendar::from_code(cal1).map_err(|e| LineError(e.to_string()))?),
                value: Some(saga_date::date::DateVal {
                    start: a,
                    stop: Some(b),
                }),
                ..SetArgs::default()
            })
            .map_err(|e| LineError(e.to_string()))?;
        dateobj.set_quality(quality);
        return Ok(dateobj);
    }

    if let Some(g) = groups(&CAL, &text) {
        let call = gedcom_calendar(g[1].as_deref());
        let data = g[2].clone().unwrap_or_default() + int_table(CALENDAR_MAP_PARSESTRING, call);
        dateobj = match g[0].as_deref() {
            Some(abt) if !abt.is_empty() => date_cnv_parse(&format!("{abt} {data}")),
            _ => date_cnv_parse(&data),
        };
        dateobj.set_quality(quality);
        return Ok(dateobj);
    }
    dateobj = date_cnv_parse(&text);
    dateobj.set_quality(quality);
    Ok(dateobj)
}

/// `GedLine.data`: a text, or what `_MAP_DATA` made of it.
#[derive(Debug, Clone, PartialEq)]
pub enum GedData {
    Str(String),
    /// `calc_sex`: a `Person` gender.
    Sex(Gender),
    Date(Date),
    Event(Box<Event>),
    Attr(Attribute),
}

impl GedData {
    /// `str(line.data)`. Gramps prints an event as Python's default `repr`, with a memory address; Saga leaves the address out.
    pub fn to_str(&self) -> String {
        match self {
            GedData::Str(s) => s.clone(),
            GedData::Sex(gender) => gender.code().to_string(),
            GedData::Date(d) => d.to_string(),
            GedData::Event(_) => "<gramps.gen.lib.event.Event object>".to_owned(),
            GedData::Attr(attr) => attr.to_string(),
        }
    }

    /// The text, for the lines whose data is one; `""` otherwise.
    pub fn text(&self) -> &str {
        match self {
            GedData::Str(s) => s,
            _ => "",
        }
    }
}

/// `GedLine`.
#[derive(Debug, Clone, PartialEq)]
pub struct GedLine {
    pub line: usize,
    pub level: i64,
    pub token: i32,
    pub token_text: String,
    pub data: GedData,
}

/// The raw tuple of the lexer: `(level, token, line_value, tag, index)`.
pub type RawLine = (i64, i32, String, String, usize);

impl GedLine {
    /// `GedLine(data)`.
    pub fn new(data: RawLine) -> Result<Self, LineError> {
        let (level, token, value, tag, index) = data;
        let mut line = GedLine {
            line: index,
            level,
            token,
            token_text: crate::pyconv::py_strip(&tag).to_owned(),
            data: GedData::Str(value),
        };
        if line.level == 0 {
            let tt = &line.token_text;
            if !tt.is_empty() && tt.starts_with('@') && tt.ends_with('@') {
                line.token = TOKEN_ID;
                let inner: String = {
                    let chars: Vec<char> = tt.chars().collect();
                    if chars.len() >= 2 {
                        chars[1..chars.len() - 1].iter().collect()
                    } else {
                        String::new()
                    }
                };
                line.token_text = inner;
                line.data = GedData::Str(crate::pyconv::py_strip(line.data.text()).to_owned());
            }
        } else {
            match line.token {
                TOKEN_UNKNOWN => line.calc_unknown(),
                TOKEN_DATE | TOKEN__DATE => line.calc_date()?,
                TOKEN_SEX => line.calc_sex(),
                TOKEN_NOTE => line.calc_note(),
                TOKEN_NCHI => line.calc_nchi(),
                TOKEN__STAT | TOKEN__UID | TOKEN_AFN | TOKEN__FSFTID => line.calc_attr(),
                _ => {}
            }
        }
        Ok(line)
    }

    /// `calc_sex`.
    fn calc_sex(&mut self) {
        let text = crate::pyconv::py_strip(self.data.text()).to_owned();
        self.data = GedData::Sex(match text.chars().next() {
            Some(c) => {
                get(SEX_MAP, c.to_string().as_str()).map_or(Person::UNKNOWN, Gender::of_stored)
            }
            None => Person::UNKNOWN,
        });
    }

    /// `calc_date`.
    fn calc_date(&mut self) -> Result<(), LineError> {
        self.data = GedData::Date(extract_date(self.data.text())?);
        self.token = TOKEN_DATE;
        Ok(())
    }

    /// `calc_unknown`.
    fn calc_unknown(&mut self) {
        if let Some(token) = get(GED_TO_GRAMPS_EVENT, self.token_text.as_str()).filter(|t| *t != 0)
        {
            let mut event = Event::new();
            event.set_description(self.data.text());
            event.set_type(EventType::from_value(token));
            self.token = TOKEN_GEVENT;
            self.data = GedData::Event(Box::new(event));
        } else if let Some(token) =
            get(GED_TO_GRAMPS_ATTR, self.token_text.as_str()).filter(|t| *t != 0)
        {
            let mut attr = Attribute::new();
            attr.value = self.data.text().to_owned();
            attr.r#type = AttributeType::from_value(token);
            self.token = TOKEN_ATTR;
            self.data = GedData::Attr(attr);
        }
    }

    /// `calc_note`.
    fn calc_note(&mut self) {
        let gid = crate::pyconv::py_strip(self.data.text()).to_owned();
        let chars: Vec<char> = gid.chars().collect();
        if chars.len() > 2 && chars[0] == '@' && chars[chars.len() - 1] == '@' {
            self.token = TOKEN_RNOTE;
            self.data = GedData::Str(chars[1..chars.len() - 1].iter().collect());
        }
    }

    /// `calc_nchi`.
    fn calc_nchi(&mut self) {
        let mut attr = Attribute::new();
        attr.value = self.data.text().to_owned();
        attr.r#type = AttributeType::from_value(AttributeType::NUM_CHILD);
        self.data = GedData::Attr(attr);
        self.token = TOKEN_ATTR;
    }

    /// `calc_attr`.
    fn calc_attr(&mut self) {
        let mut attr = Attribute::new();
        attr.value = self.data.text().to_owned();
        attr.r#type =
            AttributeType::from_tuple(Some((AttributeType::CUSTOM, Some(&self.token_text))));
        self.data = GedData::Attr(attr);
        self.token = TOKEN_ATTR;
    }
}

/// `Lexer`.
#[derive(Debug, Clone)]
pub struct Lexer {
    pub ifile: Reader,
    /// `current_list`: the lines read ahead, the next one last.
    current_list: Vec<RawLine>,
    eof: bool,
    pub index: usize,
    /// Saga: the number of each line in the file, when those read were made from others (`seven/read.rs`).
    pub(crate) numbers: Vec<usize>,
}

impl Lexer {
    /// `Lexer(ifile, __add_msg)`.
    pub fn new(ifile: Reader) -> Self {
        Lexer {
            ifile,
            current_list: Vec::new(),
            eof: false,
            index: 0,
            numbers: Vec::new(),
        }
    }

    /// `readline`: the next line, `None` at the end of the file or for a line `GedLine` refuses.
    pub fn readline(&mut self, add_msg: &mut MsgSink<'_>) -> Option<GedLine> {
        if self.current_list.len() <= 1 && !self.eof {
            self.readahead(add_msg);
        }
        let data = self.current_list.pop()?;
        GedLine::new(data).ok()
    }

    /// The lines that are about something private, by their numbers: those that a mark is under, and all that is below them.
    pub(crate) fn private_lines(&self) -> HashSet<usize> {
        struct Line {
            level: i64,
            number: usize,
            above: Option<usize>,
            tag: String,
            value: String,
        }
        let mut lines: Vec<Line> = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        for (at, line) in self.ifile.lines().enumerate() {
            let Some((level, tag, value)) = split_line(&line) else {
                continue;
            };
            // They only go on with the line before, whatever their level.
            let token = get(TOKENS, tag.as_str());
            if [Some(TOKEN_CONT), Some(TOKEN_CONC)].contains(&token) {
                if let Some(before) = lines.last_mut() {
                    if token == Some(TOKEN_CONT) {
                        before.value.push('\n');
                    }
                    before.value.push_str(&value);
                }
                continue;
            }
            while open
                .last()
                .is_some_and(|&above| lines[above].level >= level)
            {
                open.pop();
            }
            let above = open.last().copied();
            open.push(lines.len());
            lines.push(Line {
                level,
                number: self.numbers.get(at).copied().unwrap_or(at + 1),
                above,
                tag,
                value,
            });
        }
        let marks = lines
            .iter()
            .filter(|line| is_private_word(&line.tag, &line.value));
        let mut private: HashSet<usize> = marks.filter_map(|mark| mark.above).collect();
        // The line above comes first.
        for (at, line) in lines.iter().enumerate() {
            if line.above.is_some_and(|above| private.contains(&above)) {
                private.insert(at);
            }
        }
        private.into_iter().map(|at| lines[at].number).collect()
    }

    /// `__fix_token_cont`.
    fn fix_token_cont(&mut self, data: &RawLine) {
        if let Some(line) = self.current_list.first_mut() {
            line.2 = format!("{}\n{}", line.2, data.2);
        }
    }

    /// `__fix_token_conc`.
    fn fix_token_conc(&mut self, data: &RawLine) {
        if let Some(line) = self.current_list.first_mut() {
            if line.2.chars().count() == 4 {
                line.2 = format!("{} {}", line.2, data.2);
            } else {
                line.2 = format!("{}{}", line.2, data.2);
            }
        }
    }

    /// `__readahead`.
    fn readahead(&mut self, add_msg: &mut MsgSink<'_>) {
        while self.current_list.len() < 5 {
            let line = self.ifile.readline(add_msg);
            self.index += 1;
            if line.is_empty() {
                self.eof = true;
                return;
            }
            let Some((level, tag, line_value)) = split_line(&line) else {
                let problem = ljust_cut(&crate::tr("Line ignored "), 66);
                let text = line
                    .trim_end_matches(['\n', '\r'])
                    .replace('\n', &format!("{:<88}", "\n"));
                add_msg(&format!("{problem}              {text}"));
                continue;
            };
            let line_value = line_value.replace("@@", "@");
            let token = get(TOKENS, tag.as_str()).unwrap_or(TOKEN_UNKNOWN);
            let number = self.numbers.get(self.index - 1);
            let number = number.copied().unwrap_or(self.index);
            let data: RawLine = (level, token, line_value, tag, number);
            match token {
                // `fix_token_cont` on an empty list raises IndexError, which nothing catches: a CONT or CONC first line ends Gramps' import with a traceback.
                TOKEN_CONT => self.fix_token_cont(&data),
                TOKEN_CONC => self.fix_token_conc(&data),
                _ => {
                    let mut data = data;
                    data.2 = data
                        .2
                        .trim_start_matches(crate::pyconv::is_py_space)
                        .to_owned();
                    self.current_list.insert(0, data);
                }
            }
        }
    }
}

/// The level, tag and value of a raw line, as `__readahead` splits it; `None` where Gramps' `try` fails.
fn split_line(line: &str) -> Option<(i64, String, String)> {
    let line = line.trim_start_matches(' ').trim_end_matches(['\n', '\r']);
    let (level, rest) = match line.split_once(' ') {
        Some((a, b)) => (a, b),
        None => (line, ""),
    };
    let level = crate::pyconv::py_int(level)?;
    let rest = rest.trim_start_matches(' ');
    if rest.starts_with('@') {
        let mut parts = rest.splitn(3, '@');
        parts.next();
        // `line[1]` and `line[2]` raise IndexError when the text has fewer than two `@`.
        let xref = parts.next()?;
        let after = parts.next()?;
        let mut tag = format!("@{xref}@");
        let mut line_value = after
            .trim_start_matches(crate::pyconv::is_py_space)
            .to_owned();
        if line_value.starts_with("CONT ") || line_value.starts_with("CONC ") {
            let (a, b) = line_value.split_once(' ').unwrap_or((&line_value, ""));
            let (a, b) = (a.to_owned(), b.to_owned());
            tag = a;
            line_value = b;
        }
        Some((level, tag, line_value))
    } else {
        let (tag, value) = rest.split_once(' ').unwrap_or((rest, ""));
        Some((level, tag.to_owned(), value.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::readers::ReaderKind;
    use super::*;

    #[test]
    fn split_line_as_python() {
        assert_eq!(
            split_line("0 @I1@ INDI\n"),
            Some((0, "@I1@".into(), "INDI".into()))
        );
        assert_eq!(
            split_line("1 NAME John /Doe/\r\n"),
            Some((1, "NAME".into(), "John /Doe/".into()))
        );
        assert_eq!(split_line("x NAME"), None);
        assert_eq!(
            split_line("1 @N1@ CONT text"),
            Some((1, "CONT".into(), "text".into()))
        );
    }

    #[test]
    fn what_is_below_a_private_line_is_private() {
        let private = |kind, text: &[u8]| {
            let mut lines: Vec<usize> = Lexer::new(Reader::new(kind, text))
                .private_lines()
                .into_iter()
                .collect();
            lines.sort_unstable();
            lines
        };
        // The mark may come after what it is about, and blank lines and other letters change no number.
        let text = b"0 @I1@ INDI\r\n1 NAME Zo\xE9\r\n1 BIRT\r\n\r\n2 _X a\r\n3 _Y b\r\n2 RESN confidential\r\n1 SEX F\r\n";
        for kind in [ReaderKind::Ansel, ReaderKind::Cp1252, ReaderKind::Utf8] {
            assert_eq!(private(kind, text), [3, 5, 6, 7]);
        }
        let tabs = b"0 @I1@ INDI\n1 BIRT\n2 _X a\n2\tRESN\tconfidential\n";
        assert_eq!(private(ReaderKind::Ansel, tabs), [2, 3, 4]);
        // A text that goes on, at whatever level, closes nothing.
        let text = b"0 @I1@ INDI\n1 BIRT\n2 _X a\n0 CONT b\n2 RESN confidential\n";
        assert_eq!(private(ReaderKind::Utf8, text), [2, 3, 5]);
        // The reader of 7.0 cuts a text that starts with a space.
        let cut =
            b"0 @I1@ INDI\n1 BIRT\n2 RESN\n3 CONC  confidential\n1 DEAT\n2 _PRIV\n3 CONC  N\n";
        assert_eq!(private(ReaderKind::Utf8, cut), [2, 3]);
        let person = b"0 @I1@ INDI\n1 SEX F\n1 _PRIV Y\n0 @I2@ INDI\n1 RESN locked\n1 _X a\n";
        assert_eq!(private(ReaderKind::Ansel, person), [1, 2, 3]);
    }

    #[test]
    fn dates_of_gedcom() {
        assert_eq!(
            extract_date("1 JAN 1900").unwrap().to_string(),
            "1900-01-01"
        );
        assert_eq!(
            extract_date("BET 1900 AND 1910").unwrap().get_modifier(),
            saga_date::date::Modifier::Range
        );
        assert_eq!(
            extract_date("ABT 1900").unwrap().get_modifier(),
            saga_date::date::Modifier::About
        );
        assert_eq!(
            extract_date("@#DJULIAN@ 1 JAN 1700")
                .unwrap()
                .get_calendar(),
            Calendar::Julian
        );
    }

    #[test]
    fn a_swedish_date_may_name_its_month_in_full() {
        for text in ["12 March 1705 (Swedish)", "12 MAR 1705 (swedish)"] {
            let date = date_cnv_parse(text);
            assert_eq!(date.get_calendar(), Calendar::Swedish, "{text}");
            assert_eq!(date.get_ymd(), (1705, 3, 12), "{text}");
        }
        // The other calendars have the three letters alone.
        let date = date_cnv_parse("12 March 1705");
        assert_eq!(date.get_modifier(), Modifier::TextOnly);
    }
}
