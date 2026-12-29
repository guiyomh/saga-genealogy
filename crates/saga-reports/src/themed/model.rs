//! What each page of a themed book shows, whatever its theme: read from what a report wrote ([`super::record`]) and from the people it names ([`super::people`]).

use crate::registry::ReportClass;
use std::rc::Rc;

use saga_calc::pyvalue::PyValue;
use saga_calc::relationship::get_relationship_calculator;
use saga_model::eventtype::EventType;
use saga_model::mediaref::MediaRef;
use saga_model::notetype::NoteType;
use saga_model::sagatype::SagaType;

use super::people::{Fact, Gender, People, Person, Photo, joined};
use super::record::{Block, Cell, Para, Piece, Table, paras};
use super::words::{Words, capital};
use crate::menu::Menu;

/// A line of a page: what it is, then what it says.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub label: String,
    pub lines: Vec<Para>,
}

impl Row {
    fn new(label: &str, text: &str) -> Row {
        Row {
            label: label.to_owned(),
            lines: vec![para(text)],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Section {
    pub title: String,
    pub rows: Vec<Row>,
}

/// An event of a life or of a couple.
#[derive(Debug, Clone, Default)]
pub struct Moment {
    pub label: String,
    pub fact: Fact,
    pub description: String,
    /// The numbers of its sources.
    pub sources: String,
    /// Its attributes and notes.
    pub more: Vec<Para>,
    kind: i32,
    handle: String,
}

/// A place of a life, on its map.
#[derive(Debug, Clone)]
pub struct Stop {
    pub name: String,
    pub at: (f64, f64),
    /// What happened there: the event, and its date.
    pub moments: Vec<(String, String)>,
}

/// The image of a record: a birth certificate, a page of a register.
#[derive(Debug, Clone)]
pub struct Act {
    pub title: String,
    pub when: String,
    pub photo: Photo,
    /// What it says, when someone wrote it down.
    pub text: String,
    pub source: String,
}

/// A couple, seen from one of them.
#[derive(Debug, Clone, Default)]
pub struct Union {
    pub partner: Option<Rc<Person>>,
    pub moments: Vec<Moment>,
    pub rows: Vec<Row>,
    pub children: Vec<Rc<Person>>,
}

impl Union {
    pub fn wedding(&self) -> Option<&Moment> {
        self.moments.iter().find(|m| m.is(EventType::MARRIAGE))
    }
}

impl Moment {
    pub fn is(&self, kind: i32) -> bool {
        self.kind == kind
    }

    /// The number of its type in `EventType`.
    pub fn code(&self) -> i32 {
        self.kind
    }
}

/// The sheet of a person.
#[derive(Debug, Clone, Default)]
pub struct Life {
    pub person: Rc<Person>,
    /// "Mother of Julie": who they are for the home person of the tree.
    pub relation: String,
    pub name_sources: String,
    /// The age at the death, in years, when it is sure.
    pub age: Option<i64>,
    pub parents: [Option<Rc<Person>>; 2],
    /// The lines under the name.
    pub facts: Vec<(String, String)>,
    pub moments: Vec<Moment>,
    pub unions: Vec<Union>,
    pub sections: Vec<Section>,
    pub notes: Vec<Vec<Para>>,
    pub notes_title: String,
    pub pictures: Vec<(Photo, String)>,
    pub sources: Sources,
    pub stops: Vec<Stop>,
    pub acts: Vec<Act>,
}

/// The sources cited in a page, under their title.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    pub title: String,
    /// The number, the text, and whether it is a page of the source above.
    pub lines: Vec<(String, String, bool)>,
}

/// One of a couple.
#[derive(Debug, Clone, Default)]
pub struct Partner {
    pub person: Rc<Person>,
    /// When the report gives them.
    pub parents: [Option<Rc<Person>>; 2],
    pub sources: String,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone)]
pub struct Child {
    pub person: Rc<Person>,
    pub rows: Vec<Row>,
}

/// The sheet of a family.
#[derive(Debug, Clone, Default)]
pub struct Family {
    pub partners: Vec<Partner>,
    pub wedding: Option<Fact>,
    pub sections: Vec<Section>,
    pub children: Vec<Child>,
    pub notes: Vec<Vec<Para>>,
    pub sources: Sources,
}

/// A person of a detailed list.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub number: String,
    /// The numbers of the sources of the name.
    pub sources: String,
    pub person: Option<Rc<Person>>,
    pub name: String,
    pub text: Vec<Para>,
    pub children_title: String,
    pub children: Vec<(Option<Rc<Person>>, String)>,
}

