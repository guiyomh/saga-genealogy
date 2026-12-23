//! "Find duplicate records": the citations of a source that name the same record, a Saga addition (`port/plans/record-number.md`, `port/notes.md`, M7).
//!
//! Gramps' "Merge Citations" (`super::mergecitations`) merges every citation of a source with the same page, without showing them: a view of a register holds several records, and an empty page says nothing. Here a record is known by its number (`crate::recordnumber`), with the kind and the year of the event it proves, as the numbers start again each year and often for each kind of record.
//!
//! [`find`] writes nothing: it gives groups of citations, those that are surely one record and those the user must look at. [`merge`] merges the citations chosen, all in one transaction, so one undo takes everything back.

use std::collections::{BTreeMap, HashMap};

use saga_date::date::Date;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::datebase::DateBase;
use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;

use crate::ReadDb;
use crate::merge::{MergeCitationQuery, MergeError};
use crate::recordnumber::{self, Page};

/// The kind of record that proves an event: a register numbers its births, marriages and deaths apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordKind {
    Birth,
    Marriage,
    Death,
    /// Another event, by its type's number.
    Other(i32),
}

impl RecordKind {
    pub fn of(event_type: i32) -> Self {
        match event_type {
            EventType::BIRTH
            | EventType::BAPTISM
            | EventType::CHRISTEN
            | EventType::ADULT_CHRISTEN
            | EventType::STILLBIRTH => RecordKind::Birth,
            EventType::MARRIAGE
            | EventType::MARR_BANNS
            | EventType::MARR_LIC
            | EventType::MARR_CONTR
            | EventType::MARR_ALT => RecordKind::Marriage,
            EventType::DEATH
            | EventType::BURIAL
            | EventType::CREMATION
            | EventType::CAUSE_DEATH => RecordKind::Death,
            other => RecordKind::Other(other),
        }
    }
}

/// An object that uses a citation.
#[derive(Debug, Clone, PartialEq)]
pub struct Subject {
    pub class: String,
    pub handle: Handle,
    /// For an event: its kind, its type's name and its year (0 when unknown).
    pub event: Option<(RecordKind, String, i64)>,
    /// The people concerned, those of the event or of the family: their handles and names, given name first.
    pub people: Vec<(Handle, String)>,
}

/// A citation of a group.
#[derive(Debug, Clone, PartialEq)]
pub struct CitedRecord {
    pub handle: Handle,
    pub gramps_id: String,
    pub page: Page,
    pub date: Date,
    pub subjects: Vec<Subject>,
    pub notes: usize,
    pub media: usize,
}

/// Why citations are shown together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupKind {
    /// The same view, number, kind and year: one record.
    Same,
    /// The same number, but the view, the kind, the year or the date differs or is not known.
    Doubtful,
    /// The same view, and a number is missing.
    NoNumber,
}

/// Citations of one source that may be one record.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordGroup {
    pub kind: GroupKind,
    pub source: Handle,
    pub source_title: String,
    /// The one with a number first, then by Gramps ID: the first one chosen is the one kept.
    pub citations: Vec<CitedRecord>,
}

fn person_name(db: &dyn ReadDb, handle: &str) -> Option<String> {
    let person = db.get_person_from_handle(handle).ok()?;
    crate::display_name::displayer()
        .display_format(&person, saga_model::name::Name::FNLN)
        .ok()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
}

fn spouses(db: &dyn ReadDb, family: &str) -> Vec<Handle> {
    let Ok(family) = db.get_family_from_handle(family) else {
        return Vec::new();
    };
    [family.father_handle, family.mother_handle]
        .into_iter()
        .flatten()
        .filter(|h| !h.is_empty())
        .collect()
}

