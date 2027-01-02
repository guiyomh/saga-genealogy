//! What Saga writes in words of its own in a GEDCOM file, read back: the words are listed in `exportgedcom/own.rs`. In the file of another program they are met by chance only, and a line that does not say what Saga means is left to the report.
//!
//! `GedcomParser::own_tags` switches this off, to behave as Gramps (the oracle tests).

use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::familyreltype::FamilyRelType;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::sagatype::SagaType;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcattrtype::SrcAttributeType;
use saga_model::urlbase::UrlBase;
use saga_model::urltype::UrlType;

use super::dispatch::Tbl;
use super::lexer::{GedData, GedLine};
use super::parser::{GedcomParser, PResult};
use super::privacy::says_private;
use super::state::{CurrentState, Obj, shared};
use super::tables::*;

/// What the lines of a level say in Saga's words, until the handler of the level takes it.
#[derive(Debug, Clone, Default)]
pub struct Own {
    /// The attribute of the level is one of `_ATTR`, whose type is in English.
    pub is_attribute: bool,
    /// The attribute is that of the link to the event, or to the citation (`_LINK`).
    pub of_link: bool,
    /// The type of the union (`_REL`).
    pub relation: Option<FamilyRelType>,
    /// The type of the web link (`_TYPE`).
    pub url_type: Option<UrlType>,
    /// What the lines below a line without a level of its own say more of: the link to an image, a reference number, the link to the parents.
    pub details: Option<Obj>,
}

/// An attribute of a source or a citation.
fn of_source(attr: &Attribute) -> SrcAttribute {
    let mut of_source = SrcAttribute::new();
    of_source.r#type = SrcAttributeType::from_xml_str(&attr.r#type.xml_str());
    of_source.value.clone_from(&attr.value);
    of_source.private = attr.private;
    of_source
}

