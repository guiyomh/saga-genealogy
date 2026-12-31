//! Port of gramps/plugins/importer/importgeneweb.py, which Saga has since rewritten where it lost or misread what a file says.
//!
//! The format is that of GeneWeb's own reader (`gwcomp.ml`) and writer (`gwu.ml`), whose rules the comments below give. What Saga does not understand is left aside, line by line, and reported; a file in which it understands nothing is refused.

mod events;
mod text;

use saga_model::person::Gender;

use indexmap::IndexMap;
use saga_db::{DbError, DbGeneric, DbTxn};
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::person::Person;
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::privacybase::PrivacyBase;
use saga_model::refbase::RefBase;
use saga_model::sagatype::{SagaType, py_strip};
use saga_model::src::Source;
use saga_model::surnamebase::SurnameBase;

use crate::libformatting::ImportInfo;
use crate::mediafile::find_file;
use crate::tr;
use events::Fact;
pub use text::{decode, parse_date};
use text::{fields, is_date, period};

type GwResult<T = ()> = Result<T, DbError>;

/// Translates what is written in the tree: the kind of a custom event, the way someone died.
pub type Translate = fn(&str) -> String;

/// The first words of the lines that begin something in a file: a list cut short stops there.
const RECORDS: [&str; 9] = [
    "fam",
    "notes",
    "notes-db",
    "page-ext",
    "wizard-note",
    "rel",
    "pevt",
    "encoding:",
    "gwplus",
];

/// What the file says a couple is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Union {
    #[default]
    Married,
    /// `#nm`, and `#nsck`.
    NotMarried,
    /// `#eng`.
    Engaged,
    /// `#noment`: the file does not say.
    NoMention,
    /// `#pacs`, and the others of the recent versions, by the tag of the same event in `fevt`.
    Told(&'static str),
}

/// The family that the lines after `fam` are about.
#[derive(Default)]
struct CurrentFamily {
    family: Family,
    union: Union,
    /// The wedding, the engagement or the beginning of the union, once it is written.
    union_event: Option<String>,
    father_surname: String,
    /// `cbp` and `csrc`: for each child, unless the child has their own.
    children: ForChildren,
}

/// What is said once for all the children of a family.
#[derive(Clone, Default)]
struct ForChildren {
    birth_place: Option<String>,
    source: Option<String>,
}

/// How a person is written: a child is named without the surname when it is that of the father.
enum Written<'a> {
    Parent,
    Child(&'a str, &'a ForChildren),
}

/// `GeneWebParser`.
struct GeneWebParser<'db> {
    db: &'db mut DbGeneric,
    trans: DbTxn,
    tr: Translate,
    /// The folder of the file, where its images may be.
    folder: String,
    lines: Vec<String>,
    /// The number of lines read, which is the number of the last one.
    pos: usize,
    outcome: GwOutcome,
    /// Something was understood.
    understood: bool,
    /// The people, by first name, surname and number.
    ikeys: IndexMap<(String, String, u32), String>,
    pkeys: IndexMap<String, String>,
    skeys: IndexMap<String, String>,
    mkeys: IndexMap<String, String>,
    current: Option<CurrentFamily>,
}

/// The dates and places of a person's line, in the order GeneWeb writes them.
#[derive(Default)]
struct Life {
    birth: Fact,
    baptism: Fact,
    death: Option<Fact>,
    death_place: Option<String>,
    death_source: Option<String>,
    burial: Option<Fact>,
    cremation: Option<Fact>,
    burial_place: Option<String>,
    burial_source: Option<String>,
}

impl<'db> GeneWebParser<'db> {
    fn new(db: &'db mut DbGeneric, data: &[u8], folder: &str, translate: Translate) -> Self {
        GeneWebParser {
            db,
            trans: DbTxn::new(&tr("GeneWeb import"), true),
            tr: translate,
            folder: folder.to_owned(),
            lines: text::lines(data),
            pos: 0,
            outcome: GwOutcome::default(),
            understood: false,
            ikeys: IndexMap::new(),
            pkeys: IndexMap::new(),
            skeys: IndexMap::new(),
            mkeys: IndexMap::new(),
            current: None,
        }
    }

    /// The next line as it is written; `None` at the end of the file.
    fn raw_line(&mut self) -> Option<String> {
        let line = self.lines.get(self.pos)?.clone();
        self.pos += 1;
        Some(line)
    }

    /// The next line that is neither empty nor a comment, stripped, in a list that ends with `end`. `None` at its end, which the file may lack.
    fn line_until(&mut self, end: &str) -> Option<String> {
        while let Some(line) = self.raw_line() {
            let line = py_strip(&line);
            if line == end {
                return None;
            }
            let first = line.split([' ', '\t']).next().unwrap_or_default();
            if RECORDS.contains(&first) && first != end {
                self.pos -= 1;
                break;
            }
            if !line.is_empty() && !line.starts_with('#') {
                return Some(line.to_owned());
            }
        }
        self.outcome.unfinished.push(end.to_owned());
        None
    }

