//! The lines of a GEDCOM 7.0 file, as `libgedcom` reads them: those of 5.5.1, with Saga's own words. What neither has a place for stays as it is, for the reader to keep it in a note and say so in its report.

use std::collections::{HashMap, HashSet};

use super::words::{FAMILY_FACTS, List, OLD_NUMBERS, PERSON_EVENTS, PERSON_FACTS, age_of, is_in};
use super::{Node, SizeOf, VOID, dates, files, is_own, pointed, tree};
use crate::libgedcom::privacy::is_private_word;

/// The lines for the reader, each with its number in the file.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Lines {
    pub text: String,
    pub numbers: Vec<usize>,
    /// Those, in the file, that are about something private.
    pub private: HashSet<usize>,
}

/// The lines of a file in 7.0. `None` when its header says another version, which is for the reader of 5.5.1.
pub(crate) fn read(text: &str, size_of: SizeOf<'_>) -> Option<Lines> {
    let text = text.trim_start_matches('\u{FEFF}');
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if !is_seven(&text) {
        return None;
    }
    let mut records = tree(&text, |value| match pointed(value) {
        Some(to) => (to.to_owned(), true),
        None if value.starts_with("@@") => (value[1..].to_owned(), false),
        None => (value.to_owned(), false),
    });
    let mut reader = Reader {
        size_of,
        paths: HashMap::new(),
        numbers: numbers(&mut records),
        translations: HashMap::new(),
        taken: records.iter().filter_map(|r| r.xref.clone()).collect(),
    };
    let records = reader.records(records);
    let mut lines = Lines::default();
    for record in &records {
        lines.add(0, record, false);
    }
    Some(lines)
}

/// Whether the header says that the file is in 7.0.
fn is_seven(text: &str) -> bool {
    let mut above = "";
    for line in text.lines().skip(1) {
        let mut words = line.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (Some("0"), ..) => return false,
            (Some("1"), Some(tag), _) => above = tag,
            (Some("2"), Some("VERS"), Some(version)) if above == "GEDC" => {
                return version == "7" || version.starts_with("7.");
            }
            _ => {}
        }
    }
    false
}

/// The number that Saga had to change for 7.0, by the one in the file.
fn numbers(records: &mut [Node]) -> HashMap<String, String> {
    let records = records.iter_mut();
    records
        .filter_map(|record| {
            let old = record.take("_XREF")?.value;
            let other = record.xref.replace(old.clone())?;
            Some((other, old))
        })
        .collect()
}

/// A side of a frame in percent, from its place in pixels.
pub(super) fn percent(pixel: u64, size: u32) -> Option<u32> {
    let size = u64::from(size);
    let percent = (pixel * 100 + size / 2).checked_div(size)?;
    u32::try_from(percent).ok()
}

impl Lines {
    fn push(&mut self, number: usize, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
        self.numbers.push(number);
    }

    fn add(&mut self, level: usize, node: &Node, is_above_private: bool) {
        let is_private = is_above_private || is_private(node);
        if is_private {
            self.private.insert(node.line);
        }
        if node.tag.is_empty() {
            return self.push(node.line, &node.value);
        }
        let tag = match &node.xref {
            Some(xref) => format!("@{xref}@ {}", node.tag),
            None => node.tag.clone(),
        };
        if node.is_pointer {
            self.push(node.line, &format!("{level} {tag} @{}@", node.value));
        } else {
            // The escape of a calendar is not a text.
            let is_date = node.value.starts_with("@#D") || node.value.contains(" @#D");
            let text = if is_date && ["DATE", "_DATE"].contains(&node.tag.as_str()) {
                node.value.clone()
            } else {
                node.value.replace('@', "@@")
            };
            let mut texts = text.split('\n');
            let first = texts.next().unwrap_or_default();
            // The reader drops the spaces after the word.
            if first.starts_with(char::is_whitespace) {
                self.push(node.line, &format!("{level} {tag}"));
                self.push(node.line, &format!("{} CONC {first}", level + 1));
            } else if first.is_empty() {
                // The text of a record comes one space after its word, which its first line end would be taken for.
                let space = if level == 0 && text.contains('\n') {
                    " "
                } else {
                    ""
                };
                self.push(node.line, &format!("{level} {tag}{space}"));
            } else {
                self.push(node.line, &format!("{level} {tag} {first}"));
            }
            for (at, text) in texts.enumerate() {
                self.push(node.line + at + 1, &format!("{} CONT {text}", level + 1));
            }
        }
        for below in &node.below {
            self.add(level + 1, below, is_private);
        }
    }
}

