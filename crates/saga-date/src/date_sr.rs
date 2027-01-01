//! Port of gramps/gen/datehandler/_date_sr.py
//!
//! Serbian date parsing (`DateParserSR`) and display, in Latin script (`DateDisplaySR_Latin`) and Cyrillic script (`DateDisplaySR_Cyrillic`), both with the numerical format "%d.%m.%Y.".

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::date_pl::roman;
use crate::date_ru::month_at;
use crate::date_sk::display_words;
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, prepend, re_longest_first, re_match};

/// The first `register_datehandler` call of `_date_sr.py`: Latin script.
pub const HANDLER_LATIN: Handler = Handler {
    locales: &[
        "sr_RS.utf8@latin",
        "srpski",
        "Srpski",
        "sr_Latn",
        "sr_Latn_RS",
        "sr_RS@latin",
    ],
    tformat: "%d.%m.%Y.",
    parser: Some(|| Arc::new(ParserSR)),
    displayer: Some(|base| Box::new(DateDisplaySR::new(base, &LATIN))),
};

/// The second `register_datehandler` call of `_date_sr.py`: Cyrillic script.
pub const HANDLER: Handler = Handler {
    locales: &[
        "sr_RS",
        "sr",
        "sr_Cyrl",
        "sr_Cyrl_RS",
        "српски",
        "Српски",
        "serbian",
    ],
    tformat: "%d.%m.%Y.",
    parser: Some(|| Arc::new(ParserSR)),
    displayer: Some(|base| Box::new(DateDisplaySR::new(base, &CYRILLIC))),
};

/// The names `DateParserSR` adds, in its class body, to `DateParser.month_to_int` (its own `month_to_int` is the same dictionary).
const MONTHS: &[(&str, i64)] = &[
    ("januar", 1),
    ("januara", 1),
    ("jan", 1),
    ("јан", 1),
    ("јануара", 1),
    ("јануар", 1),
    ("i", 1),
    ("februar", 2),
    ("februara", 2),
    ("feb", 2),
    ("феб", 2),
    ("фебруар", 2),
    ("фебруара", 2),
    ("ii", 2),
    ("mart", 3),
    ("marta", 3),
    ("mar", 3),
    ("мар", 3),
    ("март", 3),
    ("марта", 3),
    ("iii", 3),
    ("april", 4),
    ("aprila", 4),
    ("apr", 4),
    ("апр", 4),
    ("април", 4),
    ("априла", 4),
    ("iv", 4),
    ("maj", 5),
    ("maja", 5),
    ("мај", 5),
    ("маја", 5),
    ("v", 5),
    ("jun", 6),
    ("juna", 6),
    ("јун", 6),
    ("јуна", 6),
    ("vi", 6),
    ("jul", 7),
    ("jula", 7),
    ("јул", 7),
    ("јула", 7),
    ("vii", 7),
    ("avgust", 8),
    ("avgusta", 8),
    ("avg", 8),
    ("авг", 8),
    ("август", 8),
    ("августа", 8),
    ("viii", 8),
    ("septembar", 9),
    ("septembra", 9),
    ("sep", 9),
    ("сеп", 9),
    ("септембар", 9),
    ("септембра", 9),
    ("ix", 9),
    ("oktobar", 10),
    ("oktobra", 10),
    ("okt", 10),
    ("окт", 10),
    ("октобар", 10),
    ("октобра", 10),
    ("x", 10),
    ("novembar", 11),
    ("novembra", 11),
    ("nov", 11),
    ("нов", 11),
    ("новембар", 11),
    ("новембра", 11),
    ("xi", 11),
    ("decembar", 12),
    ("decembra", 12),
    ("dec", 12),
    ("дец", 12),
    ("децембар", 12),
    ("децембра", 12),
    ("xii", 12),
];

/// `DateParserSR`.
pub struct ParserSR;

