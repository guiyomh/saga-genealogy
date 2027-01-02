//! Port of the INDI record of `GedcomParser` in gramps/plugins/lib/libgedcom.py: `__parse_indi` and the `__person_*`, `__name_*` and `__lds_*` handlers.
//!
//! Gramps adds a name, an attribute or an LDS ordinance to the person before it parses the lines below it, and the handlers change the shared object. Saga parses into a shared copy and writes it back into the person at the same place afterwards.

use saga_db::dbconst::ObjKey;
use saga_model::address::Address;
use saga_model::addressbase::AddressBase;
use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::citationbase::CitationBase;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::ldsord::LdsOrd;
use saga_model::ldsordbase::LdsOrdBase;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::notebase::NoteBase;
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::refbase::RefBase;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_model::url::Url;
use saga_model::urlbase::UrlBase;
use saga_model::urltype::UrlType;

use super::dispatch::Tbl;
use super::lexer::{GedData, GedLine, get};
use super::parser::{GedcomParser, PResult};
use super::state::{CurrentState, Obj, PlaceParser, Shared, shared};
use super::tables::*;
use crate::libmixin::DbMixin;
use crate::pyconv::py_strip;
use crate::tr;

/// `str.capitalize`.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
        None => String::new(),
    }
}

/// Add to the link of a child what the file says of it.
fn add_details(link: &mut ChildRef, read: &ChildRef) {
    for note in &read.note_list {
        link.add_note(note.clone());
    }
    for citation in &read.citation_list {
        link.add_citation(citation.clone());
    }
}

/// Where a name parsed by `__person_name` or `__parse_alias_name` goes back into the person.
#[derive(Clone, Copy)]
enum NameSlot {
    Primary,
    Alternate(usize),
}

