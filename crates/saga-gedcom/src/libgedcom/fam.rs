//! Port of the FAM record of `GedcomParser` in gramps/plugins/lib/libgedcom.py (`__parse_fam`, the `__family_*` handlers) and of the media links (`__obje`, `__media_ref_*`).

use saga_db::dbconst::ObjKey;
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
use saga_model::familyreltype::FamilyRelType;
use saga_model::ldsord::LdsOrd;
use saga_model::ldsordbase::LdsOrdBase;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::refbase::RefBase;
use saga_model::sagatype::SagaType;
use saga_model::srcmediatype::SourceMediaType;
use saga_model::tableobj::TableObject;
use saga_model::url::Url;
use saga_model::urltype::UrlType;

use super::dispatch::Tbl;
use super::lexer::{GedData, GedLine, get};
use super::parser::{GedcomParser, PResult};
use super::state::{CurrentState, Obj, PlaceParser, Shared, shared};
use super::tables::*;
use crate::tr;

/// `urllib.parse.urlparse(url).scheme`.
pub(super) fn url_scheme(url: &str) -> String {
    let Some(i) = url.find(':') else {
        return String::new();
    };
    let scheme = &url[..i];
    let mut chars = scheme.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() => {}
        _ => return String::new(),
    }
    if scheme
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    {
        scheme.to_lowercase()
    } else {
        String::new()
    }
}

/// `MEDIA_MAP.get(text.lower(), (SourceMediaType.CUSTOM, text))` as a `SourceMediaType`.
pub(super) fn media_type(text: &str) -> SourceMediaType {
    match get(MEDIA_MAP, text.to_lowercase().as_str()) {
        Some(value) => SourceMediaType::from_value(value),
        None => SourceMediaType::from_tuple(Some((SourceMediaType::CUSTOM, Some(text)))),
    }
}

/// The mime type of a media path: `mimetypes.guess_type`, else the form.
pub(super) fn mime_type_of(path: &str, form: &str) -> String {
    let full_path = saga_db::file::abspath(path);
    if let Some(value) = crate::mimetypes::guess_type(&full_path) {
        value.to_owned()
    } else if form.contains('/') {
        form.to_owned()
    } else {
        crate::mimetypes::types_map(&format!(".{form}"))
            .map(str::to_owned)
            .unwrap_or_else(|| tr("unknown"))
    }
}