#[derive(Debug, Clone)]
pub struct Branch {
    /// From 0.
    pub level: usize,
    pub person: Option<Rc<Person>>,
    pub name: String,
    pub partners: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Anniversary {
    pub day: String,
    pub kind: Kind,
    pub person: Option<Rc<Person>>,
    pub who: String,
    pub relation: String,
    pub year: String,
    pub years: String,
    /// A round number of years.
    pub round: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Birth,
    Wedding,
    Death,
    Holiday,
}

#[derive(Debug, Clone, Default)]
pub struct PlaceCard {
    pub name: String,
    /// The larger places it is in.
    pub region: String,
    pub coordinates: Option<(f64, f64)>,
    pub details: Vec<String>,
    pub events: Vec<PlaceEvent>,
}

#[derive(Debug, Clone, Default)]
pub struct PlaceEvent {
    /// The number of its type in `EventType`.
    pub code: i32,
    pub year: String,
    pub date: String,
    /// The day and the month, when the date is a day.
    pub day: String,
    pub kind: String,
    pub who: String,
    pub people: Vec<Rc<Person>>,
}

/// A value of a table, with the person it names.
pub type Value = (String, Option<Rc<Person>>);

#[derive(Debug, Clone, Default)]
pub struct Grid {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

/// The groups of a list: each its title and what it holds.
pub type Groups<T> = Vec<(String, Vec<T>)>;

/// A page, or a list that goes on over several.
#[derive(Debug, Clone)]
pub enum Page {
    Cover {
        title: String,
        subtitle: String,
        footer: String,
        photo: Option<Photo>,
    },
    Contents,
    Index,
    Text {
        title: String,
        top: Vec<Para>,
        middle: Vec<Para>,
        bottom: Vec<Para>,
    },
    Life(Box<Life>),
    Family(Box<Family>),
    /// The ancestors by number.
    Numbered {
        of: Rc<Person>,
        groups: Groups<(String, Option<Rc<Person>>, String)>,
    },
    Detailed {
        of: Rc<Person>,
        up: bool,
        groups: Groups<Entry>,
        sources: Sources,
    },
    Tree {
        of: Rc<Person>,
        rows: Vec<Branch>,
    },
    Kinship {
        of: Rc<Person>,
        groups: Groups<(Option<Rc<Person>>, String)>,
    },
    Calendar {
        title: String,
        lines: Vec<String>,
        months: Groups<Anniversary>,
    },
    Counts {
        of: Rc<Person>,
        /// The generation, how many ancestors are known and how many there could be.
        rows: Vec<(String, usize, usize)>,
        /// Who is known in each generation above, from the father's side; the first seven at most.
        tree: Vec<Vec<bool>>,
    },
    Ends {
        of: Rc<Person>,
        groups: Groups<(Option<Rc<Person>>, String, Vec<String>)>,
    },
    Places(Vec<PlaceCard>),
    Records {
        subtitle: String,
        /// The name, the value and the people of each rank.
        groups: Groups<(String, String, Vec<Rc<Person>>)>,
        footer: String,
    },
    Notes(Grid),
    Tag {
        name: String,
        grids: Vec<Grid>,
    },
    Summary {
        groups: Groups<(String, String)>,
    },
    /// A report without a page of its own.
    Plain {
        title: String,
        paras: Vec<Para>,
    },
}

/// A paragraph of plain text.
pub fn para(text: &str) -> Para {
    Para {
        pieces: vec![Piece {
            text: text.to_owned(),
            ..Piece::default()
        }],
        ..Para::default()
    }
}

/// The numbers of the sources of a row, and what is under its first line.
pub fn beside(rows: &[Row], label: &str) -> (String, Vec<Para>) {
    let Some(row) = rows.iter().find(|r| r.label == label) else {
        return (String::new(), Vec::new());
    };
    let first = row.lines.first();
    let numbers: Vec<String> = first
        .iter()
        .flat_map(|p| &p.pieces)
        .filter(|p| p.raised)
        .map(|p| p.text.clone())
        .collect();
    let more = row.lines.iter().skip(1).cloned().collect();
    (numbers.join(", "), more)
}

/// What reads the pages of a report.
pub struct Reader<'a> {
    pub people: &'a People<'a>,
    pub words: Words<'a>,
    pub map: bool,
    pub records: bool,
}

/// The first text of a cell.
fn cell_text(cell: Option<&Cell>) -> String {
    let texts: Vec<String> = cell.map_or(Vec::new(), |c| {
        paras(&c.blocks).iter().map(|p| p.text()).collect()
    });
    texts.join(" ").trim().to_owned()
}

fn about<'b>(blocks: &'b [Block], wanted: &str) -> Option<&'b str> {
    blocks.iter().find_map(|b| match b {
        Block::About { kind, handle } if *kind == wanted => Some(handle.as_str()),
        _ => None,
    })
}

fn owned(paras: Vec<&Para>) -> Vec<Para> {
    paras
        .into_iter()
        .filter(|p| !p.is_blank())
        .cloned()
        .collect()
}

/// The whole numbers of a text.
fn numbers(text: &str) -> Vec<usize> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
}

