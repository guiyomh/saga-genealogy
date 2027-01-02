//! What GEDCOM 5.5.1 allows under each line, to check the files that Saga writes (`docs/specs/exporter.md`).

/// The lines allowed in several places, and how many times: `*` for any number.
const PARTS: [(&str, &str); 7] = [
    ("<note>", "NOTE*"),
    ("<sour>", "SOUR*"),
    ("<media>", "OBJE*"),
    ("<address>", "ADDR PHON* EMAIL* FAX* WWW*"),
    (
        "<detail>",
        "TYPE DATE PLAC <address> AGNC RELI CAUS RESN <note> <sour> <media>",
    ),
    ("<change>", "CHAN"),
    ("<lds>", "DATE TEMP PLAC STAT <note> <sour>"),
];

const PERSON_EVENTS: &str = "BIRT CHR DEAT BURI CREM ADOP BAPM BARM BASM BLES CHRA CONF FCOM ORDN NATU EMIG IMMI CENS PROB WILL GRAD RETI EVEN";
const PERSON_FACTS: &str = "CAST DSCR EDUC IDNO NATI NCHI NMR OCCU PROP RELI RESI SSN TITL FACT";
const FAMILY_EVENTS: &str = "ANUL CENS DIV DIVF ENGA MARB MARC MARR MARL MARS RESI EVEN";

/// What a line may have below it, by where it is: its own word after that of the line above.
const LINES: [(&str, &str); 30] = [
    (
        "HEAD",
        "SOUR DEST DATE SUBM FILE COPR GEDC CHAR LANG PLAC NOTE",
    ),
    ("HEAD SOUR", "VERS NAME CORP DATA"),
    ("HEAD DATE", "TIME"),
    ("HEAD GEDC", "VERS FORM"),
    ("SUBM", "NAME <address> LANG* RIN <note> <change>"),
    ("REPO", "NAME <address> <note> REFN* RIN <change>"),
    ("NOTE", "REFN* RIN <sour> <change>"),
    ("OBJE", "FILE* REFN* RIN <note> <sour> <change>"),
    (
        "SOUR",
        "DATA AUTH TITL ABBR PUBL TEXT REPO* REFN* RIN <change> <note> <media>",
    ),
    ("SOUR REPO", "CALN* <note>"),
    ("* CALN", "MEDI"),
    ("* FILE", "FORM TITL"),
    ("* FORM", "TYPE"),
    ("* OBJE", "FILE*"),
    ("* CHAN", "DATE <note>"),
    ("CHAN DATE", "TIME"),
    ("* ADDR", "ADR1 ADR2 ADR3 CITY STAE POST CTRY"),
    ("* PLAC", "FORM MAP <note>"),
    ("* MAP", "LATI LONG"),
    ("* STAT", "DATE"),
    ("* REFN", "TYPE"),
    ("* NAME", "TYPE NPFX GIVN NICK SPFX SURN NSFX <note> <sour>"),
    ("* SOUR", "PAGE EVEN DATA <media> <note> QUAY"),
    ("SOUR EVEN", "ROLE"),
    ("SOUR DATA", "DATE TEXT*"),
    ("* ASSO", "RELA <note> <sour>"),
    ("* FAMS", "<note>"),
    ("* HUSB", "AGE"),
    ("* WIFE", "AGE"),
    ("ADOP FAMC", "ADOP"),
];

/// The values of the lines that have a list of them. Saga writes the format of an image as it is, PNG included.
const WORDS: [(&str, &str); 4] = [
    ("SEX", "M F U"),
    ("PEDI", "adopted birth foster sealing"),
    ("RESN", "confidential locked privacy"),
    (
        "MEDI",
        "audio book card electronic fiche film magazine manuscript map newspaper photo tombstone video",
    ),
];

/// The lines that say something only with a value.
const WITH_A_VALUE: &str = "NAME SEX CAST DSCR EDUC IDNO NATI NCHI NMR OCCU PROP RELI SSN TITL FACT REFN RFN AFN RIN FILE FORM TYPE DATE PLAC PAGE TEXT RELA AGE COPR CAUS AGNC MEDI CALN PEDI GIVN SURN NICK WWW EMAIL PHON FAX QUAY AUTH PUBL ABBR";

/// The deviations that Saga wants (`docs/specs/exporter.md`): the witnesses under their event, the sex "X", and how to reach someone.
fn wanted(above: &str, tag: &str, value: &str) -> bool {
    let event = |tag: &str| {
        [PERSON_EVENTS, PERSON_FACTS, FAMILY_EVENTS]
            .iter()
            .any(|l| l.split(' ').any(|t| t == tag))
    };
    (tag == "ASSO" && (event(above) || above.starts_with('_')))
        || (tag == "SEX" && value == "X")
        || (above == "INDI" && ["PHON", "EMAIL", "FAX", "WWW"].contains(&tag))
}

