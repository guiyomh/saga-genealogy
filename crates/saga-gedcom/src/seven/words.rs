//! The lists of words that GEDCOM 7.0 has for a value, and what Saga says in 5.5.1 for each.

/// The address of a number that the standard had a line for in 5.5.1, and that is now one of another program (`EXID`).
pub(super) const OLD_NUMBERS: [(&str, &str); 3] = [
    ("AFN", "https://gedcom.io/terms/v7/AFN"),
    ("RFN", "https://gedcom.io/terms/v7/RFN"),
    ("RIN", "https://gedcom.io/terms/v7/RIN"),
];

const ROLES: [(&str, &str); 14] = [
    ("WITN", "Witness"),
    ("CLERGY", "Clergy"),
    ("OFFICIATOR", "Celebrant"),
    ("GODP", "Godparent"),
    ("CHIL", "Child"),
    ("FATH", "Father"),
    ("FRIEND", "Friend"),
    ("HUSB", "Husband"),
    ("MOTH", "Mother"),
    ("MULTIPLE", "Multiple"),
    ("NGHBR", "Neighbor"),
    ("PARENT", "Parent"),
    ("SPOU", "Spouse"),
    ("WIFE", "Wife"),
];

const NAME_TYPES: [(&str, &str); 6] = [
    ("AKA", "aka"),
    ("BIRTH", "birth"),
    ("IMMIGRANT", "immigrant"),
    ("MAIDEN", "maiden"),
    ("MARRIED", "married"),
    ("PROFESSIONAL", "professional"),
];

const PEDIGREES: [(&str, &str); 4] = [
    ("ADOPTED", "adopted"),
    ("BIRTH", "birth"),
    ("FOSTER", "foster"),
    ("SEALING", "sealing"),
];

const MEDIA: [(&str, &str); 13] = [
    ("AUDIO", "audio"),
    ("BOOK", "book"),
    ("CARD", "card"),
    ("ELECTRONIC", "electronic"),
    ("FICHE", "fiche"),
    ("FILM", "film"),
    ("MAGAZINE", "magazine"),
    ("MANUSCRIPT", "manuscript"),
    ("MAP", "map"),
    ("NEWSPAPER", "newspaper"),
    ("PHOTO", "photo"),
    ("TOMBSTONE", "tombstone"),
    ("VIDEO", "video"),
];

/// The events of a person.
pub(super) const PERSON_EVENTS: &str = "ADOP BAPM BARM BASM BIRT BLES BURI CENS CHR CHRA CONF CREM DEAT EMIG EVEN FCOM GRAD IMMI NATU ORDN PROB RETI WILL";
/// The attributes of a person.
pub(super) const PERSON_FACTS: &str =
    "CAST DSCR EDUC FACT IDNO NATI NCHI NMR OCCU PROP RELI RESI SSN TITL";
/// The events and the attributes of a family.
pub(super) const FAMILY_FACTS: &str =
    "ANUL CENS DIV DIVF ENGA EVEN FACT MARB MARC MARL MARR MARS NCHI RESI";

/// The values for which the standard has a list.
#[derive(Debug, Clone, Copy)]
pub(super) enum List {
    Role,
    NameType,
    Pedigree,
    Medium,
    Language,
}

impl List {
    fn pairs(self) -> &'static [(&'static str, &'static str)] {
        match self {
            List::Role => &ROLES,
            List::NameType => &NAME_TYPES,
            List::Pedigree => &PEDIGREES,
            List::Medium => &MEDIA,
            List::Language => crate::exportgedcom::LANGUAGES,
        }
    }

    /// The word of 7.0 for what Saga says.
    pub(super) fn word(self, said: &str) -> Option<&'static str> {
        let pair = self.pairs().iter().find(|(_, ours)| *ours == said)?;
        Some(pair.0)
    }

    /// What Saga says for a word of 7.0.
    pub(super) fn said(self, word: &str) -> Option<&'static str> {
        let pair = self.pairs().iter().find(|(theirs, _)| *theirs == word)?;
        Some(pair.1)
    }

    /// Whether 7.0 has this word.
    pub(super) fn has(self, word: &str) -> bool {
        self.said(word).is_some()
    }
}

pub(super) fn is_in(list: &str, tag: &str) -> bool {
    list.split(' ').any(|word| word == tag)
}

/// Whether the word is that of an event or an attribute, which a citation may be about.
pub(super) fn is_fact(tag: &str) -> bool {
    [PERSON_EVENTS, PERSON_FACTS, FAMILY_FACTS]
        .iter()
        .any(|list| is_in(list, tag))
}

/// Whether the text is an age as 7.0 writes it: "> 25y 3m".
pub(super) fn is_age(text: &str) -> bool {
    let text = ["< ", "> "]
        .iter()
        .find_map(|b| text.strip_prefix(b))
        .unwrap_or(text);
    let mut units = "ymwd".chars();
    !text.is_empty()
        && text.split(' ').all(|part| {
            let Some(unit) = part.chars().last() else {
                return false;
            };
            is_number(&part[..part.len() - unit.len_utf8()]) && units.any(|u| u == unit)
        })
}

/// The age that a text means, where 7.0 writes it otherwise: "25y" for "25", "< 1y" for the "<1y" of 5.5.1.
pub(super) fn age_of(text: &str) -> Option<String> {
    if is_number(text) {
        return Some(format!("{text}y"));
    }
    let (bound, age) = text.split_at_checked(1)?;
    let age = format!("{bound} {age}");
    (["<", ">"].contains(&bound) && is_age(&age)).then_some(age)
}

pub(super) fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Whether the text is a time as 7.0 writes it: "14:30", "08:05:10.5Z".
pub(super) fn is_time(text: &str) -> bool {
    let text = text.strip_suffix('Z').unwrap_or(text);
    let (time, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let parts: Vec<&str> = time.split(':').collect();
    let below = |part: &str, most: u32| {
        is_number(part) && part.len() <= 2 && part.parse().is_ok_and(|n: u32| n < most)
    };
    is_number(fraction)
        && match parts[..] {
            [hour, minute] => !text.contains('.') && below(hour, 24) && is_sixty(minute),
            [hour, minute, second] => below(hour, 24) && is_sixty(minute) && is_sixty(second),
            _ => false,
        }
}

fn is_sixty(part: &str) -> bool {
    part.len() == 2 && is_number(part) && part < "60"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_and_times() {
        for age in ["25y", "> 25y 3m", "< 1y", "4w 2d"] {
            assert!(is_age(age), "{age}");
        }
        for text in ["", "25", "<1y", "<  1y", "3m 25y", "about 25y", "y"] {
            assert!(!is_age(text), "{text}");
        }
        assert_eq!(age_of("25").as_deref(), Some("25y"));
        assert_eq!(age_of("<1y").as_deref(), Some("< 1y"));
        for text in ["", "<", "é", "< 1y", "about 25", "<1"] {
            assert_eq!(age_of(text), None, "{text}");
        }
        for time in ["8:05", "14:30", "23:59:59.5Z"] {
            assert!(is_time(time), "{time}");
        }
        for text in ["24:00", "8h", "8:5", "noon", "8:05.5"] {
            assert!(!is_time(text), "{text}");
        }
    }
}