    /// The lines up to `end`, as they are written.
    fn text_until(&mut self, end: &str) -> String {
        let mut lines: Vec<String> = Vec::new();
        loop {
            let Some(line) = self.raw_line() else {
                self.outcome.unfinished.push(end.to_owned());
                break;
            };
            if line.trim_end() == end {
                break;
            }
            if !(lines.is_empty() && line.trim().is_empty()) {
                lines.push(line.trim_end().to_owned());
            }
        }
        lines.join("\n").trim_end().to_owned()
    }

    /// Report the line just read, or what is left of it, as not understood.
    fn ignore(&mut self, text: &str) {
        // The whole line may be reported already.
        let last = self.outcome.ignored.last();
        if last.is_some_and(|(pos, said)| *pos == self.pos && said.contains(text)) {
            return;
        }
        self.outcome.ignored.push((self.pos, text.to_owned()));
    }

    /// Report the fields that are left once a line is read.
    fn ignore_from(&mut self, fields: &[String], idx: usize) {
        if let Some(rest) = fields.get(idx..).filter(|rest| !rest.is_empty()) {
            self.ignore(&rest.join(" "));
        }
    }

    /// `parse_geneweb_file`.
    fn parse_geneweb_file(&mut self) -> GwResult {
        while let Some(line) = self.raw_line() {
            let line = py_strip(&line).to_owned();
            // A line that starts with "#" is a comment.
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields = fields(&line);
            let value = fields.get(1).map(|field| decode(field));
            // The lines about a family end where something else begins.
            if RECORDS.contains(&fields[0].as_str()) {
                self.current = None;
            }
            if self.current.is_some() && ["src", "cbp", "csrc"].contains(&fields[0].as_str()) {
                self.ignore_from(&fields, 2);
            }
            match (fields[0].as_str(), value) {
                // The encoding is seen in the text itself.
                ("gwplus" | "encoding:", _) => {}
                ("fam", Some(_)) => self.read_family_line(&fields)?,
                ("rel", Some(_)) => self.read_relations(&fields)?,
                ("notes", Some(_)) => self.read_person_notes(&fields)?,
                ("pevt", Some(_)) => self.read_person_events(&fields)?,
                ("src", Some(name)) if self.current.is_some() => {
                    let citation = self.cite(&name)?;
                    self.family_mut().add_citation(citation);
                    self.commit_family();
                }
                ("wit" | "wit:", Some(_)) if self.current.is_some() => {
                    let event = self.union_event()?;
                    self.read_witness(&fields, &event)?;
                }
                ("cbp", Some(name)) => match self.current.as_mut() {
                    Some(current) => current.children.birth_place = Some(name),
                    None => self.ignore(&line),
                },
                ("csrc", Some(name)) => match self.current.as_mut() {
                    Some(current) => current.children.source = Some(name),
                    None => self.ignore(&line),
                },
                ("comm", Some(_)) if self.current.is_some() => {
                    let note = self.add_note(line["comm".len()..].trim())?;
                    self.family_mut().add_note(note);
                    self.commit_family();
                }
                ("fevt", _) if self.current.is_some() => self.read_family_events()?,
                ("beg", _) if self.current.is_some() => self.read_children()?,
                // A note on the whole tree. "notes" alone is that of the versions before 5.00.
                (tag @ ("notes" | "notes-db"), _) => {
                    let text = self.text_until(&format!("end {tag}"));
                    self.add_tree_note(&text)?;
                }
                // A page of notes, by its name.
                ("page-ext", Some(name)) => {
                    let text = self.text_until("end page-ext");
                    self.add_tree_note(&format!("{name}\n\n{text}"))?;
                }
                // What the users of a GeneWeb site write about themselves.
                ("wizard-note", _) => {
                    self.text_until("end wizard-note");
                }
                _ => self.ignore(&line),
            }
        }
        Ok(())
    }

    /// `notes-db` and `page-ext`: their lines are indented by two spaces.
    fn add_tree_note(&mut self, text: &str) -> GwResult {
        let lines = text.lines().map(|l| l.strip_prefix("  ").unwrap_or(l));
        let text = lines.collect::<Vec<_>>().join("\n");
        if !text.trim().is_empty() {
            self.add_note(&text)?;
            self.understood = true;
        }
        Ok(())
    }

    fn add_note(&mut self, text: &str) -> GwResult<String> {
        let mut note = Note::default();
        note.set(text);
        self.db.add_note(&mut note, &mut self.trans, true)?;
        Ok(note.handle.unwrap_or_default())
    }

