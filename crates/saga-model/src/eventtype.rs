//! Port of gramps/gen/lib/eventtype.py

use saga_i18n::{Translation, glocale};

use crate::gramps_type;
use crate::grampstype::{GrampsType, is_python_space};

gramps_type! {
    /// Gramps `EventType`: event types.
    pub enum EventType: "EventType" {
        Unknown = UNKNOWN = -1,
        Marriage = MARRIAGE = 1,
        MarrSettl = MARR_SETTL = 2,
        MarrLic = MARR_LIC = 3,
        MarrContr = MARR_CONTR = 4,
        MarrBanns = MARR_BANNS = 5,
        Engagement = ENGAGEMENT = 6,
        Divorce = DIVORCE = 7,
        DivFiling = DIV_FILING = 8,
        Annulment = ANNULMENT = 9,
        MarrAlt = MARR_ALT = 10,
        Adopt = ADOPT = 11,
        Birth = BIRTH = 12,
        Death = DEATH = 13,
        AdultChristen = ADULT_CHRISTEN = 14,
        Baptism = BAPTISM = 15,
        BarMitzvah = BAR_MITZVAH = 16,
        BasMitzvah = BAS_MITZVAH = 17,
        Bless = BLESS = 18,
        Burial = BURIAL = 19,
        CauseDeath = CAUSE_DEATH = 20,
        Census = CENSUS = 21,
        Christen = CHRISTEN = 22,
        Confirmation = CONFIRMATION = 23,
        Cremation = CREMATION = 24,
        Degree = DEGREE = 25,
        Education = EDUCATION = 26,
        Elected = ELECTED = 27,
        Emigration = EMIGRATION = 28,
        FirstCommun = FIRST_COMMUN = 29,
        Immigration = IMMIGRATION = 30,
        Graduation = GRADUATION = 31,
        MedInfo = MED_INFO = 32,
        MilitaryServ = MILITARY_SERV = 33,
        Naturalization = NATURALIZATION = 34,
        NobTitle = NOB_TITLE = 35,
        NumMarriages = NUM_MARRIAGES = 36,
        Occupation = OCCUPATION = 37,
        Ordination = ORDINATION = 38,
        Probate = PROBATE = 39,
        Property = PROPERTY = 40,
        Religion = RELIGION = 41,
        Residence = RESIDENCE = 42,
        Retirement = RETIREMENT = 43,
        Will = WILL = 44,
        Stillbirth = STILLBIRTH = 45,
    }
    custom: CUSTOM = 0;
    default: BIRTH;
    menu: [
        ("Life Events", [BIRTH, BAPTISM, DEATH, STILLBIRTH, BURIAL, CREMATION, ADOPT]),
        (
            "Family",
            [
                ENGAGEMENT, MARRIAGE, DIVORCE, ANNULMENT, MARR_SETTL, MARR_LIC, MARR_CONTR,
                MARR_BANNS, DIV_FILING, MARR_ALT,
            ]
        ),
        (
            "Religious",
            [
                CHRISTEN, ADULT_CHRISTEN, CONFIRMATION, FIRST_COMMUN, BLESS, BAR_MITZVAH,
                BAS_MITZVAH, RELIGION,
            ]
        ),
        ("Vocational", [OCCUPATION, RETIREMENT, ELECTED, MILITARY_SERV, ORDINATION]),
        ("Academic", [EDUCATION, DEGREE, GRADUATION]),
        ("Travel", [EMIGRATION, IMMIGRATION, NATURALIZATION]),
        ("Legal", [PROBATE, WILL]),
        ("Residence", [RESIDENCE, CENSUS, PROPERTY]),
        ("Other", [CAUSE_DEATH, MED_INFO, NOB_TITLE, NUM_MARRIAGES]),
    ];
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
        (ADOPT, "Adopted", "Adopted"),
        (BIRTH, "Birth", "Birth"),
        (DEATH, "Death", "Death"),
        (ADULT_CHRISTEN, "Adult Christening", "Adult Christening"),
        (BAPTISM, "Baptism", "Baptism"),
        (BAR_MITZVAH, "Bar Mitzvah", "Bar Mitzvah"),
        (BAS_MITZVAH, "Bat Mitzvah", "Bas Mitzvah"),
        (BLESS, "Blessing", "Blessing"),
        (BURIAL, "Burial", "Burial"),
        (CAUSE_DEATH, "Cause Of Death", "Cause Of Death"),
        (CENSUS, "Census", "Census"),
        (CHRISTEN, "Christening", "Christening"),
        (CONFIRMATION, "Confirmation", "Confirmation"),
        (CREMATION, "Cremation", "Cremation"),
        (DEGREE, "Degree", "Degree"),
        (EDUCATION, "Education", "Education"),
        (ELECTED, "Elected", "Elected"),
        (EMIGRATION, "Emigration", "Emigration"),
        (FIRST_COMMUN, "First Communion", "First Communion"),
        (IMMIGRATION, "Immigration", "Immigration"),
        (GRADUATION, "Graduation", "Graduation"),
        (MED_INFO, "Medical Information", "Medical Information"),
        (MILITARY_SERV, "Military Service", "Military Service"),
        (NATURALIZATION, "Naturalization", "Naturalization"),
        (NOB_TITLE, "Nobility Title", "Nobility Title"),
        (NUM_MARRIAGES, "Number of Marriages", "Number of Marriages"),
        (OCCUPATION, "Occupation", "Occupation"),
        (ORDINATION, "Ordination", "Ordination"),
        (PROBATE, "Probate", "Probate"),
        (PROPERTY, "Property", "Property"),
        (RELIGION, "Religion", "Religion"),
        (RESIDENCE, "Residence", "Residence"),
        (RETIREMENT, "Retirement", "Retirement"),
        (WILL, "Will", "Will"),
        (MARRIAGE, "Marriage", "Marriage"),
        (MARR_SETTL, "Marriage Settlement", "Marriage Settlement"),
        (MARR_LIC, "Marriage License", "Marriage License"),
        (MARR_CONTR, "Marriage Contract", "Marriage Contract"),
        (MARR_BANNS, "Marriage Banns", "Marriage Banns"),
        (ENGAGEMENT, "Engagement", "Engagement"),
        (DIVORCE, "Divorce", "Divorce"),
        (DIV_FILING, "Divorce Filing", "Divorce Filing"),
        (ANNULMENT, "Annulment", "Annulment"),
        (MARR_ALT, "Alternate Marriage", "Alternate Marriage"),
        (STILLBIRTH, "Stillbirth", "Stillbirth"),
    ];
}

