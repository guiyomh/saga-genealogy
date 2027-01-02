//! Saga extension of gramps/plugins/lib/libgedcom.py: the witnesses Gramps drops.
//!
//! Gramps reads a witness of an event only from the `_WITN`, `_WTN` and `_GODP` tags (`__event_witness`). GeneWeb and Geneanet write witnesses as associations, which Gramps reports as not supported:
//! - `ASSO @I1@` under an event, with `RELA Witness`: here, the associated person gets a reference to the event, with the role `RELA` names (`__event_witness` does the same for `_WITN`);
//! - `1 ASSO @F1@` with `2 TYPE FAM` in an individual record, the same witness seen from the witness: here, the person gets a reference to the family's marriage (else its first event), unless one of the family's events already has them as a witness. Gramps reads `@F1@` as a person and creates an "Unknown" person for it.
//!
//! `GedcomParser::witnesses` switches this off, to behave as Gramps (the oracle tests). A deviation recorded in `port/notes.md`, M4.

use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::personref::PersonRef;
use saga_model::refbase::RefBase;
use saga_model::sagatype::SagaType;

use super::dispatch::Tbl;
use super::lexer::GedLine;
use super::parser::{GedcomParser, PResult};
use super::privacy::says_private;
use super::state::{CurrentState, Obj, Shared, shared};
use super::tables::*;
use crate::tr;

/// A `1 ASSO @F…@` with `TYPE FAM`, resolved once every family is read.
#[derive(Debug, Clone)]
pub struct FamilyWitness {
    /// The witness.
    pub person: String,
    /// The family they witnessed.
    pub family: String,
    /// The role, from `RELA`.
    pub role: EventRoleType,
    pub private: bool,
    /// The `ASSO` line, for the report.
    pub line: GedLine,
}

/// The role a `RELA` names: a standard role, whatever its case (`Witness`, `witness`), else a custom one; `Unknown` without `RELA`.
pub(super) fn role_from_rela(rela: Option<&str>) -> EventRoleType {
    let Some(text) = rela.map(str::trim).filter(|t| !t.is_empty()) else {
        return EventRoleType::from_value(EventRoleType::UNKNOWN);
    };
    match EventRoleType::DATAMAP
        .iter()
        .find(|e| e.xml.eq_ignore_ascii_case(text))
    {
        Some(entry) => EventRoleType::from_value(entry.value),
        None => EventRoleType::from_tuple(Some((EventRoleType::CUSTOM, Some(text)))),
    }
}