    fn family_mut(&mut self) -> &mut Family {
        &mut self.current.as_mut().expect("current family").family
    }

    fn commit_family(&mut self) {
        if let Some(current) = self.current.as_mut() {
            self.db
                .commit_family(&mut current.family, &mut self.trans, None);
        }
    }

    /// `read_family_line`.
    fn read_family_line(&mut self, fields: &[String]) -> GwResult {
        let mut current = CurrentFamily::default();
        self.db
            .add_family(&mut current.family, &mut self.trans, true)?;
        let handle = current.family.handle.clone().unwrap_or_default();
        self.current = Some(current);
        let [father_sex, mother_sex] = sexes_of_couple(fields);
        let (idx, father) = self.parse_person(fields, 1, father_sex, Written::Parent)?;
        if let Some(mut father) = father {
            if let Some(current) = self.current.as_mut() {
                current.father_surname = father.primary_name.get_surname();
            }
            self.family_mut().set_father_handle(father.handle.clone());
            self.commit_family();
            father.add_family_handle(handle.clone());
            self.db.commit_person(&mut father, &mut self.trans, None);
        }
        let idx = self.parse_marriage(fields, idx)?;
        let (idx, mother) = self.parse_person(fields, idx, mother_sex, Written::Parent)?;
        self.ignore_from(fields, idx);
        if let Some(mut mother) = mother {
            self.family_mut().set_mother_handle(mother.handle.clone());
            self.commit_family();
            mother.add_family_handle(handle);
            self.db.commit_person(&mut mother, &mut self.trans, None);
        }
        Ok(())
    }

    /// `read_relationship_person`, `read_relation_lines`: the adoptive parents, the godparents and the others linked to a person, one or two a line.
    fn read_relations(&mut self, line: &[String]) -> GwResult {
        // Here "#h" is not the sign of someone hidden: it is the sex.
        let (line, sex) = match line.last().map(String::as_str) {
            Some("#h") => (&line[..line.len() - 1], Person::MALE),
            Some("#f") => (&line[..line.len() - 1], Person::FEMALE),
            _ => (line, Person::UNKNOWN),
        };
        let (idx, person) = self.parse_person(line, 1, sex, Written::Parent)?;
        self.ignore_from(line, idx);
        let Some(mut person) = person else {
            while self.line_until("end").is_some() {}
            return Ok(());
        };
        while let Some(line) = self.line_until("end") {
            let fields = fields(&line);
            if line == "beg" {
                continue;
            }
            let (Some("-"), Some(kind)) = (fields.first().map(String::as_str), fields.get(1))
            else {
                self.ignore(&line);
                continue;
            };
            let kind = kind.trim_end_matches(':');
            // "- adop: him + her", or "- adop fath: him", or "- adop moth: her".
            let (mut idx, mut sex) = match fields.get(2).map(String::as_str) {
                Some("fath:") => (3, Person::MALE),
                Some("moth:") => (3, Person::FEMALE),
                _ => (2, Person::MALE),
            };
            loop {
                let (next, other) = self.parse_person(&fields, idx, sex, Written::Parent)?;
                if let Some(other) = other {
                    let mut link = PersonRef::default();
                    link.set_relation(self.relation(kind, sex));
                    link.set_reference_handle(other.handle);
                    person.add_person_ref(link);
                }
                idx = next;
                if sex != Person::MALE || fields.get(idx).is_none_or(|field| field != "+") {
                    break;
                }
                idx += 1;
                sex = Person::FEMALE;
            }
            self.ignore_from(&fields, idx);
            self.db.commit_person(&mut person, &mut self.trans, None);
        }
        Ok(())
    }

    /// The words for a relation of `rel`.
    fn relation(&self, kind: &str, sex: Gender) -> String {
        let [him, her] = match kind {
            "adop" => ["Adoptive father", "Adoptive mother"],
            "reco" => ["Father by recognition", "Mother by recognition"],
            "cand" => ["Possible father", "Possible mother"],
            "godp" => ["Godfather", "Godmother"],
            "fost" => ["Foster father", "Foster mother"],
            other => return decode(other),
        };
        (self.tr)(if sex == Person::FEMALE { her } else { him })
    }

    /// `read_children_lines`.
    fn read_children(&mut self) -> GwResult {
        while let Some(line) = self.line_until("end") {
            let fields = fields(&line);
            if fields[0] != "-" || fields.len() < 2 {
                self.ignore(&line);
                continue;
            }
            let Some(current) = self.current.as_ref() else {
                break;
            };
            let surname = current.father_surname.clone();
            let children = current.children.clone();
            let family = current.family.handle.clone().unwrap_or_default();
            let (idx, sex) = match fields[1].as_str() {
                "h" => (2, Person::MALE),
                "f" => (2, Person::FEMALE),
                _ => (1, Person::UNKNOWN),
            };
            let written = Written::Child(&surname, &children);
            let (idx, child) = self.parse_person(&fields, idx, sex, written)?;
            self.ignore_from(&fields, idx);
            let Some(mut child) = child else {
                continue;
            };
            let mut childref = ChildRef::default();
            childref.set_reference_handle(child.handle.clone());
            self.family_mut().add_child_ref(childref);
            self.commit_family();
            child.add_parent_family_handle(family);
            self.db.commit_person(&mut child, &mut self.trans, None);
        }
        Ok(())
    }

