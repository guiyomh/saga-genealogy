//! The events of a GeneWeb file: those of a person's line, and those that the recent versions (`gwplus`) write apart, `pevt` for a person and `fevt` for a family.
//!
//! A file of a recent version says a birth, a baptism, a death, a burial or a wedding twice: on the line of the person or of the couple, and again among the events, with its witnesses and its notes. It is one event for Saga.

use saga_date::date::Date;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::citationbase::CitationBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::familyreltype::FamilyRelType;
use saga_model::notebase::NoteBase;
use saga_model::person::Person;
use saga_model::refbase::RefBase;
use saga_model::sagatype::SagaType;

use super::text::{decode, fields, is_date, parse_date};
use super::{GeneWebParser, GwResult, RECORDS, Translate, Written};

/// What the file says of an event.
#[derive(Default)]
pub(super) struct Fact {
    pub(super) date: Option<Date>,
    pub(super) place: Option<String>,
    pub(super) source: Option<String>,
    pub(super) cause: Option<String>,
    pub(super) note: Option<String>,
    pub(super) description: String,
}

impl Fact {
    pub(super) fn is_empty(&self) -> bool {
        self.date.is_none()
            && self.place.is_none()
            && self.source.is_none()
            && self.cause.is_none()
            && self.note.is_none()
            && self.description.is_empty()
    }
}

/// An event of `pevt` or `fevt`, with the lines of its witnesses and their numbers.
struct Told {
    tag: String,
    fact: Fact,
    witnesses: Vec<(usize, Vec<String>)>,
}

pub(super) fn custom(name: String) -> EventType {
    EventType::from_tuple(Some((EventType::CUSTOM, Some(name.as_str()))))
}

/// How a person's line says a death: a date, `0` when it is not known, with a letter before for the way they died, `mj` for someone who died young, or `od` for someone who must be dead.
pub(super) fn death(field: &str, translate: Translate) -> Option<Fact> {
    let (how, date) = match field {
        "mj" => ("Died young", ""),
        "od" => ("", ""),
        _ => match field.chars().next()? {
            'k' => ("Killed", &field[1..]),
            'm' => ("Murdered", &field[1..]),
            'e' => ("Executed", &field[1..]),
            's' => ("Disappeared", &field[1..]),
            _ => ("", field),
        },
    };
    if !(date.is_empty() && field.len() == 2 || is_date(date)) {
        return None;
    }
    Some(Fact {
        date: Some(date).filter(|d| !d.is_empty()).and_then(parse_date),
        description: if how.is_empty() {
            String::new()
        } else {
            translate(how)
        },
        ..Fact::default()
    })
}

/// The parts of a title, already decoded.
pub(super) fn title_parts(title: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut chars = title.chars();
    while let Some(c) = chars.next() {
        let part = parts.last_mut().expect("one part at least");
        match c {
            ':' => parts.push(String::new()),
            '\\' => part.push(chars.next().unwrap_or('\\')),
            c => part.push(c),
        }
    }
    parts
}

/// The event of a person that a tag of `pevt` names.
fn person_event(tag: &str, translate: Translate) -> EventType {
    let standard = match tag {
        "#birt" => EventType::BIRTH,
        "#bapt" => EventType::BAPTISM,
        "#deat" => EventType::DEATH,
        "#buri" => EventType::BURIAL,
        "#crem" => EventType::CREMATION,
        "#barm" => EventType::BAR_MITZVAH,
        "#basm" => EventType::BAS_MITZVAH,
        "#bles" => EventType::BLESS,
        "#cens" | "#reci" => EventType::CENSUS,
        "#conf" => EventType::CONFIRMATION,
        "#degr" => EventType::DEGREE,
        "#educ" => EventType::EDUCATION,
        "#elec" => EventType::ELECTED,
        "#emig" => EventType::EMIGRATION,
        "#fcom" => EventType::FIRST_COMMUN,
        "#grad" => EventType::GRADUATION,
        "#immi" => EventType::IMMIGRATION,
        "#mser" => EventType::MILITARY_SERV,
        "#natu" => EventType::NATURALIZATION,
        "#occu" => EventType::OCCUPATION,
        "#ordn" => EventType::ORDINATION,
        "#prop" => EventType::PROPERTY,
        "#resi" => EventType::RESIDENCE,
        "#reti" => EventType::RETIREMENT,
        "#will" => EventType::WILL,
        _ => {
            let name = match tag {
                "#acco" => "Accomplishment",
                "#acqu" => "Acquisition",
                "#adhe" => "Adhesion",
                "#awar" => "Decoration",
                "#bapl" => "Baptism (LDS)",
                "#chgn" => "Change Name",
                "#circ" => "Circumcision",
                "#conl" => "Confirmation (LDS)",
                "#demm" => "Military Demobilisation",
                "#dist" => "Distinction",
                "#dotl" | "#endl" => "Endowment (LDS)",
                "#exco" => "Excommunication",
                "#flkl" => "Family link (LDS)",
                "#fune" => "Funeral",
                "#hosp" => "Hospitalisation",
                "#illn" => "Illness",
                "#lpas" => "Passenger list",
                "#mdis" => "Military Distinction",
                "#mobm" => "Military mobilisation",
                "#mpro" => "Military Promotion",
                "#slgc" => "Sealing to a child (LDS)",
                "#slgp" => "Sealing to the parents (LDS)",
                "#slgs" => "Sealing to the spouse (LDS)",
                "#vteb" => "Sold property",
                own => return custom(decode(&own[1..])),
            };
            return custom(translate(name));
        }
    };
    EventType::from_value(standard)
}