/// Whether the file says that this is private.
fn is_private(node: &Node) -> bool {
    let mut below = node.below.iter();
    below.any(|node| is_private_word(&node.tag, &node.value))
}

struct Reader<'a> {
    size_of: SizeOf<'a>,
    /// The path of the file of each image.
    paths: HashMap<String, String>,
    numbers: HashMap<String, String>,
    /// The notes that are the translations of a shared one.
    translations: HashMap<String, Vec<String>>,
    /// The numbers of the records.
    taken: HashSet<String>,
}

impl Reader<'_> {
    fn records(&mut self, records: Vec<Node>) -> Vec<Node> {
        let mut all = Vec::new();
        for mut record in records {
            match record.tag.as_str() {
                "HEAD" => header(&mut record),
                "OBJE" => self.image(&mut record),
                "SNOTE" => {
                    "NOTE".clone_into(&mut record.tag);
                    let others = self.translated(&mut record);
                    all.extend(others);
                }
                "SOUR" => record.below = numbered(record.below),
                "INDI" => record.below = record.below.into_iter().map(of_person).collect(),
                "FAM" => record.below = record.below.into_iter().map(of_family).collect(),
                _ => {}
            }
            all.push(record);
        }
        for record in &mut all {
            self.below(record, "");
        }
        all
    }

    /// The translations of a shared note, each a note of its own.
    fn translated(&mut self, record: &mut Node) -> Vec<Node> {
        let Some(xref) = record.xref.clone() else {
            return Vec::new();
        };
        let mut others = Vec::new();
        let mut at = 0;
        for mut note in translations(record) {
            let number = loop {
                at += 1;
                let number = format!("{xref}_T{at}");
                if self.taken.insert(number.clone()) {
                    break number;
                }
            };
            note.xref = Some(number.clone());
            self.translations
                .entry(xref.clone())
                .or_default()
                .push(number);
            others.push(note);
        }
        others
    }

    fn image(&mut self, record: &mut Node) {
        for node in &mut record.below {
            if node.tag == "FILE" {
                node.value = files::from_address(&node.value);
                if let Some(xref) = &record.xref {
                    let path = self.paths.entry(xref.clone());
                    path.or_insert_with(|| node.value.clone());
                }
            }
        }
        record.below = numbered(std::mem::take(&mut record.below));
    }

    /// What is below a line, by its word and that of the line above it.
    fn below(&mut self, node: &mut Node, above: &str) {
        let tag = node.tag.clone();
        let is_fact = above == "INDI" && (is_in(PERSON_EVENTS, &tag) || is_in(PERSON_FACTS, &tag))
            || ["INDI", "FAM"].contains(&above) && tag.starts_with('_')
            || above == "FAM" && is_in(FAMILY_FACTS, &tag);
        if is_fact {
            // "Y" says that the event took place, where the standard has no text for it.
            let has_text = ["EVEN", "RESI"].contains(&tag.as_str()) || is_in(PERSON_FACTS, &tag);
            if node.value == "Y" && !has_text && !is_own(&tag) {
                node.value.clear();
            }
            time(node);
            node.below = numbered(std::mem::take(&mut node.below));
        }
        if tag == "OBJE" && node.is_pointer {
            self.frame(node);
        }
        if tag == "SLGC" {
            node.below
                .retain(|node| !(node.tag == "FAMC" && node.is_pointer && node.value == VOID));
        }
        let mut all = Vec::new();
        for mut below in std::mem::take(&mut node.below) {
            if below.tag == "MIME" && below.value == "text/plain" {
                continue;
            }
            if ["TYPE", "NAME"].contains(&below.tag.as_str()) && below.find("_NONE").is_some() {
                continue;
            }
            if below.tag == "PHRASE" && ["HUSB", "WIFE", "ALIA"].contains(&tag.as_str()) {
                keep(&mut below);
            }
            let others = self.value(&mut below, &tag);
            self.below(&mut below, &tag);
            all.push(below);
            for mut other in others {
                self.below(&mut other, &tag);
                all.push(other);
            }
        }
        node.below = all;
    }

    /// The value of a line, by the word above it. The lines that it takes more are to go after it.
    fn value(&self, node: &mut Node, above: &str) -> Vec<Node> {
        if node.is_pointer {
            return self.link(node, above);
        }
        match (node.tag.as_str(), above) {
            ("NOTE", _) => return translations(node),
            ("NAME", "INDI") => join_parts(node),
            ("RESN", _) => node.value = node.value.to_lowercase(),
            ("ROLE", "ASSO") => {
                "RELA".clone_into(&mut node.tag);
                said(node, List::Role);
            }
            ("TYPE", "NAME") => said(node, List::NameType),
            ("MEDI", _) => said(node, List::Medium),
            ("PEDI", "FAMC") => {
                let is_other = node.value == "OTHER";
                said(node, List::Pedigree);
                if is_other {
                    "_FREL".clone_into(&mut node.tag);
                    return vec![Node {
                        line: node.line,
                        ..Node::new("_MREL", &node.value)
                    }];
                }
            }
            ("EVEN", "SOUR" | "_SOUR") => phrased(node, "EVEN"),
            ("ROLE", "EVEN") => phrased(node, "OTHER"),
            ("AGE", _) => {
                let text = node.find("PHRASE");
                let same = text.and_then(|text| age_of(&text.value));
                phrased(node, &same.unwrap_or_default());
            }
            ("STAT", "BAPL" | "CONL" | "ENDL" | "SLGC" | "SLGS") => {
                let other = match node.value.as_str() {
                    "PRE_1970" => "PRE-1970",
                    "DNS_CAN" => "DNS/CAN",
                    _ => return Vec::new(),
                };
                other.clone_into(&mut node.value);
            }
            ("STAT", "FAMC") => node.value = node.value.to_lowercase(),
            ("DATE" | "SDATE", _) => date(node),
            _ => {}
        }
        Vec::new()
    }

    fn link(&self, node: &mut Node, above: &str) -> Vec<Node> {
        if node.value == VOID {
            keep(node);
            return Vec::new();
        }
        if let Some(old) = self.numbers.get(&node.value) {
            node.value.clone_from(old);
        }
        if node.tag == "REPO" && above == "SOUR" {
            return call_numbers(node);
        }
        if node.tag != "SNOTE" {
            return Vec::new();
        }
        "NOTE".clone_into(&mut node.tag);
        let others = self.translations.get(&node.value).into_iter().flatten();
        others
            .map(|number| Node {
                line: node.line,
                ..Node::pointer("NOTE", number)
            })
            .collect()
    }

    /// The frame of someone on an image, in percent. It stays in pixels where the size of the image is not known.
    fn frame(&self, link: &mut Node) {
        let Some(at) = link.below.iter().position(|node| node.tag == "CROP") else {
            return;
        };
        let number = self.numbers.get(&link.value).unwrap_or(&link.value);
        let size = self.paths.get(number);
        let Some((width, height)) = size.and_then(|path| (self.size_of)(path)) else {
            return;
        };
        let crop = &link.below[at];
        let side = |tag: &str| crop.find(tag).map(|node| node.value.trim().parse::<u32>());
        let sides = |from: &str, length: &str, size: u32| {
            let from = side(from).unwrap_or(Ok(0)).ok()?;
            let length = side(length).unwrap_or(Ok(size.saturating_sub(from))).ok()?;
            let end = (u64::from(from) + u64::from(length)).min(u64::from(size));
            let (from, to) = (percent(from.into(), size)?, percent(end, size)?);
            (from < to).then_some((from, to))
        };
        if let (Some((left, right)), Some((top, bottom))) = (
            sides("LEFT", "WIDTH", width),
            sides("TOP", "HEIGHT", height),
        ) {
            let crop = &mut link.below[at];
            "_CROP".clone_into(&mut crop.tag);
            crop.value = format!("{left} {top} {right} {bottom}");
            crop.below
                .retain(|node| !["LEFT", "TOP", "WIDTH", "HEIGHT"].contains(&node.tag.as_str()));
        }
    }
}

