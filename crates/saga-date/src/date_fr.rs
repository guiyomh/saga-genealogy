//! Port of gramps/gen/datehandler/_date_fr.py
//!
//! French date parsing (`DateParserFR`) and display (`DateDisplayFR`), registered for fr_FR, fr, french, French, fr_CA, fr_BE and fr_CH with the numerical format "%d/%m/%Y".

use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use regex::Regex;

use crate::date::{Calendar, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, prepend, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_fr.py`.
pub const HANDLER: Handler = Handler {
    locales: &["fr_FR", "fr", "french", "French", "fr_CA", "fr_BE", "fr_CH"],
    tformat: "%d/%m/%Y",
    parser: Some(|| Arc::new(ParserFR)),
    displayer: Some(|base| Box::new(DateDisplayFR::new(base))),
};

/// A date that names its month as it is often written, and nothing else: "le 1er mars 1850", "12 janv. 1850", "12 aout 1850".
static USUAL: LazyLock<Regex> = LazyLock::new(|| {
    re_match(
        r"(?:le\s+)?(?:(?P<day>1)er\s+|(?P<days>\d+)\s+)?(?P<month>\p{Alphabetic}+)\.?(?P<year>\s+\d+(?:/\d+)?)\s*$",
        false,
    )
});

/// `DateParserFR`.
pub struct ParserFR;

impl ParserLocale for ParserFR {
    fn plain<'t>(&self, text: &'t str) -> Cow<'t, str> {
        let Some(caps) = USUAL.captures(text) else {
            return text.into();
        };
        let day = caps.name("day").or(caps.name("days"));
        let month = match &caps["month"] {
            "fevrier" | "fevr" | "fev" => "février",
            "aout" => "août",
            "decembre" | "dec" => "décembre",
            month => month,
        };
        let day = day.map_or(String::new(), |day| format!("{} ", day.as_str()));
        format!("{day}{month}{}", &caps["year"]).into()
    }

    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = Keywords::new(&[
            ("avant", Modifier::Before),
            ("av.", Modifier::Before),
            // Gramps leaves out "av", which broke the Hebrew month "Av", and "<", for XML and HTML.
            ("après", Modifier::After),
            ("ap.", Modifier::After),
            ("ap", Modifier::After),
            ("environ", Modifier::About),
            ("env.", Modifier::About),
            ("env", Modifier::About),
            ("circa", Modifier::About),
            ("ca.", Modifier::About),
            ("ca", Modifier::About),
            ("c.", Modifier::About),
            ("vers", Modifier::About),
            ("~", Modifier::About),
            ("de", Modifier::From),
            ("à", Modifier::To),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("estimée", Quality::Estimated),
            ("est.", Quality::Estimated),
            ("est", Quality::Estimated),
            ("calculée", Quality::Calculated),
            ("calc.", Quality::Calculated),
            ("calc", Quality::Calculated),
            ("comptée", Quality::Calculated),
            ("compt.", Quality::Calculated),
            ("compt", Quality::Calculated),
        ]);
        prepend(
            &mut parser.bce,
            &[
                "avant le calendrier",
                "avant notre ère",
                "avant JC",
                "avant J.C",
            ],
        );
    }

    fn before_init_strings(&self, parser: &mut DateParser) {
        parser.calendar_to_int.extend(&[
            ("révolutionnaire", Calendar::French),
            ("r", Calendar::French),
            ("perse", Calendar::Persian),
        ]);
        parser.month_to_int.extend(&[
            ("januaris", 1),
            ("januarii", 1),
            ("januarius", 1),
            ("janer", 1),
            ("jänner", 1),
            ("jenner", 1),
            ("hartmonat", 1),
            ("hartung", 1),
            ("horn", 1),
            ("eismond", 1),
            ("februaris", 2),
            ("februarii", 2),
            ("februarius", 2),
            ("hornig", 2),
            ("hornung", 2),
            ("wintermonat", 2),
            ("taumond", 2),
            ("narrenmond", 2),
            ("martii", 3),
            ("martius", 3),
            ("lenzing", 3),
            ("aprilis", 4),
            ("ostermond", 4),
            ("maius", 5),
            ("maii", 5),
            ("maien", 5),
            ("bluviose", 5),
            ("wonnemond", 5),
            ("wiesenmonat", 5),
            ("junius", 6),
            ("junii", 6),
            ("vendose", 6),
            ("brachet", 6),
            ("julius", 7),
            ("julii", 7),
            ("heuet", 7),
            ("heuert", 7),
            ("augustus", 8),
            ("augusti", 8),
            ("ernting", 8),
            ("septembris", 9),
            ("7bre", 9),
            ("7bris", 9),
            ("september", 9),
            ("scheidling", 9),
            ("october", 10),
            ("octobris", 10),
            ("8bre", 10),
            ("8bris", 10),
            ("gilbhard", 10),
            ("november", 11),
            ("novembris", 11),
            ("9bre", 11),
            ("9bris", 11),
            ("nebelmonat", 11),
            ("nebelung", 11),
            ("december", 12),
            ("decembris", 12),
            ("10bre", 12),
            ("10bris", 12),
            ("xbre", 12),
            ("xbris", 12),
            ("julmond", 12),
            ("christmond", 12),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int.words());
        let jmon_str = re_longest_first(parser.hebrew_to_int.words());
        let fmon_str = re_longest_first(parser.french_to_int.words());
        let pmon_str = re_longest_first(parser.persian_to_int.words());
        let imon_str = re_longest_first(parser.islamic_to_int.words());
        let smon_str = re_longest_first(parser.month_to_int.words());
        let p = &mut parser.patterns;
        // Different from the base, to avoid the Gregorian / French calendar conversion bug (+/-10 days).
        p.numeric = re_match(r"((\d+)[/\. ])?\s*((\d+)[/\.])?\s*(\d+)\s*$", false);
        p.span = re_match(r"(de)\s+(?P<start>.+)\s+(à)\s+(?P<stop>.+)", true);
        p.range = re_match(
            r"(entre|ent\.|ent)\s+(?P<start>.+)\s+(et)\s+(?P<stop>.+)",
            true,
        );
        // Different from the base: ".?" after the first date, and no "\s*$" at the end.
        let text2 = |mon: &str| re_match(&format!(r"(\d+)?.?\s+?{mon}\s*((\d+)(/\d+)?)?"), true);
        p.gregorian.month_within = text2(&mon_str);
        p.hebrew.month_within = text2(&jmon_str);
        p.french.month_within = text2(&fmon_str);
        p.persian.month_within = text2(&pmon_str);
        p.islamic.month_within = text2(&imon_str);
        p.swedish.month_within = text2(&smon_str);
    }
}

/// `DateDisplayFR`.
pub struct DateDisplayFR {
    base: DisplayBase,
    formats: Vec<String>,
}

impl DateDisplayFR {
    pub fn new(base: DisplayBase) -> Self {
        // formats_changed: the numerical format is named after the locale's own, "Défaut système (J/M/A)".
        let example = base
            .dhformat
            .replace("%d", "J")
            .replace("%m", "M")
            .replace("%Y", "A");
        let formats = vec![
            "AAAA-MM-JJ (ISO)".to_owned(),
            format!("Défaut système ({example})"),
            "Jour Mois Année".to_owned(),
            "Jour MOI Année".to_owned(),
            "Jour. Mois Année".to_owned(),
            "Jour. MOI Année".to_owned(),
            "Mois Jour, Année".to_owned(),
            "MOI Jour, Année".to_owned(),
            "JJ/MM/AAAA".to_owned(),
        ];
        Self { base, formats }
    }
}

impl DateDisplay for DateDisplayFR {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn display(&self, date: &crate::date::Date) -> String {
        self.display_formatted(date)
    }

    fn bce_str(&self) -> &str {
        "%s avant le calendrier"
    }

    fn formats(&self) -> Vec<String> {
        self.formats.clone()
    }

    /// `DateDisplayFR._display_gregorian`: nine formats of its own.
    fn display_gregorian(&self, date_val: Dmy, _inflect: &str) -> String {
        let b = self.base();
        let long = |m: i64| {
            usize::try_from(m)
                .ok()
                .and_then(|i| b.ds.long_months.get(i))
                .map_or_else(|| m.to_string(), ToString::to_string)
        };
        let short = |m: i64| {
            usize::try_from(m)
                .ok()
                .and_then(|i| b.ds.short_months.get(i))
                .map_or_else(|| m.to_string(), ToString::to_string)
        };
        let year = self.slash_year(date_val.year, date_val.slash);
        let (d, m, y) = (date_val.day, date_val.month, date_val.year);
        // "month year" or "year" when the day or the month is missing; otherwise the full date.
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
            1 => {
                if y < 0 || date_val.slash {
                    return self.display_iso(date_val);
                }
                if d == 0 && m == 0 {
                    y.to_string()
                } else {
                    // Unlike the base display, the year keeps its sign and "-" is not replaced.
                    b.dhformat
                        .replace("%m", &m.to_string())
                        .replace("%d", &d.to_string())
                        .replace("%Y", &y.to_string())
                }
            }
            2 => partial(&long, format!("{d} {} {year}", long(m))),
            3 => partial(&short, format!("{d} {} {year}", short(m))),
            4 => partial(&long, format!("{d}. {} {year}", long(m))),
            5 => partial(&short, format!("{d}. {} {year}", short(m))),
            6 => partial(&long, format!("{} {d}, {year}", long(m))),
            7 => partial(&short, format!("{} {d}, {year}", short(m))),
            8 => {
                // French numerical with zeros.
                if y < 0 || date_val.slash {
                    return self.display_iso(date_val);
                }
                if d == 0 && m == 0 {
                    y.to_string()
                } else {
                    b.dhformat
                        .replace("%m", &format!("{m:02}"))
                        .replace("%d", &format!("{d:02}"))
                        .replace("%Y", &y.to_string())
                }
            }
            _ => return self.display_iso(date_val),
        };
        if y < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}