impl ParserLocale for ParserSR {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.month_to_int.extend(MONTHS);
        parser.modifier_to_int = Keywords::new(&[
            ("pre", Modifier::Before),
            ("posle", Modifier::After),
            ("oko", Modifier::About),
            ("cca", Modifier::About),
            ("пре", Modifier::Before),
            ("после", Modifier::After),
            ("око", Modifier::About),
            ("од", Modifier::From),
            ("до", Modifier::To),
        ]);
        // Its own list. "pers. " and "перс. " end with a space, as in Gramps.
        parser.calendar_to_int = Keywords::complete(&[
            ("gregorijanski", Calendar::Gregorian),
            ("greg.", Calendar::Gregorian),
            ("julijanski", Calendar::Julian),
            ("jul.", Calendar::Julian),
            ("hebrejski", Calendar::Hebrew),
            ("hebr.", Calendar::Hebrew),
            ("islamski", Calendar::Islamic),
            ("isl.", Calendar::Islamic),
            ("francuski republikanski", Calendar::French),
            ("franc.", Calendar::French),
            ("persijski", Calendar::Persian),
            ("pers. ", Calendar::Persian),
            ("švedski", Calendar::Swedish),
            ("šv.", Calendar::Swedish),
            ("грегоријански", Calendar::Gregorian),
            ("грег.", Calendar::Gregorian),
            ("јулијански", Calendar::Julian),
            ("јул.", Calendar::Julian),
            ("хебрејски", Calendar::Hebrew),
            ("хебр.", Calendar::Hebrew),
            ("исламски", Calendar::Islamic),
            ("исл.", Calendar::Islamic),
            ("француски републикански", Calendar::French),
            ("франц.", Calendar::French),
            ("персијски", Calendar::Persian),
            ("перс. ", Calendar::Persian),
            ("шведски", Calendar::Swedish),
            ("шв", Calendar::Swedish),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("procenjeno", Quality::Estimated),
            ("pro.", Quality::Estimated),
            ("izračunato", Quality::Calculated),
            ("izr.", Quality::Calculated),
            ("процењено", Quality::Estimated),
            ("про.", Quality::Estimated),
            ("приближно", Quality::Estimated),
            ("израчунато", Quality::Calculated),
            ("изр.", Quality::Calculated),
            ("прорачунато", Quality::Calculated),
        ]);
        // Gramps misses a comma after "п.н.е.", so two marks become one string.
        prepend(
            &mut parser.bce,
            &[
                "пре нове ере",
                "пре Христа",
                "п.н.е.pre nove ere",
                "pre Hrista",
                "p.n.e.",
            ],
        );
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int.words());
        let p = &mut parser.patterns;
        p.gregorian.month_within = re_match(
            &format!(r"(\d+)?\.?\s*?{mon_str}\s*((\d+)(/\d+)?)?\.?\s*$"),
            true,
        );
        p.numeric = re_match(r"((\d+)[/\. ])?\s*((\d+)[/\.])?\s*(\d+)\.?$", false);
        p.span = re_match(r"(od|од|из)\s+(?P<start>.+)\s+(do|до)\s+(?P<stop>.+)", true);
        p.range = re_match(
            r"(između|између)\s+(?P<start>.+)\s+(i|и)\s+(?P<stop>.+)",
            true,
        );
    }
}

/// What `DateDisplaySR_Latin` and `DateDisplaySR_Cyrillic` define that is read: their class attributes `long_months`, `short_months`, `calendar`, `_mod_str` and `_qual_str` are hidden by those `DateDisplay.__init__` assigns from the catalogue.
pub struct Script {
    bce_str: &'static str,
    formats: [&'static str; 5],
    span: (&'static str, &'static str),
    range: (&'static str, &'static str),
}

/// `DateDisplaySR_Latin`.
pub const LATIN: Script = Script {
    bce_str: "%s p.n.e.",
    formats: [
        "GGGG-MM-DD (ISO-8601)",
        "Numerički (DD.MM.GGGG.)",
        "D. MMM GGGG.",
        "D. Mesec GGGG.",
        "D. Rb GGGG.",
    ],
    span: ("od", "do"),
    range: ("između", "i"),
};

/// `DateDisplaySR_Cyrillic`.
pub const CYRILLIC: Script = Script {
    bce_str: "%s п.н.е.",
    formats: [
        "ГГГГ-ММ-ДД (ISO-8601)",
        "Нумеричка (ДД.ММ.ГГГГ.)",
        "Д. МММ ГГГГ.",
        "Д. Месец ГГГГ.",
        "Д. Rb ГГГГ.",
    ],
    span: ("из", "до"),
    range: ("између", "и"),
};

/// `DateDisplaySR_Base` with the attributes of one of its two subclasses.
pub struct DateDisplaySR {
    base: DisplayBase,
    script: &'static Script,
}

impl DateDisplaySR {
    pub fn new(base: DisplayBase, script: &'static Script) -> Self {
        Self { base, script }
    }
}

impl DateDisplay for DateDisplaySR {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn display(&self, date: &Date) -> String {
        display_words(self, date, self.script.span, self.script.range)
    }

    fn bce_str(&self) -> &str {
        self.script.bce_str
    }

    fn formats(&self) -> Vec<String> {
        self.script
            .formats
            .iter()
            .map(|f| (*f).to_owned())
            .collect()
    }

    /// `DateDisplaySR_Base._display_gregorian`: five formats of its own, each ending with a period.
    fn display_gregorian(&self, date_val: Dmy, _inflect: &str) -> String {
        let b = self.base();
        let year = self.slash_year(date_val.year, date_val.slash);
        let (d, m, y) = (date_val.day, date_val.month, date_val.year);
        let named = |name: String| match (d, m) {
            (0, 0) => format!("{year}."),
            (0, _) => format!("{name} {year}."),
            _ => format!("{d}. {name} {year}."),
        };
        let value = match b.format {
            0 => return self.display_iso(date_val),
            1 => {
                if date_val.slash {
                    return self.display_iso(date_val);
                }
                if d == 0 && m == 0 {
                    y.to_string()
                } else {
                    b.dhformat
                        .replace("%m", &m.to_string())
                        .replace("%d", &d.to_string())
                        .replace("%Y", &y.abs().to_string())
                }
            }
            2 => named(month_at(&b.ds.short_months, m).to_string()),
            3 => named(month_at(&b.ds.long_months, m).to_string()),
            _ => named(roman(m)),
        };
        if y < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}
