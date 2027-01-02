//! What the user says of the records to find (`saga_calc::records`): from which level one is complete, where they have looked, what cannot be found, what a record does without, which source is not the record, and the tasks they gave themselves. A Saga addition (`port/notes.md`, "Records to find").

use saga_calc::ReadDb;
use saga_calc::proxy::private::sanitize_citation;
use saga_calc::records::score::{self, Record};
use saga_calc::records::search::{self, DONE, Look, NOT_FOUND, Owner, Search};
use saga_calc::records::{
    Act, Level, NOT_NEEDED, NOT_THE_RECORD, PEOPLE_IDENTIFIED, THE_RECORD, Word, act_of, grants,
    is_record, is_record_mark, level_word,
};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbError;
use saga_db::txn::DbTxn;
use saga_model::attribute::{Attribute, AttributeRoot};
use saga_model::attrtype::AttributeType;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcattrtype::SrcAttributeType;
use saga_model::tagbase::TagBase;
use serde_json::Value;

use crate::edit::{self, Saved};
use crate::i18n::tr;

/// Choose the level from which a record is complete. As the other settings of a tree, it is outside the undo history.
pub fn set_level(db: &mut DbGeneric, level: Level) {
    db.set_metadata(
        saga_calc::records::LEVEL_KEY,
        Value::from(level.key().to_owned()),
    );
}

/// The name of a record, as the user reads it.
pub fn act_name(act: Act) -> String {
    tr(search::title_word(act).en)
}

/// What the user writes about a record to find, or a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub owner: Owner,
    /// The record it is about; `None` for a task, that `title` names.
    pub act: Option<Act>,
    pub title: String,
    pub looks: Vec<Look>,
    pub not_found: bool,
    /// The event a task is about.
    pub event: Option<Handle>,
    /// The task is done.
    pub done: bool,
}

/// Put the tag `word` on a note, the one of the tree or a new one, or take it off.
fn set_tag(
    db: &mut DbGeneric,
    note: &mut Note,
    word: &Word,
    on: bool,
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    let known: Vec<Handle> = db
        .iter_tags()
        .filter_map(Result::ok)
        .filter(|tag| word.is(tag.get_name()))
        .filter_map(|tag| tag.handle)
        .collect();
    if !on {
        for tag in &known {
            note.remove_tag(tag);
        }
        return Ok(());
    }
    let tag = match known.into_iter().next() {
        Some(tag) => tag,
        None => db.add(&mut edit::new_tag(db, &tr(word.en)), trans, true)?,
    };
    note.add_tag(tag);
    Ok(())
}

/// Move a task from an event to another; the person keeps it.
fn set_event(
    db: &mut DbGeneric,
    note: &Handle,
    [from, to]: [Option<&Handle>; 2],
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    if from == to {
        return Ok(());
    }
    if let Some(from) = from {
        let mut event = db.get_event_from_handle(from)?;
        event.note_list.retain(|n| n != note);
        db.commit(&mut event, trans, None);
    }
    if let Some(to) = to {
        let mut event = db.get_event_from_handle(to)?;
        event.add_note(note.clone());
        db.commit(&mut event, trans, None);
    }
    Ok(())
}

/// Keep `entry` in a note of type To Do of its person or family: `known` when there is one, else a new one, in one transaction. A search about a record that says nothing leaves no note; a task needs a title.
pub fn save_search(db: &mut DbGeneric, known: Option<&Search>, entry: &Entry) -> Saved {
    if let Some(known) = known
        && entry.says_nothing()
    {
        return delete_search(db, &known.note);
    }
    keep_search(db, known, entry)
}

