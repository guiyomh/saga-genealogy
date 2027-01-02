//! Port of the helpers of `GedcomParser` in gramps/plugins/lib/libgedcom.py that several records share: names, sources, notes, change dates, events, photos, temples, default source and tag, and the submitter.

use saga_db::dbconst::ObjKey;
use std::sync::LazyLock;

use regex::Regex;
use saga_calc::lds::TEMPLES;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::refbase::RefBase;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_model::tableobj::TableObject;

use super::dispatch::Tbl;
use super::lexer::{GedData, GedLine, NAME_RE, SURNAME_RE, get};
use super::parser::{GedcomParser, PResult};
use super::state::{CurrentState, LocObj, Obj, shared};
use super::tables::*;
use crate::pyconv::py_strip;
use crate::tr;

/// `time.strptime` of `%d %m %Y` and an optional `%H:%M:%S` or `%H:%M`, then `time.mktime` in UTC: the seconds, or `None` for a `ValueError`.
pub(super) fn strptime_mktime(day: i64, month: i64, year: i64, tstr: Option<&str>) -> Option<i64> {
    static HMS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(2[0-3]|[0-1]\d|\d):([0-5]\d|\d):(6[0-1]|[0-5]\d|\d)$")
            .unwrap_or_else(|e| panic!("{e}"))
    });
    static HM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(2[0-3]|[0-1]\d|\d):([0-5]\d|\d)$").unwrap_or_else(|e| panic!("{e}"))
    });
    // `%d` takes 1 to 31, `%m` 1 to 12, `%Y` four digits; the date must exist.
    if !(1..=31).contains(&day) || !(1..=12).contains(&month) || !(1000..=9999).contains(&year) {
        return None;
    }
    let days_in_month = match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day > days_in_month {
        return None;
    }
    let (h, m, s) = match tstr {
        Some(t) => {
            if let Some(c) = HMS.captures(t) {
                (
                    c[1].parse::<i64>().ok()?,
                    c[2].parse::<i64>().ok()?,
                    c[3].parse::<i64>().ok()?,
                )
            } else {
                let c = HM.captures(t)?;
                (c[1].parse::<i64>().ok()?, c[2].parse::<i64>().ok()?, 0)
            }
        }
        None => (0, 0, 0),
    };
    // Days from 1970-01-01 (proleptic Gregorian).
    let (y, mo) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * mo + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + h * 3600 + m * 60 + s)
}