/// The event of a family that a tag of `fevt` names.
pub(super) fn family_event(tag: &str, translate: Translate) -> EventType {
    let standard = match tag {
        "#marr" => EventType::MARRIAGE,
        "#enga" => EventType::ENGAGEMENT,
        "#div" => EventType::DIVORCE,
        "#anul" => EventType::ANNULMENT,
        "#marb" => EventType::MARR_BANNS,
        "#marc" => EventType::MARR_CONTR,
        "#marl" => EventType::MARR_LIC,
        "#resi" => EventType::RESIDENCE,
        "#nmar" | "#nmen" => return custom(translate("Union")),
        "#sep" => return custom(translate("Separation")),
        "#pacs" => return custom("PACS".to_owned()),
        own => return custom(decode(&own[1..])),
    };
    EventType::from_value(standard)
}

impl GeneWebParser<'_> {
    /// The events of a block that ends with `end`.
    fn told_until(&mut self, end: &str) -> Vec<Told> {
        let mut told: Vec<Told> = Vec::new();
        loop {
            let Some(raw) = self.raw_line() else {
                self.outcome.unfinished.push(end.to_owned());
                break;
            };
            let line = raw.trim();
            if line == end || line == end.replace(' ', "_") {
                break;
            }
            let fields = fields(line);
            let Some(first) = fields.first() else {
                continue;
            };
            if first == "#" {
                continue;
            }
            if first.starts_with('#') {
                let (fact, idx) = fact(&fields, self.tr);
                self.ignore_from(&fields, idx);
                told.push(Told {
                    tag: first.clone(),
                    fact,
                    witnesses: Vec::new(),
                });
                continue;
            }
            if RECORDS.contains(&first.as_str()) && fields.len() > 1 && first != "notes" {
                self.pos -= 1;
                self.outcome.unfinished.push(end.to_owned());
                break;
            }
            let number = self.pos;
            let Some(event) = told.last_mut() else {
                self.ignore(line);
                continue;
            };
            if first == "wit" || first == "wit:" {
                event.witnesses.push((number, fields));
                continue;
            }
            // A note, each of its lines after "note".
            let text = match line.strip_prefix("note") {
                Some(rest) if rest.is_empty() || rest.starts_with(' ') => rest.trim(),
                _ => line,
            };
            match &mut event.fact.note {
                Some(note) => {
                    note.push('\n');
                    note.push_str(text);
                }
                None => event.fact.note = Some(text.to_owned()).filter(|text| !text.is_empty()),
            }
        }
        told
    }

    /// `pevt surname first name`, then the events of this person.
    pub(super) fn read_person_events(&mut self, line: &[String]) -> GwResult {
        let (idx, person) = self.parse_person(line, 1, Person::UNKNOWN, Written::Parent)?;
        self.ignore_from(line, idx);
        let Some(mut person) = person else {
            self.told_until("end pevt");
            return Ok(());
        };
        let handle = person.handle.clone().unwrap_or_default();
        let mut taken = Vec::new();
        for told in self.told_until("end pevt") {
            let kind = person_event(&told.tag, self.tr);
            let known = own_events(&person);
            let event = match self.same_event(&known, &taken, &kind, &told.fact)? {
                Some(event) => self.complete_event(event, told.fact)?,
                None => self.write_person_event(&mut person, kind, told.fact)?,
            };
            self.db.commit_person(&mut person, &mut self.trans, None);
            self.read_witnesses(told.witnesses, &event)?;
            // One of the witnesses may be the person.
            person = self.db.get_from_handle(&handle)?;
            taken.push(event);
        }
        Ok(())
    }

    /// `fevt`, then the events of the family.
    pub(super) fn read_family_events(&mut self) -> GwResult {
        let mut taken = Vec::new();
        for told in self.told_until("end fevt") {
            let relation = match told.tag.as_str() {
                "#marr" => Some(FamilyRelType::MARRIED),
                "#nmar" => Some(FamilyRelType::UNMARRIED),
                "#pacs" => Some(FamilyRelType::CIVIL_UNION),
                _ => None,
            };
            if let Some(relation) = relation {
                self.family_mut().r#type = FamilyRelType::from_value(relation);
                self.commit_family();
            }
            // Not an event by itself: it says only what the couple is.
            let says_only = ["#nmar", "#nmen"].contains(&told.tag.as_str());
            if says_only && told.fact.is_empty() && told.witnesses.is_empty() {
                continue;
            }
            let kind = family_event(&told.tag, self.tr);
            let refs = &self.family_mut().event_ref_list;
            let known: Vec<String> = refs.iter().filter_map(|r| r.r#ref.clone()).collect();
            let event = match self.same_event(&known, &taken, &kind, &told.fact)? {
                Some(event) => self.complete_event(event, told.fact)?,
                None => self.write_family_event(kind, told.fact)?,
            };
            self.commit_family();
            self.read_witnesses(told.witnesses, &event)?;
            taken.push(event);
        }
        Ok(())
    }

    /// The event already written that this one tells again: the same kind, and no other date nor description.
    pub(super) fn same_event(
        &self,
        known: &[String],
        taken: &[String],
        kind: &EventType,
        fact: &Fact,
    ) -> GwResult<Option<Event>> {
        for handle in known.iter().filter(|handle| !taken.contains(handle)) {
            let event: Event = self.db.get_from_handle(handle)?;
            let same_date = match &fact.date {
                Some(date) => event.date.is_empty() || event.date.is_equal(date),
                None => true,
            };
            let same_description = event.description.is_empty()
                || fact.description.is_empty()
                || event.description == fact.description;
            if event.r#type == *kind && same_date && same_description {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    /// Add to an event what it lacks.
    pub(super) fn complete_event(&mut self, mut event: Event, fact: Fact) -> GwResult<String> {
        if event.description.is_empty() {
            event.description = fact.description;
        }
        if let Some(date) = fact.date
            && event.date.is_empty()
        {
            event.date = date;
        }
        if let Some(place) = fact.place {
            if event.place.is_empty() {
                event.place = self.get_or_create_place(&place)?.handle.unwrap_or_default();
            } else if self.pkeys.get(&place) != Some(&event.place) {
                // The line of the person and the event disagree: both are kept.
                let note = self.add_note(&place)?;
                event.add_note(note);
            }
        }
        if let Some(source) = fact.source {
            let mut cited = false;
            for citation in &event.citation_list {
                let citation: saga_model::citation::Citation = self.db.get_from_handle(citation)?;
                cited |= citation.source_handle.as_deref()
                    == self.skeys.get(&source).map(String::as_str);
            }
            if !cited {
                let citation = self.cite(&source)?;
                event.add_citation(citation);
            }
        }
        if let Some(cause) = fact.cause {
            event.attribute_list.push(cause_attribute(cause));
        }
        if let Some(note) = fact.note {
            let note = self.add_note(&note)?;
            event.add_note(note);
        }
        self.db.commit_event(&mut event, &mut self.trans, None);
        Ok(event.handle.unwrap_or_default())
    }

    /// `create_event`: a new event, and its handle.
    fn write_event(&mut self, kind: EventType, fact: Fact) -> GwResult<String> {
        let mut event = Event {
            r#type: kind,
            ..Event::default()
        };
        self.db.add_event(&mut event, &mut self.trans, true)?;
        self.complete_event(event, fact)
    }

    /// A new event of a person, which the caller commits.
    pub(super) fn write_person_event(
        &mut self,
        person: &mut Person,
        kind: EventType,
        fact: Fact,
    ) -> GwResult<String> {
        let number = kind.value();
        let handle = self.write_event(kind, fact)?;
        let mut link = EventRef::default();
        link.set_reference_handle(Some(handle.clone()));
        match number {
            EventType::BIRTH if person.get_birth_ref().is_none() => {
                person.set_birth_ref(Some(link));
            }
            EventType::DEATH if person.get_death_ref().is_none() => {
                person.set_death_ref(Some(link));
            }
            _ => person.add_event_ref(link),
        }
        Ok(handle)
    }

    /// A new event of the current family, which the caller commits.
    pub(super) fn write_family_event(&mut self, kind: EventType, fact: Fact) -> GwResult<String> {
        let handle = self.write_event(kind, fact)?;
        let mut link = EventRef::default();
        link.set_reference_handle(Some(handle.clone()));
        link.set_role(EventRoleType::from_value(EventRoleType::FAMILY));
        self.family_mut().add_event_ref(link);
        Ok(handle)
    }

    fn read_witnesses(&mut self, lines: Vec<(usize, Vec<String>)>, event: &str) -> GwResult {
        let after = self.pos;
        for (number, fields) in lines {
            // For the report of a line not understood.
            self.pos = number;
            self.read_witness(&fields, event)?;
        }
        self.pos = after;
        Ok(())
    }

    /// `read_witness_line`: `wit m: surname first name`, `f:` for a woman, with the role before the name in the versions that have it.
    pub(super) fn read_witness(&mut self, fields: &[String], event: &str) -> GwResult {
        let mut sex = Person::UNKNOWN;
        let mut role = EventRoleType::WITNESS;
        let mut idx = 1;
        while let Some(field) = fields.get(idx) {
            match field.trim_end_matches(':') {
                "m" if field == "m:" => sex = Person::MALE,
                "f" if field == "f:" => sex = Person::FEMALE,
                "#godp" => role = EventRoleType::GODPARENT,
                "#offi" => role = EventRoleType::OFFICIATOR,
                other if other.starts_with('#') => {}
                _ => break,
            }
            idx += 1;
        }
        let (idx, witness) = self.parse_person(fields, idx, sex, Written::Parent)?;
        self.ignore_from(fields, idx);
        let Some(mut witness) = witness else {
            return Ok(());
        };
        let role = EventRoleType::from_value(role);
        // The recent versions name the witnesses of a wedding on two lines.
        let refs = &witness.event_ref_list;
        if refs
            .iter()
            .any(|r| r.r#ref.as_deref() == Some(event) && r.role == role)
        {
            return Ok(());
        }
        let mut link = EventRef::default();
        link.set_role(role);
        link.set_reference_handle(Some(event.to_owned()));
        witness.add_event_ref(link);
        self.db.commit_person(&mut witness, &mut self.trans, None);
        Ok(())
    }
}

/// The events that are those of a person, not the ones they only saw.
pub(super) fn own_events(person: &Person) -> Vec<String> {
    let refs = person.event_ref_list.iter();
    let own = refs.filter(|r| r.role.is_primary());
    own.filter_map(|r| r.r#ref.clone()).collect()
}

/// `#tag date #p place #c cause #s source`, and the field after.
fn fact(fields: &[String], translate: Translate) -> (Fact, usize) {
    let mut fact = Fact::default();
    let mut idx = 1;
    if let Some(date) = fields.get(idx) {
        // The way someone died may come before the date, as on their line.
        if let Some(death) = death(date, translate) {
            fact = death;
            idx += 1;
        }
    }
    while let (Some(tag), Some(value)) = (fields.get(idx), fields.get(idx + 1)) {
        let value = Some(decode(value)).filter(|value| !value.is_empty());
        match tag.as_str() {
            "#p" => fact.place = value,
            "#s" => fact.source = value,
            "#c" => fact.cause = value,
            _ => break,
        }
        idx += 2;
    }
    (fact, idx)
}

fn cause_attribute(cause: String) -> Attribute {
    Attribute {
        r#type: AttributeType::from_value(AttributeType::CAUSE),
        value: cause,
        ..Attribute::default()
    }
}