/// What uses a citation: the events first, then the people, the families and the rest.
pub fn subjects(db: &DbGeneric, citation: &str) -> Vec<Subject> {
    let mut links = db.find_backlink_handles(citation, None);
    links.sort();
    links.dedup();
    let rank = |class: &str| match class {
        "Event" => 0,
        "Person" => 1,
        "Family" => 2,
        _ => 3,
    };
    links.sort_by_key(|(class, _)| rank(class));
    links
        .into_iter()
        .map(|(class, handle)| {
            let mut event = None;
            let people: Vec<Handle> = match class.as_str() {
                "Person" => vec![handle.clone()],
                "Family" => spouses(db, &handle),
                "Event" => {
                    if let Ok(e) = db.get_event_from_handle(&handle) {
                        event = Some((
                            RecordKind::of(e.r#type.value()),
                            e.r#type.to_string(),
                            e.date().get_year(),
                        ));
                    }
                    event_people(db, &handle)
                }
                _ => Vec::new(),
            };
            Subject {
                people: people
                    .into_iter()
                    .filter_map(|h| person_name(db, &h).map(|name| (h, name)))
                    .collect(),
                class,
                handle,
                event,
            }
        })
        .collect()
}

/// The people whose event it is, in a primary role: the witnesses are not who the record is about.
fn event_people(db: &DbGeneric, event: &str) -> Vec<Handle> {
    use saga_model::eventbase::EventBase;
    let mut links = db.find_backlink_handles(event, Some(&["Person", "Family"]));
    links.sort();
    links.dedup();
    let mut people: Vec<Handle> = Vec::new();
    for (class, handle) in links {
        let found = if class == "Family" {
            spouses(db, &handle)
        } else {
            let primary = db.get_person_from_handle(&handle).is_ok_and(|p| {
                p.event_ref_list()
                    .iter()
                    .any(|r| r.r#ref.as_deref() == Some(event) && r.role.is_primary())
            });
            if primary { vec![handle] } else { Vec::new() }
        };
        for handle in found {
            if !people.contains(&handle) {
                people.push(handle);
            }
        }
    }
    people
}

/// A citation being compared, with what it is about.
struct Candidate {
    record: CitedRecord,
    citation: Citation,
}

impl Candidate {
    fn events(&self) -> impl Iterator<Item = (RecordKind, i64)> + '_ {
        self.record
            .subjects
            .iter()
            .filter_map(|s| s.event.as_ref())
            .map(|(kind, _, year)| (*kind, *year))
            .filter(|(_, year)| *year != 0)
    }

    /// An event of the same kind and year in both.
    fn same_event(&self, other: &Candidate) -> bool {
        self.events().any(|e| other.events().any(|o| o == e))
    }

    /// One of the two proves no dated event, and both concern the same person.
    fn same_person(&self, other: &Candidate) -> bool {
        let people = |c: &Candidate| -> Vec<Handle> {
            c.record
                .subjects
                .iter()
                .flat_map(|s| s.people.iter().map(|(h, _)| h.clone()))
                .collect()
        };
        let theirs = people(other);
        (self.events().next().is_none() || other.events().next().is_none())
            && people(self).iter().any(|h| theirs.contains(h))
    }

    fn dates_agree(&self, other: &Candidate) -> bool {
        let (a, b) = (self.citation.date(), other.citation.date());
        a.is_empty() || b.is_empty() || a.is_equal(b)
    }

    fn place(&self) -> String {
        self.record.page.place.to_lowercase()
    }

    fn surely(&self, other: &Candidate) -> bool {
        self.place() == other.place()
            && self.dates_agree(other)
            && (self.same_event(other) || self.same_person(other))
    }

    fn maybe(&self, other: &Candidate) -> bool {
        self.place() == other.place() || self.same_event(other) || self.same_person(other)
    }
}

/// The parts of `items` linked by `linked`, each in the order of `items`.
fn components(
    items: &[Candidate],
    linked: impl Fn(&Candidate, &Candidate) -> bool,
) -> Vec<Vec<usize>> {
    let mut left: Vec<usize> = (0..items.len()).collect();
    let mut found = Vec::new();
    while !left.is_empty() {
        let mut part = vec![left.remove(0)];
        let mut next = 0;
        while next < part.len() {
            let from = part[next];
            let (near, far): (Vec<usize>, Vec<usize>) = left
                .into_iter()
                .partition(|&i| linked(&items[from], &items[i]));
            part.extend(near);
            left = far;
            next += 1;
        }
        part.sort_unstable();
        found.push(part);
    }
    found
}

/// The citations that may be the same record, source by source. A citation without a page is never proposed.
pub fn find(db: &DbGeneric) -> Vec<RecordGroup> {
    let mut by_source: BTreeMap<Handle, Vec<Citation>> = BTreeMap::new();
    for citation in db.iter_citations().filter_map(Result::ok) {
        let Some(source) = citation.source_handle.clone() else {
            continue;
        };
        if !citation.page.trim().is_empty() {
            by_source.entry(source).or_default().push(citation);
        }
    }
    let mut groups = Vec::new();
    for (source, citations) in by_source {
        if citations.len() < 2 {
            continue;
        }
        let title = db
            .get_source_from_handle(&source)
            .map(|s| s.title.replace('\n', " "))
            .unwrap_or_default();
        source_groups(db, &source, &title, citations, &mut groups);
    }
    let locale = crate::grampslocale::gramps_locale();
    groups.sort_by_cached_key(|g| {
        (
            g.kind as u8,
            locale.sort_key(&g.source_title),
            g.citations[0].gramps_id.clone(),
        )
    });
    groups
}

fn source_groups(
    db: &DbGeneric,
    source: &Handle,
    title: &str,
    citations: Vec<Citation>,
    groups: &mut Vec<RecordGroup>,
) {
    // Only the citations that share a number or a view with another need their subjects read.
    let mut numbers: BTreeMap<String, Vec<Citation>> = BTreeMap::new();
    let mut views: BTreeMap<String, Vec<Citation>> = BTreeMap::new();
    for citation in citations {
        let page = recordnumber::split(&citation.page);
        if let Some(number) = &page.number {
            numbers
                .entry(recordnumber::key(number))
                .or_default()
                .push(citation.clone());
        }
        if !page.place.is_empty() {
            views
                .entry(page.place.to_lowercase())
                .or_default()
                .push(citation);
        }
    }
    let mut push = |kind: GroupKind, items: &[Candidate], part: &[usize]| {
        let mut citations: Vec<CitedRecord> =
            part.iter().map(|&i| items[i].record.clone()).collect();
        citations.sort_by(|a, b| {
            (a.page.number.is_none(), &a.gramps_id).cmp(&(b.page.number.is_none(), &b.gramps_id))
        });
        groups.push(RecordGroup {
            kind,
            source: source.clone(),
            source_title: title.to_owned(),
            citations,
        });
    };
    for list in numbers.into_values().filter(|l| l.len() > 1) {
        let items = candidates(db, list);
        for part in components(&items, Candidate::maybe) {
            if part.len() < 2 {
                continue;
            }
            let sure = part
                .iter()
                .all(|&a| part.iter().all(|&b| a == b || items[a].surely(&items[b])));
            let kind = if sure {
                GroupKind::Same
            } else {
                GroupKind::Doubtful
            };
            push(kind, &items, &part);
        }
    }
    for list in views.into_values().filter(|l| l.len() > 1) {
        let numbered = |c: &Citation| recordnumber::split(&c.page).number.is_some();
        if list.iter().all(numbered) {
            continue;
        }
        let items = candidates(db, list);
        let part: Vec<usize> = (0..items.len()).collect();
        push(GroupKind::NoNumber, &items, &part);
    }
}

fn candidates(db: &DbGeneric, citations: Vec<Citation>) -> Vec<Candidate> {
    citations
        .into_iter()
        .filter_map(|citation| {
            let handle = citation.handle.clone()?;
            Some(Candidate {
                record: CitedRecord {
                    gramps_id: citation.gramps_id.clone().unwrap_or_default(),
                    page: recordnumber::split(&citation.page),
                    date: citation.date().clone(),
                    subjects: subjects(db, &handle),
                    notes: citation.note_list.len(),
                    media: citation.media_list.len(),
                    handle,
                },
                citation,
            })
        })
        .collect()
}

/// Merge each list of citations into its first one, all in the transaction `name`: the number of citations merged away.
///
/// The one kept gets the notes, images, attributes, tags and references of the others, as `Citation.merge` combines them. Gramps' merge loses the page and the date of the citation that goes: here a number or a date the one kept lacks is taken from the others. Two notes with the same text, type and privacy become one; the other is removed from the tree when nothing else uses it.
pub fn merge(db: &mut DbGeneric, lists: &[Vec<Handle>], name: &str) -> Result<usize, MergeError> {
    db.with_txn(name, |db, trans| {
        // A citation can be in two lists: once merged away, the one kept stands for it.
        let mut gone: HashMap<Handle, Handle> = HashMap::new();
        let mut merged = 0;
        for list in lists {
            let mut left: Vec<Handle> = Vec::new();
            for handle in list {
                let mut handle = handle.clone();
                while let Some(kept) = gone.get(&handle) {
                    handle = kept.clone();
                }
                if !left.contains(&handle) {
                    left.push(handle);
                }
            }
            let Some((kept, others)) = left.split_first() else {
                continue;
            };
            for other in others {
                let mut phoenix = db.get_citation_from_handle(kept)?;
                let titanic = db.get_citation_from_handle(other)?;
                if phoenix.source_handle != titanic.source_handle {
                    return Err(MergeError::Assertion(
                        "the citations have the same source".to_owned(),
                    ));
                }
                if phoenix.date().is_empty() && phoenix.date().text.is_empty() {
                    *phoenix.date_mut() = titanic.date().clone();
                }
                if recordnumber::split(&phoenix.page).number.is_none()
                    && recordnumber::split(&titanic.page).number.is_some()
                {
                    phoenix.page = titanic.page.clone();
                }
                MergeCitationQuery::new(db, phoenix, titanic).execute_in(trans)?;
                gone.insert(other.clone(), kept.clone());
                merged += 1;
            }
            if others.is_empty() {
                continue;
            }
            let mut citation = db.get_citation_from_handle(kept)?;
            let mut seen: Vec<(String, i32, bool)> = Vec::new();
            let mut dropped: Vec<Handle> = Vec::new();
            citation.note_list.retain(|handle| {
                let Ok(note) = db.get_note_from_handle(handle) else {
                    return true;
                };
                let text = (note.get(), note.r#type.value(), note.private);
                if seen.contains(&text) {
                    dropped.push(handle.clone());
                    false
                } else {
                    seen.push(text);
                    true
                }
            });
            if !dropped.is_empty() {
                db.commit_citation(&mut citation, trans, None);
                for note in dropped {
                    if db.find_backlink_handles(&note, None).is_empty() {
                        db.remove(ObjKey::Note, &note, trans);
                    }
                }
            }
        }
        Ok(merged)
    })
}