/// Gramps `EventType._ABBREVIATIONS`: (code, abbreviation, context), translated with `sgettext`.
const ABBREVIATIONS: &[(i32, &str, &str)] = &[
    (EventType::BIRTH, "b.", "birth abbreviation"),
    (EventType::DEATH, "d.", "death abbreviation"),
    (EventType::MARRIAGE, "m.", "marriage abbreviation"),
    (EventType::UNKNOWN, "unkn.", "Unknown abbreviation"),
    (EventType::CUSTOM, "cust.", "Custom abbreviation"),
    (EventType::ADOPT, "adop.", "Adopted abbreviation"),
    (
        EventType::ADULT_CHRISTEN,
        "a.chr.",
        "Adult Christening abbreviation",
    ),
    (EventType::BAPTISM, "bap.", "Baptism abbreviation"),
    (EventType::BAR_MITZVAH, "bar.", "Bar Mitzvah abbreviation"),
    (EventType::BAS_MITZVAH, "bat.", "Bat Mitzvah abbreviation"),
    (EventType::BLESS, "bles.", "Blessing abbreviation"),
    (EventType::BURIAL, "bur.", "Burial abbreviation"),
    (
        EventType::CAUSE_DEATH,
        "d.cau.",
        "Cause Of Death abbreviation",
    ),
    (EventType::CENSUS, "cens.", "Census abbreviation"),
    (EventType::CHRISTEN, "chr.", "Christening abbreviation"),
    (
        EventType::CONFIRMATION,
        "conf.",
        "Confirmation abbreviation",
    ),
    (EventType::CREMATION, "crem.", "Cremation abbreviation"),
    (EventType::DEGREE, "deg.", "Degree abbreviation"),
    (EventType::EDUCATION, "edu.", "Education abbreviation"),
    (EventType::ELECTED, "elec.", "Elected abbreviation"),
    (EventType::EMIGRATION, "em.", "Emigration abbreviation"),
    (
        EventType::FIRST_COMMUN,
        "f.comm.",
        "First Communion abbreviation",
    ),
    (EventType::IMMIGRATION, "im.", "Immigration abbreviation"),
    (EventType::GRADUATION, "grad.", "Graduation abbreviation"),
    (
        EventType::MED_INFO,
        "medinf.",
        "Medical Information abbreviation",
    ),
    (
        EventType::MILITARY_SERV,
        "milser.",
        "Military Service abbreviation",
    ),
    (
        EventType::NATURALIZATION,
        "nat.",
        "Naturalization abbreviation",
    ),
    (EventType::NOB_TITLE, "nob.", "Nobility Title abbreviation"),
    (
        EventType::NUM_MARRIAGES,
        "n.o.mar.",
        "Number of Marriages abbreviation",
    ),
    (EventType::OCCUPATION, "occ.", "Occupation abbreviation"),
    (EventType::ORDINATION, "ord.", "Ordination abbreviation"),
    (EventType::PROBATE, "prob.", "Probate abbreviation"),
    (EventType::PROPERTY, "prop.", "Property abbreviation"),
    (EventType::RELIGION, "rel.", "Religion abbreviation"),
    (EventType::RESIDENCE, "res.", "Residence abbreviation"),
    (EventType::RETIREMENT, "ret.", "Retirement abbreviation"),
    (EventType::WILL, "will.", "Will abbreviation"),
    (
        EventType::MARR_SETTL,
        "m.set.",
        "Marriage Settlement abbreviation",
    ),
    (
        EventType::MARR_LIC,
        "m.lic.",
        "Marriage License abbreviation",
    ),
    (
        EventType::MARR_CONTR,
        "m.con.",
        "Marriage Contract abbreviation",
    ),
    (
        EventType::MARR_BANNS,
        "m.ban.",
        "Marriage Banns abbreviation",
    ),
    (
        EventType::MARR_ALT,
        "alt.mar.",
        "Alternate Marriage abbreviation",
    ),
    (EventType::ENGAGEMENT, "engd.", "Engagement abbreviation"),
    (EventType::DIVORCE, "div.", "Divorce abbreviation"),
    (
        EventType::DIV_FILING,
        "div.f.",
        "Divorce Filing abbreviation",
    ),
    (EventType::ANNULMENT, "annul.", "Annulment abbreviation"),
    (EventType::STILLBIRTH, "still.", "Stillbirth abbreviation"),
];