fn below(above: &str, tag: &str) -> String {
    let is = |list: &str| list.split(' ').any(|t| t == tag);
    let listed = |key: String| {
        LINES
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| (*v).to_owned())
    };
    let mut allowed = match (above, tag) {
        ("", "INDI") => format!(
            "RESN NAME* SEX {} {} BAPL* CONL* ENDL* SLGC* FAMC* FAMS* ASSO* ALIA* RFN AFN REFN* RIN <change> <note> <sour> <media>",
            PERSON_EVENTS.replace(' ', "* ") + "*",
            PERSON_FACTS.replace(' ', "* ") + "*"
        ),
        ("", "FAM") => format!(
            "RESN HUSB WIFE CHIL* NCHI SLGS* REFN* RIN {} <change> <note> <sour> <media>",
            FAMILY_EVENTS.replace(' ', "* ") + "*"
        ),
        ("INDI", "FAMC") => "PEDI STAT <note>".to_owned(),
        ("INDI", "BAPL" | "CONL" | "ENDL") | ("FAM", "SLGS") => "<lds>".to_owned(),
        ("INDI", "SLGC") => "<lds> FAMC".to_owned(),
        ("INDI", "BIRT" | "CHR" | "ADOP") => "<detail> AGE FAMC".to_owned(),
        ("INDI", _) if is(PERSON_EVENTS) || is(PERSON_FACTS) => "<detail> AGE".to_owned(),
        ("FAM", _) if is(FAMILY_EVENTS) => "<detail> HUSB WIFE".to_owned(),
        ("", _) => listed(tag.to_owned()).unwrap_or_default(),
        _ => listed(format!("{above} {tag}"))
            .or_else(|| listed(format!("* {tag}")))
            .unwrap_or_default(),
    };
    // Twice: the detail of an event has other parts in it.
    for (name, part) in PARTS.iter().chain(&PARTS) {
        allowed = allowed.replace(name, part);
    }
    allowed
}

/// The lines of a file that the standard does not allow, with what is wrong. What is below a word of Saga's own, which starts with "_", is its own too.
pub(crate) fn deviations(text: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    // For each level, its word and how many times each word came below it.
    let mut path: Vec<(String, Vec<String>)> = vec![(String::new(), Vec::new())];
    let mut values = Vec::new();
    for line in text.lines() {
        let mut words = line.splitn(3, ' ');
        let level: usize = words.next().unwrap().parse().unwrap();
        let (mut tag, mut value) = (words.next().unwrap(), words.next().unwrap_or_default());
        if level == 0 && tag.starts_with('@') {
            (tag, value) = value.split_once(' ').unwrap_or((value, ""));
        }
        let pointer = value.len() > 2
            && value.starts_with('@')
            && value.ends_with('@')
            && !value[1..value.len() - 1].contains('@');
        let escape = value.contains("@#D");
        if !pointer && !(tag == "DATE" && escape) && value.replace("@@", "").contains('@') {
            wrong.push(format!("{line}: a lone @"));
        }
        if ["CONT", "CONC"].contains(&tag) {
            continue;
        }
        path.truncate(level + 1);
        let names: Vec<String> = path.iter().map(|(name, _)| name.clone()).collect();
        let (above, counts) = path.last_mut().unwrap();
        let own = tag.starts_with('_')
            || names.iter().any(|name| {
                name.starts_with('_')
                    && !["_DEG", "_MILT", "_ELEC", "_MDCL"].contains(&name.as_str())
            });
        if !own && level > 0 {
            let over = names.len().checked_sub(2).map_or("", |n| names[n].as_str());
            let allowed = if above.starts_with('_') {
                below("INDI", "EVEN")
            } else {
                below(over, above)
            };
            let once = allowed.split_whitespace().any(|t| t == tag);
            let many = allowed
                .split_whitespace()
                .any(|t| t.strip_suffix('*') == Some(tag));
            if !once && !many && !wanted(above, tag, value) {
                wrong.push(format!("{line}: not under {above}"));
            }
            if once && !many && counts.iter().any(|t| t == tag) {
                wrong.push(format!("{line}: twice under {above}"));
            }
            let list = WORDS.iter().find(|(t, _)| *t == tag);
            if list.is_some_and(|(_, l)| !l.split(' ').any(|w| w == value))
                && !wanted(above, tag, value)
            {
                wrong.push(format!("{line}: not a word of the standard"));
            }
            if value.is_empty() && WITH_A_VALUE.split(' ').any(|t| t == tag) {
                wrong.push(format!("{line}: no value"));
            }
            if value == "Y" && !["BIRT", "CHR", "DEAT", "MARR"].contains(&tag) {
                wrong.push(format!("{line}: no Y here"));
            }
        }
        counts.push(tag.to_owned());
        path.push((tag.to_owned(), Vec::new()));
        values.push(tag);
    }
    wrong
}