impl GedcomParser<'_> {
    /// `__parse_name_personal`.
    pub fn parse_name_personal(text: &str) -> Name {
        let mut name = Name::new();
        if let Some(groups) = super::lexer::groups(&SURNAME_RE, text) {
            name.set_first_name(py_strip(groups[1].as_deref().unwrap_or("")).to_owned());
            let mut surn = Surname::new();
            surn.set_surname(py_strip(groups[0].as_deref().unwrap_or("")).to_owned());
            surn.set_primary(true);
            name.set_surname_list(vec![surn]);
        } else {
            // A group that did not take part is `None`, whose `strip` raises: the `except` then sets the first name, and keeps what was set before.
            match super::lexer::groups(&NAME_RE, text) {
                Some(names) => {
                    let Some(first) = names[0].as_deref() else {
                        name.set_first_name(py_strip(text).to_owned());
                        return name;
                    };
                    name.set_first_name(py_strip(first).to_owned());
                    let Some(surname) = names[2].as_deref() else {
                        name.set_first_name(py_strip(text).to_owned());
                        return name;
                    };
                    let mut surn = Surname::new();
                    surn.set_surname(py_strip(surname).to_owned());
                    surn.set_primary(true);
                    name.set_surname_list(vec![surn]);
                    match names[4].as_deref() {
                        Some(suffix) => name.set_suffix(py_strip(suffix).to_owned()),
                        None => name.set_first_name(py_strip(text).to_owned()),
                    }
                }
                None => name.set_first_name(py_strip(text).to_owned()),
            }
        }
        name
    }

    /// `handle_source`: a citation of the source of the line, with its subordinate lines; its handle.
    pub fn handle_source(
        &mut self,
        line: &GedLine,
        level: i64,
        state: &mut CurrentState,
    ) -> PResult<String> {
        let data = line.data.to_str();
        let mut src;
        if !data.is_empty() && !data.starts_with('@') {
            let title = data.clone();
            let fresh = saga_db::id::create_id();
            let handle = self.inline_srcs.get(&title).cloned().unwrap_or(fresh);
            src = Source::new();
            src.set_handle(Some(handle.clone()));
            let sid = self.sid("")?;
            src.set_saga_id(Some(sid));
            self.inline_srcs.insert(title, handle);
        } else {
            let sid = self.sid(&data)?;
            src = self.find_or_create_source(&sid)?;
            if src.get_title().is_empty() {
                src.set_title(data.clone());
            }
        }
        self.dbase.commit_source(&mut src, &mut self.trans, None);
        let citation = shared(Citation::new());
        let src_handle = src.handle.clone().unwrap_or_default();
        self.parse_source_reference(&citation, level, &src_handle, state)?;
        let mut citation = citation.borrow().clone();
        citation.set_reference_handle(Some(src_handle));
        self.dbase
            .add_citation(&mut citation, &mut self.trans, true)?;
        Ok(citation.handle.unwrap_or_default())
    }

    /// `__parse_source_reference`.
    pub fn parse_source_reference(
        &mut self,
        citation: &super::state::Shared<Citation>,
        level: i64,
        handle: &str,
        state: &mut CurrentState,
    ) -> PResult {
        let mut sub_state = CurrentState::new(level + 1);
        sub_state.citation = Some(citation.clone());
        sub_state.handle = Some(handle.to_owned());
        self.parse_level(&mut sub_state, Tbl::CitationParseTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        Ok(())
    }

    /// `__parse_change`: the change date of `obj`.
    pub fn parse_change(
        &mut self,
        _line: &GedLine,
        obj: &Obj,
        level: i64,
        state: &mut CurrentState,
    ) -> PResult {
        let mut tstr: Option<String> = None;
        let mut dobj: Option<saga_date::date::Date> = None;
        loop {
            let mut line = self.get_next_line()?;
            if self.level_is_finished(&line, level) {
                break;
            } else if line.token == TOKEN_TIME {
                tstr = Some(line.data.to_str());
            } else if line.token == TOKEN_DATE {
                dobj = match &line.data {
                    GedData::Date(d) => Some(d.clone()),
                    _ => None,
                };
            } else if line.token == TOKEN_NOTE || line.token == TOKEN_RNOTE {
                self.ignore(&mut line, state)?;
            } else {
                self.not_recognized(&mut line, state)?;
            }
        }
        if let Some(dobj) = dobj {
            let tstr = tstr.filter(|t| !t.is_empty());
            if let Some(val) = strptime_mktime(
                dobj.get_day(),
                dobj.get_month(),
                dobj.get_year(),
                tstr.as_deref(),
            ) {
                obj.set_change(val);
            }
        }
        Ok(())
    }

    /// `__do_refn`.
    pub fn do_refn(&mut self, line: &GedLine, state: &mut CurrentState, obj: &Obj) -> PResult {
        let mut attr = Attribute::new();
        attr.r#type = AttributeType::from_string(&line.token_text);
        attr.value = line.data.to_str();
        state.private = false;
        let attr = shared(attr);
        state.own.details = Some(Obj::Attribute(attr.clone()));
        let sub = self.chk_subordinate(state.level + 1, state, TOKEN_TYPE)?;
        state.own.details = None;
        let mut attr = attr.borrow().clone();
        attr.private = std::mem::take(&mut state.private);
        if let Some(sub) = sub {
            let mut new_note = Note::new(&sub.data.to_str());
            let nid = self.nid("")?;
            new_note.set_saga_id(Some(nid));
            new_note.set_handle(Some(saga_db::id::create_id()));
            new_note.set_type(NoteType::from_string("REFN-TYPE"));
            let change = new_note.change;
            self.dbase
                .commit_note(&mut new_note, &mut self.trans, Some(change as f64));
            attr.add_note(new_note.handle.clone().unwrap_or_default());
        }
        obj.push_attribute(attr);
        Ok(())
    }

    /// `__build_event_pair`: a new event of `event_type` with its subordinate lines, and the reference to it.
    pub fn build_event_pair(
        &mut self,
        state: &mut CurrentState,
        event_type: EventType,
        event_map: Tbl,
        description: &str,
    ) -> PResult<EventRef> {
        let mut event = Event::new();
        let event_ref = shared(EventRef::new());
        event.set_saga_id(Some(self.emapper.find_next()?));
        event.set_type(event_type);
        if !description.is_empty() && description != "Y" {
            event.set_description(description.to_owned());
        }
        self.dbase.add_event(&mut event, &mut self.trans, true)?;
        let event = shared(event);
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.event_ref = Some(event_ref.clone());
        sub_state.event = Some(event.clone());
        sub_state.person = state.person.clone();
        sub_state.pf = Some(self.place_parser.clone());
        self.parse_level(&mut sub_state, event_map, Self::undefined)?;
        {
            let mut e = event.borrow_mut();
            if description == "Y"
                && e.date.is_empty()
                && e.r#type.value() == EventType::BIRTH
                && e.place.is_empty()
            {
                e.set_description(tr("No Date Information"));
            }
        }
        state.msg += &sub_state.msg;
        let mut event = event.borrow().clone();
        self.add_place(&mut event, &sub_state)?;
        self.dbase.commit_event(&mut event, &mut self.trans, None);
        let mut event_ref = event_ref.borrow().clone();
        event_ref.set_reference_handle(event.handle.clone());
        Ok(event_ref)
    }

    /// `__build_family_event_pair`.
    pub fn build_family_event_pair(
        &mut self,
        state: &mut CurrentState,
        event_type: EventType,
        event_map: Tbl,
        description: &str,
    ) -> PResult<EventRef> {
        let mut event = Event::new();
        let event_ref = shared(EventRef::new());
        event.set_saga_id(Some(self.emapper.find_next()?));
        event.set_type(event_type);
        if !description.is_empty() && description != "Y" {
            event.set_description(description.to_owned());
        }
        self.dbase.add_event(&mut event, &mut self.trans, true)?;
        let event = shared(event);
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.family = state.family.clone();
        sub_state.event = Some(event.clone());
        sub_state.event_ref = Some(event_ref.clone());
        sub_state.pf = Some(self.place_parser.clone());
        self.parse_level(&mut sub_state, event_map, Self::undefined)?;
        state.msg += &sub_state.msg;
        let mut event = event.borrow().clone();
        self.add_place(&mut event, &sub_state)?;
        self.dbase.commit_event(&mut event, &mut self.trans, None);
        let mut event_ref = event_ref.borrow().clone();
        event_ref.set_reference_handle(event.handle.clone());
        Ok(event_ref)
    }

    /// `__do_photo`: move the primary photo first in the person's media.
    pub fn do_photo(&mut self, state: &CurrentState) -> PResult {
        let handle = if state.photo.starts_with('@') {
            let saga_id = self.oid(&state.photo.clone())?;
            self.find_media_handle(&saga_id)
        } else if !state.photo.is_empty() {
            state.photo.clone()
        } else {
            return Ok(());
        };
        let Some(person) = &state.person else {
            return Ok(());
        };
        let mut person = person.borrow_mut();
        let list = person.media_list_mut();
        if let Some(pos) = list.iter().position(|mref| {
            mref.get_reference_handle().map(String::as_str) == Some(handle.as_str())
        }) {
            let mref = list.remove(pos);
            list.insert(0, mref);
            return Ok(());
        }
        let mut mref = MediaRef::new();
        mref.set_reference_handle(Some(handle));
        list.insert(0, mref);
        Ok(())
    }

    /// `__extract_temple`.
    pub fn extract_temple(&mut self, line: &GedLine) -> String {
        let get_code = |code: &str| -> Option<String> {
            if TEMPLES.is_valid_code(code) {
                Some(code.to_owned())
            } else if TEMPLES.is_valid_name(code) {
                Some(TEMPLES.code(code))
            } else {
                None
            }
        };
        let data = line.data.to_str();
        if let Some(code) = get_code(&data).filter(|c| !c.is_empty()) {
            return code;
        }
        let first = data.split_whitespace().next().unwrap_or("");
        if let Some(code) = get_code(first).filter(|c| !c.is_empty()) {
            return code;
        }
        self.add_msg(&tr("Invalid temple code"), Some(line), None);
        data
    }

    /// `__add_default_source`.
    pub fn add_default_source(&mut self, obj: &Obj) -> PResult {
        if self.use_def_src && obj.citation_count() == 0 {
            let mut citation = Citation::new();
            citation.set_reference_handle(self.def_src.as_ref().and_then(|s| s.handle.clone()));
            self.dbase
                .add_citation(&mut citation, &mut self.trans, true)?;
            obj.add_citation(citation.handle.as_deref().unwrap_or(""));
        }
        Ok(())
    }

    /// `__add_default_tag`.
    pub fn add_default_tag(&self, obj: &Obj) {
        if let Some(tag) = &self.default_tag {
            obj.add_tag(tag.handle.as_deref().unwrap_or(""));
        }
    }

    /// `__parse_note`: a note of `obj`, inline or by reference.
    pub fn parse_note(&mut self, line: &GedLine, obj: &Obj, state: &mut CurrentState) -> PResult {
        let note_type = get(OBJ_NOTETYPE, obj.class_name()).unwrap_or(NoteType::GENERAL);
        if line.token == TOKEN_RNOTE {
            let nid = self.nid(&line.data.to_str())?;
            let handle = self.find_note_handle(&nid);
            obj.add_note(&handle);
            self.note_type_map.insert(handle, note_type);
        } else if line.data.to_str().is_empty() {
            self.add_msg(&tr("Empty note ignored"), Some(line), Some(state));
            self.skip_subordinate_levels(line.level + 1, state)?;
        } else {
            let mut new_note = Note::new(&line.data.to_str());
            let nid = self.nid("")?;
            new_note.set_saga_id(Some(nid));
            new_note.set_handle(Some(saga_db::id::create_id()));
            new_note.set_type(NoteType::from_value(note_type));
            let new_note = shared(new_note);
            let mut sub_state = CurrentState::new(state.level + 1);
            sub_state.note = Some(new_note.clone());
            self.parse_level(&mut sub_state, Tbl::NoteParseTbl, Self::undefined)?;
            state.msg += &sub_state.msg;
            let note_obj = Obj::Note(new_note.clone());
            self.add_default_tag(&note_obj);
            let mut new_note = new_note.borrow().clone();
            let change = new_note.change;
            self.dbase
                .commit_note(&mut new_note, &mut self.trans, Some(change as f64));
            obj.add_note(new_note.handle.as_deref().unwrap_or(""));
        }
        Ok(())
    }

    /// `__parse_inline_note`: a level 0 `NOTE` record.
    pub fn parse_inline_note(&mut self, line: &GedLine, level: i64) -> PResult {
        let mut state = CurrentState::new(1);
        let data = line.data.to_str();
        if data.is_empty()
            && !self
                .nid_map
                .map()
                .contains_key(&super::state::IdMapper::clean(&line.token_text))
        {
            self.add_msg(&tr("Empty note ignored"), Some(line), None);
            self.skip_subordinate_levels(level, &mut state)?;
        } else {
            let gid = self.record_id(line, ObjKey::Note)?;
            let handle = self.find_note_handle(&gid);
            let mut new_note = Note::new(&data);
            new_note.set_handle(Some(handle.clone()));
            new_note.set_saga_id(Some(gid));
            if let Some(t) = self.note_type_map.get(&handle) {
                new_note.set_type(NoteType::from_value(*t));
            }
            let new_note = shared(new_note);
            let mut sub_state = CurrentState::new(state.level);
            sub_state.note = Some(new_note.clone());
            self.parse_level(&mut sub_state, Tbl::NoteParseTbl, Self::undefined)?;
            state.msg += &sub_state.msg;
            let mut new_note = new_note.borrow().clone();
            let change = new_note.change;
            self.dbase
                .commit_note(&mut new_note, &mut self.trans, Some(change as f64));
            self.own_text_is_note(&new_note)?;
            let record = tr("NOTE Gramps ID %s").replacen(
                "%s",
                new_note.saga_id.as_deref().unwrap_or(""),
                1,
            );
            self.check_msgs(&record, &state, None)?;
        }
        Ok(())
    }

    /// `__note_chan`.
    pub fn note_chan(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(note) = state.note.clone() {
            self.parse_change(line, &Obj::Note(note), state.level + 1, state)?;
        }
        Ok(())
    }

    /// `__optional_note`.
    pub fn optional_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        match state.obj.clone() {
            Some(obj) => self.parse_note(line, &obj, state),
            None => Ok(()),
        }
    }

    /// `__subm_name`.
    pub fn subm_name(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(res) = &state.res {
            res.borrow_mut().set_name(line.data.to_str());
        }
        Ok(())
    }

    /// `__subm_addr`.
    pub fn subm_addr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        use saga_model::locationbase::LocationBase;
        let Some(res) = state.res.clone() else {
            return Ok(());
        };
        let free_form = line.data.to_str();
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.location = Some(LocObj::Researcher(res.clone()));
        self.parse_level(&mut sub_state, Tbl::ParseLocTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        let mut r = res.borrow().clone();
        self.merge_address(&free_form, &mut r, line, state);
        let street = r.get_street().to_owned();
        r.set_address(street);
        *res.borrow_mut() = r;
        Ok(())
    }

    /// `__subm_phon`.
    pub fn subm_phon(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        use saga_model::locationbase::LocationBase;
        let Some(res) = state.res.clone() else {
            return Ok(());
        };
        if !res.borrow().get_phone().is_empty() {
            self.add_msg(
                &tr("Only one phone number supported"),
                Some(line),
                Some(state),
            );
        } else {
            res.borrow_mut().set_phone(line.data.to_str());
        }
        Ok(())
    }

    /// `__subm_email`.
    pub fn subm_email(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(res) = &state.res
            && res.borrow().get_email().is_empty()
        {
            res.borrow_mut().set_email(line.data.to_str());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_dates_as_strptime() {
        assert_eq!(strptime_mktime(1, 1, 1970, None), Some(0));
        assert_eq!(
            strptime_mktime(2, 1, 1970, Some("1:02:03")),
            Some(86400 + 3723)
        );
        assert_eq!(
            strptime_mktime(2, 1, 1970, Some("10:20")),
            Some(86400 + 37200)
        );
        assert_eq!(strptime_mktime(31, 2, 2000, None), None);
        assert_eq!(strptime_mktime(29, 2, 2000, None), Some(951782400));
        assert_eq!(strptime_mktime(0, 2, 2000, None), None);
        assert_eq!(strptime_mktime(1, 2, 2000, Some("25:00")), None);
    }

    #[test]
    fn name_personal_as_gramps() {
        let name = GedcomParser::parse_name_personal("John /Doe/ Jr");
        assert_eq!(name.first_name, "John");
        assert_eq!(name.surname_list[0].surname, "Doe");
        assert_eq!(name.suffix, "Jr");
        let name = GedcomParser::parse_name_personal("John");
        assert_eq!(name.first_name, "John");
        assert!(name.surname_list.is_empty());
    }
}