impl EventType {
    /// Gramps `is_birth`.
    pub fn is_birth(&self) -> bool {
        self.value() == Self::BIRTH
    }

    /// Gramps `is_baptism`.
    pub fn is_baptism(&self) -> bool {
        self.value() == Self::BAPTISM
    }

    /// Gramps `is_death`.
    pub fn is_death(&self) -> bool {
        self.value() == Self::DEATH
    }

    /// Gramps `is_burial`.
    pub fn is_burial(&self) -> bool {
        self.value() == Self::BURIAL
    }

    /// Gramps `is_birth_fallback`: stillbirth, baptism or christening.
    pub fn is_birth_fallback(&self) -> bool {
        [Self::STILLBIRTH, Self::BAPTISM, Self::CHRISTEN].contains(&self.value())
    }

    /// Gramps `is_death_fallback`: stillbirth, burial, cremation, cause of death or probate.
    pub fn is_death_fallback(&self) -> bool {
        [
            Self::STILLBIRTH,
            Self::BURIAL,
            Self::CREMATION,
            Self::CAUSE_DEATH,
            Self::PROBATE,
        ]
        .contains(&self.value())
    }

    /// Gramps `is_marriage`.
    pub fn is_marriage(&self) -> bool {
        self.value() == Self::MARRIAGE
    }

    /// Gramps `is_marriage_fallback`: engagement or alternate marriage.
    pub fn is_marriage_fallback(&self) -> bool {
        [Self::ENGAGEMENT, Self::MARR_ALT].contains(&self.value())
    }

    /// Gramps `is_divorce`.
    pub fn is_divorce(&self) -> bool {
        self.value() == Self::DIVORCE
    }

    /// Gramps `is_divorce_fallback`: annulment or divorce filing.
    pub fn is_divorce_fallback(&self) -> bool {
        [Self::ANNULMENT, Self::DIV_FILING].contains(&self.value())
    }

    /// Gramps `is_relationship_event`: divorce, marriage or annulment.
    pub fn is_relationship_event(&self) -> bool {
        [Self::DIVORCE, Self::MARRIAGE, Self::ANNULMENT].contains(&self.value())
    }

    /// Gramps `is_type`: whether the value is the code of the first row whose untranslated string is `event_name`.
    pub fn is_type(&self, event_name: &str) -> bool {
        Self::DATAMAP
            .iter()
            .find(|row| row.xml == event_name)
            .is_some_and(|row| self.value() == row.value)
    }

    /// Gramps `get_abbreviation()`, translated with `glocale`.
    pub fn get_abbreviation(&self) -> String {
        self.get_abbreviation_with(glocale().as_ref())
    }

    /// Gramps `get_abbreviation(trans_text)`: the listed abbreviation, translated by `translation`; otherwise, from the string of the type, the first letter of each word, or the first three letters, lowercased, with a final period.
    pub fn get_abbreviation_with(&self, translation: &dyn Translation) -> String {
        let code = self.value();
        if let Some((_, abbrev, context)) = ABBREVIATIONS.iter().find(|(c, _, _)| *c == code) {
            return translation.sgettext(abbrev, context);
        }
        let abbrev = self.string();
        if abbrev.contains(' ') {
            let letters: String = abbrev
                .split(is_python_space)
                .filter(|word| !word.is_empty())
                .filter_map(|word| word.chars().next())
                .map(|letter| letter.to_lowercase().collect::<String>())
                .collect::<Vec<_>>()
                .join(".");
            return letters + ".";
        }
        let start: String = abbrev.chars().take(3).collect();
        start.to_lowercase() + "."
    }
}