/// Keep a line that Saga has no place for: the reader puts it in a note and says so, where it would take it for something else.
fn keep(node: &mut Node) {
    let value = if node.is_pointer {
        format!("@{}@", node.value)
    } else {
        std::mem::take(&mut node.value)
    };
    node.value = format!("{} {value}", node.tag).trim_end().to_owned();
    "_KEPT".clone_into(&mut node.tag);
    node.is_pointer = false;
}

/// What a word of the standard says, or the text beside it when there is none for it. A text beside another word stays below it.
fn said(node: &mut Node, list: List) {
    if node.value == "OTHER"
        && let Some(text) = node.take("PHRASE")
    {
        node.value = text.value;
    } else if let Some(said) = list.said(&node.value) {
        said.clone_into(&mut node.value);
    }
}

/// Saga has one number in a link to an archive: the others take a link each.
fn call_numbers(link: &mut Node) -> Vec<Node> {
    let is_private = is_private(link);
    let mut is_first = true;
    let mut others = Vec::new();
    for below in std::mem::take(&mut link.below) {
        if below.tag != "CALN" || std::mem::replace(&mut is_first, false) {
            link.below.push(below);
        } else {
            let other = Node {
                line: below.line,
                ..Node::pointer("REPO", &link.value)
            };
            let mut other = other.with(below);
            if is_private {
                other.below.push(Node::new("_PRIV", "Y"));
            }
            others.push(other);
        }
    }
    others
}

