//! Where the user has looked for a record, and the tasks they gave themselves about someone. Each is kept in a note of type "To Do", so that Gramps shows it and an export to Gramps keeps it whole: on the person, or on the family for a marriage.
//!
//! The first line names the record ("Death record", "Acte de décès"), or is the user's own words for a task; each search follows on its line, with its date: "2026-12-03: Deaths of Vervins, 1903–1912: nothing". A record that cannot be found bears the tag [`NOT_FOUND`]. A task that is done bears the tag [`DONE`]; one about an event is on this event too, so that it stays with the person when the event goes. A To Do note written in Gramps is read the same way.

use saga_model::baseobj::Handle;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use super::{Act, Word};
use crate::ReadDb;

/// The tag of what the user gave up finding.
pub const NOT_FOUND: Word = Word {
    en: "Not found",
    fr: "Introuvable",
};

/// The tag of a task that is done.
pub const DONE: Word = Word {
    en: "Done",
    fr: "Fait",
};

/// The first line of the note about a record.
pub fn title_word(act: Act) -> Word {
    match act {
        Act::Birth => Word {
            en: "Birth record",
            fr: "Acte de naissance",
        },
        Act::Marriage => Word {
            en: "Marriage record",
            fr: "Acte de mariage",
        },
        Act::Death => Word {
            en: "Death record",
            fr: "Acte de décès",
        },
    }
}

/// What a search is kept on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Owner {
    Person(Handle),
    Family(Handle),
}

/// A place looked in, and what it gave.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Look {
    /// "2026-12-03"; empty for a line without a date.
    pub date: String,
    pub text: String,
}

/// What a To Do note says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    pub note: Handle,
    pub owner: Owner,
    /// The record it is about; `None` for a task, that [`Self::title`] names.
    pub act: Option<Act>,
    pub title: String,
    pub looks: Vec<Look>,
    pub not_found: bool,
    /// The event a task is about.
    pub event: Option<Handle>,
    /// The task is done.
    pub done: bool,
}

/// "2026-12-03: text", cut in two.
fn dated(line: &str) -> Option<(&str, &str)> {
    let (date, text) = line.split_at_checked(10)?;
    let digits = date.bytes().enumerate().all(|(i, b)| match i {
        4 | 7 => b == b'-',
        _ => b.is_ascii_digit(),
    });
    let text = text.trim_start().strip_prefix(':')?;
    digits.then(|| (date, text.trim_start()))
}

/// The title and the searches of a text.
pub fn parse(text: &str) -> (String, Vec<Look>) {
    let mut lines = text.trim().lines();
    let title = lines.next().unwrap_or_default().trim().to_owned();
    let mut looks: Vec<Look> = Vec::new();
    for line in lines {
        match (dated(line), looks.last_mut()) {
            (Some((date, text)), _) => looks.push(Look {
                date: date.to_owned(),
                text: text.to_owned(),
            }),
            (None, Some(look)) => {
                look.text.push('\n');
                look.text.push_str(line);
            }
            (None, None) if line.trim().is_empty() => {}
            (None, None) => looks.push(Look {
                date: String::new(),
                text: line.to_owned(),
            }),
        }
    }
    for look in &mut looks {
        look.text.truncate(look.text.trim_end().len());
    }
    (title, looks)
}

/// The text [`parse`] reads.
pub fn write(title: &str, looks: &[Look]) -> String {
    let mut text = title.trim().to_owned();
    for look in looks {
        text.push('\n');
        if !look.date.is_empty() {
            text.push_str(&look.date);
            text.push_str(": ");
        }
        text.push_str(look.text.trim());
    }
    text
}

fn read(db: &dyn ReadDb, owner: &Owner, handle: &Handle) -> Option<Search> {
    let note: Note = db.get_note_from_handle(handle).ok()?;
    if note.get_type().value() != NoteType::TODO {
        return None;
    }
    let (title, looks) = parse(&note.get());
    let acts: &[Act] = match owner {
        Owner::Person(_) => &[Act::Birth, Act::Death],
        Owner::Family(_) => &[Act::Marriage],
    };
    let act = acts.iter().copied().find(|act| title_word(*act).is(&title));
    let tagged = |word: &Word| {
        note.tag_list.iter().any(|tag| {
            db.get_tag_from_handle(tag)
                .is_ok_and(|tag| word.is(tag.get_name()))
        })
    };
    let event = match act {
        Some(_) => None,
        None => db
            .find_backlink_handles(handle, Some(&["Event"]))
            .into_iter()
            .map(|(_, event)| event)
            .next(),
    };
    Some(Search {
        note: handle.clone(),
        owner: owner.clone(),
        act,
        title,
        looks,
        not_found: tagged(&NOT_FOUND),
        event,
        done: act.is_none() && tagged(&DONE),
    })
}

/// The searches kept on a person and on their families.
pub fn of_person(db: &dyn ReadDb, person: &Person) -> Vec<Search> {
    let mut found = Vec::new();
    if let Some(handle) = &person.handle {
        let owner = Owner::Person(handle.clone());
        found.extend(person.note_list.iter().filter_map(|n| read(db, &owner, n)));
    }
    for handle in &person.family_list {
        if let Ok(family) = db.get_family_from_handle(handle) {
            let owner = Owner::Family(handle.clone());
            found.extend(family.note_list.iter().filter_map(|n| read(db, &owner, n)));
        }
    }
    found
}

/// What a To Do note says, with the person or the family it is on; `None` for another note, and for one that is on neither.
pub fn of_note(db: &dyn ReadDb, note: &Handle) -> Option<Search> {
    db.find_backlink_handles(note, Some(&["Person", "Family"]))
        .into_iter()
        .map(|(class, owner)| match class.as_str() {
            "Person" => Owner::Person(owner),
            _ => Owner::Family(owner),
        })
        .find_map(|owner| read(db, &owner, note))
}

/// The search about a record, among those of its person.
pub fn about<'a>(searches: &'a [Search], act: Act, family: Option<&str>) -> Option<&'a Search> {
    searches.iter().find(|search| {
        search.act == Some(act)
            && match &search.owner {
                Owner::Person(_) => true,
                Owner::Family(handle) => Some(handle.as_str()) == family,
            }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_read_as_it_was_written() {
        let looks = vec![
            Look {
                date: "2026-12-03".into(),
                text: "Décès de Vervins : rien\nà revoir après 1912".into(),
            },
            Look {
                date: "2026-12-04".into(),
                text: "Geneanet".into(),
            },
        ];
        let text = write("Acte de décès", &looks);
        assert_eq!(
            text,
            "Acte de décès\n2026-12-03: Décès de Vervins : rien\nà revoir après 1912\n2026-12-04: Geneanet"
        );
        assert_eq!(parse(&text), ("Acte de décès".to_owned(), looks));
    }

    /// A note written by hand in Gramps, with accents where a date would be.
    #[test]
    fn a_note_without_dates_is_read() {
        let (title, looks) = parse("Contrat de mariage\n\nété à Laon, é\nsuite");
        assert_eq!(title, "Contrat de mariage");
        assert_eq!(looks.len(), 1);
        assert_eq!(looks[0].date, "");
        assert_eq!(looks[0].text, "été à Laon, é\nsuite");
        assert_eq!(parse(""), (String::new(), Vec::new()));
    }

    #[test]
    fn a_title_is_known_in_both_languages() {
        assert!(title_word(Act::Death).is(" acte de DÉCÈS "));
        assert!(title_word(Act::Death).is("Death record"));
        assert!(!title_word(Act::Death).is("Birth record"));
    }
}
