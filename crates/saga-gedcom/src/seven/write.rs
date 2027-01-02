//! The lines that `exportgedcom` wrote for 5.5.1, as GEDCOM 7.0 wants them: nothing outside the standard but Saga's own words, which the header declares.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use super::words::{
    FAMILY_FACTS, List, OLD_NUMBERS, PERSON_EVENTS, PERSON_FACTS, is_age, is_fact, is_in,
    is_number, is_time,
};
use super::{Node, SizeOf, VOID, dates, files, is_own, pointed, tree};
use crate::libgedcom::dates::phrase;
use crate::mimetypes::types_map;
use crate::tr;

/// Where Saga's own words are explained.
const WORDS_OF_SAGA: &str = "https://github.com/guiyomh/saga-genealogy/blob/main/docs/gedcom.md#";

/// The file in 7.0, from the one in 5.5.1. `None` for a text that is not GEDCOM, which the writer does not make.
pub(crate) fn write(text: &str, size_of: SizeOf<'_>) -> Option<String> {
    let records = tree(text, |value| match pointed(value) {
        Some(to) => (to.to_owned(), true),
        None => (value.replace("@@", "@"), false),
    })?;
    let numbers = numbers(&records);
    let mut writer = Writer {
        size_of,
        paths: paths(&records, &numbers),
        numbers,
        own: BTreeSet::new(),
    };
    let mut records: Vec<Node> = records
        .into_iter()
        .map(|record| writer.record(record))
        .collect();
    if let Some(head) = records.first_mut() {
        writer.declare(head);
    }
    let mut out = "\u{FEFF}".to_owned();
    for record in &records {
        line(&mut out, 0, record);
    }
    Some(out)
}

/// The path of the file of each image, by the number that the image takes.
fn paths(records: &[Node], numbers: &HashMap<String, String>) -> HashMap<String, String> {
    let images = records.iter().filter(|record| record.tag == "OBJE");
    images
        .filter_map(|image| {
            let number = image.xref.as_ref()?;
            let number = numbers.get(number).unwrap_or(number);
            Some((number.clone(), image.find("FILE")?.value.clone()))
        })
        .collect()
}

/// The number of each record that 7.0 does not allow, with the one it takes: 7.0 has capital letters, figures and "_" only.
fn numbers(records: &[Node]) -> HashMap<String, String> {
    let is_good = |number: &str| {
        number != VOID
            && number
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    };
    let all = || records.iter().filter_map(|record| record.xref.as_ref());
    let mut taken: HashSet<String> = all().filter(|n| is_good(n)).cloned().collect();
    let mut numbers = HashMap::new();
    for number in all().filter(|number| !is_good(number)) {
        let plain: String = number
            .to_ascii_uppercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let mut other = format!("{plain}_");
        for n in 2.. {
            if taken.insert(other.clone()) {
                break;
            }
            other = format!("{plain}_{n}");
        }
        numbers.insert(number.clone(), other);
    }
    numbers
}

/// Write a line and those below it.
fn line(out: &mut String, level: usize, node: &Node) {
    let _ = write!(out, "{level} ");
    if let Some(xref) = &node.xref {
        let _ = write!(out, "@{xref}@ ");
    }
    out.push_str(&node.tag);
    if node.is_pointer {
        let _ = write!(out, " @{}@", node.value);
    } else if !node.value.is_empty() {
        let is_allowed = |c: &char| *c == '\t' || *c == '\n' || !c.is_control();
        let text: String = node.value.chars().filter(is_allowed).collect();
        for (at, text) in text.split('\n').enumerate() {
            if at > 0 {
                let _ = write!(out, "\n{} CONT", level + 1);
            }
            if !text.is_empty() {
                let escape = if text.starts_with('@') { "@" } else { "" };
                let _ = write!(out, " {escape}{text}");
            }
        }
    }
    out.push('\n');
    for below in &node.below {
        line(out, level + 1, below);
    }
}

struct Writer<'a> {
    size_of: SizeOf<'a>,
    paths: HashMap<String, String>,
    numbers: HashMap<String, String>,
    /// Saga's own words that the file has.
    own: BTreeSet<String>,
}

