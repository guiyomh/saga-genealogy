//! Port of gramps/gen/datehandler/_date_de.py
//!
//! German date parsing (`DateParserDE`) and display (`DateDisplayDE`), registered for de_DE, german, German, de_CH, de_LI, de_LU, de_BE and de with the numerical format "%d.%m.%Y", and again for de_AT (`DateParserDE_AT`, `DateDisplayDE_AT`, which add nothing).

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The first `register_datehandler` call of `_date_de.py`.
pub const HANDLER: Handler = Handler {
    locales: &[
        "de_DE", "german", "German", "de_CH", "de_LI", "de_LU", "de_BE", "de",
    ],
    tformat: "%d.%m.%Y",
    parser: Some(|| Arc::new(ParserDE)),
    displayer: Some(|base| Box::new(DateDisplayDE::new(base))),
};

/// The second `register_datehandler` call: `DateParserDE_AT` and `DateDisplayDE_AT`, empty subclasses.
pub const HANDLER_AT: Handler = Handler {
    locales: &["de_AT"],
    tformat: "%d.%m.%Y",
    parser: Some(|| Arc::new(ParserDE)),
    displayer: Some(|base| Box::new(DateDisplayDE::new(base))),
};

/// `DateParserDE`.
pub struct ParserDE;

impl ParserLocale for ParserDE {
    fn class_tables(&self, parser: &mut DateParser) {
        // `month_to_int = DateParser.month_to_int`: the class body adds its names to the base class dictionary, before any prefix table is built.
        let months: &[(&str, i64)] = &[
            ("januar", 1),
            ("jan", 1),
            ("jänner", 1),
            ("jän", 1),
            ("januaris", 1),
            ("ianarius", 1),
            ("januarii", 1),
            ("januarius", 1),
            ("january", 1),
            ("ianuary", 1),
            ("mensis", 1),
            ("februaris", 2),
            ("februarii", 2),
            ("februarius", 2),
            ("february", 2),
            ("martii", 3),
            ("martius", 3),
            ("martij", 3),
            ("marty", 3),
            ("aprilis", 4),
            ("maius", 5),
            ("majus", 5),
            ("maii", 5),
            ("maij", 5),
            ("may", 5),
            ("junius", 6),
            ("iunius", 6),
            ("junii", 6),
            ("iunius", 6),
            ("junij", 6),
            ("iunij", 6),
            ("juny", 6),
            ("iuny", 6),
            ("julius", 7),
            ("iulius", 7),
            ("julii", 7),
            ("iulii", 7),
            ("july", 7),
            ("iuly", 7),
            ("quintilis", 7),
            ("augustus", 8),
            ("augusti", 8),
            ("sextilis", 8),
            ("septembris", 9),
            ("7ber", 9),
            ("7bris", 9),
            ("viiber", 9),
            ("viibris", 9),
            ("september", 9),
            ("october", 10),
            ("octobris", 10),
            ("8bris", 10),
            ("viiiber", 10),
            ("viiibris", 10),
            ("novembris", 11),
            ("9ber", 11),
            ("9bris", 11),
            ("ixber", 11),
            ("ixbris", 11),
            ("november", 11),
            ("decembris", 12),
            ("10bris", 12),
            ("xbris", 12),
            ("december", 12),
            ("jenner", 1),
            ("feber", 2),
            ("merz", 3),
            ("augst", 8),
            ("7ber", 9),
            ("8ber", 10),
            ("9ber", 11),
            ("10ber", 12),
            ("xber", 12),
            ("hartung", 1),
            ("hartmonat", 1),
            ("hartmond", 1),
            ("eismond", 1),
            ("eismonat", 1),
            ("lassmonat", 1),
            ("wolfsmonat", 1),
            ("wintermonat", 1),
            ("hornung", 2),
            ("hintester", 2),
            ("sporkel", 2),
            ("spörkel", 2),
            ("rebmonat", 2),
            ("schmelzmond", 2),
            ("taumond", 2),
            ("narrenmond", 2),
            ("rebmond", 2),
            ("letzter Wintermonat", 2),
            ("lenzing", 3),
            ("lenzmond", 3),
            ("lenzmonat", 3),
            ("frühlingsmonat", 3),
            ("launing", 4),
            ("grasmond", 4),
            ("ostermond", 4),
            ("ostermonat", 4),
            ("beuet", 5),
            ("blühmond", 5),
            ("winnemond", 5),
            ("wonnemond", 5),
            ("wonnemonat", 5),
            ("weidenmonat", 5),
            ("blumenmond", 5),
            ("brachet", 6),
            ("brachmond", 6),
            ("brachmonat", 6),
            ("johannismond", 6),
            ("weidemaent", 6),
            ("heuet", 7),
            ("heuert", 7),
            ("heumond", 7),
            ("heumonat", 7),
            ("bärenmonat", 7),
            ("honigmond", 7),
            ("honigmonat", 7),
            ("ernting", 8),
            ("erntemond", 8),
            ("bisemond", 8),
            ("holzing", 9),
            ("holzmond", 9),
            ("scheiding", 9),
            ("scheidung", 9),
            ("erster herbstmond", 9),
            ("herbstmonat", 9),
            ("engelmonat", 9),
            ("gilbhard", 10),
            ("gilbhart", 10),
            ("weinmond", 10),
            ("weinmonat", 10),
            ("zweiter herbstmond", 10),
            ("windmond", 11),
            ("windmonat", 11),
            ("nebelung", 11),
            ("nebelmond", 11),
            ("schlachtmond", 11),
            ("wintermond", 11),
            ("dritter herbstmond", 11),
            ("julmond", 12),
            ("heilmond", 12),
            ("christmond", 12),
            ("christmonat", 12),
            ("dustermond", 12),
            ("heiligenmonat", 12),
            ("wendeling", 11),
        ];
        for (name, month) in months {
            parser.month_to_int.insert((*name).to_owned(), *month);
        }
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("vor", Modifier::Before as i64),
            ("nach", Modifier::After as i64),
            ("gegen", Modifier::About as i64),
            ("um", Modifier::About as i64),
            ("etwa", Modifier::About as i64),
            ("circa", Modifier::About as i64),
            ("ca.", Modifier::About as i64),
            ("ab", Modifier::From as i64),
            ("von", Modifier::From as i64),
            ("bis", Modifier::To as i64),
        ]);
        // A class attribute of its own: `self.calendar_to_int` no longer reads the translated names of the prefix table.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregorianisch", Calendar::Gregorian.code()),
            ("greg.", Calendar::Gregorian.code()),
            ("julianisch", Calendar::Julian.code()),
            ("jul.", Calendar::Julian.code()),
            ("hebräisch", Calendar::Hebrew.code()),
            ("hebr.", Calendar::Hebrew.code()),
            ("islamisch", Calendar::Islamic.code()),
            ("isl.", Calendar::Islamic.code()),
            ("französisch republikanisch", Calendar::French.code()),
            ("franz.", Calendar::French.code()),
            ("persisch", Calendar::Persian.code()),
            ("schwedisch", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("geschätzt", Quality::Estimated as i64),
            ("gesch.", Quality::Estimated as i64),
            ("errechnet", Quality::Calculated as i64),
            ("berechnet", Quality::Calculated as i64),
            ("ber.", Quality::Calculated as i64),
        ]);
        let mut bce: Vec<String> = [
            "vor unserer Zeitrechnung",
            "vor unserer Zeit",
            "vor der Zeitrechnung",
            "vor der Zeit",
            "v. u. Z.",
            "v. d. Z.",
            "v.u.Z.",
            "v.d.Z.",
            "vor Christi Geburt",
            "vor Christus",
            "v. Chr.",
        ]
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
        p.span = re_match(r"(von|vom)\s+(?P<start>.+)\s+(bis)\s+(?P<stop>.+)", true);
        p.range = re_match(r"zwischen\s+(?P<start>.+)\s+und\s+(?P<stop>.+)", true);
        // ".?" after the day, and no "\s*$" at the end.
        p.text2 = re_match(&format!(r"(\d+)?.?\s+?{mon_str}\s*((\d+)(/\d+)?)?"), true);
        p.jtext2 = re_match(&format!(r"(\d+)?.?\s+?{jmon_str}\s*((\d+)(/\d+)?)?"), true);
    }
}