    /// `read_person_notes_lines`.
    fn read_person_notes(&mut self, fields: &[String]) -> GwResult {
        let (idx, person) = self.parse_person(fields, 1, Person::UNKNOWN, Written::Parent)?;
        self.ignore_from(fields, idx);
        let text = self.text_until("end notes");
        let Some(mut person) = person else {
            return Ok(());
        };
        let text = text.strip_prefix("beg").map_or(text.as_str(), |rest| {
            if rest.is_empty() || rest.starts_with('\n') {
                rest.trim_start_matches('\n')
            } else {
                &text
            }
        });
        if !text.is_empty() {
            let note = self.add_note(text)?;
            person.add_note(note);
            self.db.commit_person(&mut person, &mut self.trans, None);
        }
        Ok(())
    }

    /// `parse_marriage`: `+date`, what the couple is, `#mp place`, `#ms source`, then `-date` when they divorced or `#sep`.
    fn parse_marriage(&mut self, fields: &[String], mut idx: usize) -> GwResult<usize> {
        let start = idx;
        while fields.get(idx).is_some_and(|f| !f.starts_with('+')) {
            idx += 1;
        }
        self.ignore_from(&fields[..idx], start);
        let mut fact = Fact::default();
        let mut union = Union::Married;
        let mut divorce = None;
        let mut separation = None;
        while let Some(field) = fields.get(idx) {
            let next = fields.get(idx + 1);
            let date = next.filter(|next| is_date(next));
            let mut value = || {
                idx += usize::from(next.is_some());
                next.map(|next| decode(next))
                    .filter(|text| !text.is_empty())
            };
            if let Some(rest) = field.strip_prefix('+') {
                if !rest.is_empty() {
                    fact.date = parse_date(rest);
                }
            } else if let Some(rest) = field.strip_prefix('-') {
                let date = if rest.is_empty() {
                    None
                } else {
                    parse_date(rest)
                };
                divorce = Some(date);
            } else {
                match field.as_str() {
                    "#mp" => fact.place = value(),
                    "#ms" => fact.source = value(),
                    "#sep" => {
                        separation = Some(date.and_then(|date| parse_date(date)));
                        idx += usize::from(date.is_some());
                    }
                    "#nm" => union = Union::NotMarried,
                    "#eng" => union = Union::Engaged,
                    "#noment" => union = Union::NoMention,
                    // Then the sexes of the couple.
                    "#nsck" | "#nsckm" => {
                        if field == "#nsck" {
                            union = Union::NotMarried;
                        }
                        if next.is_some_and(|next| are_sexes(field, next)) {
                            value();
                        }
                    }
                    kind if told_union(kind).is_some() => {
                        union = told_union(kind).map_or(union, Union::Told);
                        if next.is_some_and(|next| are_sexes(field, next)) {
                            value();
                        }
                    }
                    // Never the name of the mother.
                    unknown if unknown.starts_with('#') => self.ignore(unknown),
                    _ => break,
                }
            }
            idx += 1;
        }
        if let Some(current) = self.current.as_mut() {
            current.union = union;
        }
        self.say_union();
        if matches!(union, Union::Engaged | Union::Told(_)) || !fact.is_empty() {
            let event = self.write_family_event(union_type(union, self.tr), fact)?;
            if let Some(current) = self.current.as_mut() {
                current.union_event = Some(event);
            }
            if union == Union::Married {
                self.family_mut().r#type = FamilyRelType::from_value(FamilyRelType::MARRIED);
            }
        }
        let ends = [
            (divorce, EventType::from_value(EventType::DIVORCE)),
            (separation, events::custom((self.tr)("Separation"))),
        ];
        for (end, kind) in ends {
            if let Some(date) = end {
                let fact = Fact {
                    date,
                    ..Fact::default()
                };
                self.write_family_event(kind, fact)?;
            }
        }
        self.commit_family();
        Ok(idx)
    }

    /// Write what the couple is, when they are not married.
    fn say_union(&mut self) {
        let relation = match self.current.as_ref().map(|c| c.union) {
            Some(Union::NotMarried) => FamilyRelType::UNMARRIED,
            Some(Union::Told("#pacs")) => FamilyRelType::CIVIL_UNION,
            _ => return,
        };
        self.family_mut().r#type = FamilyRelType::from_value(relation);
    }