impl Writer<'_> {
    /// The list of Saga's own words goes in the header.
    fn declare(&self, head: &mut Node) {
        if self.own.is_empty() {
            return;
        }
        let tags = self.own.iter();
        let schema = tags.fold(Node::new("SCHMA", ""), |schema, tag| {
            schema.with(Node::new(
                "TAG",
                &format!("{tag} {WORDS_OF_SAGA}{}", tag.to_lowercase()),
            ))
        });
        head.below.insert(1, schema);
    }

    fn record(&mut self, mut record: Node) -> Node {
        if let Some(xref) = &record.xref
            && let Some(other) = self.numbers.get(xref)
        {
            record.below.push(Node::new("_XREF", xref));
            record.xref = Some(other.clone());
        }
        match record.tag.as_str() {
            "HEAD" => header(&mut record),
            "NOTE" => "SNOTE".clone_into(&mut record.tag),
            "OBJE" => image(&mut record),
            "REPO" if record.find("NAME").is_none() => record.below.insert(0, no_name()),
            "INDI" | "FAM" => {
                let is_family = record.tag == "FAM";
                let below = std::mem::take(&mut record.below).into_iter();
                let below = below.map(|node| {
                    if is_family {
                        of_family(node)
                    } else {
                        of_person(node)
                    }
                });
                record.below = below.collect();
            }
            _ => {}
        }
        self.below(&mut record, "");
        record
    }

    /// What is below a line, by the word of the line, and by that of the one above it.
    fn below(&mut self, node: &mut Node, above: &str) {
        let tag = node.tag.clone();
        if is_own(&tag) {
            self.own.insert(tag.clone());
        }
        match tag.as_str() {
            "FAMC" if above == "INDI" => child_link(node),
            "REPO" if above == "SOUR" => medium(node),
            "OBJE" if node.is_pointer => self.frame(node),
            "SLGC" if node.find("FAMC").is_none() => node.below.push(Node::pointer("FAMC", VOID)),
            _ => {}
        }
        if above == "INDI" && (is_in(PERSON_EVENTS, &tag) || is_in(PERSON_FACTS, &tag))
            || above == "FAM" && is_in(FAMILY_FACTS, &tag)
        {
            time(node);
        }
        for below in &mut node.below {
            value(below, &tag);
            if below.is_pointer
                && let Some(other) = self.numbers.get(&below.value)
            {
                below.value.clone_from(other);
            }
            self.below(below, &tag);
        }
    }

    /// The frame of someone on an image: 7.0 counts it in pixels, Saga in percent. It stays as Saga says it where the size of the image is not known, or where it would not come back the same.
    fn frame(&self, link: &mut Node) {
        let Some(at) = link.below.iter().position(|node| node.tag == "_CROP") else {
            return;
        };
        let sides = link.below[at].value.split(' ').map(str::parse);
        let Ok([left, top, right, bottom]) =
            <[u32; 4]>::try_from(sides.flatten().collect::<Vec<u32>>())
        else {
            return;
        };
        let size = self.paths.get(&link.value);
        let Some((width, height)) = size.and_then(|path| (self.size_of)(path)) else {
            return;
        };
        let (Some((left, width)), Some((top, height))) =
            (pixels(left, right, width), pixels(top, bottom, height))
        else {
            return;
        };
        let sides = [
            ("TOP", top),
            ("LEFT", left),
            ("HEIGHT", height),
            ("WIDTH", width),
        ];
        link.below[at] = sides
            .iter()
            .fold(Node::new("CROP", ""), |crop, (side, length)| {
                crop.with(Node::new(side, &length.to_string()))
            });
    }
}

/// Two sides in percent as the first in pixels and the distance between them, when they come back the same.
fn pixels(from: u32, to: u32, size: u32) -> Option<(u32, u32)> {
    let pixel = |side: u32| (u64::from(side) * u64::from(size) + 50) / 100;
    if from >= to || to > 100 {
        return None;
    }
    let (start, end) = (pixel(from), pixel(to));
    let is_same = super::read::percent(start, size) == Some(from)
        && super::read::percent(end, size) == Some(to);
    let length = u32::try_from(end - start).ok()?;
    is_same.then_some((u32::try_from(start).ok()?, length))
}

/// A name that the standard wants, where there is none.
fn no_name() -> Node {
    Node::new("NAME", &tr("Unknown")).with(Node::new("_NONE", "Y"))
}

