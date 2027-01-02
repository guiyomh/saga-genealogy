//! What GEDCOM 7.0 allows under each line, to check the files that Saga writes (`docs/specs/exporter.md`). `standard70.txt` has the structures of the standard (`gedcom.io/terms/v7`), one per line: its name, what its value is, and the words allowed below it, with `*` for any number and the name of the structure where it is not the word.

use std::collections::{HashMap, HashSet};

const TABLE: &str = include_str!("standard70.txt");

/// The words that a value is taken from, by structure.
const ENUMS: [(&str, &str); 11] = [
    ("SEX", "M F X U"),
    ("RESN", "CONFIDENTIAL LOCKED PRIVACY"),
    ("QUAY", "0 1 2 3"),
    ("PEDI", "ADOPTED BIRTH FOSTER SEALING OTHER"),
    ("FAMC-ADOP", "HUSB WIFE BOTH"),
    ("FAMC-STAT", "CHALLENGED DISPROVEN PROVEN"),
    (
        "ROLE",
        "CHIL CLERGY FATH FRIEND GODP HUSB MOTH MULTIPLE NGHBR OFFICIATOR PARENT SPOU WIFE WITN OTHER",
    ),
    (
        "NAME-TYPE",
        "AKA BIRTH IMMIGRANT MAIDEN MARRIED PROFESSIONAL OTHER",
    ),
    (
        "MEDI",
        "AUDIO BOOK CARD ELECTRONIC FICHE FILM MAGAZINE MANUSCRIPT MAP NEWSPAPER PHOTO TOMBSTONE VIDEO OTHER",
    ),
    (
        "ord-STAT",
        "BIC CANCELED CHILD COMPLETED EXCLUDED DNS DNS_CAN INFANT PRE_1970 STILLBORN SUBMITTED UNCLEARED",
    ),
    (
        "SOUR-EVEN",
        "ADOP ANUL BAPM BARM BASM BIRT BLES BURI CAST CENS CHR CHRA CONF CREM DEAT DIV DIVF DSCR EDUC EMIG ENGA EVEN FACT FCOM GRAD IDNO IMMI MARB MARC MARL MARR MARS NATI NATU NCHI NMR OCCU ORDN PROB PROP RELI RESI RETI SSN TITL WILL",
    ),
];

/// The words that a structure must have.
const REQUIRED: [(&str, &str); 16] = [
    ("HEAD", "GEDC"),
    ("GEDC", "VERS"),
    ("record-SUBM", "NAME"),
    ("record-REPO", "NAME"),
    ("record-OBJE", "FILE"),
    ("FILE", "FORM"),
    ("INDI-EVEN", "TYPE"),
    ("FAM-EVEN", "TYPE"),
    ("INDI-FACT", "TYPE"),
    ("FAM-FACT", "TYPE"),
    ("IDNO", "TYPE"),
    ("ASSO", "ROLE"),
    ("SLGC", "FAMC"),
    ("EXID", "TYPE"),
    ("CHAN", "DATE"),
    ("ord-STAT", "DATE"),
];

struct Structure {
    value: &'static str,
    below: Vec<(&'static str, bool, &'static str)>,
}

fn structures() -> HashMap<&'static str, Structure> {
    let detail = TABLE.lines().next().unwrap().split_once(": ").unwrap().1;
    let words = |list: &'static str| {
        list.split_whitespace().map(|word| {
            let (word, name) = word.split_once('=').unwrap_or((word, ""));
            let tag = word.trim_end_matches('*');
            let name = if name.is_empty() { tag } else { name };
            (tag, word.ends_with('*'), name)
        })
    };
    let lines = TABLE.lines().skip(1);
    lines
        .map(|line| {
            let (head, list) = line.split_once(':').unwrap();
            let (name, value) = head.split_once(' ').unwrap();
            let below = match list.trim().strip_prefix("<detail>") {
                Some(list) => words(detail).chain(words(list)).collect(),
                None => words(list).collect(),
            };
            (name, Structure { value, below })
        })
        .collect()
}