impl GedcomParser<'_> {
    /// Saga: `ASSO` under an event. Gramps calls `__ignore`.
    pub fn event_asso(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        if !self.witnesses || !data.starts_with('@') {
            return self.ignore(line, state);
        }
        let (mut rela, mut record_type, mut private) = (None, None, false);
        let event_ref = shared(EventRef::new());
        let mut sub_state = CurrentState::new(state.level + 1);
        loop {
            let mut sub = self.get_next_line()?;
            if self.level_is_finished(&sub, state.level + 1) {
                break;
            }
            if sub.level == state.level + 1 && sub.token == TOKEN_RELA {
                rela = Some(sub.data.to_str());
            } else if sub.level == state.level + 1 && sub.token == TOKEN_TYPE {
                record_type = Some(sub.data.to_str());
            } else if says_private(&sub) {
                private = true;
            } else if self.witness_detail(&mut sub, &event_ref, &mut sub_state)? {
            } else {
                self.add_msg(&tr("Skipped subordinate line"), Some(&sub), Some(state));
            }
        }
        state.msg += &sub_state.msg;
        if record_type.is_some_and(|t| !t.trim().eq_ignore_ascii_case("INDI")) {
            self.add_msg(
                &tr("Tag recognized but not supported"),
                Some(line),
                Some(state),
            );
            return Ok(());
        }
        let event_handle = state.event.as_ref().and_then(|e| e.borrow().handle.clone());
        let mut event_ref = event_ref.borrow().clone();
        event_ref.set_reference_handle(event_handle);
        event_ref.set_role(role_from_rela(rela.as_deref()));
        event_ref.private = private;
        let pid = self.pid(&data)?;
        let intid = self.gid2id.get(&pid).cloned();
        // The person of the record being read is committed at its end: give them the reference in memory.
        if let Some(person) = &state.person
            && intid.is_some()
            && person.borrow().handle == intid
        {
            person.borrow_mut().add_event_ref(event_ref);
            return Ok(());
        }
        let mut wit = self.find_or_create_person(&pid)?;
        wit.add_event_ref(event_ref);
        self.dbase.commit_person(&mut wit, &mut self.trans, None);
        Ok(())
    }

    /// A note, a citation or an attribute of the link between a witness and the event. `false` for anything else.
    fn witness_detail(
        &mut self,
        line: &mut GedLine,
        event_ref: &Shared<EventRef>,
        state: &mut CurrentState,
    ) -> PResult<bool> {
        let object = Obj::EventRef(event_ref.clone());
        if line.level != state.level {
            return Ok(false);
        }
        match line.token {
            TOKEN_NOTE | TOKEN_RNOTE => self.parse_note(line, &object, state)?,
            TOKEN_SOUR => {
                let citation = self.handle_source(line, state.level, state)?;
                object.add_citation(&citation);
            }
            _ if self.own_tags && line.token_text == "_ATTR" => {
                let (attr, _) = self.own_attribute(line, state)?;
                object.push_attribute(attr);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Saga: `TYPE` under an individual's `ASSO`. Gramps calls `__ignore`.
    pub fn person_asso_type(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if !self.witnesses {
            return self.ignore(line, state);
        }
        state.asso_type = Some(line.data.to_str());
        Ok(())
    }

    /// Saga: `__person_asso`, which reads the record type before the reference: with `TYPE FAM`, the family's witness.
    pub fn person_asso_typed(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        let data = line.data.to_str();
        let r = shared(PersonRef::new());
        let mut sub_state = CurrentState::with_person(state.person.clone(), state.level + 1);
        sub_state.r#ref = Some(r.clone());
        sub_state.ignore = false;
        self.parse_level(&mut sub_state, Tbl::AssoParseTbl, Self::ignore)?;
        state.msg += &sub_state.msg;
        let Some(person) = state.person.clone() else {
            return Ok(());
        };
        let is_family = sub_state
            .asso_type
            .as_deref()
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("FAM"));
        if is_family {
            let fid = self.fid(&data)?;
            let family = self.find_family_handle(&fid);
            let person = person.borrow().handle.clone().unwrap_or_default();
            let relation = r.borrow().get_relation().to_owned();
            self.family_witnesses.push(FamilyWitness {
                person,
                family,
                role: role_from_rela(Some(&relation)),
                private: r.borrow().private,
                line: line.clone(),
            });
            return Ok(());
        }
        let pid = self.pid(&data)?;
        let handle = self.find_person_handle(&pid);
        r.borrow_mut().set_reference_handle(Some(handle));
        if !sub_state.ignore {
            person.borrow_mut().add_person_ref(r.borrow().clone());
        }
        Ok(())
    }

    /// Saga: give each family witness a reference to the family's marriage, unless the family's events already have them as a witness.
    pub fn resolve_family_witnesses(&mut self) -> PResult {
        for w in std::mem::take(&mut self.family_witnesses) {
            if !self.dbase.has_family_handle(&w.family) || !self.dbase.has_person_handle(&w.person)
            {
                self.add_msg("Witness of a missing family, not kept", Some(&w.line), None);
                continue;
            }
            let family = self.dbase.get_family_from_handle(&w.family)?;
            let events: Vec<String> = family
                .event_ref_list
                .iter()
                .filter_map(|r| r.get_reference_handle().cloned())
                .collect();
            let mut person = self.dbase.get_person_from_handle(&w.person)?;
            let already = person.event_ref_list.iter_mut().find(|r| {
                r.get_role().value() != EventRoleType::PRIMARY
                    && r.get_reference_handle().is_some_and(|h| events.contains(h))
            });
            if let Some(event_ref) = already {
                // Said twice, once as private: it is private.
                if w.private && !event_ref.private {
                    event_ref.private = true;
                    self.dbase.commit_person(&mut person, &mut self.trans, None);
                }
                continue;
            }
            let mut target = None;
            for handle in &events {
                let event = self.dbase.get_event_from_handle(handle)?;
                if event.get_type().value() == EventType::MARRIAGE {
                    target = Some(handle.clone());
                    break;
                }
            }
            let Some(target) = target.or_else(|| events.first().cloned()) else {
                self.add_msg(
                    "Witness of a family without event, not kept",
                    Some(&w.line),
                    None,
                );
                continue;
            };
            let mut event_ref = EventRef::new();
            event_ref.set_reference_handle(Some(target));
            event_ref.set_role(w.role);
            event_ref.private = w.private;
            person.add_event_ref(event_ref);
            self.dbase.commit_person(&mut person, &mut self.trans, None);
        }
        Ok(())
    }
}