    /// The event that the witnesses of the couple saw, written now if the file gives nothing else of it.
    fn union_event(&mut self) -> GwResult<String> {
        let current = self.current.as_ref().expect("current family");
        if let Some(event) = &current.union_event {
            return Ok(event.clone());
        }
        let kind = union_type(current.union, self.tr);
        let event = self.write_family_event(kind, Fact::default())?;
        if let Some(current) = self.current.as_mut() {
            current.union_event = Some(event.clone());
        }
        self.commit_family();
        Ok(event)
    }

    /// A name of the given type, first name and surname.
    fn make_name(kind: i32, first: &str, surname: &str) -> Name {
        let mut name = Name {
            r#type: NameType::from_value(kind),
            first_name: first.to_owned(),
            ..Name::default()
        };
        name.get_primary_surname().set_surname(surname);
        name
    }

    /// The names of a person, which find them if the file has named them before; nobody when the names are missing.
    fn parse_name(
        &mut self,
        fields: &[String],
        mut idx: usize,
        written: &Written,
    ) -> GwResult<(usize, Option<Person>, String, String)> {
        let next = |idx: &mut usize| {
            let field = fields.get(*idx).filter(|field| !field.starts_with('+'));
            let text = field.map(|field| decode(field));
            *idx += usize::from(text.is_some());
            text.unwrap_or_default()
        };
        let (first, surname) = match written {
            Written::Parent => {
                let surname = next(&mut idx);
                (next(&mut idx), surname)
            }
            Written::Child(surname, _) => {
                let first = next(&mut idx);
                let named = fields.get(idx).is_some_and(|field| {
                    field == "?" || !field.starts_with(|c: char| "({[~?<>!#-0123456789".contains(c))
                });
                let surname = if named {
                    next(&mut idx)
                } else {
                    (*surname).to_owned()
                };
                (first, surname)
            }
        };
        // "Jean.1" is another Jean, not another first name.
        let (first, number) = match first.rsplit_once('.') {
            Some((name, digits)) if digits.bytes().all(|b| b.is_ascii_digit()) => {
                match digits.parse() {
                    Ok(number) => (name.to_owned(), number),
                    Err(_) => (first, 0),
                }
            }
            _ => (first, 0),
        };
        let named = !first.is_empty() || matches!(written, Written::Parent) && !surname.is_empty();
        let person = match named {
            true => Some(self.get_or_create_person(&first, &surname, number)?),
            false => None,
        };
        Ok((idx, person, first, surname))
    }