/// The lines of a file that the standard does not allow, each with the reason.
pub(crate) fn deviations(text: &str) -> Vec<String> {
    let structures = structures();
    let mut wrong = Vec::new();
    let Some(text) = text.strip_prefix("\u{FEFF}0 HEAD\n1 GEDC\n2 VERS 7.0\n") else {
        return vec!["the start of the file".to_owned()];
    };
    let text = format!("0 HEAD\n1 GEDC\n2 VERS 7.0\n{text}");
    let records: HashMap<&str, &str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("0 @")?.split_once("@ "))
        .map(|(number, tag)| (number, tag.split(' ').next().unwrap()))
        .collect();
    let declared: HashSet<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("2 TAG ")?.split(' ').next())
        .collect();
    // The lines above, each with its structure ("" under a word of Saga's own) and the words already below it.
    let mut path: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in text.lines().chain(["0 TRLR"]) {
        let mut words = line.splitn(3, ' ');
        let level: usize = words.next().unwrap().parse().unwrap();
        let mut tag = words.next().unwrap_or_default();
        let mut value = words.next().unwrap_or_default();
        if level == 0 && tag.starts_with('@') {
            let number = tag.trim_matches('@');
            if number
                .bytes()
                .any(|b| !(b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
            {
                wrong.push(format!("{line}: number of a record"));
            }
            (tag, value) = value.split_once(' ').unwrap_or((value, ""));
        }
        while path.len() > level {
            let (name, below) = path.pop().unwrap();
            for (_, needed) in REQUIRED.iter().filter(|(owner, _)| *owner == name) {
                if !below.contains(needed) {
                    wrong.push(format!("{name} without {needed}, before {line}"));
                }
            }
        }
        if tag == "CONT" || tag == "TRLR" {
            continue;
        }
        if tag == "CONC" || path.len() != level {
            wrong.push(format!("{line}: level or CONC"));
            continue;
        }
        if value.chars().any(|c| c.is_control() && c != '\t') {
            wrong.push(format!("{line}: control character"));
        }
        let mut name = "";
        if tag.starts_with('_') {
            if !declared.contains(tag) {
                wrong.push(format!("{line}: not declared"));
            }
        } else if level == 0 {
            let of_record = format!("record-{tag}");
            let known = structures.keys().find(|k| **k == of_record);
            name = if tag == "HEAD" {
                "HEAD"
            } else {
                known.copied().unwrap_or("?")
            };
        } else if let Some((above, before)) = path.last().filter(|(above, _)| !above.is_empty()) {
            match structures[above].below.iter().find(|(t, ..)| *t == tag) {
                None => wrong.push(format!("{line}: not under {above}")),
                Some((_, is_many, structure)) => {
                    name = structure;
                    if !is_many && before.contains(&tag) {
                        wrong.push(format!("{line}: twice under {above}"));
                    }
                }
            }
        }
        if let Some(structure) = structures.get(name) {
            if let Some(reason) = wrong_value(name, structure.value, value, &records) {
                wrong.push(format!("{line}: {reason}"));
            }
        }
        if let Some((_, before)) = path.last_mut() {
            before.push(tag);
        }
        path.push((name, Vec::new()));
    }
    wrong
}

fn wrong_value(
    name: &str,
    kind: &str,
    value: &str,
    records: &HashMap<&str, &str>,
) -> Option<&'static str> {
    if let Some(record) = kind.strip_prefix("@record-") {
        let to = value.trim_matches('@');
        let is_right = to == "VOID" || records.get(to) == Some(&record);
        return (!is_right).then_some("does not point to the right record");
    }
    if value.starts_with('@') && !value.starts_with("@@") {
        return Some("a pointer or an \"@\" that is alone");
    }
    let is_right = match kind {
        "-" => value.is_empty(),
        "Y" => ["", "Y"].contains(&value),
        "nonNegativeInteger" => value.parse::<u32>().is_ok(),
        "Enum" | "List#Enum" => {
            let (_, words) = ENUMS.iter().find(|(of, _)| *of == name)?;
            words.split(' ').any(|word| word == value)
        }
        "Date" | "Date#exact" | "Date#period" => is_date(value),
        "Age" => is_age(value),
        "mediaType" => value
            .split_once('/')
            .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()),
        "FilePath" => !value.contains([' ', '\\']),
        "Language" => (2..=3).contains(&value.len()),
        _ => true,
    };
    (!is_right).then_some("not a value of the standard")
}

/// "> 25y 3m": a bound, then the years, the months, the weeks and the days, or nothing beside a text.
fn is_age(value: &str) -> bool {
    let parts = value
        .split(' ')
        .skip_while(|part| ["<", ">"].contains(part));
    let units: Option<Vec<usize>> = parts
        .map(|part| {
            let unit = "ymwd".find(part.chars().last()?)?;
            part[..part.len() - 1].parse::<u32>().ok().map(|_| unit)
        })
        .collect();
    value.is_empty()
        || units.is_some_and(|units| !units.is_empty() && units.is_sorted_by(|a, b| a < b))
}

/// The words of a date, whatever their order.
fn is_date(value: &str) -> bool {
    const WORDS: &str = "FROM TO BET AND BEF AFT ABT CAL EST GREGORIAN JULIAN FRENCH_R HEBREW BCE JAN FEB MAR APR MAY JUN JUL AUG SEP OCT NOV DEC VEND BRUM FRIM NIVO PLUV VENT GERM FLOR PRAI MESS THER FRUC COMP TSH CSH KSL TVT SHV ADR ADS NSN IYR SVN TMZ AAV ELL";
    value.is_empty()
        || value
            .split(' ')
            .all(|word| WORDS.split(' ').any(|w| w == word) || word.parse::<u32>().is_ok())
}