fn header(head: &mut Node) {
    head.below
        .retain(|node| !["GEDC", "CHAR", "FILE"].contains(&node.tag.as_str()));
    let version = Node::new("GEDC", "").with(Node::new("VERS", "7.0"));
    head.below.insert(0, version);
    if let Some(language) = head.below.iter_mut().find(|node| node.tag == "LANG")
        && let Some(code) = List::Language.word(&language.value)
    {
        code.clone_into(&mut language.value);
    }
}

/// The record of an image.
fn image(record: &mut Node) {
    for node in &mut record.below {
        if node.tag == "FILE" {
            node.value = files::to_address(&node.value);
            if let Some(form) = node.below.iter_mut().find(|node| node.tag == "FORM") {
                let kind = types_map(&format!(".{}", form.value.to_lowercase()));
                form.value = kind.unwrap_or("application/octet-stream").to_owned();
            }
        } else if let Some(number) = old_number(node) {
            *node = number;
        } else if node.tag == "_ATTR" {
            let taken = std::mem::take(node);
            *node = other_number(taken);
        }
    }
}

/// A number that had a line of its own in 5.5.1.
fn old_number(node: &Node) -> Option<Node> {
    let (_, kind) = OLD_NUMBERS.iter().find(|(tag, _)| *tag == node.tag)?;
    let (place, number) = match node.value.split_once(':') {
        Some((place, number)) if node.tag == "RFN" && !number.is_empty() => (place, number),
        _ => ("", node.value.as_str()),
    };
    let kind = match place {
        "" => (*kind).to_owned(),
        place => format!("{kind}#{place}"),
    };
    let mut other = Node::new("EXID", number).with(Node::new("TYPE", &kind));
    other.below.extend(node.below.iter().cloned());
    Some(other)
}

/// An attribute that is a number of another program, when nothing else is known of it.
fn other_number(mut node: Node) -> Node {
    let kind = match &node.below[..] {
        [kind] if kind.tag == "TYPE" => kind.value.as_str(),
        _ => return node,
    };
    if node.value.is_empty() {
        return node;
    }
    if kind.starts_with("http://") || kind.starts_with("https://") {
        "EXID".clone_into(&mut node.tag);
    } else if kind == "_UID" {
        "UID".clone_into(&mut node.tag);
        node.below.clear();
    }
    node
}

/// A line of a person.
fn of_person(mut node: Node) -> Node {
    if let Some(number) = old_number(&node) {
        return number;
    }
    match node.tag.as_str() {
        "_UID" => "UID".clone_into(&mut node.tag),
        // 7.0 has them under an event or an address only.
        "PHON" | "EMAIL" | "FAX" | "WWW" => node.tag.insert(0, '_'),
        "OBJE" if !node.is_pointer => return web_link(node),
        "FACT" => node = other_number(node),
        "NCHI" | "NMR" if !is_number(&node.value) => {
            let (tag, kind) = match node.tag.as_str() {
                "NCHI" => ("FACT", "Number of Children"),
                _ => ("EVEN", "Number of Marriages"),
            };
            tag.clone_into(&mut node.tag);
            node.below.insert(0, Node::new("TYPE", kind));
        }
        _ => {}
    }
    fact(&mut node);
    node
}

/// A line of a family.
fn of_family(mut node: Node) -> Node {
    match node.tag.as_str() {
        "_UID" => "UID".clone_into(&mut node.tag),
        "EVEN" if node.find("_FACT").is_some() => {
            node.take("_FACT");
            "FACT".clone_into(&mut node.tag);
            node = other_number(node);
        }
        "NCHI" if !is_number(&node.value) => {
            "FACT".clone_into(&mut node.tag);
            node.below
                .insert(0, Node::new("TYPE", "Number of Children"));
        }
        _ => {}
    }
    fact(&mut node);
    node
}

/// The address of a site, which 5.5.1 has as an image: 7.0 has images in records only.
fn web_link(node: Node) -> Node {
    let mut link = Node::new("_URL", "");
    for below in node.below {
        match below.tag.as_str() {
            "FILE" => {
                link.value.clone_from(&below.value);
                let title = below.below.into_iter().filter(|node| node.tag == "TITL");
                link.below.extend(title);
            }
            "_TYPE" => link.below.push(Node::new("TYPE", &below.value)),
            _ => link.below.push(below),
        }
    }
    link
}