    /// `parse_person`: the person from the field `idx` on, and the field after.
    fn parse_person(
        &mut self,
        fields: &[String],
        idx: usize,
        sex: Gender,
        written: Written,
    ) -> GwResult<(usize, Option<Person>)> {
        let (mut idx, person, firstname, surname) = self.parse_name(fields, idx, &written)?;
        let Some(mut person) = person else {
            self.ignore(&fields.join(" "));
            return Ok((idx, None));
        };
        if person.gender == Person::UNKNOWN {
            person.set_gender(sex);
        }
        let mut life = Life::default();
        let mut source = None;
        let mut public_name: Option<String> = None;
        let mut firstname_aliases = Vec::new();
        let mut nick_names = Vec::new();
        let mut name_aliases = Vec::new();
        let mut surname_aliases = Vec::new();
        // The first date is that of the birth, unless something that comes after it is already read.
        let mut birth_read = false;
        while let Some(field) = fields.get(idx) {
            let next = fields.get(idx + 1);
            let date = next.filter(|next| is_date(next));
            let mut value = || {
                idx += usize::from(next.is_some());
                next.map(|next| decode(next))
                    .filter(|text| !text.is_empty())
            };
            let inner = |close: char| field[1..].strip_suffix(close).unwrap_or(&field[1..]);
            match field.as_str() {
                "#nick" => nick_names.extend(value()),
                "#alias" => name_aliases.extend(value()),
                "#salias" => surname_aliases.extend(value()),
                "#src" => source = value(),
                "#occu" => {
                    if let Some(description) = value() {
                        let fact = Fact {
                            description,
                            ..Fact::default()
                        };
                        let kind = EventType::from_value(EventType::OCCUPATION);
                        // The file may have told it before this line, in `pevt`.
                        match self.same_event(&events::own_events(&person), &[], &kind, &fact)? {
                            Some(event) => self.complete_event(event, fact)?,
                            None => self.write_person_event(&mut person, kind, fact)?,
                        };
                    }
                }
                "#image" | "#photo" => {
                    if let Some(path) = value() {
                        self.add_image(&mut person, &path)?;
                    }
                }
                "#bp" | "#bs" => {
                    birth_read = true;
                    let value = value();
                    if field == "#bp" {
                        life.birth.place = value;
                    } else {
                        life.birth.source = value;
                    }
                }
                "#pp" => {
                    birth_read = true;
                    life.baptism.place = value();
                }
                "#ps" => {
                    birth_read = true;
                    life.baptism.source = value();
                }
                "#dp" => life.death_place = value(),
                "#ds" => life.death_source = value(),
                "#rp" => life.burial_place = value(),
                "#rs" => life.burial_source = value(),
                "#buri" | "#crem" => {
                    let fact = Fact {
                        date: date.and_then(|date| parse_date(date)),
                        ..Fact::default()
                    };
                    idx += usize::from(date.is_some());
                    let known = match field.as_str() {
                        "#buri" => &mut life.burial,
                        _ => &mut life.cremation,
                    };
                    if known.is_some() {
                        let again = date.map(|date| format!("{field} {date}"));
                        self.ignore(again.as_ref().unwrap_or(field));
                    } else {
                        *known = Some(fact);
                    }
                }
                "#apubl" => {}
                "#apriv" | "#h" => person.set_privacy(true),
                // Nobody knows whether they died.
                "?" => birth_read = true,
                _ => match field.chars().next() {
                    Some('(') => {
                        public_name = Some(decode(inner(')'))).filter(|name| !name.is_empty());
                    }
                    Some('{') => firstname_aliases.push(decode(inner('}'))),
                    Some('[') => self.add_title(&mut person, inner(']'))?,
                    Some('!') => {
                        birth_read = true;
                        life.baptism.date = parse_date(&field[1..]);
                    }
                    _ if !birth_read && is_date(field) => {
                        birth_read = true;
                        life.birth.date = parse_date(field);
                    }
                    _ => match events::death(field, self.tr) {
                        Some(_) if life.death.is_some() => self.ignore(field),
                        Some(death) => life.death = Some(death),
                        None => break,
                    },
                },
            }
            idx += 1;
        }
        if let Written::Child(_, all) = written {
            if life.birth.place.is_none() {
                life.birth.place.clone_from(&all.birth_place);
            }
            if source.is_none() {
                source.clone_from(&all.source);
            }
        }
        if let Some(public) = &public_name {
            let mut name = person.primary_name.clone();
            name.r#type = NameType::from_value(NameType::BIRTH);
            person.add_alternate_name(name);
            person.set_primary_name(Self::make_name(NameType::AKA, public, &surname));
        }
        for aka in nick_names {
            person.attribute_list.push(Attribute {
                r#type: AttributeType::from_value(AttributeType::NICKNAME),
                value: aka,
                ..Attribute::default()
            });
        }
        for aka in firstname_aliases.iter().chain(&name_aliases) {
            person.add_alternate_name(Self::make_name(NameType::AKA, aka, &surname));
        }
        for aka in surname_aliases {
            let first = public_name.as_ref().unwrap_or(&firstname);
            person.add_alternate_name(Self::make_name(NameType::AKA, first, &aka));
        }
        if let Some(source) = source {
            let citation = self.cite(&source)?;
            person.add_citation(citation);
        }
        self.write_life(&mut person, life)?;
        self.db.commit_person(&mut person, &mut self.trans, None);
        Ok((idx, Some(person)))
    }

    /// Write the birth, the baptism, the death, the burial and the cremation of a person's line.
    fn write_life(&mut self, person: &mut Person, life: Life) -> GwResult {
        let place_and_source =
            |fact: Option<Fact>, place: &Option<String>, source: &Option<String>| {
                let known = place.is_some() || source.is_some();
                fact.or(known.then(Fact::default)).map(|fact| Fact {
                    place: place.clone(),
                    source: source.clone(),
                    ..fact
                })
            };
        let known = |fact: Fact| Some(fact).filter(|fact| !fact.is_empty());
        let death = place_and_source(life.death, &life.death_place, &life.death_source);
        let (place, source) = (&life.burial_place, &life.burial_source);
        // Where someone rests, when the file does not say whether they were buried or cremated, is written as a burial.
        let (burial, cremation) = match life.cremation {
            None => (place_and_source(life.burial, place, source), None),
            cremation => (
                life.burial
                    .and_then(|fact| place_and_source(Some(fact), place, source)),
                place_and_source(cremation, place, source),
            ),
        };
        let facts = [
            (known(life.birth), EventType::BIRTH),
            (known(life.baptism), EventType::BAPTISM),
            (death, EventType::DEATH),
            (burial, EventType::BURIAL),
            (cremation, EventType::CREMATION),
        ];
        for (fact, kind) in facts {
            let Some(mut fact) = fact else {
                continue;
            };
            let kind = EventType::from_value(kind);
            // The file may have told it before this line, in `pevt`.
            match self.same_event(&events::own_events(person), &[], &kind, &fact)? {
                Some(mut event) => {
                    // The place of this line comes first, and the other becomes the note.
                    let mut places = self.pkeys.iter();
                    let told = places.find(|(_, handle)| **handle == event.place);
                    let told = told.map(|(place, _)| place.clone());
                    if let (Some(place), Some(told)) = (&fact.place, told) {
                        let place = self.get_or_create_place(place)?;
                        event.place = place.handle.unwrap_or_default();
                        fact.place = Some(told);
                    }
                    self.complete_event(event, fact)?
                }
                None => self.write_person_event(person, kind, fact)?,
            };
        }
        Ok(())
    }

