//! What a GEDCOM file says is private: `RESN confidential`, the standard's word for a person, a family or an event, and `_PRIV Y`, which Saga writes under everything else that can be private. Both are read wherever they are.

use saga_model::attrbase::AttributeRootBase;
use saga_model::notebase::NoteBase;
use saga_model::placebase::PlaceBase;
use saga_model::urlbase::UrlBase;

use super::dispatch::Tbl;
use super::lexer::GedLine;
use super::parser::{GedcomParser, PResult};
use super::state::CurrentState;
use super::tables::*;

/// Whether the line says that what it is under is private. `RESN locked` only asks not to change it.
pub(super) fn says_private(line: &GedLine) -> bool {
    match line.token {
        TOKEN__PRIV => is_private_word("_PRIV", &line.data.to_str()),
        TOKEN_RESN => is_private_word("RESN", &line.data.to_str()),
        _ => false,
    }
}

/// The same, from the word of the line and its text.
pub(crate) fn is_private_word(tag: &str, text: &str) -> bool {
    let text = text.trim().to_lowercase();
    match tag {
        "_PRIV" => text != "n",
        "RESN" => text.contains("confidential") || text.contains("privacy"),
        _ => false,
    }
}

impl GedcomParser<'_> {
    /// Mark as private what the line is under: the object of the level, or what `last`, the line before it, has just added to it. `false` when there is nothing there to mark.
    pub(super) fn mark_private(
        &mut self,
        line: &GedLine,
        last: i32,
        map: Tbl,
        state: &mut CurrentState,
    ) -> PResult<bool> {
        if line.level > state.level {
            return self.mark_last(last, map, state);
        }
        macro_rules! mark {
            ($object:expr) => {
                match &$object {
                    Some(object) => object.borrow_mut().private = true,
                    None => return Ok(false),
                }
            };
        }
        match map {
            Tbl::IndiParseTbl => mark!(state.person),
            Tbl::FamilyFunc => mark!(state.family),
            Tbl::EventParseTbl | Tbl::AdoptParseTbl => mark!(state.event),
            Tbl::NameParseTbl => mark!(state.name),
            Tbl::PersonFactParseTbl | Tbl::PersonAttrParseTbl | Tbl::EventCauseTbl => {
                mark!(state.attr);
            }
            Tbl::LdsParseTbl => mark!(state.lds_ord),
            Tbl::AssoParseTbl => mark!(state.r#ref),
            Tbl::CitationParseTbl => mark!(state.citation),
            Tbl::SourceFunc => mark!(state.source),
            Tbl::RepoParseTbl => mark!(state.repo),
            Tbl::RepoRefTbl => mark!(state.repo_ref),
            Tbl::ObjeFunc => mark!(state.media),
            Tbl::NoteParseTbl => mark!(state.note),
            Tbl::ParseAddrTbl => mark!(state.addr),
            Tbl::EventPlaceMap | Tbl::ParseLocTbl => mark!(state.place),
            // The caller marks the reference, which it makes afterwards.
            Tbl::FamcParseTbl | Tbl::FamilyRelTbl | Tbl::MediaParseTbl => state.private = true,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Mark what a line without a level of its own has just added: a telephone number, the text of a source…
    fn mark_last(&mut self, last: i32, map: Tbl, state: &CurrentState) -> PResult<bool> {
        let is_url = [TOKEN_PHON, TOKEN_FAX, TOKEN_EMAIL, TOKEN_WWW].contains(&last);
        let is_number = [TOKEN_REFN, TOKEN_RFN, TOKEN_RIN, TOKEN_TYPE].contains(&last);
        match map {
            Tbl::IndiParseTbl if is_url => {
                if let Some(person) = &state.person
                    && let Some(url) = person.borrow_mut().urls_mut().last_mut()
                {
                    url.private = true;
                    return Ok(true);
                }
            }
            Tbl::RepoParseTbl if is_url && last != TOKEN_PHON => {
                if let Some(repo) = &state.repo
                    && let Some(url) = repo.borrow_mut().urls_mut().last_mut()
                {
                    url.private = true;
                    return Ok(true);
                }
            }
            Tbl::IndiParseTbl if is_number => {
                if let Some(person) = &state.person
                    && let Some(attr) = person.borrow_mut().attribute_list_mut().last_mut()
                {
                    attr.private = true;
                    return Ok(true);
                }
            }
            Tbl::FamilyFunc if is_number => {
                if let Some(family) = &state.family
                    && let Some(attr) = family.borrow_mut().attribute_list_mut().last_mut()
                {
                    attr.private = true;
                    return Ok(true);
                }
            }
            Tbl::EventParseTbl | Tbl::AdoptParseTbl
                if is_url || [TOKEN_AGNC, TOKEN_TIME, TOKEN_ATTR, TOKEN_RIN].contains(&last) =>
            {
                if let Some(event) = &state.event
                    && let Some(attr) = event.borrow_mut().attribute_list_mut().last_mut()
                {
                    attr.private = true;
                    return Ok(true);
                }
            }
            Tbl::EventParseTbl | Tbl::AdoptParseTbl if last == TOKEN_AGE => {
                return Ok(Self::mark_last_age(state));
            }
            Tbl::ObjeFunc if last == TOKEN_RIN => {
                if let Some(media) = &state.media
                    && let Some(attr) = media.borrow_mut().attribute_list_mut().last_mut()
                {
                    attr.private = true;
                    return Ok(true);
                }
            }
            Tbl::LdsParseTbl if last == TOKEN_PLAC => {
                let place = state.lds_ord.as_ref();
                let place = place.map(|l| l.borrow().get_place_handle().to_owned());
                if let Some(place) = place.filter(|place| !place.is_empty()) {
                    let mut place = self.dbase.get_place_from_handle(&place)?;
                    place.private = true;
                    self.dbase.commit_place(&mut place, &mut self.trans, None);
                    return Ok(true);
                }
            }
            Tbl::CitationParseTbl | Tbl::CitationDataTbl if last == TOKEN_TEXT => {
                let note = state.citation.as_ref();
                let note = note.and_then(|c| c.borrow().get_note_list().last().cloned());
                if let Some(note) = note {
                    let mut note = self.dbase.get_note_from_handle(&note)?;
                    note.private = true;
                    self.dbase.commit_note(&mut note, &mut self.trans, None);
                    return Ok(true);
                }
            }
            _ => {}
        }
        Ok(false)
    }

    /// Mark the age just read, which the reference to the event keeps.
    pub(super) fn mark_last_age(state: &CurrentState) -> bool {
        if let Some(event_ref) = &state.event_ref
            && let Some(attr) = event_ref.borrow_mut().attribute_list_mut().last_mut()
        {
            attr.private = true;
            return true;
        }
        false
    }
}
