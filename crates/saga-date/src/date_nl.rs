//! Port of gramps/gen/datehandler/_date_nl.py
//!
//! Dutch date parsing (`DateParserNL`) and display (`DateDisplayNL`), registered for nl_NL, dutch, Dutch, nl_BE and nl with the numerical format "%d-%m-%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_nl.py`.
pub const HANDLER: Handler = Handler {
    locales: &["nl_NL", "dutch", "Dutch", "nl_BE", "nl"],
    tformat: "%d-%m-%Y",
    parser: Some(|| Arc::new(ParserNL)),
    displayer: Some(|base| Box::new(DateDisplayNL::new(base))),
};

/// `DateParserNL`.
pub struct ParserNL;

impl ParserLocale for ParserNL {
    fn class_tables(&self, parser: &mut DateParser) {
        // `month_to_int = DateParser.month_to_int`: the class body adds its names to the base class dictionary, before any prefix table is built.
        let months: &[(&str, i64)] = &[
            ("januari", 1),
            ("jan", 1),
            ("januaris", 1),
            ("feber", 2),
            ("februaris", 2),
            ("merz", 3),
            ("maa", 3),
            ("mrt", 3),
            ("aprilis", 4),
            ("maius", 5),
            ("junius", 6),
            ("julius", 7),
            ("augst", 8),
            ("7ber", 9),
            ("7bris", 9),
            ("8ber", 10),
            ("8bris", 10),
            ("9ber", 11),
            ("9bris", 11),
            ("10ber", 12),
            ("10bris", 12),
            ("xber", 12),
            ("xbris", 12),
        ];
        for (name, month) in months {
            parser.month_to_int.insert((*name).to_owned(), *month);
        }
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("voor", Modifier::Before as i64),
            ("na", Modifier::After as i64),
            ("ca.", Modifier::About as i64),
            ("circa", Modifier::About as i64),
            ("om", Modifier::About as i64),
            ("omstreeks", Modifier::About as i64),
            ("ongeveer", Modifier::About as i64),
            ("rond", Modifier::About as i64),
            ("tegen", Modifier::About as i64),
            ("van", Modifier::From as i64),
            ("tot", Modifier::To as i64),
        ]);
        // A class attribute of its own: `self.calendar_to_int` no longer reads the translated names of the prefix table.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregoriaans", Calendar::Gregorian.code()),
            ("greg.", Calendar::Gregorian.code()),
            ("juliaans", Calendar::Julian.code()),
            ("jul.", Calendar::Julian.code()),
            ("hebreeuws", Calendar::Hebrew.code()),
            ("hebr.", Calendar::Hebrew.code()),
            ("islamitisch", Calendar::Islamic.code()),
            ("isl.", Calendar::Islamic.code()),
            ("frans republiekeins", Calendar::French.code()),
            ("fran.", Calendar::French.code()),
            ("persisch", Calendar::Persian.code()),
            ("zweeds", Calendar::Swedish.code()),
            ("z", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("geschat", Quality::Estimated as i64),
            ("gesch.", Quality::Estimated as i64),
            ("berekend", Quality::Calculated as i64),
            ("ber.", Quality::Calculated as i64),
        ]);
        let mut bce: Vec<String> = ["voor onze tijdrekening", "voor Christus", "v. Chr."]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        bce.append(&mut parser.bce);
        parser.bce = bce;
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        let jmon_str = re_longest_first(parser.hebrew_to_int_view().keys());
        let p = &mut parser.patterns;
        p.span = re_match(r"(van)\s+(?P<start>.+)\s+(tot)\s+(?P<stop>.+)", true);
        p.range = re_match(r"tussen\s+(?P<start>.+)\s+en\s+(?P<stop>.+)", true);
        // ".?" after the day, and no "\s*$" at the end.
        p.text2 = re_match(&format!(r"(\d+)?.?\s+?{mon_str}\s*((\d+)(/\d+)?)?"), true);
        p.jtext2 = re_match(&format!(r"(\d+)?.?\s+?{jmon_str}\s*((\d+)(/\d+)?)?"), true);
    }
}

/// `DateDisplayNL`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str` and `_qual_str` are hidden by the catalogue's, which `DateDisplay.__init__` assigns, so they are not ported.
pub struct DateDisplayNL {
    base: DisplayBase,
}

impl DateDisplayNL {
    pub fn new(base: DisplayBase) -> Self {
        Self { base }
    }
}

/// `months[month]` as text; Gramps fails on a month beyond the table (`IndexError`), Saga shows the number.
fn month_text(months: &[saga_i18n::lexeme::Lexeme], month: i64) -> String {
    usize::try_from(month)
        .ok()
        .and_then(|i| months.get(i))
        .map_or_else(|| month.to_string(), ToString::to_string)
}

impl DateDisplay for DateDisplayNL {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn bce_str(&self) -> &str {
        "%s v. Chr."
    }

    fn formats(&self) -> Vec<String> {
        [
            "JJJJ-MM-DD (ISO)",
            "Numeriek DD/MM/JJJJ",
            "Maand Dag, Jaar",
            "Mnd. Dag Jaar",
            "Dag Maand Jaar",
            "Dag Mnd. Jaar",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayNL.display`.
    fn display(&self, date: &Date) -> String {
        let modifier = date.get_modifier();
        let cal = date.get_calendar();
        let start = date.get_start_date();
        let qual_str = self.qual_str(date.get_quality());
        if modifier == Modifier::TextOnly {
            return date.get_text().to_owned();
        }
        if start == Date::EMPTY {
            return String::new();
        }
        let scal = self.format_extras(cal, date.get_new_year());
        match modifier {
            Modifier::Span => {
                let d1 = self.display_cal(cal, start, "");
                let d2 = self.display_cal(cal, date.get_stop_date(), "");
                format!("{qual_str}van {d1} tot {d2}{scal}")
            }
            Modifier::Range => {
                let d1 = self.display_cal(cal, start, "");
                let d2 = self.display_cal(cal, date.get_stop_date(), "");
                format!("{qual_str}tussen {d1} en {d2}{scal}")
            }
            _ => {
                let text = self.display_cal(cal, start, "");
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
        }
    }

    /// `DateDisplayNL._display_gregorian`: six formats of its own.
    fn display_gregorian(&self, date_val: Dmy, _inflect: &str) -> String {
        let b = self.base();
        let long = |m: i64| month_text(&b.ds.long_months, m);
        let short = |m: i64| month_text(&b.ds.short_months, m);
        let year = self.slash_year(date_val.year, date_val.slash);
        let (d, m, y) = (date_val.day, date_val.month, date_val.year);
        // "month year" or "year" when the day is missing; otherwise the full date.
        let partial = |name: &dyn Fn(i64) -> String, full: String| -> String {
            if d == 0 {
                if m == 0 {
                    year.clone()
                } else {
                    format!("{} {year}", name(m))
                }
            } else {
                full
            }
        };
        let value = match b.format {
            0 => return self.display_iso(date_val),
            1 if date_val.slash => return self.display_iso(date_val),
            1 => {
                if d == 0 && m == 0 {
                    y.to_string()
                } else {
                    b.dhformat
                        .replace("%m", &m.to_string())
                        .replace("%d", &d.to_string())
                        .replace("%Y", &y.abs().to_string())
                        .replace('-', "/")
                }
            }
            2 => partial(&long, format!("{} {d}, {year}", long(m))),
            3 => partial(&short, format!("{} {d}, {year}", short(m))),
            4 => partial(&long, format!("{d} {} {year}", long(m))),
            _ => partial(&short, format!("{d} {} {year}", short(m))),
        };
        if y < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}