impl Reader<'_> {
    /// The pages a report's text makes. `class` is the report's class in Gramps.
    pub fn pages(&self, class: ReportClass, blocks: &[Block], menu: &Menu) -> Vec<Page> {
        let page = match class {
            ReportClass::SimpleBookTitle => self.cover(blocks),
            ReportClass::TableOfContents => Page::Contents,
            ReportClass::AlphabeticalIndex => Page::Index,
            ReportClass::CustomText => text(blocks),
            ReportClass::FamilyGroup => return self.split(blocks, "family", |b| self.family(b)),
            ReportClass::IndivCompleteReport => {
                return self.split(blocks, "person", |b| self.life(b));
            }
            ReportClass::PlaceReport => Page::Places(self.places(blocks)),
            ReportClass::RecordsReport => self.records(blocks),
            ReportClass::NoteLinkReport => {
                let (_, grids) = self.grids(blocks);
                Page::Notes(grids.into_iter().next().unwrap_or_default())
            }
            ReportClass::TagReport => Page::Tag {
                name: menu
                    .get_option_by_name("tag")
                    .map(|o| o.get_value().py_str())
                    .unwrap_or_default(),
                grids: self.grids(blocks).1,
            },
            ReportClass::SummaryReport => summary(blocks),
            ReportClass::BirthdayReport => self.calendar(blocks),
            _ => match self.centre(menu).map(|of| self.centred(class, blocks, of)) {
                Some(Some(page)) => page,
                _ => plain(blocks),
            },
        };
        vec![page]
    }

    /// The person the report starts from.
    fn centre(&self, menu: &Menu) -> Option<Rc<Person>> {
        let option = menu.get_option_by_name("pid")?;
        let id = match option.get_value() {
            PyValue::Str(id) => id.clone(),
            _ => return None,
        };
        let person = self.people.db.get_person_from_saga_id(&id).ok()??;
        self.people.get(person.handle.as_deref()?)
    }

    fn centred(&self, class: ReportClass, blocks: &[Block], of: Rc<Person>) -> Option<Page> {
        Some(match class {
            ReportClass::AncestorReport => Page::Numbered {
                groups: self.numbered(blocks),
                of,
            },
            ReportClass::DetAncestorReport => self.detailed(blocks, of, true),
            ReportClass::DetDescendantReport => self.detailed(blocks, of, false),
            ReportClass::DescendantReport => Page::Tree {
                rows: self.tree(blocks),
                of,
            },
            ReportClass::KinshipReport => Page::Kinship {
                groups: self.kinship(blocks),
                of,
            },
            ReportClass::NumberOfAncestorsReport => {
                let rows = self.counts(blocks);
                Page::Counts {
                    tree: self.known_above(&of.handle, rows.len().saturating_sub(1)),
                    rows,
                    of,
                }
            }
            ReportClass::EndOfLineReport => Page::Ends {
                groups: self.ends(blocks),
                of,
            },
            _ => return None,
        })
    }

    /// One page for each object the report writes about.
    fn split(&self, blocks: &[Block], kind: &str, page: impl Fn(&[Block]) -> Page) -> Vec<Page> {
        let mut starts: Vec<usize> = blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| matches!(b, Block::About { kind: k, .. } if *k == kind))
            .map(|(i, _)| i)
            .collect();
        starts.push(blocks.len());
        starts
            .windows(2)
            .map(|w| page(&blocks[w[0]..w[1]]))
            .collect()
    }

    fn named(&self, p: &Para) -> Option<Rc<Person>> {
        self.people.get(p.person()?)
    }

    fn cover(&self, blocks: &[Block]) -> Page {
        let of = |style: &str| {
            let lines = paras(blocks);
            let found = lines.iter().find(|p| p.style == style);
            found.map(|p| p.text()).unwrap_or_default()
        };
        Page::Cover {
            title: of("SBT-Title"),
            subtitle: of("SBT-Subtitle"),
            footer: of("SBT-Footer"),
            photo: blocks.iter().find_map(|b| match b {
                Block::Picture { path, crop } => self.people.photos.get(path, *crop),
                _ => None,
            }),
        }
    }

    // The sheet of a person.

    fn moment(&self, label: &str, cell: &Cell) -> Option<Moment> {
        let handle = about(&cell.blocks, "event")?;
        let event = self.people.db.get_event_from_handle(handle).ok()?;
        let mut lines = paras(&cell.blocks).into_iter();
        let sources = lines.next().map(Para::sources).unwrap_or_default();
        Some(Moment {
            label: label.to_owned(),
            fact: self.people.fact(&event),
            description: event.description.trim().to_owned(),
            sources,
            more: owned(lines.collect()),
            kind: event.r#type.value(),
            handle: handle.to_owned(),
        })
    }

    fn life(&self, blocks: &[Block]) -> Page {
        let handle = about(blocks, "person").unwrap_or_default();
        let person = self.people.get(handle).unwrap_or_default();
        let mut life = Life {
            parents: self.people.parents(handle),
            person: person.clone(),
            sources: sources(blocks),
            ..Life::default()
        };
        for block in blocks {
            let Block::Table(table) = block else { continue };
            match table.name.as_str() {
                "person" => {
                    let values = table.rows.first().and_then(|r| r.get(1));
                    let name = values.and_then(|c| paras(&c.blocks).into_iter().next());
                    life.name_sources = name.map(Para::sources).unwrap_or_default();
                }
                "homerelation" => {}
                "three" => self.union(table, &mut life),
                "images" => self.gallery(table, &mut life),
                "note" => {
                    let (title, rows) = headed(table);
                    life.notes_title = title.unwrap_or_default();
                    life.notes = rows
                        .iter()
                        .map(|r| owned(r.iter().flat_map(|c| paras(&c.blocks)).collect()))
                        .filter(|n| !n.is_empty())
                        .collect();
                }
                _ => self.section(table, &mut life),
            }
        }
        life.relation = self.relation(&person);
        life.age = self.age(&life);
        life.facts = self.facts(&life);
        if self.map {
            life.stops = stops(&life);
        }
        if self.records {
            life.acts = self.acts(&life);
        }
        Page::Life(Box::new(life))
    }

    /// "Mother of Julie", for the home person of the tree; empty for a stranger.
    fn relation(&self, person: &Person) -> String {
        let db = self.people.db;
        let locale = self.people.saga_locale();
        let Ok(Some(home)) = db.get_default_person() else {
            return String::new();
        };
        let Some(home_card) = home.handle.as_deref().and_then(|h| self.people.get(h)) else {
            return String::new();
        };
        if home_card.handle == person.handle {
            return String::new();
        }
        let Some(record) = self.people.record(&person.handle) else {
            return String::new();
        };
        let relation = get_relationship_calculator(true, Some(locale))
            .get_one_relationship(db, Some(&home), &record, Some(locale))
            .map(|(text, _, _)| text)
            .unwrap_or_default();
        if relation.is_empty() {
            return relation;
        }
        let text = self.words.with("RELATION of %s", &home_card.first);
        capital(&text.replacen("RELATION", &relation, 1))
    }

    fn section(&self, table: &Table, life: &mut Life) {
        let (title, rows) = headed(table);
        let mut section = Section {
            title: title.clone().unwrap_or_default(),
            rows: Vec::new(),
        };
        for row in rows {
            let label = cell_text(row.first());
            if let Some(moment) = row.get(1).and_then(|c| self.moment(&label, c)) {
                life.moments.push(moment);
                continue;
            }
            // The titles of the columns.
            if row.len() > 2
                && row
                    .iter()
                    .skip(1)
                    .flat_map(|c| paras(&c.blocks))
                    .any(|p| p.style == "IDS-TableSection")
            {
                if !label.is_empty() && section.title.is_empty() && title.is_none() {
                    section.title = label;
                }
                continue;
            }
            let row = match row.len() {
                0 => continue,
                1 => Row {
                    label: String::new(),
                    lines: owned(paras(&row[0].blocks)),
                },
                2 => Row {
                    label,
                    lines: owned(paras(&row[1].blocks)),
                },
                _ => {
                    let texts: Vec<String> = row.iter().map(|c| cell_text(Some(c))).collect();
                    let mut texts = texts.into_iter().filter(|t| !t.is_empty());
                    let label = texts.next().unwrap_or_default();
                    Row::new(&label, &texts.collect::<Vec<_>>().join(", "))
                }
            };
            if !row.lines.iter().all(Para::is_blank) || !row.label.is_empty() {
                section.rows.push(row);
            }
        }
        match life.sections.last_mut() {
            Some(last) if title.is_none() && last.rows.is_empty() => {
                last.rows = section.rows;
            }
            _ if title.is_none() && section.rows.is_empty() => {}
            _ => life.sections.push(section),
        }
        // A heading whose rows were all events, or whose rows come in the next table.
        if life
            .sections
            .last()
            .is_some_and(|s| s.rows.is_empty() && !table.name.starts_with("ordinances"))
        {
            life.sections.pop();
        }
    }

    fn union(&self, table: &Table, life: &mut Life) {
        let family = table
            .rows
            .iter()
            .flatten()
            .find_map(|c| about(&c.blocks, "family"));
        let Some(family) = family.and_then(|h| self.people.db.get_family_from_handle(h).ok())
        else {
            return;
        };
        let of = [&family.father_handle, &family.mother_handle]
            .into_iter()
            .flatten()
            .find(|h| **h != life.person.handle);
        let mut union = Union {
            partner: of.and_then(|h| self.people.get(h)),
            ..Union::default()
        };
        for row in &table.rows {
            let label = cell_text(row.first());
            let Some(cell) = row.get(1) else { continue };
            if let Some(moment) = self.moment(&label, cell) {
                union.moments.push(moment);
                continue;
            }
            let lines = paras(&cell.blocks);
            let children: Vec<_> = lines.iter().filter_map(|p| self.named(p)).collect();
            if cell.style == "IDS-ListCell" && !children.is_empty() {
                union.children = children;
            } else {
                union.rows.push(Row {
                    label,
                    lines: owned(lines),
                });
            }
        }
        life.unions.push(union);
    }

    fn gallery(&self, table: &Table, life: &mut Life) {
        for cell in table.rows.iter().flatten() {
            let mut caption = String::new();
            for block in &cell.blocks {
                match block {
                    Block::Para(p) if p.style == "IDS-ImageCaption" => caption = p.text(),
                    Block::Picture { path, crop } => {
                        if let Some(photo) = self.people.photos.get(path, *crop) {
                            life.pictures.push((photo, caption.clone()));
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// What stands under the name: the first names, the birth, the baptism, the death and the trades.
    fn facts(&self, life: &Life) -> Vec<(String, String)> {
        let w = &self.words;
        let person = &life.person;
        let mut facts = Vec::new();
        if person.given != person.first && person.given.contains(' ') {
            facts.push((w.t("First names"), person.given.clone()));
        }
        let find = |kinds: &[i32]| {
            let found = life.moments.iter().find(|m| kinds.contains(&m.kind));
            found.map(|m| m.fact.clone())
        };
        let mut add = |label: String, fact: Option<Fact>, end: String| {
            if let Some(line) = fact.map(|f| f.line()).filter(|l| !l.is_empty()) {
                facts.push((label, line + &end));
            }
        };
        add(
            w.born(person.gender),
            person.birth.clone().or_else(|| find(&[EventType::BIRTH])),
            String::new(),
        );
        let baptised = w.of(
            person.gender,
            ["Baptised|male", "Baptised|female", "Baptism"],
        );
        add(
            baptised,
            find(&[
                EventType::BAPTISM,
                EventType::CHRISTEN,
                EventType::ADULT_CHRISTEN,
            ]),
            String::new(),
        );
        add(
            w.died(person.gender),
            person.death.clone(),
            life.age.map_or(String::new(), |years| {
                format!(", {}", w.with("at the age of %s", &years.to_string()))
            }),
        );
        let trades: Vec<&str> = life
            .moments
            .iter()
            .filter(|m| m.is(EventType::OCCUPATION))
            .map(|m| m.description.as_str())
            .collect();
        if !joined(&trades).is_empty() {
            facts.push((w.t("Occupation"), joined(&trades)));
        }
        facts
    }

    /// The age at the death, when both dates are days.
    fn age(&self, life: &Life) -> Option<i64> {
        let day = |event_ref: Option<&saga_model::eventref::EventRef>| {
            use saga_model::datebase::DateBase;
            let event = self.people.event(event_ref?.r#ref.as_ref())?;
            let date = event.get_date_object();
            let sure = date.get_modifier() == saga_date::date::Modifier::None;
            Some(date.get_ymd()).filter(|(y, m, d)| sure && *y != 0 && *m != 0 && *d != 0)
        };
        let record = self.people.record(&life.person.handle)?;
        let (birth, death) = (day(record.get_birth_ref())?, day(record.get_death_ref())?);
        let years = death.0 - birth.0 - i64::from((death.1, death.2) < (birth.1, birth.2));
        (years > 1).then_some(years)
    }

    /// The images of the records of a life: those of its events, and of the sources they cite.
    fn acts(&self, life: &Life) -> Vec<Act> {
        let db = self.people.db;
        let mut seen: Vec<String> = Vec::new();
        let mut acts = Vec::new();
        let mut add =
            |title: &str, when: &str, media: &[MediaRef], source: &str, notes: &[String]| {
                for media_ref in media {
                    let handle = media_ref.r#ref.clone().unwrap_or_default();
                    if seen.contains(&handle) {
                        continue;
                    }
                    let Some(photo) = self.people.picture(media_ref) else {
                        continue;
                    };
                    seen.push(handle.clone());
                    let object = db.get_media_from_handle(&handle).ok();
                    // The text of the record first: that of the image may be of another one it shows.
                    let mut said = self.text_of(notes, &[NoteType::TRANSCRIPT]);
                    if said.is_empty() {
                        said = object
                            .map(|m| self.transcript(&m.note_list))
                            .unwrap_or_default();
                    }
                    if said.is_empty() {
                        said = self.transcript(notes);
                    }
                    acts.push(Act {
                        title: title.to_owned(),
                        when: when.to_owned(),
                        photo,
                        text: said,
                        source: source.to_owned(),
                    });
                }
            };
        let weddings = life.unions.iter().flat_map(|u| &u.moments);
        let mut moments: Vec<&Moment> = life.moments.iter().chain(weddings).collect();
        moments.sort_by_key(|m| m.fact.sort);
        for moment in moments {
            let Ok(event) = db.get_event_from_handle(&moment.handle) else {
                continue;
            };
            let when = moment.fact.line();
            add(
                &moment.label,
                &when,
                &event.media_list,
                "",
                &event.note_list,
            );
            for citation in &event.citation_list {
                let Ok(citation) = db.get_citation_from_handle(citation) else {
                    continue;
                };
                let source = citation
                    .source_handle
                    .as_deref()
                    .and_then(|h| db.get_source_from_handle(h).ok());
                let title = source.as_ref().map(|s| s.title.clone()).unwrap_or_default();
                let line = joined(&[&title, citation.page.trim()]);
                add(
                    &moment.label,
                    &when,
                    &citation.media_list,
                    &line,
                    &citation.note_list,
                );
                if let Some(source) = source {
                    add(
                        &moment.label,
                        &when,
                        &source.media_list,
                        &line,
                        &citation.note_list,
                    );
                }
            }
        }
        acts
    }

    /// The text of a record, when a note holds it.
    fn transcript(&self, notes: &[String]) -> String {
        let kinds = [
            NoteType::TRANSCRIPT,
            NoteType::SOURCE_TEXT,
            NoteType::CITATION,
        ];
        self.text_of(notes, &kinds)
    }

    /// The text of the first note of one of these types.
    fn text_of(&self, notes: &[String], kinds: &[i32]) -> String {
        notes
            .iter()
            .filter_map(|h| self.people.db.get_note_from_handle(h).ok())
            .find(|n| kinds.contains(&n.r#type.value()))
            .map(|n| n.text.string.trim().to_owned())
            .unwrap_or_default()
    }

    // The sheet of a family.

    fn family(&self, blocks: &[Block]) -> Page {
        let mut family = Family {
            sources: sources(blocks),
            ..Family::default()
        };
        let record = about(blocks, "family")
            .and_then(|h| self.people.db.get_family_from_handle(h).ok())
            .unwrap_or_default();
        family.wedding = record.event_ref_list.iter().find_map(|r| {
            let event = self.people.event(r.r#ref.as_ref())?;
            (event.r#type.value() == EventType::MARRIAGE).then(|| self.people.fact(&event))
        });
        for handle in [&record.father_handle, &record.mother_handle]
            .into_iter()
            .flatten()
        {
            if let Some(person) = self.people.get(handle) {
                family.partners.push(Partner {
                    person,
                    ..Partner::default()
                });
            }
        }
        let mut title = String::new();
        let mut note = false;
        for block in blocks {
            match block {
                Block::Table(t) if t.name == "Couple" => {
                    for cell in t.rows.iter().flatten() {
                        self.partner(cell, &mut family);
                    }
                }
                Block::Table(t) if t.name == "Children" => {
                    for row in &t.rows {
                        self.child(row, &mut family);
                    }
                }
                Block::Table(t) => {
                    let rows = facts_of(t);
                    if !rows.is_empty() {
                        family.sections.push(Section {
                            title: std::mem::take(&mut title),
                            rows,
                        });
                    }
                }
                Block::Para(p) if p.style == "Saga-Section" => {
                    title = p.text();
                    note = false;
                }
                Block::Para(p) if p.style == "FGR-Note" && !p.is_blank() => {
                    match family.notes.last_mut() {
                        Some(last) if note => last.push(p.clone()),
                        _ => family.notes.push(vec![p.clone()]),
                    }
                    note = true;
                }
                _ => {}
            }
        }
        Page::Family(Box::new(family))
    }

    fn partner(&self, cell: &Cell, family: &mut Family) {
        let lines = paras(&cell.blocks);
        let Some(name) = lines.iter().find(|p| p.style == "Saga-Name") else {
            return;
        };
        let handle = name.person().unwrap_or_default();
        let Some(partner) = family
            .partners
            .iter_mut()
            .find(|p| p.person.handle == handle)
        else {
            return;
        };
        partner.sources = name.sources();
        for block in &cell.blocks {
            // The picture stands with the name in a table of its own.
            if let Block::Table(t) = block
                && t.name != "Portrait"
            {
                partner.rows.extend(facts_of(t));
            }
        }
        let parents: Vec<Para> = lines
            .iter()
            .filter(|p| p.style == "Saga-Parents")
            .map(|p| (*p).clone())
            .collect();
        if !parents.is_empty() {
            partner.parents = self.people.parents(handle);
            let names = partner.parents.iter().flatten();
            let names: Vec<&str> = names.map(|p| p.name.as_str()).collect();
            let row = if names.is_empty() {
                Row {
                    label: String::new(),
                    lines: parents,
                }
            } else {
                Row::new(&self.words.t("Parents"), &joined(&names))
            };
            partner.rows.push(row);
        }
    }

    fn child(&self, row: &[Cell], family: &mut Family) {
        for cell in row {
            let lines = paras(&cell.blocks);
            let Some(person) = lines
                .iter()
                .find(|p| p.style == "Saga-Child")
                .and_then(|p| self.named(p))
            else {
                continue;
            };
            let mut rows = Vec::new();
            tables(&cell.blocks, &mut |t| {
                if t.name == "Facts" {
                    rows.extend(facts_of(t));
                }
            });
            family.children.push(Child { person, rows });
        }
    }

    // The lists.

    fn numbered(&self, blocks: &[Block]) -> Groups<(String, Option<Rc<Person>>, String)> {
        let mut groups: Groups<_> = Vec::new();
        for p in paras(blocks) {
            match p.style.as_str() {
                "AHN-Generation" => groups.push((p.text(), Vec::new())),
                "AHN-Entry" => {
                    let number = p.leader.clone().unwrap_or_default();
                    let name = p.pieces.first().map(|p| p.text.clone()).unwrap_or_default();
                    if let Some((_, group)) = groups.last_mut() {
                        group.push((
                            number.trim().trim_end_matches('.').to_owned(),
                            self.named(p),
                            name,
                        ));
                    }
                }
                _ => {}
            }
        }
        groups
    }

    fn detailed(&self, blocks: &[Block], of: Rc<Person>, up: bool) -> Page {
        let mut groups: Groups<Entry> = Vec::new();
        for p in paras(blocks) {
            let Some((_, style)) = p.style.split_once('-') else {
                continue;
            };
            if style == "Generation" {
                groups.push((p.text(), Vec::new()));
                continue;
            }
            let Some((_, entries)) = groups.last_mut() else {
                continue;
            };
            if style == "First-Entry" {
                // The name, bold, then the sentences.
                let bold = p.pieces.iter().take_while(|p| p.bold).count();
                let mut text = p.clone();
                let head: Vec<Piece> = text.pieces.drain(..bold).collect();
                let sources: Vec<String> = head
                    .into_iter()
                    .filter(|p| p.raised)
                    .map(|p| p.text)
                    .collect();
                let person = self.named(p);
                entries.push(Entry {
                    number: p
                        .leader
                        .as_deref()
                        .unwrap_or_default()
                        .trim()
                        .trim_end_matches('.')
                        .to_owned(),
                    name: person
                        .as_ref()
                        .map_or_else(|| p.text(), |person| person.name.clone()),
                    person,
                    sources: sources.join(", "),
                    text: Some(text).filter(|t| !t.is_blank()).into_iter().collect(),
                    ..Entry::default()
                });
                continue;
            }
            let Some(entry) = entries.last_mut() else {
                continue;
            };
            match style {
                "ChildTitle" => entry.children_title = p.text(),
                "ChildList" => {
                    let person = self.named(p);
                    entry.children.push((person, p.text()));
                }
                _ if p.style.starts_with("Endnotes") || p.is_blank() => {}
                "Title" => {}
                _ => entry.text.push(p.clone()),
            }
        }
        Page::Detailed {
            of,
            up,
            groups,
            sources: sources(blocks),
        }
    }

    fn tree(&self, blocks: &[Block]) -> Vec<Branch> {
        let mut rows: Vec<Branch> = Vec::new();
        for p in paras(blocks) {
            if p.style.starts_with("DR-Spouse") {
                if let Some(row) = rows.last_mut() {
                    let person = self.named(p);
                    row.partners
                        .push(person.map_or_else(|| p.text(), |q| q.name.clone()));
                }
            } else if let Some(level) = p.style.strip_prefix("DR-Level") {
                rows.push(Branch {
                    level: level.parse::<usize>().unwrap_or(1).saturating_sub(1),
                    person: self.named(p),
                    name: p.text(),
                    partners: Vec::new(),
                });
            }
        }
        rows
    }

    fn kinship(&self, blocks: &[Block]) -> Groups<(Option<Rc<Person>>, String)> {
        let mut groups: Groups<_> = Vec::new();
        for p in paras(blocks) {
            match p.style.as_str() {
                "KIN-Subtitle" => groups.push((p.text(), Vec::new())),
                "KIN-Normal" if !p.is_blank() => {
                    if let Some((_, group)) = groups.last_mut() {
                        group.push((self.named(p), p.text()));
                    }
                }
                _ => {}
            }
        }
        groups
    }

    fn calendar(&self, blocks: &[Block]) -> Page {
        let mut months: Groups<Anniversary> = Vec::new();
        let mut lines = Vec::new();
        let mut title = String::new();
        for block in blocks {
            match block {
                Block::Para(p) if p.style == "BIR-Title" => title = p.text(),
                Block::Para(p) if p.style == "BIR-Monthstyle" => {
                    months.push((p.text(), Vec::new()));
                }
                Block::Para(p) if !p.is_blank() && p.style != "Saga-Legend" => {
                    lines.push(p.text());
                }
                Block::Table(t) if t.name == "Days" => {
                    let Some((_, month)) = months.last_mut() else {
                        continue;
                    };
                    for row in &t.rows {
                        let day = cell_text(row.first());
                        for cell in row.iter().skip(1) {
                            tables(&cell.blocks, &mut |t| {
                                for event in &t.rows {
                                    month.push(self.anniversary(&day, event));
                                }
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        Page::Calendar {
            title,
            lines,
            months,
        }
    }

    fn anniversary(&self, day: &str, row: &[Cell]) -> Anniversary {
        let mut out = Anniversary {
            day: day.to_owned(),
            ..Anniversary::default()
        };
        for p in row.iter().flat_map(|c| paras(&c.blocks)) {
            match p.style.as_str() {
                "Saga-Birth" => out.kind = Kind::Birth,
                "Saga-Wedding" => out.kind = Kind::Wedding,
                "Saga-Death" => out.kind = Kind::Death,
                "Saga-Holiday" => {
                    out.kind = Kind::Holiday;
                    out.who = p.text();
                }
                "Saga-Who" => {
                    out.who = p.text();
                    out.person = self.named(p);
                }
                "Saga-Detail" => out.relation = p.text(),
                "Saga-Years" | "Saga-RoundYears" => {
                    out.round |= p.style == "Saga-RoundYears";
                    if out.year.is_empty() {
                        out.year = p.text();
                    } else {
                        out.years = p.text();
                    }
                }
                _ => {}
            }
        }
        out
    }

    fn counts(&self, blocks: &[Block]) -> Vec<(String, usize, usize)> {
        let lines = paras(blocks);
        let lines: Vec<_> = lines.iter().filter(|p| p.style == "NOA-Normal").collect();
        let last = lines.len().saturating_sub(1);
        lines[..last]
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let generation = i + 1;
                // The number of the generation and that of its people, in the order of the language.
                let mut found = numbers(&p.text());
                let at = found.iter().position(|n| *n == generation)?;
                found.remove(at);
                let label = self.words.with("Generation %s", &generation.to_string());
                let possible = 1usize.checked_shl(i as u32).unwrap_or(usize::MAX);
                Some((label, *found.first()?, possible))
            })
            .collect()
    }

    /// The known ancestors of `count` generations, at their places.
    fn known_above(&self, handle: &str, count: usize) -> Vec<Vec<bool>> {
        let mut row = vec![Some(handle.to_owned())];
        let mut out = Vec::new();
        for _ in 0..count.min(7) {
            row = row
                .iter()
                .flat_map(|handle| match handle {
                    Some(h) => self.people.parents(h).map(|p| p.map(|p| p.handle.clone())),
                    None => [None, None],
                })
                .collect();
            out.push(row.iter().map(Option::is_some).collect());
        }
        out
    }

    fn ends(&self, blocks: &[Block]) -> Groups<(Option<Rc<Person>>, String, Vec<String>)> {
        let mut groups: Groups<(Option<Rc<Person>>, String, Vec<String>)> = Vec::new();
        for p in paras(blocks) {
            if p.style == "EOL-Generation" {
                groups.push((p.text(), Vec::new()));
                continue;
            }
            let Some((_, group)) = groups.last_mut() else {
                continue;
            };
            match p.style.as_str() {
                "EOL-Normal" => group.push((self.named(p), p.text(), Vec::new())),
                "EOL-Pedigree" => {
                    if let Some((_, _, path)) = group.last_mut() {
                        *path = p.text().split(" -- ").map(str::to_owned).collect();
                    }
                }
                _ => {}
            }
        }
        groups
    }

    fn places(&self, blocks: &[Block]) -> Vec<PlaceCard> {
        let mut cards: Vec<PlaceCard> = Vec::new();
        for block in blocks {
            match block {
                Block::About {
                    kind: "place",
                    handle,
                } => {
                    let place = self.people.db.get_place_from_handle(handle).ok();
                    cards.push(PlaceCard {
                        name: place
                            .as_ref()
                            .map(|p| p.name.value.clone())
                            .unwrap_or_default(),
                        coordinates: place
                            .and_then(|p| saga_calc::tilemap::decimal(&p.lat, &p.long)),
                        ..PlaceCard::default()
                    });
                }
                Block::Para(p) => {
                    let Some(card) = cards.last_mut() else {
                        continue;
                    };
                    match p.style.as_str() {
                        // "1. Gainesville, Llano, TX, USA".
                        "PLC-PlaceTitle" => {
                            let title = p.text();
                            let title = title.split_once(". ").map_or(title.as_str(), |t| t.1);
                            let region = title.strip_prefix(card.name.as_str());
                            card.region = region
                                .unwrap_or(title)
                                .trim_start_matches([',', ' '])
                                .to_owned();
                        }
                        "PLC-PlaceDetails" if !p.is_blank() => {
                            card.details.push(p.text().replace(" ()", ""));
                        }
                        _ => {}
                    }
                }
                Block::Table(t) => {
                    if let Some(card) = cards.last_mut() {
                        card.events.extend(self.place_events(t));
                    }
                }
                _ => {}
            }
        }
        cards
    }

    /// The rows of a table of a place, those of a person under their event.
    fn place_events(&self, table: &Table) -> Vec<PlaceEvent> {
        let mut out = Vec::new();
        for row in table.rows.iter().skip(1) {
            let Some(handle) = row.iter().find_map(|c| about(&c.blocks, "event")) else {
                continue;
            };
            let Ok(event) = self.people.db.get_event_from_handle(handle) else {
                continue;
            };
            let fact = self.people.fact(&event);
            let people = self.people.of_event(handle);
            let names: Vec<&str> = people.iter().map(|p| p.name.as_str()).collect();
            out.push(PlaceEvent {
                who: if names.is_empty() {
                    self.people.participants(handle)
                } else {
                    names.join(&format!(" {} ", self.words.t("and")))
                },
                code: event.r#type.value(),
                year: fact.year,
                date: fact.date,
                day: fact.day,
                kind: self.people.locale.tr(&event.r#type.xml_str()),
                people,
            });
        }
        out
    }

    fn records(&self, blocks: &[Block]) -> Page {
        let mut groups: Groups<(String, String, Vec<Rc<Person>>)> = Vec::new();
        let (mut subtitle, mut footer) = (String::new(), String::new());
        for p in paras(blocks) {
            match p.style.as_str() {
                "REC-Subtitle" => subtitle = p.text().trim_matches(['(', ')']).to_owned(),
                "REC-Heading" => groups.push((p.text(), Vec::new())),
                "REC-Footer" => footer = p.text(),
                "REC-Normal" => {
                    let Some((_, group)) = groups.last_mut() else {
                        continue;
                    };
                    // The rank, the names, then the value between parentheses.
                    let whole = p.text();
                    let whole = whole.split_once(". ").map_or(whole.as_str(), |t| t.1);
                    let last = p
                        .pieces
                        .iter()
                        .rfind(|q| !q.raised && !q.text.trim().is_empty());
                    let value = last.and_then(|q| q.text.rfind(" (").map(|at| &q.text[at + 2..]));
                    let value = value.unwrap_or_default().trim_end().trim_end_matches(')');
                    let name = whole.trim_end_matches(')');
                    let name = name.strip_suffix(value).unwrap_or(name);
                    let people = p.marks.iter().filter_map(|m| m.handle.as_deref());
                    group.push((
                        name.trim_end_matches([' ', '(']).to_owned(),
                        value.to_owned(),
                        people.filter_map(|h| self.people.get(h)).collect(),
                    ));
                }
                _ => {}
            }
        }
        Page::Records {
            subtitle,
            groups,
            footer,
        }
    }

    /// The tables of a report whose first row has the titles of the columns, each under the heading before it.
    fn grids(&self, blocks: &[Block]) -> (String, Vec<Grid>) {
        let mut heading = String::new();
        let mut title = String::new();
        let mut grids = Vec::new();
        for block in blocks {
            match block {
                Block::Para(p) if p.style.ends_with("Title") => title = p.text(),
                Block::Para(p) if p.style.ends_with("Heading") => heading = p.text(),
                Block::Table(t) => {
                    let mut rows = t.rows.iter();
                    let columns = rows.next().map_or(Vec::new(), |r| {
                        r.iter().map(|c| cell_text(Some(c))).collect()
                    });
                    let value = |c: &Cell| {
                        let lines = paras(&c.blocks);
                        let person = lines.iter().find_map(|p| self.named(p));
                        let text = person
                            .as_ref()
                            .map_or_else(|| cell_text(Some(c)), |p| p.name.clone());
                        (text, person)
                    };
                    grids.push(Grid {
                        title: std::mem::take(&mut heading),
                        columns,
                        rows: rows.map(|r| r.iter().map(value).collect()).collect(),
                    });
                }
                _ => {}
            }
        }
        (title, grids)
    }
}

/// Every table named by a report, those inside the others too.
fn tables(blocks: &[Block], f: &mut dyn FnMut(&Table)) {
    for block in blocks {
        if let Block::Table(t) = block {
            f(t);
            for cell in t.rows.iter().flatten() {
                tables(&cell.blocks, f);
            }
        }
    }
}

/// The rows of a table of facts: the label, then what it says on one line.
fn facts_of(table: &Table) -> Vec<Row> {
    table
        .rows
        .iter()
        .filter_map(|row| {
            let label = cell_text(row.first());
            let mut line = Para::default();
            let mut more = Vec::new();
            for p in row.iter().skip(1).flat_map(|c| paras(&c.blocks)) {
                if p.is_blank() {
                    continue;
                }
                if p.style == "Saga-Detail" {
                    more.push(p.clone());
                    continue;
                }
                if !line.pieces.is_empty() {
                    line.pieces.push(Piece {
                        text: ", ".to_owned(),
                        ..Piece::default()
                    });
                }
                line.pieces.extend(p.pieces.iter().cloned());
                line.marks.extend(p.marks.iter().cloned());
            }
            if line.pieces.is_empty() && more.is_empty() {
                return None;
            }
            let lines = Some(line)
                .filter(|l| !l.pieces.is_empty())
                .into_iter()
                .chain(more)
                .collect();
            Some(Row { label, lines })
        })
        .collect()
}

/// The title a table starts with, and its other rows.
fn headed(table: &Table) -> (Option<String>, &[Vec<Cell>]) {
    let title = table.rows.first().and_then(|row| {
        let lines: Vec<&Para> = row.iter().flat_map(|c| paras(&c.blocks)).collect();
        lines
            .iter()
            .find(|p| p.style == "IDS-SectionTitle")
            .map(|p| p.text())
    });
    let skip = usize::from(title.is_some());
    (title, &table.rows[skip..])
}

fn sources(blocks: &[Block]) -> Sources {
    let mut out = Sources::default();
    for p in paras(blocks) {
        let number = p.leader.clone().unwrap_or_default();
        let number = number.trim().trim_end_matches([' ', ':', '.']).to_owned();
        match p.style.as_str() {
            "Endnotes-Header" => out.title = p.text(),
            "Endnotes-Source" => out.lines.push((number, p.text(), false)),
            _ if p.style.starts_with("Endnotes") && !p.is_blank() => {
                out.lines.push((number, p.text(), true));
            }
            _ => {}
        }
    }
    out
}

/// The places of a life that have coordinates, in the order of the events.
fn stops(life: &Life) -> Vec<Stop> {
    let mut moments: Vec<&Moment> = life
        .moments
        .iter()
        .chain(life.unions.iter().flat_map(|u| &u.moments))
        .collect();
    moments.sort_by_key(|m| m.fact.sort);
    let mut stops: Vec<Stop> = Vec::new();
    for moment in moments {
        let Some(at) = moment.fact.coordinates else {
            continue;
        };
        let line = (moment.label.clone(), moment.fact.date.clone());
        match stops.iter_mut().find(|s| s.at == at) {
            Some(stop) => stop.moments.push(line),
            None => stops.push(Stop {
                name: moment.fact.place.clone(),
                at,
                moments: vec![line],
            }),
        }
    }
    stops
}

/// A text with its lines apart, as the author typed them.
fn text(blocks: &[Block]) -> Page {
    let of = |style: &str| -> Vec<Para> {
        let mut out = Vec::new();
        for p in paras(blocks).into_iter().filter(|p| p.style == style) {
            let whole: String = p.pieces.iter().map(|p| p.text.as_str()).collect();
            out.extend(
                whole
                    .split('\n')
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| para(l.trim())),
            );
        }
        out
    };
    let mut top = of("CBT-Initial");
    let title = if top.is_empty() {
        String::new()
    } else {
        top.remove(0).text()
    };
    Page::Text {
        title,
        top,
        middle: of("CBT-Middle"),
        bottom: of("CBT-Final"),
    }
}

fn summary(blocks: &[Block]) -> Page {
    let mut groups: Groups<(String, String)> = Vec::new();
    for p in paras(blocks) {
        match p.style.as_str() {
            "SR-Heading" => groups.push((p.text(), Vec::new())),
            "SR-Normal" => {
                if let Some((_, group)) = groups.last_mut() {
                    let text = p.text();
                    let (label, value) = text.rsplit_once(':').unwrap_or((text.as_str(), ""));
                    let trim = |t: &str| t.trim_matches(|c: char| c.is_whitespace()).to_owned();
                    group.push((trim(label), trim(value)));
                }
            }
            _ => {}
        }
    }
    Page::Summary { groups }
}

fn plain(blocks: &[Block]) -> Page {
    let mut lines = owned(paras(blocks));
    let title = if lines.is_empty() {
        String::new()
    } else {
        lines.remove(0).text()
    };
    Page::Plain {
        title,
        paras: lines,
    }
}

/// The word for a parent, a partner or a child.
pub fn kin(words: &Words, gender: Gender, what: Kin) -> String {
    words.of(
        gender,
        match what {
            Kin::Parent => ["Father", "Mother", "Parent"],
            Kin::Partner => ["Husband", "Wife", "Partner"],
            Kin::Child => ["Son", "Daughter", "Child"],
        },
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kin {
    Parent,
    Partner,
    Child,
}

impl Life {
    /// The great dates of the life, at most `max`, those whose year is known: the birth, the weddings and the death first, then the other events, then the births of the children.
    pub fn timeline(&self, words: &Words, max: usize) -> Vec<(String, String, String)> {
        // How much each matters, its date, then what it shows.
        let mut found: Vec<(u8, i64, (String, String, String))> = Vec::new();
        let first = [EventType::BIRTH, EventType::DEATH];
        let near = [
            EventType::BAPTISM,
            EventType::CHRISTEN,
            EventType::BURIAL,
            EventType::CREMATION,
        ];
        let weddings = self.unions.iter().flat_map(|u| &u.moments);
        for moment in self.moments.iter().chain(weddings) {
            if moment.fact.year.is_empty() {
                continue;
            }
            let rank = match moment.kind {
                k if first.contains(&k) => 0,
                EventType::MARRIAGE => 1,
                // They repeat the date of the birth or of the death.
                k if near.contains(&k) => 4,
                _ => 2,
            };
            let shown = (
                moment.fact.year.clone(),
                moment.label.clone(),
                moment.fact.place.clone(),
            );
            found.push((rank, moment.fact.sort, shown));
        }
        for child in self.unions.iter().flat_map(|u| &u.children) {
            if let Some(birth) = child.birth.as_ref().filter(|b| !b.year.is_empty()) {
                let shown = (
                    birth.year.clone(),
                    child.first.clone(),
                    kin(words, child.gender, Kin::Child),
                );
                found.push((3, birth.sort, shown));
            }
        }
        found.sort_by_key(|f| (f.0, f.1));
        found.truncate(max);
        found.sort_by_key(|f| f.1);
        found.into_iter().map(|f| f.2).collect()
    }

    /// The events that say more than the great dates do: every one, when some are left out or have sources, a description or notes.
    pub fn told(&self, shown: usize) -> Vec<&Moment> {
        let more =
            |m: &Moment| !m.sources.is_empty() || !m.description.is_empty() || !m.more.is_empty();
        if self.moments.len() > shown || self.moments.iter().any(more) {
            self.moments.iter().collect()
        } else {
            Vec::new()
        }
    }

    /// A short note, to be quoted, and the others.
    pub fn quote(&self) -> (Option<&Para>, Vec<&Vec<Para>>) {
        let short =
            |n: &&Vec<Para>| n.len() == 1 && !n[0].fixed && n[0].text().chars().count() <= 220;
        let quoted = self.notes.iter().position(|n| short(&n));
        let others = self.notes.iter().enumerate();
        let others = others.filter(|(i, _)| Some(*i) != quoted).map(|(_, n)| n);
        (quoted.map(|i| &self.notes[i][0]), others.collect())
    }
}

impl Moment {
    /// "2 mai 1926, Angers", with the place in full.
    pub fn line(&self) -> String {
        joined(&[&self.fact.date, &self.fact.place_title])
    }
}

/// "Mariés le 3 juillet 1976", or the date as it is when it is not a day; empty without one.
pub fn wedding(words: &Words, fact: &Fact) -> String {
    if fact.date.is_empty() {
        String::new()
    } else if fact.day.is_empty() {
        words.with("Married: %s", &fact.date)
    } else {
        words.with("Married on %s", &fact.date)
    }
}

/// "Née en 1954", or the years of the life when it is over.
pub fn dates(words: &Words, person: &Person) -> String {
    let birth = person.birth.as_ref().map_or("", |b| b.year.as_str());
    if person.death.is_none() && !birth.is_empty() {
        if let Some(year) = birth.strip_prefix('~') {
            let texts = [
                "Born about %s|male",
                "Born about %s|female",
                "Born about %s",
            ];
            return words.of(person.gender, texts).replacen("%s", year, 1);
        }
        let text = match person.gender {
            Gender::Male => "Born in %s|male",
            Gender::Female => "Born in %s|female",
            Gender::Other => "Born in %s",
        };
        return words.with(text, birth);
    }
    person.years()
}