/// As [`save_search`], for who may delete nothing: a note that says nothing any more stays, with its other tags and all that refers to it.
pub fn keep_search(db: &mut DbGeneric, known: Option<&Search>, entry: &Entry) -> Saved {
    if known.is_none() && entry.says_nothing() {
        return Ok(None);
    }
    let looks: Vec<Look> = entry
        .looks
        .iter()
        .filter(|look| !look.text.trim().is_empty())
        .cloned()
        .collect();
    let title = match (entry.act, known) {
        // The words it was written with, in whichever language.
        (Some(act), Some(known)) if known.act == Some(act) => known.title.clone(),
        (Some(act), _) => act_name(act),
        // On one line: the lines after it are the searches.
        (None, _) => entry.title.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    if title.is_empty() {
        return Err(edit::dialog(
            tr("Cannot save the task"),
            tr("Say what is to be done."),
        ));
    }
    let text = search::write(&title, &looks);
    let mut note = match known {
        Some(known) => db.get_note_from_handle(&known.note)?,
        None => {
            let mut note = Note::default();
            note.set_type(NoteType::from_value(NoteType::TODO));
            note
        }
    };
    let was_lost = known.is_some_and(|known| known.not_found);
    let was_done = known.is_some_and(|known| known.done);
    let was_on = known.and_then(|known| known.event.as_ref());
    let same_text = search::parse(&note.get()) == search::parse(&text);
    let same_state =
        was_lost == entry.not_found && was_done == entry.done && was_on == entry.event.as_ref();
    if known.is_some() && same_text && same_state {
        return Ok(None);
    }
    if !same_text {
        note.set(&text);
    }
    let msg = match entry.act {
        Some(_) => tr("Note a search (%s)"),
        None => tr("Task (%s)"),
    }
    .replace("%s", &title);
    db.with_txn(&msg, |db, trans| {
        if entry.not_found != was_lost {
            set_tag(db, &mut note, &NOT_FOUND, entry.not_found, trans)?;
        }
        if entry.done != was_done {
            set_tag(db, &mut note, &DONE, entry.done, trans)?;
        }
        if let Some(known) = known {
            db.commit_note(&mut note, trans, None);
            set_event(db, &known.note, [was_on, entry.event.as_ref()], trans)?;
            return Ok(Some(msg.clone()));
        }
        let handle = db.add_note(&mut note, trans, true)?;
        set_event(db, &handle, [None, entry.event.as_ref()], trans)?;
        match &entry.owner {
            Owner::Person(owner) => {
                let mut person = db.get_person_from_handle(owner)?;
                person.add_note(handle);
                db.commit(&mut person, trans, None);
            }
            Owner::Family(owner) => {
                let mut family = db.get_family_from_handle(owner)?;
                family.add_note(handle);
                db.commit(&mut family, trans, None);
            }
        }
        Ok(Some(msg.clone()))
    })
}

impl Entry {
    /// What a search or a task says already, to change a part of it.
    pub fn of(known: &Search) -> Self {
        Entry {
            owner: known.owner.clone(),
            act: known.act,
            title: known.title.clone(),
            looks: known.looks.clone(),
            not_found: known.not_found,
            event: known.event.clone(),
            done: known.done,
        }
    }

    /// Whether this is a search about a record, with no place looked at and no word that it cannot be found.
    fn says_nothing(&self) -> bool {
        self.act.is_some()
            && !self.not_found
            && self.looks.iter().all(|look| look.text.trim().is_empty())
    }
}

/// Say that a task is done, or that it is not: it is kept either way.
pub fn set_done(db: &mut DbGeneric, task: &Search, done: bool) -> Saved {
    let entry = Entry {
        done,
        ..Entry::of(task)
    };
    save_search(db, Some(task), &entry)
}

/// Why nothing can be noted about a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoSearch {
    /// It is not expected of the person: a death of someone who may be alive, a marriage of someone without a couple.
    NotExpected,
    /// The person has several marriages, of these families.
    Which(Vec<Handle>),
    /// The record is found, by this citation.
    Found(Option<Handle>),
}

/// The record to find that a search would be about: `family` tells one marriage from another.
pub fn to_find(
    db: &dyn ReadDb,
    person: &Person,
    act: Act,
    family: Option<&str>,
) -> Result<Record, NoSearch> {
    let (mut records, _) = score::of_person(db, person);
    records.retain(|r| r.act == act && (family.is_none() || r.family.as_deref() == family));
    if records.len() > 1 {
        let families = records.into_iter().filter_map(|r| r.family);
        return Err(NoSearch::Which(families.collect()));
    }
    let record = records.pop().ok_or(NoSearch::NotExpected)?;
    match record.reached.level {
        Some(_) => Err(NoSearch::Found(record.reached.citation)),
        None => Ok(record),
    }
}

/// Delete a search or a task with what it says; undoing brings it back.
pub fn delete_search(db: &mut DbGeneric, note: &str) -> Saved {
    crate::delete::delete_object(db, ObjKey::Note, note)
}

fn attribute(kind: &Word, value: String) -> SrcAttribute {
    let mut attribute = SrcAttribute::default();
    attribute.set_type(SrcAttributeType::from_string(&tr(kind.en)));
    attribute.set_value(value);
    attribute
}