/// An event or an attribute: one of which nothing is known says "Y", and one without a word of its own has a type.
fn fact(node: &mut Node) {
    if node.find("_NONE").is_some() {
        node.below.retain(|n| n.tag != "_NONE" && n.tag != "TYPE");
        "Y".clone_into(&mut node.value);
    }
    let has_type = node.find("TYPE").is_some();
    if ["EVEN", "FACT", "IDNO"].contains(&node.tag.as_str()) && !has_type {
        let kind = Node::new("TYPE", &tr("Unknown")).with(Node::new("_NONE", "Y"));
        node.below.insert(0, kind);
    }
}

/// The time of an event goes under its date, when that is all that is known of it.
fn time(event: &mut Node) {
    let is_plain_time = |node: &Node| {
        let kind = node.below.first().filter(|_| node.below.len() == 1);
        node.tag == "_ATTR"
            && is_time(&node.value)
            && kind.is_some_and(|kind| kind.tag == "TYPE" && kind.value == "Time")
    };
    let Some(date) = event.below.iter().position(|node| node.tag == "DATE") else {
        return;
    };
    if let Some(at) = event.below.iter().position(is_plain_time) {
        let time = Node::new("TIME", &event.below[at].value);
        event.below[date].below.push(time);
        event.below.remove(at);
    }
}

/// The link between a child and a family, where 7.0 has a word for a link of any type.
fn child_link(link: &mut Node) {
    let of = |tag: &str| link.find(tag).map(|node| node.value.clone());
    if let Some(kind) = of("_FREL")
        && of("_MREL").as_ref() == Some(&kind)
        && !kind.is_empty()
    {
        link.take("_MREL");
        if let Some(at) = link.below.iter().position(|node| node.tag == "_FREL") {
            link.below[at] = Node::new("PEDI", "OTHER").with(Node::new("PHRASE", &kind));
        }
    }
}

/// The medium of a source that the standard has no word for, after the number it is kept under.
fn medium(link: &mut Node) {
    let is_known = |node: &Node| node.tag == "_MEDI" && node.value != "Unknown";
    let number = link.below.iter().position(|node| node.tag == "CALN");
    let medium = link.below.iter().position(is_known);
    if let (Some(number), Some(medium)) = (number, medium)
        && !link.below[medium].value.is_empty()
    {
        let mut medium = link.below[medium].clone();
        link.take("_MEDI");
        "MEDI".clone_into(&mut medium.tag);
        link.below[number].below.push(medium);
    }
}

/// The value of a line, by the word above it.
fn value(node: &mut Node, above: &str) {
    if node.is_pointer {
        if node.tag == "NOTE" {
            "SNOTE".clone_into(&mut node.tag);
        }
        return;
    }
    match (node.tag.as_str(), above) {
        ("RESN", _) => node.value = node.value.to_uppercase(),
        ("RELA", "ASSO") => {
            "ROLE".clone_into(&mut node.tag);
            node.set_word(List::Role.word(&node.value));
        }
        ("TYPE", "NAME") => node.set_word(List::NameType.word(&node.value)),
        ("PEDI", _) if node.value != "OTHER" => node.set_word(List::Pedigree.word(&node.value)),
        ("MEDI", _) => node.set_word(List::Medium.word(&node.value)),
        ("EVEN", "SOUR" | "_SOUR") if !is_fact(&node.value) => {
            let text = std::mem::replace(&mut node.value, "EVEN".to_owned());
            node.below.push(Node::new("PHRASE", &text));
        }
        // The word of the standard, or a text between parentheses.
        ("ROLE", "EVEN") if !List::Role.has(&node.value) => node.set_word(None),
        ("AGE", _) if !is_age(&node.value) => {
            let text = std::mem::take(&mut node.value);
            let years = is_number(&text).then(|| format!("{text}y"));
            node.value = years.unwrap_or_default();
            node.below.insert(0, Node::new("PHRASE", &text));
        }
        ("DATE", _) => date(node),
        _ => {}
    }
}

/// A date that 7.0 cannot say is a text. The one that Saga reads back is beside it, when the text is not enough.
fn date(node: &mut Node) {
    if node.value.is_empty() {
        return;
    }
    if let Some(date) = dates::to_seven(&node.value) {
        node.value = date;
        return;
    }
    let date = std::mem::take(&mut node.value);
    if let Some(text) = phrase(&date) {
        node.below.push(Node::new("PHRASE", text));
    } else {
        node.below.push(Node::new("PHRASE", &date));
        node.below.push(Node::new("_DATE", &date));
    }
}