impl GedcomParser<'_> {
    /// The family of the state.
    fn family(state: &CurrentState) -> Shared<saga_model::family::Family> {
        state
            .family
            .clone()
            .unwrap_or_else(|| shared(saga_model::family::Family::new()))
    }

    /// `__parse_fam`.
    pub fn parse_fam(&mut self, line: &GedLine) -> PResult {
        let gid = self.record_id(line, ObjKey::Family)?;
        let family = shared(self.find_or_create_family(&gid)?);
        let mut state = CurrentState::new(1);
        state.family = Some(family.clone());
        state.child_ref_count = 0;
        self.parse_level(&mut state, Tbl::FamilyFunc, Self::family_even)?;
        if let Some(addr) = state.addr.clone() {
            let addr = addr.borrow().clone();
            let (father, mother, children) = {
                let f = family.borrow();
                (
                    f.get_father_handle().cloned(),
                    f.get_mother_handle().cloned(),
                    f.get_child_ref_list()
                        .iter()
                        .filter_map(|r| r.r#ref.clone())
                        .collect::<Vec<_>>(),
                )
            };
            for handle in [father, mother].into_iter().flatten().chain(children) {
                if let Ok(mut person) = self.dbase.get_person_from_handle(&handle) {
                    person.add_address(addr.clone());
                    self.dbase.commit_person(&mut person, &mut self.trans, None);
                }
            }
        }
        if let Some(relation) = state.own.relation.take() {
            family.borrow_mut().r#type = relation;
        }
        let obj = Obj::Family(family.clone());
        self.add_default_source(&obj)?;
        self.add_default_tag(&obj);
        let record = tr("FAM (family) Gramps ID %s").replacen(
            "%s",
            family.borrow().saga_id.as_deref().unwrap_or(""),
            1,
        );
        self.check_msgs(&record, &state, Some(&obj))?;
        let mut family = family.borrow().clone();
        let change = family.change;
        self.dbase
            .commit_family(&mut family, &mut self.trans, Some(change as f64));
        Ok(())
    }

    /// `__family_husb`.
    pub fn family_husb(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let pid = self.pid(&line.data.to_str())?;
        let handle = self.find_person_handle(&pid);
        Self::family(state)
            .borrow_mut()
            .set_father_handle(Some(handle));
        Ok(())
    }

    /// `__family_wife`.
    pub fn family_wife(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let pid = self.pid(&line.data.to_str())?;
        let handle = self.find_person_handle(&pid);
        Self::family(state)
            .borrow_mut()
            .set_mother_handle(Some(handle));
        Ok(())
    }

    /// `__family_std_event`: a family event of a type Gramps knows, built by the lexer.
    pub fn family_std_event(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let GedData::Event(event) = &line.data else {
            return Ok(());
        };
        let mut event = (**event).clone();
        event.set_saga_id(Some(self.emapper.find_next()?));
        let mut event_ref = EventRef::new();
        event_ref.set_role(EventRoleType::from_value(EventRoleType::FAMILY));
        let event_ref = shared(event_ref);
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
        if event.r#type.value() == EventType::MARRIAGE {
            let descr = event.get_description().to_owned();
            let family = Self::family(state);
            let mut f = family.borrow_mut();
            if descr == "Civil Union" {
                f.r#type = FamilyRelType::from_value(FamilyRelType::CIVIL_UNION);
                event.set_description(String::new());
            } else if descr == "Unmarried" {
                f.r#type = FamilyRelType::from_value(FamilyRelType::UNMARRIED);
                event.set_description(String::new());
            } else {
                f.r#type = FamilyRelType::from_value(FamilyRelType::MARRIED);
            }
            if descr == "Y" {
                event.set_description(String::new());
            }
        }
        self.dbase.commit_event(&mut event, &mut self.trans, None);
        let mut event_ref = event_ref.borrow().clone();
        event_ref.set_reference_handle(event.handle.clone());
        Self::family(state).borrow_mut().add_event_ref(event_ref);
        Ok(())
    }

    /// `__family_even`: a custom family event of the tag.
    pub fn family_even(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let cust_tag = get(CUSTOMEVENTTAGS, line.token_text.as_str())
            .map(tr)
            .unwrap_or_else(|| line.token_text.clone());
        let cust_type = EventType::from_tuple(Some((EventType::CUSTOM, Some(&cust_tag))));
        let mut event = saga_model::event::Event::new();
        let mut event_ref = EventRef::new();
        event_ref.set_role(EventRoleType::from_value(EventRoleType::FAMILY));
        let event_ref = shared(event_ref);
        event.set_saga_id(Some(self.emapper.find_next()?));
        event.set_type(cust_type);
        let data = line.data.to_str();
        if !data.is_empty() && data != "Y" {
            event.set_description(data);
        }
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
        Self::family(state).borrow_mut().add_event_ref(event_ref);
        Ok(())
    }

    /// `__family_chil`.
    pub fn family_chil(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let family = Self::family(state);
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.family = Some(family.clone());
        sub_state.mrel = None;
        sub_state.frel = None;
        self.parse_level(&mut sub_state, Tbl::FamilyRelTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        let pid = self.pid(&line.data.to_str())?;
        let child = self.find_or_create_person(&pid)?;
        let mut f = family.borrow_mut();
        let found = f
            .child_ref_list
            .iter()
            .position(|r| r.get_reference_handle() == child.handle.as_ref());
        match found {
            Some(index) => {
                let mut r = f.child_ref_list.remove(index);
                if let Some(frel) = &sub_state.frel {
                    r.set_father_relation(frel.clone());
                }
                if let Some(mrel) = &sub_state.mrel {
                    r.set_mother_relation(mrel.clone());
                }
                r.private |= sub_state.private;
                // `set_child_ref_order`.
                let at = (state.child_ref_count.max(0) as usize).min(f.child_ref_list.len());
                f.child_ref_list.insert(at, r);
                state.child_ref_count += 1;
            }
            None => {
                let mut r = ChildRef::new();
                r.set_reference_handle(child.handle.clone());
                r.private = sub_state.private;
                if let Some(frel) = &sub_state.frel {
                    r.set_father_relation(frel.clone());
                }
                if let Some(mrel) = &sub_state.mrel {
                    r.set_mother_relation(mrel.clone());
                }
                f.add_child_ref(r);
            }
        }
        Ok(())
    }

    /// `__family_slgs`.
    pub fn family_slgs(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let family = Self::family(state);
        let mut lds_ord = LdsOrd::new();
        lds_ord.set_type(LdsOrd::SEAL_TO_SPOUSE);
        let index = {
            let mut f = family.borrow_mut();
            f.lds_ord_list_mut().push(lds_ord.clone());
            f.lds_ord_list().len() - 1
        };
        let lds_ord = shared(lds_ord);
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.lds_ord = Some(lds_ord.clone());
        sub_state.place = None;
        sub_state.family = Some(family.clone());
        sub_state.place_fields = Some(shared(PlaceParser::new(None)));
        self.parse_level(&mut sub_state, Tbl::LdsParseTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        family.borrow_mut().lds_ord_list_mut()[index] = lds_ord.borrow().clone();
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

    /// `__family_source`.
    pub fn family_source(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        Self::family(state)
            .borrow_mut()
            .add_citation(citation_handle);
        Ok(())
    }

    /// `__family_object`.
    pub fn family_object(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Family(Self::family(state));
        self.obje(line, state, &obj)
    }

    /// `__family_comm`: Gramps adds the text itself as a note handle.
    pub fn family_comm(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::family(state)
            .borrow_mut()
            .add_note(line.data.to_str());
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__family_note`.
    pub fn family_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Family(Self::family(state));
        self.parse_note(line, &obj, state)
    }

    /// `__family_chan`.
    pub fn family_chan(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Family(Self::family(state));
        self.parse_change(line, &obj, state.level + 1, state)
    }

    /// `__family_attr`: an attribute built by the lexer.
    pub fn family_attr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let GedData::Attr(attr) = &line.data else {
            return Ok(());
        };
        let family = Self::family(state);
        let index = {
            let mut f = family.borrow_mut();
            f.add_attribute(attr.clone());
            f.attribute_list().len() - 1
        };
        let attr = shared(attr.clone());
        let mut sub_state = CurrentState::with_person(state.person.clone(), state.level + 1);
        sub_state.attr = Some(attr.clone());
        self.parse_level(&mut sub_state, Tbl::PersonAttrParseTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        family.borrow_mut().attribute_list_mut()[index] = attr.borrow().clone();
        Ok(())
    }

    /// `__family_refn`.
    pub fn family_refn(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Family(Self::family(state));
        self.do_refn(line, state, &obj)
    }

    /// `__family_cust_attr`.
    pub fn family_cust_attr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut attr = Attribute::new();
        attr.r#type = AttributeType::from_string(&line.token_text);
        attr.value = line.data.to_str();
        Self::family(state).borrow_mut().add_attribute(attr);
        Ok(())
    }

    /// `__obje`: a media link of `pri_obj`, by reference or inline.
    pub fn obje(&mut self, line: &GedLine, state: &mut CurrentState, pri_obj: &Obj) -> PResult {
        let data = line.data.to_str();
        if data.starts_with('@') {
            let saga_id = self.oid(&data)?;
            let handle = self.find_media_handle(&saga_id);
            state.private = false;
            let oref = shared(MediaRef::new());
            state.own.details = Some(Obj::MediaRef(oref.clone()));
            let primary = self.chk_subordinate(state.level + 1, state, TOKEN__PRIM)?;
            state.own.details = None;
            if primary.is_some_and(|sub| sub.data.to_str() == "Y") {
                state.photo = handle.clone();
            }
            let mut oref = oref.borrow().clone();
            oref.set_reference_handle(Some(handle));
            oref.private = std::mem::take(&mut state.private);
            pri_obj.add_media_reference(oref);
            return Ok(());
        }
        let media = shared(Media::new());
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.form = String::new();
        sub_state.attr = None;
        sub_state.filename = String::new();
        sub_state.title = String::new();
        sub_state.media = Some(media.clone());
        sub_state.prim = Some(String::new());
        self.parse_level(&mut sub_state, Tbl::MediaParseTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        if sub_state.filename.is_empty() {
            self.add_msg(&tr("Filename omitted"), Some(line), Some(state));
        }
        if sub_state.form == "url" {
            let mut url = Url::new();
            url.set_path(sub_state.filename.clone());
            url.set_description(sub_state.title.clone());
            let url_type = sub_state.own.url_type.take();
            url.set_type(url_type.unwrap_or_else(|| UrlType::from_value(UrlType::WEB_HOME)));
            url.private = sub_state.private;
            if !pri_obj.add_url(url) {
                let mut new_note = Note::new(&sub_state.filename);
                let nid = self.nid("")?;
                new_note.set_saga_id(Some(nid));
                new_note.set_handle(Some(saga_db::id::create_id()));
                new_note.set_type(NoteType::from_value(
                    get(OBJ_NOTETYPE, pri_obj.class_name()).unwrap_or(NoteType::GENERAL),
                ));
                new_note.private = sub_state.private;
                let change = new_note.change;
                self.dbase
                    .commit_note(&mut new_note, &mut self.trans, Some(change as f64));
                pri_obj.add_note(new_note.handle.as_deref().unwrap_or(""));
            }
            return Ok(());
        }
        let scheme = url_scheme(&sub_state.filename);
        let path = if !sub_state.filename.is_empty()
            && (scheme.is_empty() || scheme.chars().count() == 1 || scheme == "file")
        {
            let (valid, path) = self.find_file(&sub_state.filename, &self.dir_path.clone());
            if !valid {
                let msg = tr("Could not import %s").replacen("%s", &sub_state.filename, 1);
                self.add_msg(&msg, Some(line), Some(state));
            }
            path
        } else {
            sub_state.filename.clone()
        };
        let mut photo = match self.media_map.get(&path).cloned() {
            None => {
                let mut photo = Media::new();
                photo.set_path(&path);
                if !sub_state.title.is_empty() {
                    photo.set_description(sub_state.title.clone());
                } else {
                    photo.set_description(path.replace('\\', "/"));
                }
                photo.set_mime_type(mime_type_of(&path, &sub_state.form));
                if let Some(attr) = &sub_state.attr {
                    photo.attribute_list_mut().push(attr.borrow().clone());
                }
                self.dbase.add_media(&mut photo, &mut self.trans, true)?;
                self.media_map
                    .insert(path.clone(), photo.handle.clone().unwrap_or_default());
                photo
            }
            Some(handle) => self.dbase.get_media_from_handle(&handle)?,
        };
        for note in media.borrow().note_list.clone() {
            photo.add_note(note);
        }
        self.dbase.commit_media(&mut photo, &mut self.trans, None);
        if sub_state.prim.as_deref() == Some("Y") {
            state.photo = photo.handle.clone().unwrap_or_default();
        }
        let mut oref = MediaRef::new();
        oref.set_reference_handle(photo.handle.clone());
        oref.private = sub_state.private;
        pri_obj.add_media_reference(oref);
        Ok(())
    }

    /// `__media_ref_form`.
    pub fn media_ref_form(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.form = line.data.to_str().to_lowercase();
        Ok(())
    }

    /// `__media_ref_medi`.
    pub fn media_ref_medi(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut attr = Attribute::new();
        attr.r#type = AttributeType::from_string(&tr("Media-Type"));
        attr.value = media_type(&line.data.to_str()).string();
        state.attr = Some(shared(attr));
        Ok(())
    }

    /// `__media_ref_titl`.
    pub fn media_ref_titl(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.title = line.data.to_str();
        Ok(())
    }

    /// `__media_ref_file`.
    pub fn media_ref_file(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if !state.filename.is_empty() {
            self.add_msg(
                &tr("Multiple FILE in a single OBJE ignored"),
                Some(line),
                Some(state),
            );
            return self.skip_subordinate_levels(state.level + 1, state);
        }
        state.filename = line.data.to_str();
        Ok(())
    }

    /// `__media_ref_prim`.
    pub fn media_ref_prim(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.prim = Some(line.data.to_str());
        Ok(())
    }

    /// `__family_adopt`.
    pub fn family_adopt(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.frel = Some(ChildRefType::from_value(ChildRefType::ADOPTED));
        state.mrel = Some(ChildRefType::from_value(ChildRefType::ADOPTED));
        Ok(())
    }

    /// `__family_frel`.
    pub fn family_frel(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let key = crate::pyconv::py_strip(&line.data.to_str()).to_lowercase();
        state.frel = get(PEDIGREE_TYPES, key.as_str()).map(ChildRefType::from_value);
        Ok(())
    }

    /// `__family_mrel`.
    pub fn family_mrel(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let key = crate::pyconv::py_strip(&line.data.to_str()).to_lowercase();
        state.mrel = get(PEDIGREE_TYPES, key.as_str()).map(ChildRefType::from_value);
        Ok(())
    }

    /// `__family_stat`.
    pub fn family_stat(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.mrel = Some(ChildRefType::from_value(ChildRefType::BIRTH));
        state.frel = Some(ChildRefType::from_value(ChildRefType::BIRTH));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schemes_as_urlparse() {
        assert_eq!(url_scheme("http://x"), "http");
        assert_eq!(url_scheme("C:\\photos\\a.jpg"), "c");
        assert_eq!(url_scheme("photos/a.jpg"), "");
        assert_eq!(url_scheme("1a:b"), "");
    }
}
