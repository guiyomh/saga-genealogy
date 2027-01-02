//! Port of the SOUR, OBJE and REPO records of `GedcomParser` in gramps/plugins/lib/libgedcom.py, with the citations (`__citation_*`) and the attributes of a person (`__person_attr_*`).

use saga_db::dbconst::ObjKey;
use saga_model::addressbase::AddressBase;
use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::locationbase::LocationBase;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::refbase::RefBase;
use saga_model::reporef::RepoRef;
use saga_model::sagatype::SagaType;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcattrtype::SrcAttributeType;
use saga_model::srcmediatype::SourceMediaType;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::tableobj::TableObject;
use saga_model::url::Url;
use saga_model::urlbase::UrlBase;
use saga_model::urltype::UrlType;

use super::dispatch::Tbl;
use super::fam::{media_type, url_scheme};
use super::lexer::{GedData, GedLine, get};
use super::parser::{GedcomParser, PResult};
use super::state::{CurrentState, Obj, Shared, shared};
use super::tables::*;
use crate::pyconv::{py_int, py_strip};
use crate::tr;

/// A `SrcAttribute` of the type and value.
pub(super) fn src_attr(attr_type: &str, value: String) -> SrcAttribute {
    let mut sattr = SrcAttribute::new();
    sattr.r#type = SrcAttributeType::from_string(attr_type);
    sattr.value = value;
    sattr
}