/// A value with the text beside it, where Saga has one text for both. The text alone when the value is `nothing`, which is there for the standard only.
fn phrased(node: &mut Node, nothing: &str) {
    if let Some(text) = node.take("PHRASE") {
        node.value = if node.value.is_empty() || node.value == nothing {
            text.value
        } else {
            format!("{} ({})", node.value, text.value)
        };
    }
}

/// The parts of a name: 7.0 has a line for each given name, 5.5.1 one for all.
fn join_parts(name: &mut Node) {
    for (tag, between) in [
        ("NPFX", " "),
        ("GIVN", " "),
        ("NICK", ", "),
        ("SPFX", " "),
        ("SURN", ", "),
        ("NSFX", " "),
    ] {
        let is_part = |node: &Node| node.tag == tag && node.below.is_empty();
        let parts = name.below.iter().filter(|node| is_part(node));
        let parts: Vec<&str> = parts.map(|node| node.value.as_str()).collect();
        if parts.len() < 2 {
            continue;
        }
        let all = parts.join(between);
        let mut is_first = true;
        name.below.retain_mut(|node| {
            if !is_part(node) {
                return true;
            }
            node.value.clone_from(&all);
            std::mem::replace(&mut is_first, false)
        });
    }
}

/// The translations of a note, which are notes with this type.
fn translations(note: &mut Node) -> Vec<Node> {
    let below = std::mem::take(&mut note.below).into_iter();
    let (others, below) = below.partition(|node| node.tag == "TRAN");
    note.below = below;
    let others: Vec<Node> = others;
    let is_private = is_private(note);
    others
        .into_iter()
        .map(|mut other| {
            "NOTE".clone_into(&mut other.tag);
            if is_private {
                other.below.push(Node::new("_PRIV", "Y"));
            }
            other.with(Node::new("_TYPE", "Translation"))
        })
        .collect()
}

fn header(head: &mut Node) {
    head.take("SCHMA");
    if let Some(language) = head.below.iter_mut().find(|node| node.tag == "LANG") {
        let code = language.value.split('-').next().unwrap_or_default();
        if let Some(name) = List::Language.said(code) {
            name.clone_into(&mut language.value);
        }
    }
}

