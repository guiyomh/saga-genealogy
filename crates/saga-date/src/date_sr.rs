//! Port of gramps/gen/datehandler/_date_sr.py
//!
//! Serbian date parsing (`DateParserSR`) and display, in Latin script (`DateDisplaySR_Latin`) and Cyrillic script (`DateDisplaySR_Cyrillic`), both with the numerical format "%d.%m.%Y.".

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::date_pl::roman;
use crate::date_ru::{month_at, prepend};
use crate::date_sk::display_words;
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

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
        for &(name, month) in MONTHS {
            parser.month_to_int.insert(name.to_owned(), month);
        }
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("pre", Modifier::Before as i64),
            ("posle", Modifier::After as i64),
            ("oko", Modifier::About as i64),
            ("cca", Modifier::About as i64),
            ("пре", Modifier::Before as i64),
            ("после", Modifier::After as i64),
            ("око", Modifier::About as i64),
            ("од", Modifier::From as i64),
            ("до", Modifier::To as i64),
        ]);
        // A class attribute of its own: it shadows `DateParser.calendar_to_int`. "pers. " and "перс. " end with a space, as in Gramps.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregorijanski", Calendar::Gregorian.code()),
            ("greg.", Calendar::Gregorian.code()),
            ("julijanski", Calendar::Julian.code()),
            ("jul.", Calendar::Julian.code()),
            ("hebrejski", Calendar::Hebrew.code()),
            ("hebr.", Calendar::Hebrew.code()),
            ("islamski", Calendar::Islamic.code()),
            ("isl.", Calendar::Islamic.code()),
            ("francuski republikanski", Calendar::French.code()),
            ("franc.", Calendar::French.code()),
            ("persijski", Calendar::Persian.code()),
            ("pers. ", Calendar::Persian.code()),
            ("švedski", Calendar::Swedish.code()),
            ("šv.", Calendar::Swedish.code()),
            ("грегоријански", Calendar::Gregorian.code()),
            ("грег.", Calendar::Gregorian.code()),
            ("јулијански", Calendar::Julian.code()),
            ("јул.", Calendar::Julian.code()),
            ("хебрејски", Calendar::Hebrew.code()),
            ("хебр.", Calendar::Hebrew.code()),
            ("исламски", Calendar::Islamic.code()),
            ("исл.", Calendar::Islamic.code()),
            ("француски републикански", Calendar::French.code()),
            ("франц.", Calendar::French.code()),
            ("персијски", Calendar::Persian.code()),
            ("перс. ", Calendar::Persian.code()),
            ("шведски", Calendar::Swedish.code()),
            ("шв", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("procenjeno", Quality::Estimated as i64),
            ("pro.", Quality::Estimated as i64),
            ("izračunato", Quality::Calculated as i64),
            ("izr.", Quality::Calculated as i64),
            ("процењено", Quality::Estimated as i64),
            ("про.", Quality::Estimated as i64),
            ("приближно", Quality::Estimated as i64),
            ("израчунато", Quality::Calculated as i64),
            ("изр.", Quality::Calculated as i64),
            ("прорачунато", Quality::Calculated as i64),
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
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        let p = &mut parser.patterns;
        p.text2 = re_match(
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
