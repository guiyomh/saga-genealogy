//! Port of the event details of `GedcomParser` in gramps/plugins/lib/libgedcom.py: the `__event_*`, `__place_*`, `__address_*` and `__location_*` handlers, and the adoption links (`__person_adopt_famc`, `__person_birth_famc`).

use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::baseobj::Equivalence;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::location::Location;
use saga_model::locationbase::LocationBase;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::refbase::RefBase;
use saga_model::sagatype::SagaType;
use saga_model::secondaryobj::SecondaryObject;

use super::dispatch::Tbl;
use super::lexer::{GedData, GedLine, get};
use super::parser::{GedcomParser, PResult};
use super::privacy::says_private;
use super::state::{CurrentState, LocObj, Obj, PlaceParser, Shared, shared};
use super::tables::*;
use crate::libmixin::DbMixin;
use crate::pyconv::py_strip;
use crate::tr;

impl GedcomParser<'_> {
    /// The event of the state.
    fn event(state: &CurrentState) -> Shared<saga_model::event::Event> {
        state
            .event
            .clone()
            .unwrap_or_else(|| shared(saga_model::event::Event::new()))
    }

    /// An attribute of the event of the state.
    fn add_event_attr(state: &CurrentState, attr_type: AttributeType, value: String) {
        let mut attr = Attribute::new();
        attr.r#type = attr_type;
        attr.value = value;
        Self::event(state).borrow_mut().add_attribute(attr);
    }

    /// `__event_object`.
    pub fn event_object(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Event(Self::event(state));
        self.obje(line, state, &obj)
    }

    /// `__event_type`.
    pub fn event_type(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        let event = Self::event(state);
        let mut e = event.borrow_mut();
        if e.get_type().is_custom() {
            let named = get(GED_TO_GRAMPS_EVENT, data.as_str()).map(EventType::from_value);
            let name = match named.or_else(|| self.own_event_type(&data)) {
                Some(kind) => kind,
                None => EventType::from_tuple(Some((EventType::CUSTOM, Some(&data)))),
            };
            e.set_type(name);
        } else if self.own_tags && data == e.get_type().xml_str() {
            // An event of which nothing else is known.
        } else if get(GED_TO_GRAMPS_EVENT, data.as_str()).is_none() {
            match data.chars().next() {
                // Gramps takes "Yearly feast" for a yes.
                Some('Y') if !self.own_tags || data == "Y" => {}
                None => {}
                Some(_) => e.set_description(data.clone()),
            }
        }
        Ok(())
    }

    /// `__event_date`.
    pub fn event_date(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let GedData::Date(date) = &line.data {
            Self::event(state)
                .borrow_mut()
                .set_date_object(date.clone());
        }
        Ok(())
    }

    /// `__event_place`.
    pub fn event_place(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        let event = Self::event(state);
        let bad_place = {
            let e = event.borrow();
            self.is_ftw
                && FTW_BAD_PLACE.contains(&e.r#type.value())
                && e.get_description().is_empty()
        };
        if bad_place {
            event.borrow_mut().set_description(data);
            return Ok(());
        }
        let place = match state.place.clone() {
            Some(place) => {
                if place.borrow().place_type.string() != tr("Address") {
                    self.add_msg(&tr("A second PLAC ignored"), Some(line), Some(state));
                } else {
                    let mut p = place.borrow_mut();
                    p.set_title(data.clone());
                    p.name.set_value(data.clone());
                }
                place
            }
            None => {
                let mut p = Place::new();
                p.set_title(data.clone());
                p.name.set_value(data.clone());
                let place = shared(p);
                state.place = Some(place.clone());
                place
            }
        };
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.place = Some(place.clone());
        self.parse_level(&mut sub_state, Tbl::EventPlaceMap, Self::undefined)?;
        state.msg += &sub_state.msg;
        if let Some(pf) = sub_state.pf {
            state.pf = Some(pf);
        }
        // `state.place.merge(sub_state.place)`: the same object.
        let acquisition = place.borrow().clone();
        place.borrow_mut().merge(&acquisition);
        Ok(())
    }

    /// The place of the state.
    fn state_place(state: &CurrentState) -> Shared<Place> {
        state.place.clone().unwrap_or_else(|| shared(Place::new()))
    }

    /// `__event_place_note`.
    pub fn event_place_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Place(Self::state_place(state));
        self.parse_note(line, &obj, state)
    }

    /// `__event_place_form`.
    pub fn event_place_form(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.pf = Some(shared(PlaceParser::new(Some(line))));
        Ok(())
    }

    /// `__event_place_object`.
    pub fn event_place_object(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Place(Self::state_place(state));
        self.obje(line, state, &obj)
    }

    /// `__event_place_sour`.
    pub fn event_place_sour(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        Self::state_place(state)
            .borrow_mut()
            .add_citation(citation_handle);
        Ok(())
    }

    /// `__place_map`.
    pub fn place_map(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.place = state.place.clone();
        self.parse_level(&mut sub_state, Tbl::PlaceMapTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        state.place = sub_state.place;
        Ok(())
    }

    /// `__place_lati`.
    pub fn place_lati(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_place(state)
            .borrow_mut()
            .set_latitude(line.data.to_str());
        Ok(())
    }

    /// `__place_long`.
    pub fn place_long(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_place(state)
            .borrow_mut()
            .set_longitude(line.data.to_str());
        Ok(())
    }

    /// `__event_addr`: the address of an event, as a location of its place.
    pub fn event_addr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let free_form = line.data.to_str();
        let location = shared(Location::new());
        let sub_place = shared(Place::new());
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.location = Some(LocObj::Location(location.clone()));
        sub_state.event = state.event.clone();
        sub_state.place = Some(sub_place.clone());
        self.parse_level(&mut sub_state, Tbl::ParseLocTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        let mut loc = location.borrow().clone();
        let title = self.merge_address(&free_form, &mut loc, line, state);
        let location = loc;
        if self.addr_is_detail
            && let Some(state_place) = state.place.clone()
        {
            let (sp_title, sp_refs, private) = {
                let sp = state_place.borrow();
                let refs = sp.get_placeref_list().clone();
                (sp.get_title().to_owned(), refs, Some(sp.private))
            };
            let mut place = match self.find_place(&sp_title, None, Some(&sp_refs), private)? {
                None => {
                    let mut place = state_place.borrow().clone();
                    self.dbase.add_place(&mut place, &mut self.trans, true)?;
                    self.place_names
                        .entry(place.get_title().to_owned())
                        .or_default()
                        .push(place.handle.clone().unwrap_or_default());
                    place
                }
                Some(mut place) => {
                    let acquisition = state_place.borrow().clone();
                    place.merge(&acquisition);
                    self.dbase.commit_place(&mut place, &mut self.trans, None);
                    place
                }
            };
            let place_title = self.pd.display(&*self.dbase, Some(&place), None, None)?;
            let pf = state
                .pf
                .clone()
                .unwrap_or_else(|| self.place_parser.clone());
            pf.borrow()
                .load_place(&mut self.place_import, &mut place, &place_title);
            let mut place_detail = Place::new();
            let mut name = PlaceName::new();
            name.set_value(title.clone());
            place_detail.set_name(name);
            place_detail.set_title(title);
            place_detail.set_type(PlaceType::from_tuple(Some((
                PlaceType::CUSTOM,
                Some(&tr("Detail")),
            ))));
            let mut placeref = PlaceRef::new();
            placeref.set_reference_handle(place.handle.clone());
            place_detail.set_placeref_list(vec![placeref]);
            state.place = Some(shared(place_detail));
        } else {
            match state.place.clone() {
                Some(place) => {
                    let populated = {
                        let p = place.borrow();
                        !p.get_alternate_locations().is_empty()
                            && !Self::get_first_loc(&p).is_some_and(|l| l.is_empty())
                    };
                    if populated {
                        self.add_msg(
                            &tr("Location already populated; ADDR ignored"),
                            Some(line),
                            Some(state),
                        );
                    } else {
                        place.borrow_mut().add_alternate_locations(location);
                    }
                }
                None => {
                    let mut place = Place::new();
                    place.add_alternate_locations(location);
                    let mut name = PlaceName::new();
                    name.set_value(title.clone());
                    place.set_name(name);
                    place.set_title(title);
                    place.set_type(PlaceType::from_tuple(Some((
                        PlaceType::CUSTOM,
                        Some(&tr("Address")),
                    ))));
                    state.place = Some(shared(place));
                }
            }
        }
        let acquisition = sub_place.borrow().clone();
        Self::state_place(state).borrow_mut().merge(&acquisition);
        Ok(())
    }

    /// `__add_location`.
    pub fn add_location(place: &mut Place, location: Location) {
        if place
            .get_alternate_locations()
            .iter()
            .any(|loc| loc.is_equivalent(&location) == Equivalence::Identical)
        {
            return;
        }
        place.add_alternate_locations(location);
    }

    /// `__event_privacy`.
    pub fn event_privacy(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let private = super::privacy::says_private(line);
        Self::event(state).borrow_mut().private |= private;
        Ok(())
    }

    /// `__event_note`.
    pub fn event_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Event(Self::event(state));
        self.parse_note(line, &obj, state)
    }

    /// `__event_inline_note`.
    pub fn event_inline_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        if data.chars().take(13).collect::<String>() == "Description: " {
            Self::event(state)
                .borrow_mut()
                .set_description(data.chars().skip(13).collect::<String>());
            Ok(())
        } else {
            self.event_note(line, state)
        }
    }

    /// `__event_source`.
    pub fn event_source(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.event_marks.clear();
        let citation_handle = self.handle_source(line, state.level, state)?;
        let event = Self::event(state);
        let mut event = event.borrow_mut();
        for mut mark in self.event_marks.drain(..) {
            mark.add_citation(citation_handle.clone());
            event.add_attribute(mark);
        }
        event.add_citation(citation_handle);
        Ok(())
    }

    /// `__event_rin`.
    pub fn event_rin(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_event_attr(
            state,
            AttributeType::from_string(&line.token_text),
            line.data.to_str(),
        );
        Ok(())
    }

    /// `__event_attr`: an attribute built by the lexer.
    pub fn event_attr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let GedData::Attr(attr) = &line.data {
            Self::event(state).borrow_mut().add_attribute(attr.clone());
        }
        Ok(())
    }

    /// `__event_phon`.
    pub fn event_phon(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_event_attr(
            state,
            AttributeType::from_string(&tr("Phone")),
            line.data.to_str(),
        );
        Ok(())
    }

    /// `__event_fax`.
    pub fn event_fax(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_event_attr(
            state,
            AttributeType::from_string(&tr("FAX")),
            line.data.to_str(),
        );
        Ok(())
    }

    /// `__event_email`.
    pub fn event_email(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_event_attr(
            state,
            AttributeType::from_string(&tr("EMAIL")),
            line.data.to_str(),
        );
        Ok(())
    }

    /// `__event_www`.
    pub fn event_www(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_event_attr(
            state,
            AttributeType::from_string(&tr("WWW")),
            line.data.to_str(),
        );
        Ok(())
    }

    /// `__event_cause`.
    pub fn event_cause(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut attr = Attribute::new();
        attr.r#type = AttributeType::from_value(AttributeType::CAUSE);
        attr.value = line.data.to_str();
        let event = Self::event(state);
        let index = {
            let mut e = event.borrow_mut();
            e.add_attribute(attr.clone());
            e.attribute_list().len() - 1
        };
        let attr = shared(attr);
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.event = Some(event.clone());
        sub_state.attr = Some(attr.clone());
        self.parse_level(&mut sub_state, Tbl::EventCauseTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        event.borrow_mut().attribute_list_mut()[index] = attr.borrow().clone();
        Ok(())
    }

    /// `__event_cause_source`.
    pub fn event_cause_source(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        if let Some(attr) = &state.attr {
            attr.borrow_mut().add_citation(citation_handle);
        }
        Ok(())
    }

    /// An attribute of the event reference of the state.
    fn add_event_ref_attr(state: &CurrentState, attr_type: i32, value: String) {
        let mut attr = Attribute::new();
        attr.r#type = AttributeType::from_value(attr_type);
        attr.value = value;
        if let Some(event_ref) = &state.event_ref {
            event_ref.borrow_mut().add_attribute(attr);
        }
    }

    /// `__event_age`.
    pub fn event_age(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_event_ref_attr(state, AttributeType::AGE, line.data.to_str());
        Ok(())
    }

    /// `__event_husb`.
    pub fn event_husb(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        loop {
            let mut line = self.get_next_line()?;
            if self.level_is_finished(&line, state.level + 1) {
                break;
            } else if line.token == TOKEN_AGE {
                Self::add_event_ref_attr(state, AttributeType::FATHER_AGE, line.data.to_str());
            } else if says_private(&line) {
                Self::mark_last_age(state);
            } else if let Some(event_ref) = state.event_ref.clone()
                && self.own_detail_of_last(&line, &Obj::EventRef(event_ref), state)?
            {
            } else if line.token == TOKEN_WIFE {
                self.event_wife(&mut line, state)?;
                break;
            }
        }
        Ok(())
    }

    /// `__event_wife`.
    pub fn event_wife(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        loop {
            let mut line = self.get_next_line()?;
            if self.level_is_finished(&line, state.level + 1) {
                break;
            } else if line.token == TOKEN_AGE {
                Self::add_event_ref_attr(state, AttributeType::MOTHER_AGE, line.data.to_str());
            } else if says_private(&line) {
                Self::mark_last_age(state);
            } else if let Some(event_ref) = state.event_ref.clone()
                && self.own_detail_of_last(&line, &Obj::EventRef(event_ref), state)?
            {
            } else if line.token == TOKEN_HUSB {
                self.event_husb(&mut line, state)?;
                break;
            }
        }
        Ok(())
    }

    /// `__event_agnc`.
    pub fn event_agnc(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_event_attr(
            state,
            AttributeType::from_value(AttributeType::AGENCY),
            line.data.to_str(),
        );
        Ok(())
    }

    /// `__event_time`.
    pub fn event_time(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if state.event.is_some() {
            Self::add_event_attr(
                state,
                AttributeType::from_value(AttributeType::TIME),
                line.data.to_str(),
            );
        }
        Ok(())
    }

    /// `__event_witness`.
    pub fn event_witness(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        if data.starts_with('@') {
            let pid = self.pid(&data)?;
            let mut wit = self.find_or_create_person(&pid)?;
            let mut event_ref = EventRef::new();
            event_ref.set_reference_handle(Self::event(state).borrow().handle.clone());
            loop {
                let line = self.get_next_line()?;
                if self.level_is_finished(&line, state.level + 1) {
                    break;
                } else if line.token == TOKEN_TYPE {
                    let text = line.data.to_str();
                    let role = if text == "WITNESS_OF_MARRIAGE" {
                        EventRoleType::from_value(EventRoleType::WITNESS)
                    } else {
                        EventRoleType::from_tuple(Some((EventRoleType::CUSTOM, Some(&text))))
                    };
                    event_ref.set_role(role);
                }
            }
            wit.add_event_ref(event_ref);
            self.dbase.commit_person(&mut wit, &mut self.trans, None);
        } else {
            Self::add_event_attr(
                state,
                AttributeType::from_value(AttributeType::WITNESS),
                data,
            );
        }
        Ok(())
    }

    /// `__person_adopt_famc`.
    pub fn person_adopt_famc(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let gid = self.fid(&line.data.to_str())?;
        let handle = self.find_family_handle(&gid);
        let mut family = self.find_or_create_family(&gid)?;
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.mrel = Some(ChildRefType::from_value(ChildRefType::BIRTH));
        sub_state.frel = Some(ChildRefType::from_value(ChildRefType::BIRTH));
        self.parse_level(&mut sub_state, Tbl::ParsePersonAdopt, Self::undefined)?;
        state.msg += &sub_state.msg;
        let adopt = ChildRefType::from_value(ChildRefType::ADOPTED);
        let mut mrel = sub_state.mrel.unwrap_or_else(|| adopt.clone());
        let mut frel = sub_state.frel.unwrap_or_else(|| adopt.clone());
        if mrel.value() == ChildRefType::BIRTH && frel.value() == ChildRefType::BIRTH {
            mrel = adopt.clone();
            frel = adopt;
        }
        let person = state
            .person
            .clone()
            .unwrap_or_else(|| shared(saga_model::person::Person::new()));
        person.borrow_mut().add_parent_family_handle(handle);
        let person_handle = person.borrow().handle.clone();
        match family
            .child_ref_list
            .iter_mut()
            .find(|r| r.get_reference_handle() == person_handle.as_ref())
        {
            Some(r) => {
                r.set_father_relation(frel);
                r.set_mother_relation(mrel);
            }
            None => {
                let mut r = ChildRef::new();
                r.set_reference_handle(person_handle);
                r.set_father_relation(frel);
                r.set_mother_relation(mrel);
                family.add_child_ref(r);
                self.dbase.commit_family(&mut family, &mut self.trans, None);
            }
        }
        Ok(())
    }

    /// `__person_adopt_famc_adopt`.
    pub fn person_adopt_famc_adopt(
        &mut self,
        line: &mut GedLine,
        state: &mut CurrentState,
    ) -> PResult {
        let data = line.data.to_str();
        let adopt = || Some(ChildRefType::from_value(ChildRefType::ADOPTED));
        match py_strip(&data) {
            "HUSB" => state.frel = adopt(),
            "WIFE" => state.mrel = adopt(),
            _ => {
                state.mrel = adopt();
                state.frel = adopt();
            }
        }
        Ok(())
    }

    /// `__person_birth_famc`.
    pub fn person_birth_famc(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let fid = self.fid(&line.data.to_str())?;
        let handle = self.find_family_handle(&fid);
        let person = state
            .person
            .clone()
            .unwrap_or_else(|| shared(saga_model::person::Person::new()));
        person.borrow_mut().add_parent_family_handle(handle.clone());
        let birth = ChildRefType::from_value(ChildRefType::BIRTH);
        let (mut family, _new) = self
            .dbase
            .find_family_from_handle(&handle, &mut self.trans)?;
        let person_handle = person.borrow().handle.clone();
        match family
            .child_ref_list
            .iter_mut()
            .find(|r| r.get_reference_handle() == person_handle.as_ref())
        {
            Some(r) => {
                r.set_father_relation(birth.clone());
                r.set_mother_relation(birth);
            }
            None => {
                let mut r = ChildRef::new();
                r.set_reference_handle(person_handle);
                r.set_father_relation(birth.clone());
                r.set_mother_relation(birth);
                family.add_child_ref(r);
                self.dbase.commit_family(&mut family, &mut self.trans, None);
            }
        }
        Ok(())
    }

    /// The address of the state.
    fn state_addr(state: &CurrentState) -> Shared<saga_model::address::Address> {
        state
            .addr
            .clone()
            .unwrap_or_else(|| shared(saga_model::address::Address::new()))
    }

    /// `__address_date`.
    pub fn address_date(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let GedData::Date(date) = &line.data {
            Self::state_addr(state)
                .borrow_mut()
                .set_date_object(date.clone());
        }
        Ok(())
    }

    /// `__address_adr1`.
    pub fn address_adr1(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let addr = Self::state_addr(state);
        if !addr.borrow().get_street().is_empty() {
            self.add_msg(&tr("Warn: ADDR overwritten"), Some(line), Some(state));
        }
        addr.borrow_mut().set_street(line.data.to_str());
        Ok(())
    }

    /// `__address_adr2`.
    pub fn address_adr2(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_addr(state)
            .borrow_mut()
            .set_locality(line.data.to_str());
        Ok(())
    }

    /// `__address_city`.
    pub fn address_city(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_addr(state)
            .borrow_mut()
            .set_city(line.data.to_str());
        Ok(())
    }

    /// `__address_state`.
    pub fn address_state(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_addr(state)
            .borrow_mut()
            .set_state(line.data.to_str());
        Ok(())
    }

    /// `__address_post`.
    pub fn address_post(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_addr(state)
            .borrow_mut()
            .set_postal_code(line.data.to_str());
        Ok(())
    }

    /// `__address_country`.
    pub fn address_country(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_addr(state)
            .borrow_mut()
            .set_country(line.data.to_str());
        Ok(())
    }

    /// `__address_sour`.
    pub fn address_sour(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        Self::state_addr(state)
            .borrow_mut()
            .add_citation(citation_handle);
        Ok(())
    }

    /// `__address_note`.
    pub fn address_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Address(Self::state_addr(state));
        self.parse_note(line, &obj, state)
    }

    /// The location of the state, created when missing.
    fn state_location(state: &mut CurrentState) -> LocObj {
        state
            .location
            .get_or_insert_with(|| LocObj::Location(shared(Location::new())))
            .clone()
    }

    /// `__location_adr1`.
    pub fn location_adr1(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let loc = Self::state_location(state);
        if !loc.with(|l| l.get_street().is_empty()) {
            self.add_msg(&tr("Warn: ADDR overwritten"), Some(line), Some(state));
        }
        loc.with(|l| l.set_street(line.data.to_str()));
        Ok(())
    }

    /// `__location_adr2`.
    pub fn location_adr2(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_location(state).with(|l| l.set_locality(line.data.to_str()));
        Ok(())
    }

    /// `__location_city`.
    pub fn location_city(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_location(state).with(|l| l.set_city(line.data.to_str()));
        Ok(())
    }

    /// `__location_stae`.
    pub fn location_stae(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_location(state).with(|l| l.set_state(line.data.to_str()));
        Ok(())
    }

    /// `__location_post`.
    pub fn location_post(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_location(state).with(|l| l.set_postal_code(line.data.to_str()));
        Ok(())
    }

    /// `__location_ctry`.
    pub fn location_ctry(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_location(state).with(|l| l.set_country(line.data.to_str()));
        Ok(())
    }

    /// `__location_phone`.
    pub fn location_phone(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::state_location(state).with(|l| l.set_phone(line.data.to_str()));
        Ok(())
    }

    /// `__location_note`.
    pub fn location_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if state.event.is_some() {
            let obj = Obj::Place(Self::state_place(state));
            self.parse_note(line, &obj, state)
        } else {
            self.not_recognized(line, state)
        }
    }
}