/// Say that everyone the record of a citation names is identified, or take it back.
pub fn set_people_identified(db: &mut DbGeneric, citation: &str, identified: bool) -> Saved {
    let new = attribute(&PEOPLE_IDENTIFIED, tr("Yes"));
    set_attribute(db, citation, Level::People, identified, new)
}

/// Say that the record of a citation does without a level, or take it back: a record copied by hand has no image to download.
pub fn set_not_needed(db: &mut DbGeneric, citation: &str, level: Level, not_needed: bool) -> Saved {
    let new = attribute(&NOT_NEEDED, tr(level_word(level).en));
    set_attribute(db, citation, level, not_needed, new)
}

/// Whether a citation reads as the record of an event, or as a mention (`is`), for everyone: for who sees the whole tree, and for who does not see its private records, where a mark, on the event or on the citation, or the source of the citation may be hidden.
fn reads_as(db: &dyn ReadDb, event: &Event, citation: &Citation, act: Act, is: bool) -> bool {
    let mut shown = sanitize_citation(db, citation);
    shown.source_handle = shown
        .source_handle
        .filter(|h| db.get_source_from_handle(h).is_ok_and(|s| !s.private));
    let mut shown_event = event.clone();
    shown_event.attribute_list.retain(|a| !a.private);
    [(event, citation), (&shown_event, &shown)]
        .into_iter()
        .all(|(event, citation)| is_record(db, event, citation, act) == is)
}

/// Say on `event`, not saved yet, whether one of its citations is its record or another source about it; the other events of the citation do not change. Nothing is written when Saga thinks the same without it, private records shown or hidden, nor for an event whose record Saga does not look for.
pub fn mark_record(db: &dyn ReadDb, event: &mut Event, citation: &Citation, is: bool) {
    let (Some(act), Some(handle)) = (act_of(&event.r#type), &citation.handle) else {
        return;
    };
    unmark_record(event, handle);
    if !reads_as(db, event, citation, act, is) {
        let kind = if is { &THE_RECORD } else { &NOT_THE_RECORD };
        let mut mark = Attribute::default();
        mark.set_type(AttributeType::from_string(&tr(kind.en)));
        mark.set_value(act_name(act));
        mark.citation_list.push(handle.clone());
        event.attribute_list.push(mark);
    }
}

/// Take back what an event says of one of its citations.
fn unmark_record(event: &mut Event, citation: &Handle) {
    event.attribute_list.retain_mut(|attribute| {
        if !is_record_mark(attribute) || !attribute.citation_list.contains(citation) {
            return true;
        }
        attribute.citation_list.retain(|h| h != citation);
        !attribute.citation_list.is_empty()
    });
}

/// Say whether a citation of an event is its record: the source stays, and the record is still to be found.
pub fn set_is_record(db: &mut DbGeneric, event: &str, citation: &str, is: bool) -> Saved {
    let mut event = db.get_event_from_handle(event)?;
    let citation = db.get_citation_from_handle(citation)?;
    match act_of(&event.r#type) {
        Some(act) if !reads_as(db, &event, &citation, act, is) => {}
        _ => return Ok(None),
    }
    mark_record(db, &mut event, &citation, is);
    edit::save_event(db, &mut event)
}

/// Take a citation that is about to be deleted out of the marks of its events.
pub(crate) fn forget_citation(
    db: &mut DbGeneric,
    citation: &Handle,
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    for (_, event) in db.find_backlink_handles(citation, Some(&["Event"])) {
        let mut event = db.get_event_from_handle(&event)?;
        let before = event.attribute_list.clone();
        unmark_record(&mut event, citation);
        if event.attribute_list != before {
            db.commit(&mut event, trans, None);
        }
    }
    Ok(())
}

fn set_attribute(
    db: &mut DbGeneric,
    citation: &str,
    level: Level,
    on: bool,
    new: SrcAttribute,
) -> Saved {
    let mut citation: Citation = db.get_citation_from_handle(citation)?;
    if citation.attribute_list.iter().any(|a| grants(a, level)) == on {
        return Ok(None);
    }
    if on {
        citation.attribute_list.push(new);
    } else {
        citation.attribute_list.retain(|a| !grants(a, level));
    }
    edit::save_citation(db, &mut citation)
}