impl GedcomParser<'_> {
    /// The person of the state.
    fn person(state: &CurrentState) -> Shared<saga_model::person::Person> {
        state
            .person
            .clone()
            .unwrap_or_else(|| shared(saga_model::person::Person::new()))
    }

    /// `__parse_indi`.
    pub fn parse_indi(&mut self, line: &GedLine) -> PResult {
        let real_id = self.record_id(line, ObjKey::Person)?;
        let person = shared(self.find_or_create_person(&real_id)?);
        let mut state = CurrentState::with_person(Some(person.clone()), 1);
        self.parse_level(&mut state, Tbl::IndiParseTbl, Self::person_event)?;
        let obj = Obj::Person(person.clone());
        self.add_default_source(&obj)?;
        self.add_default_tag(&obj);
        self.do_photo(&state)?;
        let record = tr("INDI (individual) Gramps ID %s").replacen(
            "%s",
            person.borrow().saga_id.as_deref().unwrap_or(""),
            1,
        );
        self.check_msgs(&record, &state, Some(&obj))?;
        let mut person = person.borrow().clone();
        let change = person.change;
        self.dbase
            .commit_person(&mut person, &mut self.trans, Some(change as f64));
        Ok(())
    }

    /// `__person_sour`.
    pub fn person_sour(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        Self::person(state)
            .borrow_mut()
            .add_citation(citation_handle);
        Ok(())
    }

    /// `__person_refn`.
    pub fn person_refn(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Person(Self::person(state));
        self.do_refn(line, state, &obj)
    }

    /// `__person_attr`.
    pub fn person_attr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut attr = Attribute::new();
        attr.r#type =
            AttributeType::from_tuple(Some((AttributeType::CUSTOM, Some(&line.token_text))));
        attr.value = line.data.to_str();
        Self::person(state).borrow_mut().add_attribute(attr);
        Ok(())
    }

    /// `__person_event`: a custom event of the tag.
    pub fn person_event(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let cust_tag = get(CUSTOMEVENTTAGS, line.token_text.as_str())
            .map(tr)
            .unwrap_or_else(|| line.token_text.clone());
        let cust_type = EventType::from_tuple(Some((EventType::CUSTOM, Some(&cust_tag))));
        let event_ref =
            self.build_event_pair(state, cust_type, Tbl::EventParseTbl, &line.data.to_str())?;
        Self::person(state).borrow_mut().add_event_ref(event_ref);
        Ok(())
    }

    /// `__fam_even`.
    pub fn fam_even(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if self.is_own_fact(state.level + 1)? {
            return self.own_family_fact(line, state);
        }
        let mut event_ref = self.build_family_event_pair(
            state,
            EventType::from_value(EventType::CUSTOM),
            Tbl::EventParseTbl,
            &line.data.to_str(),
        )?;
        if self.own_tags {
            event_ref.set_role(EventRoleType::from_value(EventRoleType::FAMILY));
        }
        if let Some(family) = &state.family {
            family.borrow_mut().add_event_ref(event_ref);
        }
        Ok(())
    }

    /// `__person_chan`.
    pub fn person_chan(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Person(Self::person(state));
        self.parse_change(line, &obj, state.level + 1, state)
    }

    /// `__person_resn`.
    pub fn person_resn(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut attr = Attribute::new();
        attr.r#type = AttributeType::from_tuple(Some((AttributeType::CUSTOM, Some("RESN"))));
        Self::person(state).borrow_mut().add_attribute(attr);
        Ok(())
    }

    /// `__person_alt_name`.
    pub fn person_alt_name(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        if data.is_empty() {
            self.add_msg(
                &tr("Empty Alias <NAME PERSONAL> ignored"),
                Some(line),
                Some(state),
            );
            self.skip_subordinate_levels(state.level + 1, state)?;
        } else if data.starts_with('@') {
            let pid = self.pid(&data)?;
            let handle = self.find_person_handle(&pid);
            let mut r = PersonRef::new();
            r.set_reference_handle(Some(handle));
            r.set_relation("Alias");
            Self::person(state).borrow_mut().add_person_ref(r);
        } else {
            self.parse_alias_name(line, state)?;
        }
        Ok(())
    }

    /// Parse the lines below a name, then write it back into the person.
    fn parse_name_level(
        &mut self,
        name: Name,
        slot: NameSlot,
        state: &mut CurrentState,
    ) -> PResult {
        let person = Self::person(state);
        // The names and the nicknames that the lines below the name add to the person (`_MARNM`, `_AKA`…).
        let before = {
            let p = person.borrow();
            (p.alternate_names.len(), p.attribute_list.len())
        };
        let name = shared(name);
        let mut sub_state = CurrentState::with_person(Some(person.clone()), state.level + 1);
        sub_state.name = Some(name.clone());
        sub_state.name_is_primary = matches!(slot, NameSlot::Primary);
        self.parse_level(&mut sub_state, Tbl::NameParseTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        let name = name.borrow().clone();
        let mut p = person.borrow_mut();
        if name.private {
            for added in p.alternate_names.iter_mut().skip(before.0) {
                added.private = true;
            }
            for added in p.attribute_list.iter_mut().skip(before.1) {
                added.private = true;
            }
        }
        match slot {
            NameSlot::Primary => p.primary_name = name,
            NameSlot::Alternate(index) => p.alternate_names[index] = name,
        }
        Ok(())
    }

    /// `__parse_alias_name`.
    pub fn parse_alias_name(&mut self, line: &GedLine, state: &mut CurrentState) -> PResult {
        let mut name = Self::parse_name_personal(&line.data.to_str());
        name.set_type(NameType::from_value(NameType::AKA));
        let person = Self::person(state);
        let index = {
            let mut p = person.borrow_mut();
            p.alternate_names.push(name.clone());
            p.alternate_names.len() - 1
        };
        self.parse_name_level(name, NameSlot::Alternate(index), state)
    }

    /// `__person_object`.
    pub fn person_object(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Person(Self::person(state));
        self.obje(line, state, &obj)
    }

    /// `__person_photo`.
    pub fn person_photo(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.photo = line.data.to_str();
        Ok(())
    }

    /// `__person_name`.
    pub fn person_name(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut name = Self::parse_name_personal(&line.data.to_str());
        let person = Self::person(state);
        let slot = if state.name_cnt == 0 {
            name.set_type(NameType::from_value(NameType::BIRTH));
            person.borrow_mut().set_primary_name(name.clone());
            NameSlot::Primary
        } else {
            name.set_type(NameType::from_value(NameType::AKA));
            let mut p = person.borrow_mut();
            p.alternate_names.push(name.clone());
            NameSlot::Alternate(p.alternate_names.len() - 1)
        };
        state.name_cnt += 1;
        self.parse_name_level(name, slot, state)
    }

    /// `__person_sex`.
    pub fn person_sex(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let GedData::Sex(sex) = line.data {
            Self::person(state).borrow_mut().set_gender(sex);
        }
        Ok(())
    }

    /// `__person_even`.
    pub fn person_even(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let event_ref = self.build_event_pair(
            state,
            EventType::from_value(EventType::CUSTOM),
            Tbl::EventParseTbl,
            &line.data.to_str(),
        )?;
        Self::person(state).borrow_mut().add_event_ref(event_ref);
        Ok(())
    }

    /// `__person_std_event`: an event of a type Gramps knows, built by the lexer.
    pub fn person_std_event(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let GedData::Event(event) = &line.data else {
            return Ok(());
        };
        if event.r#type.value() == EventType::OCCUPATION && self.is_own_fact(state.level + 1)? {
            let mut attr = Attribute::new();
            attr.r#type = AttributeType::from_value(AttributeType::OCCUPATION);
            event.get_description().clone_into(&mut attr.value);
            return self.parse_person_attr(attr, Tbl::PersonAttrParseTbl, state);
        }
        let mut event = (**event).clone();
        event.set_saga_id(Some(self.emapper.find_next()?));
        let event_ref = shared(EventRef::new());
        self.dbase.add_event(&mut event, &mut self.trans, true)?;
        let event = shared(event);
        let mut sub_state = CurrentState::with_person(state.person.clone(), state.level + 1);
        sub_state.event = Some(event.clone());
        sub_state.event_ref = Some(event_ref.clone());
        sub_state.pf = Some(self.place_parser.clone());
        self.parse_level(&mut sub_state, Tbl::EventParseTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        let mut event = event.borrow().clone();
        self.add_place(&mut event, &sub_state)?;
        self.dbase.commit_event(&mut event, &mut self.trans, None);
        let mut event_ref = event_ref.borrow().clone();
        event_ref.set_reference_handle(event.handle.clone());
        Self::person(state).borrow_mut().add_event_ref(event_ref);
        Ok(())
    }

    /// `__person_reli`.
    pub fn person_reli(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let event_ref = self.build_event_pair(
            state,
            EventType::from_value(EventType::RELIGION),
            Tbl::EventParseTbl,
            &line.data.to_str(),
        )?;
        Self::person(state).borrow_mut().add_event_ref(event_ref);
        Ok(())
    }

    /// `__person_birt`.
    pub fn person_birt(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let event_ref = self.build_event_pair(
            state,
            EventType::from_value(EventType::BIRTH),
            Tbl::EventParseTbl,
            &line.data.to_str(),
        )?;
        let person = Self::person(state);
        let mut p = person.borrow_mut();
        if p.get_birth_ref().is_some() {
            p.add_event_ref(event_ref);
        } else {
            p.set_birth_ref(Some(event_ref));
        }
        Ok(())
    }

    /// `__person_adop`.
    pub fn person_adop(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let event_ref = self.build_event_pair(
            state,
            EventType::from_value(EventType::ADOPT),
            Tbl::AdoptParseTbl,
            &line.data.to_str(),
        )?;
        Self::person(state).borrow_mut().add_event_ref(event_ref);
        Ok(())
    }

    /// `__person_deat`.
    pub fn person_deat(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let event_ref = self.build_event_pair(
            state,
            EventType::from_value(EventType::DEATH),
            Tbl::EventParseTbl,
            &line.data.to_str(),
        )?;
        let person = Self::person(state);
        let mut p = person.borrow_mut();
        if p.get_death_ref().is_some() {
            p.add_event_ref(event_ref);
        } else {
            p.set_death_ref(Some(event_ref));
        }
        Ok(())
    }

    /// `__person_note`.
    pub fn person_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Person(Self::person(state));
        self.parse_note(line, &obj, state)
    }

    /// `__person_rnote`.
    pub fn person_rnote(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.person_note(line, state)
    }

    /// `__person_addr`.
    pub fn person_addr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if self.is_ftw {
            return self.person_resi(line, state);
        }
        let free_form = line.data.to_str();
        let addr = shared(Address::new());
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.addr = Some(addr.clone());
        self.parse_level(&mut sub_state, Tbl::ParseAddrTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        let mut addr = addr.borrow().clone();
        self.merge_address(&free_form, &mut addr, line, state);
        Self::person(state).borrow_mut().add_address(addr);
        Ok(())
    }

    /// `__person_resi`: an FTM address, read again as the place of a residence event.
    pub fn person_resi(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.backoff = true;
        line.level += 1;
        if let Some(current) = &mut self.groups {
            current.level += 1;
        }
        let event_ref = self.build_event_pair(
            state,
            EventType::from_value(EventType::RESIDENCE),
            Tbl::EventParseTbl,
            "",
        )?;
        Self::person(state).borrow_mut().add_event_ref(event_ref);
        Ok(())
    }

    /// A URL of the person.
    fn add_person_url(state: &CurrentState, path: String, url_type: UrlType) {
        let mut url = Url::new();
        url.set_path(path);
        url.set_type(url_type);
        Self::person(state).borrow_mut().add_url(url);
    }

    /// `__person_phon`.
    pub fn person_phon(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_person_url(
            state,
            line.data.to_str(),
            UrlType::from_string(&tr("Phone")),
        );
        Ok(())
    }

    /// `__person_fax`.
    pub fn person_fax(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_person_url(state, line.data.to_str(), UrlType::from_string(&tr("FAX")));
        Ok(())
    }

    /// `__person_email`.
    pub fn person_email(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_person_url(
            state,
            line.data.to_str(),
            UrlType::from_value(UrlType::EMAIL),
        );
        Ok(())
    }

    /// `__person_www`.
    pub fn person_www(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_person_url(
            state,
            line.data.to_str(),
            UrlType::from_value(UrlType::WEB_HOME),
        );
        Ok(())
    }

    /// `__person_titl`: a nobility title event.
    pub fn person_titl(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut event = saga_model::event::Event::new();
        let event_ref = shared(EventRef::new());
        event.set_saga_id(Some(self.emapper.find_next()?));
        event.set_type(EventType::from_value(EventType::NOB_TITLE));
        event.set_description(line.data.to_str());
        let event = shared(event);
        let mut sub_state = CurrentState::with_person(state.person.clone(), state.level + 1);
        sub_state.event = Some(event.clone());
        sub_state.event_ref = Some(event_ref.clone());
        sub_state.pf = Some(self.place_parser.clone());
        self.parse_level(&mut sub_state, Tbl::EventParseTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        let mut event = event.borrow().clone();
        self.add_place(&mut event, &sub_state)?;
        self.dbase.add_event(&mut event, &mut self.trans, true)?;
        let mut event_ref = event_ref.borrow().clone();
        event_ref.set_reference_handle(event.handle.clone());
        Self::person(state).borrow_mut().add_event_ref(event_ref);
        Ok(())
    }

    /// The name of the state.
    fn name(state: &CurrentState) -> Shared<Name> {
        state.name.clone().unwrap_or_else(|| shared(Name::new()))
    }

    /// `__name_type`.
    pub fn name_type(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        let upper = data.to_uppercase();
        let name_type = if ["_OTHN", "_AKA", "AKA", "AKAN"].contains(&upper.as_str()) {
            NameType::from_value(NameType::AKA)
        } else if ["_MAR", "_MARN", "_MARNM", "MARRIED"].contains(&upper.as_str()) {
            NameType::from_value(NameType::MARRIED)
        } else if self.own_tags && upper == "BIRTH" {
            NameType::from_value(NameType::BIRTH)
        } else if self.own_tags {
            NameType::from_xml_str(&data)
        } else {
            NameType::from_tuple(Some((NameType::CUSTOM, Some(&data))))
        };
        Self::name(state).borrow_mut().set_type(name_type);
        Ok(())
    }

    /// `__name_date`.
    pub fn name_date(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        use saga_model::datebase::DateBase;
        if let (Some(name), GedData::Date(date)) = (&state.name, &line.data) {
            name.borrow_mut().set_date_object(date.clone());
        }
        Ok(())
    }

    /// `__name_note`.
    pub fn name_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Name(Self::name(state));
        self.parse_note(line, &obj, state)
    }

    /// `__name_alia`.
    pub fn name_alia(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.parse_alias_name(line, state)
    }

    /// `__name_npfx`.
    pub fn name_npfx(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::name(state)
            .borrow_mut()
            .set_title(py_strip(&line.data.to_str()).to_owned());
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__name_givn`.
    pub fn name_givn(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::name(state)
            .borrow_mut()
            .set_first_name(py_strip(&line.data.to_str()).to_owned());
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__name_spfx`.
    pub fn name_spfx(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        let spfx = py_strip(&data).split(", ").next().unwrap_or("").to_owned();
        {
            let name = Self::name(state);
            let mut name = name.borrow_mut();
            if let Some(first) = name.surname_list.first_mut() {
                first.set_prefix(spfx);
            } else {
                let mut surn = Surname::new();
                surn.set_prefix(spfx);
                surn.set_primary(true);
                name.set_surname_list(vec![surn]);
            }
        }
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__name_surn`.
    pub fn name_surn(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        {
            let name = Self::name(state);
            let mut name = name.borrow_mut();
            let mut overwrite = !name.surname_list.is_empty();
            for part in py_strip(&data).split(", ") {
                if overwrite {
                    name.surname_list[0].set_surname(part);
                    overwrite = false;
                } else {
                    let mut surn = Surname::new();
                    surn.set_surname(part);
                    surn.set_primary(name.surname_list.is_empty());
                    name.surname_list.push(surn);
                }
            }
        }
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// The primary name as Gramps sees it while a name is parsed.
    fn current_primary_name(state: &CurrentState) -> Name {
        if state.name_is_primary {
            Self::name(state).borrow().clone()
        } else {
            Self::person(state).borrow().primary_name.clone()
        }
    }

    /// `__name_marnm` and `__name_adpn`: a name from the line, with `name_type`.
    fn other_name(&mut self, line: &GedLine, state: &CurrentState, name_type: NameType) {
        let data = line.data.to_str();
        let text = py_strip(&data);
        let parts: Vec<&str> = text.split_whitespace().collect();
        if parts.len() == 1 {
            let mut name = Self::current_primary_name(state);
            let mut surn = Surname::new();
            surn.set_surname(py_strip(parts[0]));
            surn.set_primary(true);
            name.set_surname_list(vec![surn]);
            name.set_type(name_type);
            Self::person(state).borrow_mut().add_alternate_name(name);
        } else if parts.len() > 1 {
            let mut name = Self::parse_name_personal(text);
            name.set_type(name_type);
            Self::person(state).borrow_mut().add_alternate_name(name);
        }
    }

    /// `__name_marnm`.
    pub fn name_marnm(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.other_name(line, state, NameType::from_value(NameType::MARRIED));
        Ok(())
    }

    /// `__name_nsfx`.
    pub fn name_nsfx(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        {
            let name = Self::name(state);
            let mut name = name.borrow_mut();
            if name.suffix.is_empty() || name.suffix == data {
                name.set_suffix(data);
            } else {
                let suffix = format!("{} {data}", name.suffix);
                name.set_suffix(suffix);
            }
        }
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__name_nick`.
    pub fn name_nick(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::name(state)
            .borrow_mut()
            .set_nick_name(py_strip(&line.data.to_str()).to_owned());
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__name_call`.
    pub fn name_call(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::name(state)
            .borrow_mut()
            .set_call_name(py_strip(&line.data.to_str()).to_owned());
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__name_aka`.
    pub fn name_aka(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        let lname: Vec<&str> = data.split_whitespace().collect();
        match lname.len() {
            0 => {}
            1 => {
                let mut attr = Attribute::new();
                attr.r#type = AttributeType::from_value(AttributeType::NICKNAME);
                attr.value = data.clone();
                Self::person(state).borrow_mut().add_attribute(attr);
            }
            n => {
                let mut name = Name::new();
                let mut surname = Surname::new();
                surname.set_surname(py_strip(lname[n - 1]));
                surname.set_primary(true);
                name.set_surname_list(vec![surname]);
                name.set_first_name(lname[..n - 1].join(" "));
                name.set_type(NameType::from_value(NameType::AKA));
                Self::person(state).borrow_mut().add_alternate_name(name);
            }
        }
        Ok(())
    }

    /// `__name_adpn`.
    pub fn name_adpn(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let name_type = NameType::from_tuple(Some((NameType::CUSTOM, Some("Adopted"))));
        self.other_name(line, state, name_type);
        Ok(())
    }

    /// `__name_sour`.
    pub fn name_sour(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        Self::name(state).borrow_mut().add_citation(citation_handle);
        Ok(())
    }

    /// Parse the lines below an attribute of the person, then add it.
    fn parse_person_attr(
        &mut self,
        attr: Attribute,
        tbl: Tbl,
        state: &mut CurrentState,
    ) -> PResult {
        let person = Self::person(state);
        let index = {
            let mut p = person.borrow_mut();
            p.add_attribute(attr.clone());
            p.attribute_list().len() - 1
        };
        let attr = shared(attr);
        let mut sub_state = CurrentState::with_person(Some(person.clone()), state.level + 1);
        sub_state.attr = Some(attr.clone());
        self.parse_level(&mut sub_state, tbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        person.borrow_mut().attribute_list_mut()[index] = attr.borrow().clone();
        Ok(())
    }

    /// `__person_std_attr`: an attribute of a type Gramps knows, built by the lexer.
    pub fn person_std_attr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let GedData::Attr(attr) = &line.data else {
            return Ok(());
        };
        let attr = attr.clone();
        self.parse_person_attr(attr, Tbl::PersonAttrParseTbl, state)
    }

    /// `__person_fact`.
    pub fn person_fact(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut attr = Attribute::new();
        attr.value = line.data.to_str();
        self.parse_person_attr(attr, Tbl::PersonFactParseTbl, state)
    }

    /// `__person_fact_type`.
    pub fn person_fact_type(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(attr) = &state.attr {
            // The name in the language of Saga, else in English, which its own files are written in.
            let name = line.data.to_str();
            let mut kind = AttributeType::from_string(&name);
            if state.own.is_attribute || kind.value() == AttributeType::CUSTOM {
                kind = AttributeType::from_xml_str(&name);
            }
            attr.borrow_mut().r#type = kind;
        }
        Ok(())
    }

    /// `__person_bapl`.
    pub fn person_bapl(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.build_lds_ord(state, LdsOrd::BAPTISM)
    }

    /// `__person_conl`.
    pub fn person_conl(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.build_lds_ord(state, LdsOrd::CONFIRMATION)
    }

    /// `__person_inil`.
    pub fn person_inil(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.build_lds_ord(state, LdsOrd::INITIATORY)
    }

    /// `__person_endl`.
    pub fn person_endl(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.build_lds_ord(state, LdsOrd::ENDOWMENT)
    }

    /// `__person_slgc`.
    pub fn person_slgc(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.build_lds_ord(state, LdsOrd::SEAL_TO_PARENTS)
    }

    /// `build_lds_ord`.
    pub fn build_lds_ord(&mut self, state: &mut CurrentState, lds_type: i64) -> PResult {
        let person = Self::person(state);
        let mut lds_ord = LdsOrd::new();
        lds_ord.set_type(lds_type);
        let index = {
            let mut p = person.borrow_mut();
            p.lds_ord_list_mut().push(lds_ord.clone());
            p.lds_ord_list().len() - 1
        };
        let lds_ord = shared(lds_ord);
        let mut sub_state = CurrentState::with_person(Some(person.clone()), state.level + 1);
        sub_state.lds_ord = Some(lds_ord.clone());
        sub_state.place = None;
        sub_state.place_fields = Some(shared(PlaceParser::new(None)));
        self.parse_level(&mut sub_state, Tbl::LdsParseTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        person.borrow_mut().lds_ord_list_mut()[index] = lds_ord.borrow().clone();
        if let (Some(place), Some(fields)) = (&sub_state.place, &sub_state.place_fields) {
            let mut p = place.borrow().clone();
            let place_title = self.pd.display(&*self.dbase, Some(&p), None, None)?;
            fields
                .borrow()
                .load_place(&mut self.place_import, &mut p, &place_title);
            *place.borrow_mut() = p;
        }
        Ok(())
    }

    /// The LDS ordinance of the state.
    fn lds(state: &CurrentState) -> Shared<LdsOrd> {
        state
            .lds_ord
            .clone()
            .unwrap_or_else(|| shared(LdsOrd::new()))
    }

    /// `__lds_temple`.
    pub fn lds_temple(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let value = self.extract_temple(line);
        if !value.is_empty() {
            Self::lds(state).borrow_mut().set_temple(value);
        }
        Ok(())
    }

    /// `__lds_date`.
    pub fn lds_date(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        use saga_model::datebase::DateBase;
        if let GedData::Date(date) = &line.data {
            Self::lds(state).borrow_mut().set_date_object(date.clone());
        }
        Ok(())
    }

    /// `__lds_famc`.
    pub fn lds_famc(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let gid = self.fid(&line.data.to_str())?;
        let handle = self.find_family_handle(&gid);
        Self::lds(state)
            .borrow_mut()
            .set_family_handle(Some(handle));
        Ok(())
    }

    /// `__lds_form`.
    pub fn lds_form(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.pf = Some(shared(PlaceParser::new(Some(line))));
        Ok(())
    }

    /// `__lds_plac`: a new place of the title.
    pub fn lds_plac(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        use saga_model::placebase::PlaceBase;
        let title = line.data.to_str();
        let handle = match self.find_place(&title, None, None, None)? {
            Some(place) => place.handle.clone(),
            None => {
                let mut place = Place::new();
                place.set_title(title.clone());
                place.name.set_value(title.clone());
                self.dbase.add_place(&mut place, &mut self.trans, true)?;
                self.place_names
                    .entry(place.get_title().to_owned())
                    .or_default()
                    .push(place.handle.clone().unwrap_or_default());
                place.handle.clone()
            }
        };
        Self::lds(state)
            .borrow_mut()
            .set_place_handle(handle.unwrap_or_default());
        Ok(())
    }

    /// `__lds_sour`.
    pub fn lds_sour(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        Self::lds(state).borrow_mut().add_citation(citation_handle);
        Ok(())
    }

    /// `__lds_note`.
    pub fn lds_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::LdsOrd(Self::lds(state));
        self.parse_note(line, &obj, state)
    }

    /// `__lds_stat`.
    pub fn lds_stat(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let status = get(LDS_STATUS, line.data.to_str().as_str()).unwrap_or(LdsOrd::STATUS_NONE);
        Self::lds(state).borrow_mut().set_status(status);
        Ok(())
    }

    /// `__person_famc`: the person is a child of the family.
    pub fn person_famc(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if line.data.to_str().is_empty() {
            return self.not_recognized(line, state);
        }
        let person = Self::person(state);
        let mut sub_state = CurrentState::with_person(Some(person.clone()), state.level + 1);
        sub_state.ftype = None;
        sub_state.primary = false;
        let gid = self.fid(&line.data.to_str())?;
        let handle = self.find_family_handle(&gid);
        // What the file says of the link, when Saga reads it as such.
        let link = shared(ChildRef::new());
        if self.own_tags {
            sub_state.own.details = Some(Obj::ChildRef(link.clone()));
        }
        self.parse_level(&mut sub_state, Tbl::FamcParseTbl, Self::undefined)?;
        let link = link.borrow().clone();
        state.msg += &sub_state.msg;
        if !person
            .borrow()
            .get_parent_family_handle_list()
            .contains(&handle)
        {
            person.borrow_mut().add_parent_family_handle(handle.clone());
            let (mut family, _new) = self
                .dbase
                .find_family_from_handle(&handle, &mut self.trans)?;
            family.set_saga_id(Some(gid));
            let person_handle = person.borrow().handle.clone();
            let index = match family
                .child_ref_list
                .iter()
                .position(|r| r.get_reference_handle() == person_handle.as_ref())
            {
                Some(index) => index,
                None => {
                    let mut r = ChildRef::new();
                    r.set_reference_handle(person_handle);
                    family.add_child_ref(r);
                    family.child_ref_list.len() - 1
                }
            };
            let r = &mut family.child_ref_list[index];
            r.private |= sub_state.private;
            add_details(r, &link);
            if let Some(ftype) = &sub_state.ftype {
                r.set_mother_relation(ftype.clone());
                r.set_father_relation(ftype.clone());
            } else {
                if let Some(frel) = &sub_state.frel {
                    r.set_father_relation(frel.clone());
                }
                if let Some(mrel) = &sub_state.mrel {
                    r.set_mother_relation(mrel.clone());
                }
            }
            self.dbase.commit_family(&mut family, &mut self.trans, None);
        } else if sub_state.private || self.own_tags {
            // The adoption has already named the family.
            let mut family = self.find_or_create_family(&gid)?;
            let person_handle = person.borrow().handle.clone();
            let mut links = family.child_ref_list.iter_mut();
            if let Some(r) = links.find(|r| r.get_reference_handle() == person_handle.as_ref()) {
                r.private |= sub_state.private;
                add_details(r, &link);
                if let (Some(frel), Some(mrel)) = (&sub_state.frel, &sub_state.mrel)
                    && self.own_tags
                {
                    r.set_father_relation(frel.clone());
                    r.set_mother_relation(mrel.clone());
                }
            }
            self.dbase.commit_family(&mut family, &mut self.trans, None);
        }
        Ok(())
    }

    /// `__person_famc_pedi`.
    pub fn person_famc_pedi(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let value = get(PEDIGREE_TYPES, line.data.to_str().to_lowercase().as_str())
            .unwrap_or(ChildRefType::UNKNOWN);
        state.ftype = Some(ChildRefType::from_value(value));
        Ok(())
    }

    /// `PEDIGREE_TYPES.get(...)`, else a `ChildRefType` of the capitalized text.
    fn relation(&self, line: &GedLine) -> ChildRefType {
        let data = line.data.to_str();
        if let Some(value) = get(PEDIGREE_TYPES, py_strip(&data.to_lowercase())) {
            return ChildRefType::from_value(value);
        }
        let relation = ChildRefType::from_string(py_strip(&capitalize(&data)));
        if self.own_tags && relation.is_custom() {
            return ChildRefType::from_xml_str(py_strip(&data));
        }
        relation
    }

    /// `__person_famc_frel`.
    pub fn person_famc_frel(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.frel = Some(self.relation(line));
        Ok(())
    }

    /// `__person_famc_mrel`.
    pub fn person_famc_mrel(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.mrel = Some(self.relation(line));
        Ok(())
    }

    /// `__person_famc_note`.
    pub fn person_famc_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        // Of the link in a file of Saga. From another program it stays on the person, where the user sees it: no screen shows the notes of a link.
        if let Some(link) = state.own.details.clone()
            && self.genby == "Saga"
        {
            return self.parse_note(line, &link, state);
        }
        self.person_note(line, state)
    }

    /// `__person_famc_primary`.
    pub fn person_famc_primary(
        &mut self,
        _line: &mut GedLine,
        state: &mut CurrentState,
    ) -> PResult {
        state.primary = true;
        Ok(())
    }

    /// `__person_famc_sour`.
    pub fn person_famc_sour(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.person_sour(line, state)
    }

    /// `__person_fams`.
    pub fn person_fams(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let gid = self.fid(&line.data.to_str())?;
        let handle = self.find_family_handle(&gid);
        let person = Self::person(state);
        person.borrow_mut().add_family_handle(handle);
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.obj = Some(Obj::Person(person));
        self.parse_level(&mut sub_state, Tbl::OptNoteTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        Ok(())
    }

    /// `__person_asso`.
    pub fn person_asso(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if self.witnesses {
            return self.person_asso_typed(line, state);
        }
        let pid = self.pid(&line.data.to_str())?;
        let handle = self.find_person_handle(&pid);
        let mut r = PersonRef::new();
        r.set_reference_handle(Some(handle));
        let r = shared(r);
        let mut sub_state = CurrentState::with_person(state.person.clone(), state.level + 1);
        sub_state.r#ref = Some(r.clone());
        sub_state.ignore = false;
        self.parse_level(&mut sub_state, Tbl::AssoParseTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        if !sub_state.ignore {
            Self::person(state)
                .borrow_mut()
                .add_person_ref(r.borrow().clone());
        }
        Ok(())
    }

    /// `__person_asso_rela`.
    pub fn person_asso_rela(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(r) = &state.r#ref {
            r.borrow_mut().set_relation(line.data.to_str());
        }
        Ok(())
    }

    /// `__person_asso_sour`.
    pub fn person_asso_sour(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        if let Some(r) = &state.r#ref {
            r.borrow_mut().add_citation(citation_handle);
        }
        Ok(())
    }

    /// `__person_asso_note`.
    pub fn person_asso_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(r) = state.r#ref.clone() {
            self.parse_note(line, &Obj::PersonRef(r), state)?;
        }
        Ok(())
    }
}