/// `DateDisplayDE`. Its class attributes `calendar`, `_mod_str` and `_qual_str` are hidden by the instance attributes `DateDisplay.__init__` takes from the catalogue, so they are not ported.
pub struct DateDisplayDE {
    base: DisplayBase,
}

impl DateDisplayDE {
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

impl DateDisplay for DateDisplayDE {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn bce_str(&self) -> &str {
        "%s v. u. Z."
    }

    fn formats(&self) -> Vec<String> {
        [
            "JJJJ-MM-DD (ISO)",
            "Numerisch",
            "Monat Tag Jahr",
            "MONAT Tag Jahr",
            "Tag. Monat Jahr",
            "Tag. MONAT Jahr",
            "Numerisch mit führenden Nullen",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayDE.display`.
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
                format!("{qual_str}von {d1} bis {d2}{scal}")
            }
            Modifier::Range => {
                let d1 = self.display_cal(cal, start, "");
                let d2 = self.display_cal(cal, date.get_stop_date(), "");
                format!("{qual_str}zwischen {d1} und {d2}{scal}")
            }
            _ => {
                let text = self.display_cal(cal, start, "");
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
        }
    }

    /// `DateDisplayDE._display_gregorian`: seven formats of its own.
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
        let numerical = |pad: bool| -> String {
            if d == 0 && m == 0 {
                y.to_string()
            } else {
                let (ms, ds) = if pad {
                    (format!("{m:02}"), format!("{d:02}"))
                } else {
                    (m.to_string(), d.to_string())
                };
                b.dhformat
                    .replace("%m", &ms)
                    .replace("%d", &ds)
                    .replace("%Y", &y.to_string())
            }
        };
        let value = match b.format {
            0 => return self.display_iso(date_val),
            1 | 6 if date_val.slash => return self.display_iso(date_val),
            1 => numerical(false),
            2 => partial(&long, format!("{} {d}, {year}", long(m))),
            3 => partial(&short, format!("{} {d}, {year}", short(m))),
            4 => partial(&long, format!("{d}. {} {year}", long(m))),
            6 => numerical(true),
            _ => partial(&short, format!("{d}. {} {year}", short(m))),
        };
        if y < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}
