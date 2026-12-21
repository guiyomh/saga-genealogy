//! Port of gramps/gen/datehandler/_date_uk.py
//!
//! Ukrainian date parsing (`DateParserUK`) and display (`DateDisplayUK`), registered for uk_UA, uk, ukrainian and Ukrainian with the numerical format "%d.%m.%Y".

use std::sync::Arc;

use crate::date::{Modifier, Quality};
use crate::date_ru::prepend;
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_uk.py`.
pub const HANDLER: Handler = Handler {
    locales: &["uk_UA", "uk", "ukrainian", "Ukrainian"],
    tformat: "%d.%m.%Y",
    parser: Some(|| Arc::new(ParserUK)),
    displayer: Some(|base| Box::new(DateDisplayUK(base))),
};

/// `DateParserUK`.
pub struct ParserUK;

impl ParserLocale for ParserUK {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("перед", Modifier::Before as i64),
            ("раніше", Modifier::Before as i64),
            ("після", Modifier::After as i64),
            ("п.", Modifier::After as i64),
            ("за", Modifier::After as i64),
            ("приблизно", Modifier::About as i64),
            ("прибл.", Modifier::About as i64),
            ("приб.", Modifier::About as i64),
            ("близько", Modifier::About as i64),
            ("бл.", Modifier::About as i64),
            ("біля", Modifier::About as i64),
            ("від", Modifier::From as i64),
            ("до", Modifier::To as i64),
        ]);
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("за оцінкою", Quality::Estimated as i64),
            ("за оц.", Quality::Estimated as i64),
            ("оцінено", Quality::Estimated as i64),
            ("орієнтовно", Quality::Estimated as i64),
            ("приблизно", Quality::Estimated as i64),
            ("прибл.", Quality::Estimated as i64),
            ("підраховано", Quality::Calculated as i64),
            ("підрах.", Quality::Calculated as i64),
            ("розраховано", Quality::Calculated as i64),
            ("розрахунково", Quality::Calculated as i64),
            ("розрах.", Quality::Calculated as i64),
        ]);
        prepend(
            &mut parser.bce,
            &[
                "до нашої ери",
                "до н. е.",
                "до н.е.",
                "до народження Христа",
            ],
        );
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        // Gramps adds these after `DateParser.init_strings`: the Hebrew pattern is already compiled without them.
        for (name, month) in [
            ("мархешван", 2),
            ("ве адар", 7),
            ("адар бет", 7),
            ("авів", 8),
        ] {
            parser.hebrew_to_int.insert(name.to_owned(), month);
        }
        // The span pattern, with its look-ahead, is `match_span_groups`.
        parser.patterns.range = re_match(r"(між)\s+(?P<start>.+)\s+(і|та)\s+(?P<stop>.+)", true);
    }

    fn match_span_groups(&self, text: &str) -> Option<Option<(String, String)>> {
        Some(match_span(text))
    }
}

/// Python `\s` in a `str` pattern.
fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// Python `re.IGNORECASE` on one character.
fn same_ci(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

/// Whether `word` is at `at`, ignoring case.
fn word_at(chars: &[char], at: usize, word: &str) -> bool {
    let w: Vec<char> = word.chars().collect();
    at + w.len() <= chars.len() && w.iter().zip(&chars[at..]).all(|(a, b)| same_ci(*a, *b))
}

/// The length of the run of spaces at `at`.
fn spaces_at(chars: &[char], at: usize) -> usize {
    chars[at.min(chars.len())..]
        .iter()
        .take_while(|c| is_space(**c))
        .count()
}

/// The end of the line from `at`: `.` stops at a newline.
fn line_end(chars: &[char], at: usize) -> usize {
    chars[at..]
        .iter()
        .position(|c| *c == '\n')
        .map_or(chars.len(), |i| at + i)
}

/// `re.compile(r"(з|від)\s+(?P<start>.+)\s+(по|до(?!\s+н))\s+(?P<stop>.+)", re.IGNORECASE).match(text)`, which the `regex` crate cannot compile because of the look-ahead ("до" followed by "н" is the BCE mark "до н. е."). The loops try the same choices in the same order as Python's backtracking: greedy runs longest first, alternatives left to right.
fn match_span(text: &str) -> Option<(String, String)> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let collect = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    for prefix in ["з", "від"] {
        if !word_at(&chars, 0, prefix) {
            continue;
        }
        let p = prefix.chars().count();
        for k1 in (1..=spaces_at(&chars, p)).rev() {
            let sb = p + k1;
            if sb >= n {
                continue;
            }
            for e in (sb + 1..=line_end(&chars, sb)).rev() {
                for j in (1..=spaces_at(&chars, e)).rev() {
                    let kp = e + j;
                    for keyword in ["по", "до"] {
                        if !word_at(&chars, kp, keyword) {
                            continue;
                        }
                        let ke = kp + 2;
                        let run = spaces_at(&chars, ke);
                        if keyword == "до"
                            && run > 0
                            && ke + run < n
                            && same_ci(chars[ke + run], 'н')
                        {
                            continue;
                        }
                        for k in (1..=run).rev() {
                            let ss = ke + k;
                            let se = line_end(&chars, ss);
                            if se > ss {
                                return Some((collect(sb, e), collect(ss, se)));
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

/// `DateDisplayUK`.
pub struct DateDisplayUK(pub DisplayBase);

impl DateDisplay for DateDisplayUK {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn display(&self, date: &crate::date::Date) -> String {
        self.display_formatted(date)
    }

    fn bce_str(&self) -> &str {
        "%s до н.е."
    }
}

#[cfg(test)]
mod tests {
    use super::match_span;

    #[test]
    fn span_skips_the_bce_mark() {
        let g = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
        assert_eq!(match_span("з 1700 до 1800"), g("1700", "1800"));
        assert_eq!(match_span("з 1700 по 1800"), g("1700", "1800"));
        // "до н. е." is a BCE mark, not the end of the span.
        assert_eq!(
            match_span("з 1700 до н. е. по 1800"),
            g("1700 до н. е.", "1800")
        );
        assert_eq!(match_span("з 1700 до Н. е."), None);
        assert_eq!(match_span("Від 1 до 2 до 3"), g("1 до 2", "3"));
        assert_eq!(match_span("з 1700"), None);
        // Results of Python's `re` on the same pattern.
        assert_eq!(match_span("з  а   до  "), g("а  ", " "));
        assert_eq!(match_span("з а до  н"), None);
        assert_eq!(match_span("З а  ДО\tб"), g("а ", "б"));
    }
}