impl GedcomParser<'_> {
    /// Read a line that is one of Saga's words. `false` when it is not, or not where Saga writes it.
    pub(super) fn own_line(
        &mut self,
        line: &GedLine,
        last: i32,
        map: Tbl,
        state: &mut CurrentState,
    ) -> PResult<bool> {
        if !self.own_tags || !line.token_text.starts_with('_') {
            return Ok(false);
        }
        if line.token_text == "_KEPT" {
            let mut line = line.clone();
            let text = line.data.to_str();
            let (tag, value) = text.split_once(' ').unwrap_or((&text, ""));
            tag.clone_into(&mut line.token_text);
            line.data = GedData::Str(value.to_owned());
            return self.not_recognized(&mut line, state).map(|()| true);
        }
        if line.level > state.level {
            return self.own_line_of_last(line, last, map, state);
        }
        let text = line.data.to_str();
        match (line.token_text.as_str(), map) {
            ("_ATTR", _) => return self.own_attribute_line(line, map, state),
            ("_LINK", Tbl::PersonFactParseTbl) => state.own.of_link = true,
            ("_TYPE", Tbl::NoteParseTbl) => match &state.note {
                Some(note) => note.borrow_mut().set_type(NoteType::from_xml_str(&text)),
                None => return Ok(false),
            },
            ("_TYPE", Tbl::MediaParseTbl) if state.form == "url" => {
                state.own.url_type = Some(UrlType::from_xml_str(&text));
            }
            ("_REL", Tbl::FamilyFunc) => {
                state.own.relation = Some(FamilyRelType::from_xml_str(&text));
            }
            ("_DATE", Tbl::NameParseTbl) => self.name_date(&mut line.clone(), state)?,
            ("_NONE", Tbl::EventParseTbl | Tbl::AdoptParseTbl) => match &state.event {
                Some(event) => event.borrow_mut().set_description(String::new()),
                None => return Ok(false),
            },
            ("_NONE", Tbl::SubmParseTbl) => match &state.res {
                Some(owner) => owner.borrow_mut().set_name(String::new()),
                None => return Ok(false),
            },
            ("_STATUS", Tbl::LdsParseTbl) => self.lds_stat(&mut line.clone(), state)?,
            ("_NOTE" | "_SOUR", _) => {
                let details = state.attr.clone().map(Obj::Attribute);
                return match details.or_else(|| state.own.details.clone()) {
                    Some(details) => self.own_detail(line, &details, state),
                    None => Ok(false),
                };
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// A line under one that has no level of its own: an address, a number, an attribute of an event.
    fn own_line_of_last(
        &mut self,
        line: &GedLine,
        last: i32,
        map: Tbl,
        state: &mut CurrentState,
    ) -> PResult<bool> {
        let is_url = [TOKEN_PHON, TOKEN_FAX, TOKEN_EMAIL, TOKEN_WWW].contains(&last);
        if line.token_text == "_TITL" && is_url {
            let title = line.data.to_str();
            let mut is_read = false;
            if let (Tbl::IndiParseTbl, Some(person)) = (map, &state.person)
                && let Some(url) = person.borrow_mut().urls_mut().last_mut()
            {
                url.set_description(title);
                is_read = true;
            } else if let (Tbl::RepoParseTbl, Some(repo)) = (map, &state.repo)
                && let Some(url) = repo.borrow_mut().urls_mut().last_mut()
            {
                url.set_description(title);
                is_read = true;
            }
            return Ok(is_read);
        }
        let owner = match map {
            Tbl::EventParseTbl | Tbl::AdoptParseTbl if last == TOKEN_AGE => {
                state.event_ref.clone().map(Obj::EventRef)
            }
            Tbl::EventParseTbl | Tbl::AdoptParseTbl
                if is_url || [TOKEN_AGNC, TOKEN_ATTR].contains(&last) =>
            {
                state.event.clone().map(Obj::Event)
            }
            Tbl::IndiParseTbl if last == TOKEN_RFN => state.person.clone().map(Obj::Person),
            Tbl::ObjeFunc if last == TOKEN_RIN => state.media.clone().map(Obj::Media),
            _ => None,
        };
        match owner {
            Some(owner) => self.own_detail_of_last(line, &owner, state),
            None => Ok(false),
        }
    }

    /// A note or a citation of the last attribute of `owner`.
    pub(super) fn own_detail_of_last(
        &mut self,
        line: &GedLine,
        owner: &Obj,
        state: &mut CurrentState,
    ) -> PResult<bool> {
        let Some(Some(attr)) = owner.attributes(|list| list.last().cloned()) else {
            return Ok(false);
        };
        let attr = shared(attr);
        let is_read = self.own_detail(line, &Obj::Attribute(attr.clone()), state)?;
        owner.attributes(|list| {
            if let Some(last) = list.last_mut() {
                *last = attr.borrow().clone();
            }
        });
        Ok(is_read)
    }

    /// A note or a citation of an object for which the standard has no place for them; for the link to an image, its frame and its attributes too.
    pub(super) fn own_detail(
        &mut self,
        line: &GedLine,
        object: &Obj,
        state: &mut CurrentState,
    ) -> PResult<bool> {
        if !self.own_tags {
            return Ok(false);
        }
        let text = line.data.to_str();
        let is_link = text.starts_with('@');
        match (line.token_text.as_str(), object) {
            ("_NOTE", _) if is_link => {
                let mut note = line.clone();
                note.token = TOKEN_RNOTE;
                note.data = GedData::Str(text.trim_matches('@').to_owned());
                self.parse_note(&note, object, state)?;
            }
            ("_SOUR", _) if is_link => {
                let citation = self.handle_source(line, line.level, state)?;
                object.add_citation(&citation);
            }
            ("_CROP", Obj::MediaRef(link)) => {
                let sides = text.split_whitespace().map(str::parse::<i32>);
                let sides: Result<Vec<i32>, _> = sides.collect();
                let frame: Option<[i32; 4]> = sides.ok().and_then(|sides| sides.try_into().ok());
                // In percent: another program may mean something else by this word.
                let is_frame = |[left, top, right, bottom]: &[i32; 4]| {
                    (0..*right).contains(left)
                        && (0..*bottom).contains(top)
                        && *right <= 100
                        && *bottom <= 100
                };
                let Some(frame) = frame.filter(is_frame) else {
                    return Ok(false);
                };
                link.borrow_mut().set_rectangle(Some(frame));
            }
            ("_ATTR", Obj::MediaRef(_)) => {
                let (attr, _) = self.own_attribute(line, state)?;
                object.push_attribute(attr);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// `_ATTR` with the lines below it: the attribute, and whether it is that of the link to the event.
    pub(super) fn own_attribute(
        &mut self,
        line: &GedLine,
        state: &mut CurrentState,
    ) -> PResult<(Attribute, bool)> {
        let mut attr = Attribute::new();
        // Without a `TYPE`, its type is not known.
        attr.r#type = AttributeType::from_xml_str("");
        attr.value = line.data.to_str();
        let attr = shared(attr);
        let mut sub_state = CurrentState::new(line.level + 1);
        sub_state.attr = Some(attr.clone());
        sub_state.own.is_attribute = true;
        self.parse_level(&mut sub_state, Tbl::PersonFactParseTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        let attr = attr.borrow().clone();
        Ok((attr, sub_state.own.of_link))
    }

    fn own_attribute_line(
        &mut self,
        line: &GedLine,
        map: Tbl,
        state: &mut CurrentState,
    ) -> PResult<bool> {
        let has_attributes = matches!(
            map,
            Tbl::IndiParseTbl
                | Tbl::EventParseTbl
                | Tbl::AdoptParseTbl
                | Tbl::CitationParseTbl
                | Tbl::SourceFunc
                | Tbl::ObjeFunc
        );
        if !has_attributes {
            return Ok(false);
        }
        let (attr, of_link) = self.own_attribute(line, state)?;
        match map {
            Tbl::CitationParseTbl if of_link => self.event_marks.push(attr),
            Tbl::CitationParseTbl => {
                if let Some(citation) = &state.citation {
                    citation.borrow_mut().add_attribute(of_source(&attr));
                }
            }
            Tbl::SourceFunc => {
                if let Some(source) = &state.source {
                    source.borrow_mut().add_attribute(of_source(&attr));
                }
            }
            _ => {
                let owner = match map {
                    Tbl::IndiParseTbl => state.person.clone().map(Obj::Person),
                    Tbl::ObjeFunc => state.media.clone().map(Obj::Media),
                    _ if of_link => state.event_ref.clone().map(Obj::EventRef),
                    _ => state.event.clone().map(Obj::Event),
                };
                if let Some(owner) = owner {
                    owner.push_attribute(attr);
                }
            }
        }
        Ok(true)
    }

    /// Whether the event whose line has just been read is an attribute: `_FACT Y`, which Saga writes first.
    pub(super) fn is_own_fact(&mut self, level: i64) -> PResult<bool> {
        if !self.own_tags {
            return Ok(false);
        }
        let next = self.get_next_line()?;
        let is_fact = next.level == level && next.token_text == "_FACT";
        if !is_fact {
            self.backup();
        }
        Ok(is_fact)
    }

    /// An attribute of the family, written as an event.
    pub(super) fn own_family_fact(&mut self, line: &GedLine, state: &mut CurrentState) -> PResult {
        let (attr, _) = self.own_attribute(line, state)?;
        if let Some(family) = &state.family {
            family.borrow_mut().add_attribute(attr);
        }
        Ok(())
    }

    /// The type of the event that `TYPE` names, in English as Saga writes it; `None` for a name that is not one of its types.
    pub(super) fn own_event_type(&self, name: &str) -> Option<saga_model::eventtype::EventType> {
        let kind = saga_model::eventtype::EventType::from_xml_str(name);
        (self.own_tags && !kind.is_custom()).then_some(kind)
    }

    /// The type and the privacy that the lines below the text of a source give it. The type is `None` in the file of another program.
    pub(super) fn own_text_details(&mut self, line: &GedLine) -> PResult<(Option<NoteType>, bool)> {
        let (mut kind, mut private) = (None, false);
        while self.own_tags {
            let next = self.get_next_line()?;
            if next.level <= line.level || !(next.token_text == "_TYPE" || says_private(&next)) {
                self.backup();
                break;
            }
            if next.token_text == "_TYPE" {
                kind = Some(NoteType::from_xml_str(&next.data.to_str()));
            } else {
                private = true;
            }
        }
        Ok((kind, private))
    }
}

impl GedcomParser<'_> {
    /// A note read as the text of a source, and now as a record because something else has it too, is one note: the record.
    pub(super) fn own_text_is_note(&mut self, note: &Note) -> PResult {
        let key = (note.r#type.xml_str(), note.private, note.get());
        let (Some(text), Some(record)) = (self.texts.remove(&key), &note.handle) else {
            return Ok(());
        };
        for (_, citation) in self.dbase.find_backlink_handles(&text, Some(&["Citation"])) {
            let mut citation = self.dbase.get_citation_from_handle(&citation)?;
            for handle in &mut citation.note_list {
                if *handle == text {
                    handle.clone_from(record);
                }
            }
            self.dbase
                .commit_citation(&mut citation, &mut self.trans, None);
        }
        self.dbase.remove_note(&text, &mut self.trans);
        Ok(())
    }
}

impl Obj {
    /// Do something with the attributes of the object; `None` when it can have none.
    fn attributes<R>(&self, with: impl FnOnce(&mut Vec<Attribute>) -> R) -> Option<R> {
        Some(match self {
            Obj::Person(o) => with(o.borrow_mut().attribute_list_mut()),
            Obj::Family(o) => with(o.borrow_mut().attribute_list_mut()),
            Obj::Event(o) => with(o.borrow_mut().attribute_list_mut()),
            Obj::EventRef(o) => with(o.borrow_mut().attribute_list_mut()),
            Obj::Media(o) => with(o.borrow_mut().attribute_list_mut()),
            Obj::MediaRef(o) => with(o.borrow_mut().attribute_list_mut()),
            _ => return None,
        })
    }

    /// Add an attribute, if the object can have some.
    pub fn push_attribute(&self, attr: Attribute) {
        self.attributes(|list| list.push(attr));
    }
}