    /// `[name:title:place:start:end:number]`: a title held by a person. The parts at the end may be missing, and `\\:` is a colon.
    fn add_title(&mut self, person: &mut Person, field: &str) -> GwResult {
        let parts = events::title_parts(&decode(field));
        let part = |i: usize| parts.get(i).map(String::as_str).filter(|p| !p.is_empty());
        let mut description = part(1).unwrap_or_default().to_owned();
        if let Some(number) = part(5) {
            description = format!("{description}, {number}");
        }
        let fact = Fact {
            date: period(part(3).and_then(parse_date), part(4).and_then(parse_date)),
            place: part(2).map(str::to_owned),
            note: part(0).filter(|name| *name != "*").map(str::to_owned),
            description,
            ..Fact::default()
        };
        let kind = EventType::from_value(EventType::NOB_TITLE);
        self.write_person_event(person, kind, fact)?;
        Ok(())
    }

    /// The image of a person: a file beside the GeneWeb file or among those of the tree, or an address. One that is not there keeps its place, and is reported.
    fn add_image(&mut self, person: &mut Person, path: &str) -> GwResult {
        let mut path = path.to_owned();
        if !path.contains("://") {
            let (found, file) = find_file(self.db, &path, &self.folder);
            if !found {
                self.outcome.missing_images.push(path);
            }
            path = file;
        }
        let handle = match self.mkeys.get(&path) {
            Some(handle) => handle.clone(),
            None => {
                let mime = crate::mimetypes::guess_type(&path);
                let mut media = Media::default();
                media.set_path(&path);
                media.set_description(path.rsplit('/').next().unwrap_or(&path).to_owned());
                media.set_mime_type(mime.map_or_else(|| tr("unknown"), str::to_owned));
                self.db.add_media(&mut media, &mut self.trans, true)?;
                let handle = media.handle.unwrap_or_default();
                self.mkeys.insert(path, handle.clone());
                handle
            }
        };
        let mut link = MediaRef::default();
        link.set_reference_handle(Some(handle));
        person.add_media_reference(link);
        Ok(())
    }

    /// `get_or_create_person`: "?" is nobody known, so never the same person twice.
    fn get_or_create_person(
        &mut self,
        first: &str,
        surname: &str,
        number: u32,
    ) -> GwResult<Person> {
        let key = (first.to_owned(), surname.to_owned(), number);
        if let Some(handle) = self.ikeys.get(&key)
            && first != "?"
            && surname != "?"
        {
            return self.db.get_from_handle(handle);
        }
        self.understood = true;
        let mut person = Person::default();
        person.set_primary_name(Self::make_name(NameType::BIRTH, first, surname));
        self.db.add_person(&mut person, &mut self.trans, true)?;
        self.ikeys
            .insert(key, person.handle.clone().unwrap_or_default());
        Ok(person)
    }

    /// [`Self::get_or_create_source`], the handle of the citation.
    fn cite(&mut self, source: &str) -> GwResult<String> {
        let citation = self.get_or_create_source(source)?;
        Ok(citation.handle.unwrap_or_default())
    }

    /// `get_or_create_place`.
    fn get_or_create_place(&mut self, place_name: &str) -> GwResult<Place> {
        if let Some(handle) = self.pkeys.get(place_name) {
            return self.db.get_from_handle(handle);
        }
        let mut place = Place::default();
        let mut name = PlaceName::default();
        name.set_value(place_name.to_owned());
        place.name = name;
        place.title = place_name.to_owned();
        self.db.add_place(&mut place, &mut self.trans, true)?;
        self.db.commit_place(&mut place, &mut self.trans, None);
        self.pkeys.insert(
            place_name.to_owned(),
            place.handle.clone().unwrap_or_default(),
        );
        Ok(place)
    }

    /// `get_or_create_source`: a new citation of the source of that name.
    fn get_or_create_source(&mut self, source_name: &str) -> GwResult<Citation> {
        let source_handle = match self.skeys.get(source_name) {
            Some(handle) => {
                let source: Source = self.db.get_from_handle(handle)?;
                source.handle.unwrap_or_default()
            }
            None => {
                let mut source = Source {
                    title: source_name.to_owned(),
                    ..Source::default()
                };
                self.db.add_source(&mut source, &mut self.trans, true)?;
                self.db.commit_source(&mut source, &mut self.trans, None);
                let handle = source.handle.clone().unwrap_or_default();
                self.skeys.insert(source_name.to_owned(), handle.clone());
                handle
            }
        };
        let mut citation = Citation::default();
        citation.set_reference_handle(Some(source_handle));
        self.db.add_citation(&mut citation, &mut self.trans, true)?;
        self.db
            .commit_citation(&mut citation, &mut self.trans, None);
        Ok(citation)
    }
}