impl GedcomParser<'_> {
    /// The citation of the state.
    fn citation(state: &CurrentState) -> Shared<saga_model::citation::Citation> {
        state
            .citation
            .clone()
            .unwrap_or_else(|| shared(saga_model::citation::Citation::new()))
    }

    /// The source of the state.
    fn source(state: &CurrentState) -> Shared<saga_model::src::Source> {
        state
            .source
            .clone()
            .unwrap_or_else(|| shared(saga_model::src::Source::new()))
    }

    /// The media of the state.
    fn media(state: &CurrentState) -> Shared<Media> {
        state.media.clone().unwrap_or_else(|| shared(Media::new()))
    }

    /// The repository of the state.
    fn repo(state: &CurrentState) -> Shared<saga_model::repo::Repository> {
        state
            .repo
            .clone()
            .unwrap_or_else(|| shared(saga_model::repo::Repository::new()))
    }

    /// A note of the text and type, added to the database: its handle.
    fn add_text_note(&mut self, text: &str, note_type: NoteType) -> PResult<String> {
        let mut note = Note::new("");
        note.set(text);
        let saga_id = self.nid("")?;
        note.set_saga_id(Some(saga_id));
        note.set_type(note_type);
        self.dbase.add_note(&mut note, &mut self.trans, true)?;
        Ok(note.handle.unwrap_or_default())
    }

    /// `__citation_page`.
    pub fn citation_page(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::citation(state)
            .borrow_mut()
            .set_page(line.data.to_str());
        Ok(())
    }

    /// `__citation_date`.
    pub fn citation_date(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let GedData::Date(date) = &line.data {
            Self::citation(state)
                .borrow_mut()
                .set_date_object(date.clone());
        }
        Ok(())
    }

    /// `__citation_data`.
    pub fn citation_data(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.citation = state.citation.clone();
        self.parse_level(&mut sub_state, Tbl::CitationDataTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        Ok(())
    }

    /// `__citation_data_date`.
    pub fn citation_data_date(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.citation_date(line, state)
    }

    /// `__source_text`.
    pub fn source_text(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let handle = self.add_text_note(
            &line.data.to_str(),
            NoteType::from_value(NoteType::SOURCE_TEXT),
        )?;
        Self::source(state).borrow_mut().add_note(handle);
        Ok(())
    }

    /// `__citation_data_text`.
    pub fn citation_data_text(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let text = line.data.to_str();
        let (kind, private) = self.own_text_details(line)?;
        let key = kind.as_ref().map(|k| (k.xml_str(), private, text.clone()));
        let known = key.as_ref().and_then(|key| self.texts.get(key).cloned());
        let handle = match known {
            Some(handle) => handle,
            None => {
                let kind = kind.unwrap_or_else(|| NoteType::from_value(NoteType::SOURCE_TEXT));
                let handle = self.add_text_note(&text, kind)?;
                if private {
                    let mut note = self.dbase.get_note_from_handle(&handle)?;
                    note.private = true;
                    self.dbase.commit_note(&mut note, &mut self.trans, None);
                }
                if let Some(key) = key {
                    self.texts.insert(key, handle.clone());
                }
                handle
            }
        };
        Self::citation(state).borrow_mut().add_note(handle);
        Ok(())
    }

    /// `__citation_link`.
    pub fn citation_link(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        let mut note = Note::new("");
        let tag = StyledTextTag::new(
            StyledTextTagType::from_value(StyledTextTagType::LINK),
            Some(StyleValue::Str(data.clone())),
            vec![(0, data.chars().count() as i64)],
        );
        note.set_styledtext(StyledText::new(data, vec![tag]));
        let saga_id = self.nid("")?;
        note.set_saga_id(Some(saga_id));
        note.set_type(NoteType::from_value(NoteType::CITATION));
        self.dbase.add_note(&mut note, &mut self.trans, true)?;
        Self::citation(state)
            .borrow_mut()
            .add_note(note.handle.unwrap_or_default());
        Ok(())
    }

    /// `__citation__just`.
    pub fn citation_just(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let handle = self.add_text_note(
            &line.data.to_str(),
            NoteType::from_string(&tr("Citation Justification")),
        )?;
        Self::citation(state).borrow_mut().add_note(handle);
        Ok(())
    }

    /// `__citation__apid`.
    pub fn citation_apid(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::citation(state)
            .borrow_mut()
            .add_attribute(src_attr("_APID", line.data.to_str()));
        Ok(())
    }

    /// `__citation_data_note`.
    pub fn citation_data_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Citation(Self::citation(state));
        self.parse_note(line, &obj, state)
    }

    /// `__citation_obje`.
    pub fn citation_obje(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Citation(Self::citation(state));
        self.obje(line, state, &obj)
    }

    /// `__citation_refn`.
    pub fn citation_refn(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.add_msg(&tr("REFN ignored"), Some(line), Some(state));
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__citation_even`.
    pub fn citation_even(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::citation(state)
            .borrow_mut()
            .add_attribute(src_attr("EVEN", line.data.to_str()));
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.citation = state.citation.clone();
        self.parse_level(&mut sub_state, Tbl::CitationEvenTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        Ok(())
    }

    /// `__citation_even_role`.
    pub fn citation_even_role(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::citation(state)
            .borrow_mut()
            .add_attribute(src_attr("EVEN:ROLE", line.data.to_str()));
        Ok(())
    }

    /// `__citation_quay`.
    pub fn citation_quay(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let Some(val) = py_int(&line.data.to_str()) else {
            return Ok(());
        };
        let val = val.min(3);
        let level = if val > 1 { val + 1 } else { val };
        Self::citation(state)
            .borrow_mut()
            .set_confidence_level(level);
        Ok(())
    }

    /// `__citation_note`.
    pub fn citation_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.citation_data_note(line, state)
    }

    /// `__parse_source`.
    pub fn parse_source(&mut self, line: &GedLine, level: i64) -> PResult {
        let sid = self.record_id(line, ObjKey::Source)?;
        let mut source = self.find_or_create_source(&sid)?;
        let title =
            tr("No title - ID %s").replacen("%s", source.saga_id.as_deref().unwrap_or(""), 1);
        source.set_title(title);
        let source = shared(source);
        let mut state = CurrentState::new(level);
        state.source = Some(source.clone());
        self.parse_level(&mut state, Tbl::SourceFunc, Self::undefined)?;
        let record = tr("SOUR (source) Gramps ID %s").replacen(
            "%s",
            source.borrow().saga_id.as_deref().unwrap_or(""),
            1,
        );
        self.check_msgs(&record, &state, Some(&Obj::Source(source.clone())))?;
        let mut source = source.borrow().clone();
        let change = source.change;
        self.dbase
            .commit_source(&mut source, &mut self.trans, Some(change as f64));
        Ok(())
    }

    /// `__source_attr`.
    pub fn source_attr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::source(state)
            .borrow_mut()
            .add_attribute(src_attr(&line.token_text, line.data.to_str()));
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__source_object`.
    pub fn source_object(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Source(Self::source(state));
        self.obje(line, state, &obj)
    }

    /// `__source_chan`.
    pub fn source_chan(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Source(Self::source(state));
        self.parse_change(line, &obj, state.level + 1, state)
    }

    /// `__source_repo`.
    pub fn source_repo(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        let repo = if data.starts_with('@') {
            let gid = self.rid(&data)?;
            self.find_or_create_repository(&gid)?
        } else if data.is_empty() {
            let gid = self.rid("")?;
            let mut repo = self.find_or_create_repository(&gid)?;
            self.dbase
                .commit_repository(&mut repo, &mut self.trans, None);
            repo
        } else {
            let gid = match self.repo2id.get(&data).cloned() {
                Some(gid) => gid,
                None => self.rid("")?,
            };
            let mut repo = self.find_or_create_repository(&gid)?;
            self.repo2id
                .insert(data.clone(), repo.saga_id.clone().unwrap_or_default());
            repo.set_name(data);
            self.dbase
                .commit_repository(&mut repo, &mut self.trans, None);
            repo
        };
        let mut repo_ref = RepoRef::new();
        repo_ref.set_reference_handle(repo.handle.clone());
        let repo_ref = shared(repo_ref);
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.repo_ref = Some(repo_ref.clone());
        self.parse_level(&mut sub_state, Tbl::RepoRefTbl, Self::undefined)?;
        state.msg += &sub_state.msg;
        Self::source(state)
            .borrow_mut()
            .add_repo_reference(repo_ref.borrow().clone());
        Ok(())
    }

    /// `__repo_ref_call`.
    pub fn repo_ref_call(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(r) = &state.repo_ref {
            r.borrow_mut().set_call_number(line.data.to_str());
        }
        Ok(())
    }

    /// `__repo_ref_medi`.
    pub fn repo_ref_medi(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(r) = &state.repo_ref {
            let text = line.data.to_str();
            let medium = if self.own_tags && text == "Unknown" {
                SourceMediaType::from_value(SourceMediaType::UNKNOWN)
            } else {
                media_type(&text)
            };
            r.borrow_mut().set_media_type(medium);
        }
        Ok(())
    }

    /// `__repo_ref_note`.
    pub fn repo_ref_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(r) = state.repo_ref.clone() {
            self.parse_note(line, &Obj::RepoRef(r), state)?;
        }
        Ok(())
    }

    /// `__repo_chan`.
    pub fn repo_chan(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Repository(Self::repo(state));
        self.parse_change(line, &obj, state.level + 1, state)
    }

    /// `__source_abbr`.
    pub fn source_abbr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::source(state)
            .borrow_mut()
            .set_abbreviation(line.data.to_str());
        Ok(())
    }

    /// `__source_note`.
    pub fn source_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Source(Self::source(state));
        self.parse_note(line, &obj, state)
    }

    /// `__source_auth`.
    pub fn source_auth(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::source(state)
            .borrow_mut()
            .set_author(line.data.to_str());
        Ok(())
    }

    /// `__source_publ`.
    pub fn source_publ(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::source(state)
            .borrow_mut()
            .set_publication_info(line.data.to_str());
        self.skip_subordinate_levels(state.level + 1, state)
    }

    /// `__source_title`.
    pub fn source_title(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::source(state)
            .borrow_mut()
            .set_title(line.data.to_str().replace('\n', " "));
        Ok(())
    }

    /// `__source_taxt_peri`.
    pub fn source_taxt_peri(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let source = Self::source(state);
        if source.borrow().get_title().is_empty() {
            source
                .borrow_mut()
                .set_title(line.data.to_str().replace('\n', " "));
        }
        Ok(())
    }

    /// `__parse_obje`: a level 0 media record.
    pub fn parse_obje(&mut self, line: &GedLine) -> PResult {
        let oid = self.record_id(line, ObjKey::Media)?;
        let media = shared(self.find_or_create_media(&oid)?);
        let mut state = CurrentState::new(1);
        state.media = Some(media.clone());
        self.parse_level(&mut state, Tbl::ObjeFunc, Self::undefined)?;
        let path = media.borrow().get_path().to_owned();
        if path.is_empty() {
            self.add_msg(&tr("Filename omitted"), Some(line), Some(&mut state));
        }
        let mime = if let Some(value) = crate::mimetypes::guess_type(&path) {
            value.to_owned()
        } else if state.form.contains('/') {
            state.form.clone()
        } else {
            crate::mimetypes::types_map(&format!(".{}", state.form))
                .map(str::to_owned)
                .unwrap_or_else(|| tr("unknown"))
        };
        media.borrow_mut().set_mime_type(mime);
        let obj = Obj::Media(media.clone());
        self.add_default_source(&obj)?;
        self.add_default_tag(&obj);
        let record = tr("OBJE (multi-media object) Gramps ID %s").replacen(
            "%s",
            media.borrow().saga_id.as_deref().unwrap_or(""),
            1,
        );
        self.check_msgs(&record, &state, Some(&obj))?;
        let mut media = media.borrow().clone();
        let change = media.change;
        self.dbase
            .commit_media(&mut media, &mut self.trans, Some(change as f64));
        Ok(())
    }

    /// `__obje_form`.
    pub fn obje_form(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        state.form = py_strip(&line.data.to_str().to_lowercase()).to_owned();
        Ok(())
    }

    /// `__obje_file`.
    pub fn obje_file(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let media = Self::media(state);
        if !media.borrow().get_path().is_empty() {
            self.add_msg(
                &tr("Multiple FILE in a single OBJE ignored"),
                Some(line),
                Some(state),
            );
            return self.skip_subordinate_levels(state.level + 1, state);
        }
        let data = line.data.to_str();
        let scheme = url_scheme(&data);
        let path = if !data.is_empty()
            && (scheme.is_empty() || scheme.chars().count() == 1 || scheme == "file")
        {
            let (file_ok, filename) = self.find_file(&data, &self.dir_path.clone());
            if state.form != "url" && !file_ok {
                let msg = tr("Could not import %s").replacen("%s", &data, 1);
                self.add_msg(&msg, Some(line), Some(state));
            }
            filename
        } else {
            data
        };
        let mut m = media.borrow_mut();
        m.set_path(&path);
        if m.get_description().is_empty() {
            m.set_description(path.replace('\\', "/"));
        }
        Ok(())
    }

    /// `__obje_title`.
    pub fn obje_title(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::media(state)
            .borrow_mut()
            .set_description(line.data.to_str());
        Ok(())
    }

    /// `__obje_text`.
    pub fn obje_text(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut new_note = Note::new(&line.data.to_str());
        let nid = self.nid("")?;
        new_note.set_saga_id(Some(nid));
        new_note.set_handle(Some(saga_db::id::create_id()));
        new_note.set_type(NoteType::from_value(NoteType::MEDIA));
        let change = new_note.change;
        self.dbase
            .commit_note(&mut new_note, &mut self.trans, Some(change as f64));
        Self::media(state)
            .borrow_mut()
            .add_note(new_note.handle.unwrap_or_default());
        Ok(())
    }

    /// `__obje_date`.
    pub fn obje_date(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let GedData::Date(date) = &line.data {
            Self::media(state)
                .borrow_mut()
                .set_date_object(date.clone());
        }
        Ok(())
    }

    /// `__obje_note`.
    pub fn obje_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Media(Self::media(state));
        self.parse_note(line, &obj, state)
    }

    /// `__obje_sour`.
    pub fn obje_sour(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        Self::media(state)
            .borrow_mut()
            .add_citation(citation_handle);
        Ok(())
    }

    /// `__obje_refn`.
    pub fn obje_refn(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Media(Self::media(state));
        self.do_refn(line, state, &obj)
    }

    /// `__obje_type`.
    pub fn obje_type(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut attr = Attribute::new();
        attr.r#type = AttributeType::from_string(&tr("Media-Type"));
        attr.value = media_type(&line.data.to_str()).string();
        Self::media(state)
            .borrow_mut()
            .attribute_list_mut()
            .push(attr);
        Ok(())
    }

    /// `__obje_rin`.
    pub fn obje_rin(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let mut attr = Attribute::new();
        attr.r#type = AttributeType::from_string(&line.token_text);
        attr.value = line.data.to_str();
        Self::media(state)
            .borrow_mut()
            .attribute_list_mut()
            .push(attr);
        Ok(())
    }

    /// `__obje_chan`.
    pub fn obje_chan(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Media(Self::media(state));
        self.parse_change(line, &obj, state.level + 1, state)
    }

    /// `__person_attr_type`.
    pub fn person_attr_type(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let Some(attr) = state.attr.clone() else {
            return Ok(());
        };
        if attr.borrow().r#type.string().is_empty() {
            let data = line.data.to_str();
            let name = match get(GED_TO_GRAMPS_EVENT, data.as_str()) {
                Some(value) => AttributeType::from_value(value),
                None => AttributeType::from_string(&data),
            };
            attr.borrow_mut().r#type = name;
            Ok(())
        } else {
            self.ignore(line, state)
        }
    }

    /// `__person_attr_source`.
    pub fn person_attr_source(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let citation_handle = self.handle_source(line, state.level, state)?;
        if let Some(attr) = &state.attr {
            attr.borrow_mut().add_citation(citation_handle);
        }
        Ok(())
    }

    /// `__person_attr_place`.
    pub fn person_attr_place(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let Some(attr) = state.attr.clone() else {
            return Ok(());
        };
        if attr.borrow().value.is_empty() {
            attr.borrow_mut().value = line.data.to_str();
            self.skip_subordinate_levels(state.level + 1, state)
        } else {
            self.ignore(line, state)
        }
    }

    /// `__person_attr_note`.
    pub fn person_attr_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if let Some(attr) = state.attr.clone() {
            self.parse_note(line, &Obj::Attribute(attr), state)?;
        }
        Ok(())
    }

    /// `__parse_repo`.
    pub fn parse_repo(&mut self, line: &GedLine) -> PResult {
        let rid = self.record_id(line, ObjKey::Repository)?;
        let repo = shared(self.find_or_create_repository(&rid)?);
        let mut state = CurrentState::new(1);
        state.repo = Some(repo.clone());
        self.parse_level(&mut state, Tbl::RepoParseTbl, Self::ignore)?;
        let record = tr("REPO (repository) Gramps ID %s").replacen(
            "%s",
            repo.borrow().saga_id.as_deref().unwrap_or(""),
            1,
        );
        self.check_msgs(&record, &state, Some(&Obj::Repository(repo.clone())))?;
        let mut repo = repo.borrow().clone();
        let change = repo.change;
        self.dbase
            .commit_repository(&mut repo, &mut self.trans, Some(change as f64));
        Ok(())
    }

    /// `__repo_name`.
    pub fn repo_name(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::repo(state).borrow_mut().set_name(line.data.to_str());
        Ok(())
    }

    /// `__repo_note`.
    pub fn repo_note(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let obj = Obj::Repository(Self::repo(state));
        self.parse_note(line, &obj, state)
    }

    /// `__repo_addr`.
    pub fn repo_addr(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let free_form = line.data.to_str();
        let addr = shared(saga_model::address::Address::new());
        let mut sub_state = CurrentState::new(state.level + 1);
        sub_state.addr = Some(addr.clone());
        self.parse_level(&mut sub_state, Tbl::ParseAddrTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        let mut addr = addr.borrow().clone();
        self.merge_address(&free_form, &mut addr, line, state);
        Self::repo(state).borrow_mut().add_address(addr);
        Ok(())
    }

    /// `__repo_phon`.
    pub fn repo_phon(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let repo = Self::repo(state);
        // That of the address above it, which may be the private one.
        let has_phone = match repo.borrow().get_address_list().last() {
            Some(addr) => !addr.get_phone().is_empty(),
            None => return Ok(()),
        };
        if has_phone {
            self.add_msg(
                &tr("Only one phone number supported"),
                Some(line),
                Some(state),
            );
        } else if let Some(addr) = repo.borrow_mut().address_list_mut().last_mut() {
            addr.set_phone(line.data.to_str());
        }
        Ok(())
    }

    /// A URL of the repository.
    fn add_repo_url(state: &CurrentState, path: String, url_type: UrlType) {
        let mut url = Url::new();
        url.set_path(path);
        url.set_type(url_type);
        Self::repo(state).borrow_mut().add_url(url);
    }

    /// `__repo_fax`.
    pub fn repo_fax(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_repo_url(state, line.data.to_str(), UrlType::from_string(&tr("FAX")));
        Ok(())
    }

    /// `__repo_www`.
    pub fn repo_www(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_repo_url(
            state,
            line.data.to_str(),
            UrlType::from_value(UrlType::WEB_HOME),
        );
        Ok(())
    }

    /// `__repo_email`.
    pub fn repo_email(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        Self::add_repo_url(
            state,
            line.data.to_str(),
            UrlType::from_value(UrlType::EMAIL),
        );
        Ok(())
    }
}