/// The numbers of other programs: each is an attribute, whose type is the address that says whose number it is.
fn numbered(below: Vec<Node>) -> Vec<Node> {
    let attribute = |mut node: Node| {
        match node.tag.as_str() {
            "EXID" => match old_number(&node) {
                Some(number) if number.tag == "RIN" => return number,
                _ => {
                    "_ATTR".clone_into(&mut node.tag);
                    if node.find("TYPE").is_none() {
                        node.below.insert(0, Node::new("TYPE", "EXID"));
                    }
                }
            },
            "UID" => {
                "_ATTR".clone_into(&mut node.tag);
                node.below.insert(0, Node::new("TYPE", "_UID"));
            }
            _ => {}
        }
        node
    };
    below.into_iter().map(attribute).collect()
}

/// A number that has a line of its own in 5.5.1.
fn old_number(node: &Node) -> Option<Node> {
    let kind = &node.find("TYPE")?.value;
    let (kind, place) = kind.split_once('#').unwrap_or((kind, ""));
    let (tag, _) = OLD_NUMBERS.iter().find(|(_, address)| *address == kind)?;
    let mut number = node.clone();
    number.take("TYPE");
    (*tag).clone_into(&mut number.tag);
    if *tag == "RFN" && !place.is_empty() {
        number.value = format!("{place}:{}", number.value);
    }
    Some(number)
}

/// A line of a person.
fn of_person(mut node: Node) -> Node {
    match node.tag.as_str() {
        "EXID" => match old_number(&node) {
            Some(number) => return number,
            None => {
                "FACT".clone_into(&mut node.tag);
                if node.find("TYPE").is_none() {
                    node.below.insert(0, Node::new("TYPE", "EXID"));
                }
            }
        },
        "UID" => "_UID".clone_into(&mut node.tag),
        "_PHON" | "_EMAIL" | "_FAX" | "_WWW" => {
            node.tag.remove(0);
        }
        "_URL" => return web_link(node),
        "NO" | "CREA" | "INIL" => keep(&mut node),
        _ => {}
    }
    node
}

/// A line of a family.
fn of_family(mut node: Node) -> Node {
    match node.tag.as_str() {
        "UID" => "_UID".clone_into(&mut node.tag),
        "FACT" | "EXID" => {
            if node.tag == "EXID" && node.find("TYPE").is_none() {
                node.below.insert(0, Node::new("TYPE", "EXID"));
            }
            "EVEN".clone_into(&mut node.tag);
            node.below.insert(
                0,
                Node {
                    line: node.line,
                    ..Node::new("_FACT", "Y")
                },
            );
        }
        "NO" | "CREA" | "ASSO" => keep(&mut node),
        _ => {}
    }
    node
}

/// The address of a site of a person, as Saga writes it in 5.5.1.
fn web_link(node: Node) -> Node {
    let line = node.line;
    let at = |node: Node| Node { line, ..node };
    let mut file = at(Node::new("FILE", &node.value)).with(at(Node::new("FORM", "url")));
    let mut link = at(Node::new("OBJE", ""));
    let mut others = Vec::new();
    for mut below in node.below {
        match below.tag.as_str() {
            "TITL" => file.below.push(below),
            "TYPE" => {
                "_TYPE".clone_into(&mut below.tag);
                others.push(below);
            }
            _ => others.push(below),
        }
    }
    link.below.push(file);
    link.below.extend(others);
    link
}

/// The time of an event is an attribute of it.
fn time(event: &mut Node) {
    let date = event.below.iter_mut().find(|node| node.tag == "DATE");
    if let Some(time) = date.and_then(|date| date.take("TIME")) {
        let attribute = Node {
            line: time.line,
            below: time.below,
            ..Node::new("_ATTR", &time.value)
        };
        event.below.push(attribute.with(Node {
            line: time.line,
            ..Node::new("TYPE", "Time")
        }));
    }
    event
        .below
        .retain(|node| node.tag != "DATE" || !node.value.is_empty() || !node.below.is_empty());
}

fn date(node: &mut Node) {
    if let Some(date) = node.take("_DATE") {
        node.value = date.value;
        node.take("PHRASE");
    } else if node.value.is_empty() {
        if let Some(text) = node.take("PHRASE") {
            node.value = format!("({})", text.value);
        }
    } else if let Some(date) = dates::from_seven(&node.value) {
        node.value = date;
    }
}