/// The union that the recent versions say with the two letters of the sexes after it.
fn told_union(field: &str) -> Option<&'static str> {
    match field {
        "#pacs" => Some("#pacs"),
        "#banns" => Some("#marb"),
        "#contract" => Some("#marc"),
        "#license" => Some("#marl"),
        "#residence" => Some("#resi"),
        _ => None,
    }
}

/// The kind of event that begins a union.
fn union_type(union: Union, translate: Translate) -> EventType {
    match union {
        Union::Married => EventType::from_value(EventType::MARRIAGE),
        Union::Engaged => EventType::from_value(EventType::ENGAGEMENT),
        Union::Told(tag) => events::family_event(tag, translate),
        Union::NotMarried | Union::NoMention => events::custom(translate("Union")),
    }
}

/// Whether the field after the kind of a union says the sexes of the couple. They always follow `#nsck` and `#nsckm`; after another kind, two letters may be the name of the wife.
fn are_sexes(kind: &str, next: &str) -> bool {
    let always = kind.starts_with("#nsck");
    next.len() == 2 && (always || next.chars().all(|c| "mfn?".contains(c)))
}

/// The sexes of a couple: a man and a woman, unless `#nsck` or `#nsckm` says otherwise, by "m", "f" or another letter.
fn sexes_of_couple(fields: &[String]) -> [Gender; 2] {
    let says = |f: &String| f == "#nsck" || f == "#nsckm" || told_union(f).is_some();
    let at = fields.iter().position(says);
    let letters = at.and_then(|at| {
        let next = fields.get(at + 1)?;
        are_sexes(&fields[at], next).then_some(next)
    });
    let mut letters = letters.map_or("mf", String::as_str).chars();
    [(); 2].map(|()| match letters.next() {
        Some('m') => Person::MALE,
        Some('f') => Person::FEMALE,
        _ => Person::UNKNOWN,
    })
}

/// What `importData` returns and what it has to tell the user.
#[derive(Debug, Default)]
pub struct GwOutcome {
    /// The import is done.
    pub info: Option<ImportInfo>,
    pub notify_error: Vec<(String, String)>,
    /// The error of the tree that stopped the import.
    pub exception: Option<String>,
    /// Nothing in the file is GeneWeb: it is empty, or another kind of file. The tree is as it was.
    pub not_geneweb: bool,
    /// What was not understood, with the number of its line.
    pub ignored: Vec<(usize, String)>,
    /// The lines that should end a part of the file and are not there: it was probably cut.
    pub unfinished: Vec<String>,
    /// The images that are not where the file says.
    pub missing_images: Vec<String>,
}

/// `importData(database, filename, user)`.
pub fn import_data(database: &mut DbGeneric, filename: &str) -> GwOutcome {
    import_data_with(database, filename, tr)
}

/// [`import_data`], with the words written in the tree translated by `translate`.
pub fn import_data_with(
    database: &mut DbGeneric,
    filename: &str,
    translate: Translate,
) -> GwOutcome {
    let mut outcome = GwOutcome::default();
    let data = match std::fs::read(filename) {
        Ok(data) => data,
        Err(err) => {
            outcome.notify_error.push((
                tr("%s could not be opened\n").replacen("%s", filename, 1),
                err.to_string(),
            ));
            return outcome;
        }
    };
    let folder = saga_model::path::dirname(filename);
    let mut txn = database.transaction_begin(&tr("GeneWeb import"), true);
    let mut parser = GeneWebParser::new(database, &data, folder, translate);
    let result = parser.parse_geneweb_file();
    let understood = parser.understood;
    let mut outcome = std::mem::take(&mut parser.outcome);
    drop(parser);
    if result.is_ok() && !understood {
        database.transaction_abort(&mut txn);
        outcome.not_geneweb = true;
        return outcome;
    }
    let result = match result {
        Ok(()) => database.transaction_commit(&mut txn),
        Err(err) => {
            // The batch transaction is rolled back.
            database.transaction_abort(&mut txn);
            Err(err)
        }
    };
    match result {
        Ok(()) => {
            let mut info = IndexMap::new();
            info.insert(tr("Results"), tr("done"));
            outcome.info = Some(ImportInfo::new(Some(info)));
        }
        Err(err) => outcome.exception = Some(err.to_string()),
    }
    outcome
}
