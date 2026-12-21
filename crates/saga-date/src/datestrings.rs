//! Port of gramps/gen/datehandler/_datestrings.py
//!
//! The string tables `DateDisplay` and `DateParser` share, translated through a [`Translation`]. Index 0 of each month table is empty, as in Gramps, so that a month number indexes it directly.

use saga_i18n::Translation;

use saga_i18n::lexeme::{Lexeme, lexgettext};

/// `DateStrings`.
#[derive(Debug, Clone)]
pub struct DateStrings {
    pub long_months: Vec<Lexeme>,
    pub short_months: Vec<Lexeme>,
    pub alt_long_months: Vec<String>,
    /// In `Date.CAL_*` order.
    pub calendar: Vec<String>,
    pub hebrew: Vec<Lexeme>,
    pub french: Vec<Lexeme>,
    pub islamic: Vec<Lexeme>,
    pub persian: Vec<Lexeme>,
    /// Indexed by `Date.MOD_*`.
    pub modifiers: Vec<Lexeme>,
    /// Indexed by `Date.QUAL_*`.
    pub qualifiers: Vec<Lexeme>,
    pub long_days: Vec<Lexeme>,
    pub short_days: Vec<Lexeme>,
}

/// `DateStrings.swedish_SV`: Swedish month names, only used to parse Swedish calendar dates.
pub const SWEDISH_SV: [&str; 13] = [
    "",
    "Januari",
    "Februari",
    "Mars",
    "April",
    "Maj",
    "Juni",
    "Juli",
    "Augusti",
    "September",
    "Oktober",
    "November",
    "December",
];

fn lex_table(t: &dyn Translation, context: &str, msgids: &[&str]) -> Vec<Lexeme> {
    std::iter::once(Lexeme::plain(""))
        .chain(msgids.iter().map(|m| lexgettext(t, m, context)))
        .collect()
}

impl DateStrings {
    /// `DateStrings(locale)`.
    pub fn new(t: &dyn Translation) -> Self {
        let months = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let long_months = lex_table(t, "localized lexeme inflections", &months);
        let short_months = lex_table(
            t,
            "localized lexeme inflections - short month form",
            &[
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ],
        );
        let alt_long_months = std::iter::once(String::new())
            .chain(
                months
                    .iter()
                    .map(|m| t.sgettext("", &format!("alternative month names for {m}"))),
            )
            .collect();
        let calendar = [
            "Gregorian",
            "Julian",
            "Hebrew",
            "French Republican",
            "Persian",
            "Islamic",
            "Swedish",
        ]
        .iter()
        .map(|c| t.sgettext(c, "calendar"))
        .collect();
        let hebrew = lex_table(
            t,
            "Hebrew month lexeme",
            &[
                "Tishri", "Heshvan", "Kislev", "Tevet", "Shevat", "AdarI", "AdarII", "Nisan",
                "Iyyar", "Sivan", "Tammuz", "Av", "Elul",
            ],
        );
        let french = lex_table(
            t,
            "French month lexeme",
            &[
                "Vendémiaire",
                "Brumaire",
                "Frimaire",
                "Nivôse",
                "Pluviôse",
                "Ventôse",
                "Germinal",
                "Floréal",
                "Prairial",
                "Messidor",
                "Thermidor",
                "Fructidor",
                "Extra",
            ],
        );
        let islamic = lex_table(
            t,
            "Islamic month lexeme",
            &[
                "Muharram",
                "Safar",
                "Rabi`al-Awwal",
                "Rabi`ath-Thani",
                "Jumada l-Ula",
                "Jumada t-Tania",
                "Rajab",
                "Sha`ban",
                "Ramadan",
                "Shawwal",
                "Dhu l-Qa`da",
                "Dhu l-Hijja",
            ],
        );
        let persian = lex_table(
            t,
            "Persian month lexeme",
            &[
                "Farvardin",
                "Ordibehesht",
                "Khordad",
                "Tir",
                "Mordad",
                "Shahrivar",
                "Mehr",
                "Aban",
                "Azar",
                "Dey",
                "Bahman",
                "Esfand",
            ],
        );
        let m = |msgid: &str| lexgettext(t, msgid, "date modifier");
        let empty = || Lexeme::plain("");
        let modifiers = vec![
            empty(),
            m("before "),
            m("after "),
            m("about "),
            empty(),
            empty(),
            empty(),
            m("from "),
            m("to "),
        ];
        let qualifiers = vec![
            empty(),
            lexgettext(t, "estimated ", "date quality"),
            lexgettext(t, "calculated ", "date quality"),
        ];
        let long_days = lex_table(
            t,
            "",
            &[
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
            ],
        );
        let short_days = lex_table(t, "", &["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]);
        Self {
            long_months,
            short_months,
            alt_long_months,
            calendar,
            hebrew,
            french,
            islamic,
            persian,
            modifiers,
            qualifiers,
            long_days,
            short_days,
        }
    }
}
