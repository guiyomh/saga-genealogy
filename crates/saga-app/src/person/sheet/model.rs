//! The person sheet, as data: what the sheet shows of a person, read from the tree, without GPUI. One page, in the order of the design the user approved on 2026-12-25 ("D"; `port/notes.md`, M9).
//!
//! It gathers what Gramps' person editor (gramps/gui/editors/editperson.py) shows in its tabs and its relationship view (gramps/plugins/view/relview.py) shows of the families, on one page: the vital events, the parents with the siblings and the grandparents, each union with its spouse and children, in Gramps' family order, every event with its date, place, description, role, other participants and citations, the media, the names, the associations and the notes. The timeline (`crate::person::life`), the Sosa number, the link with the home person (`crate::person::home_link`) and the light of the records are Saga's additions (`port/notes.md`, M7 and M9).

use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_calc::{ReadDb, display_name};
use saga_model::baseobj::Handle;
use saga_model::datebase::get_date;
use saga_model::eventbase::EventBase;
use saga_model::family::Family;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::labels::{birth_and_death, gender_name, marriage_text, place_of};

use crate::i18n::{gramps, tr};
use crate::media::record_media::{RecordMedia, portrait, split_media};
use crate::person::card::{PersonCard, card, card_of, with_symbols};
use crate::person::home_link::sosa_number;
use crate::person::sheet::half_siblings::{HalfSiblings, half_siblings};
use crate::records::lines::{EventLine, MediaLine, citations, event_line};

/// How well the vital events are sourced: the dots of the list and the badge of the sheet (Saga's addition).
pub use saga_calc::sourcing::Sourcing;

/// A vital event: birth, baptism or christening, marriage, death, burial or cremation, with the fallbacks of gramps/gen/utils/db.py for birth and death.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VitalLine {
    pub kind: String,
    pub event: EventLine,
    /// The icon of the kind (`crate::ui::assets`): birth, baptism, marriage, death or burial.
    pub icon: &'static str,
    /// For the death, the age at death (`get_age` of gramps/gen/utils/db.py), at the precision of the preferences.
    pub age: Option<String>,
}

/// A name of the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameLine {
    /// The type, without what the catalogue explains between brackets: "Nom marital".
    pub type_name: String,
    pub name: String,
    /// Whether the head of the sheet gives the name a line: every alternate name; the primary name, which is already the title, only when it has a date, a source or a type of its own.
    pub listed: bool,
    pub primary: bool,
    /// The name's date, as the date displayer writes it; empty without one.
    pub date: String,
    /// Where the name appears: the text of its first citation; empty without one.
    pub source: String,
}

/// An association (`PersonRef`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Association {
    /// Its index in the person's list, for the association form.
    pub index: usize,
    pub relation: String,
    pub person: PersonCard,
}

/// A family where the person is a child: the parents, their marriage and the siblings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentFamily {
    pub handle: Handle,
    pub father: Option<PersonCard>,
    pub mother: Option<PersonCard>,
    pub marriage: String,
    pub siblings: Vec<PersonCard>,
}

/// A family where the person is a parent: the spouse, the relationship type, the marriage and the children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Union {
    pub handle: Handle,
    pub spouse: Option<PersonCard>,
    /// Who the spouse was: their occupation, their parents, their death.
    pub summary: Option<SpouseSummary>,
    pub relationship: String,
    pub marriage: String,
    pub children: Vec<PersonCard>,
}

/// The spouse of a union, summed up under their name: their occupation, their parents, their death.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpouseSummary {
    pub card: PersonCard,
    /// The description of their first occupation event.
    pub occupation: Option<String>,
    pub father: Option<PersonCard>,
    pub mother: Option<PersonCard>,
    /// Their death (or its fallback): date and place, when known.
    pub death: Option<String>,
}

/// The parents of the person's father or mother, and their other children: the uncles and aunts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grandparents {
    pub side: crate::person::home_link::Side,
    pub family: ParentFamily,
}

/// The Sosa number of the person among the ancestors of the home person, and that person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sosa {
    pub number: u128,
    pub of: PersonCard,
}

impl Sosa {
    /// The generation, 1 for the home person, 2 for their parents.
    pub fn generation(&self) -> u32 {
        self.number.max(1).ilog2() + 1
    }
}

/// An attribute on the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeLine {
    pub kind: String,
    pub value: String,
    pub sourced: bool,
}

/// The person sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonSheet {
    pub card: PersonCard,
    pub saga_id: String,
    pub given: String,
    pub surname: String,
    /// Every surname, with its prefix and connector: "Garner von Zieliński".
    pub surnames: String,
    pub suffix: String,
    /// The title and the nickname of the primary name ("Maître", "le Grand Auguste"); empty without one.
    pub title: String,
    pub nick: String,
    /// Whether the person is marked private.
    pub private: bool,
    /// Whether they can be searched on other sites (`saga_calc::websearch::searchable`): not someone who may be alive.
    pub searchable: bool,
    /// The person's tags: name and colour (`crate::ui::colors::parse_color`).
    pub tags: Vec<(String, Option<u32>)>,
    /// The person's attributes: type, value, and whether a citation backs it. The private ones are shown too: the sheet is the user's own view.
    pub attributes: Vec<AttributeLine>,
    /// The birth and the death in words, for the header (`crate::person::life::headline`).
    pub birth_text: Option<String>,
    pub death_text: Option<String>,
    /// The descriptions of the person's occupation events, each once.
    pub occupations: Vec<String>,
    pub gender_name: String,
    pub sosa: Option<Sosa>,
    pub names: Vec<NameLine>,
    pub vitals: Vec<VitalLine>,
    /// How far their records have got, and what is to be done about them (`crate::todo`).
    pub todo: crate::todo::model::PersonTodo,
    pub events: Vec<EventLine>,
    pub associations: Vec<Association>,
    /// The photo of the header ([`portrait`]).
    pub portrait: Option<MediaLine>,
    /// The person's media, without those shown under "Records".
    pub media: Vec<MediaLine>,
    /// The media of the events and of their citations, under "Records".
    pub records: Vec<RecordMedia>,
    pub notes: Vec<String>,
    pub parents: Vec<ParentFamily>,
    /// The children the person's parents had in other unions.
    pub half_siblings: Vec<HalfSiblings>,
    pub unions: Vec<Union>,
    /// The families of the person's father, then mother, as children.
    pub grandparents: Vec<Grandparents>,
    /// The events on a timeline, with those of the close family.
    pub life: Vec<crate::person::life::LifeLine>,
    /// Every place of the events, with or without coordinates.
    pub place_lines: Vec<crate::person::life::PlaceLine>,
    pub home_link: crate::person::home_link::HomeLink,
    /// The places of the person's events and of the person's families' events, the commune standing for a place without coordinates: the sheet's map.
    pub places: Vec<crate::places::place_map::MapPlace>,
}

/// The descriptions of a person's occupation events, each once.
pub(crate) fn occupations(db: &dyn ReadDb, person: &Person) -> Vec<String> {
    use saga_model::eventtype::EventType;
    let mut found: Vec<String> = Vec::new();
    for event in person
        .get_event_ref_list()
        .iter()
        .filter(|r| r.get_role().is_primary())
        .filter_map(|r| r.r#ref.as_ref())
        .filter_map(|h| db.get_event_from_handle(h).ok())
        .filter(|event| event.get_type().value() == EventType::OCCUPATION)
    {
        let description = event.get_description().to_owned();
        if !description.is_empty() && !found.contains(&description) {
            found.push(description);
        }
    }
    found
}

/// What the sheet says of a spouse.
fn spouse_summary(db: &dyn ReadDb, spouse: &Person) -> SpouseSummary {
    let occupation = occupations(db, spouse).into_iter().next();
    let parents = spouse
        .get_parent_family_handle_list()
        .first()
        .and_then(|h| db.get_family_from_handle(h).ok());
    let death = get_death_or_fallback(db, spouse, None)
        .ok()
        .flatten()
        .map(|found| {
            [get_date(&found.event), place_of(db, &found.event)]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty());
    SpouseSummary {
        card: card(db, spouse),
        occupation,
        father: parents
            .as_ref()
            .and_then(|f| card_of(db, f.get_father_handle())),
        mother: parents
            .as_ref()
            .and_then(|f| card_of(db, f.get_mother_handle())),
        death,
    }
}

fn children(db: &dyn ReadDb, family: &Family, except: Option<&str>) -> Vec<PersonCard> {
    family
        .get_child_ref_list()
        .iter()
        .filter_map(|child| child.r#ref.as_ref())
        .filter(|handle| Some(handle.as_str()) != except)
        .filter_map(|handle| card_of(db, Some(handle)))
        .collect()
}

/// The type of a name, as its line shows it.
fn name_type(name: &Name) -> String {
    let text = name.get_type().to_string();
    if name.get_type().value() != NameType::MARRIED {
        return text;
    }
    // "Nom marital (nom de l'époux)": the explanation is for the form.
    match text.split_once(" (") {
        Some((short, _)) => short.to_owned(),
        None => text,
    }
}

/// What the person list shows of a person besides the name: the years and the light of the records. Computed for the visible rows only.
pub fn list_extras(db: &dyn ReadDb, handle: &str) -> (String, Sourcing) {
    let Ok(person) = db.get_person_from_handle(handle) else {
        return (String::new(), Sourcing::None);
    };
    let sourcing = saga_calc::sourcing::sourcing(db, &person);
    let (birth, death) = birth_and_death(db, &person);
    (with_symbols((&birth, &death)), sourcing)
}

/// The age at death in words, at the precision of the preferences (`preferences.age-display-precision`), as `RelationshipView.write_person_event` writes it. In years alone, it is that of the timeline (`life::age`), which is not rounded up as `Span.format` does; a date that is open on one side keeps the words of `Span` ("more than").
fn age_at_death(db: &dyn ReadDb, person: &Person) -> Option<String> {
    let mut span = saga_calc::utils_db::get_age_span(db, person, true)
        .ok()
        .flatten()?;
    let precision = crate::settings::get_int("preferences.age-display-precision").clamp(1, 3);
    let whole = || {
        let birth = get_birth_or_fallback(db, person, None).ok()??.event.date;
        let death = get_death_or_fallback(db, person, None).ok()??.event.date;
        crate::person::life::age(&birth, &death)
    };
    let age = (precision == 1)
        .then(whole)
        .flatten()
        .unwrap_or_else(|| span.format(precision, true, saga_i18n::glocale().as_ref()));
    (!age.is_empty()).then(|| tr("aged %s").replace("%s", &age))
}

fn vitals(db: &dyn ReadDb, person: &Person, handle: &str) -> Vec<VitalLine> {
    use saga_calc::sourcing::{self, Vital};
    let age = age_at_death(db, person);
    sourcing::vital_events(db, person)
        .into_iter()
        .map(|(vital, event)| {
            let (kind, icon) = match vital {
                Vital::Birth => (tr("Birth"), "birth"),
                Vital::Baptism => (tr("Baptism"), "baptism"),
                Vital::Marriage => (gramps("Marriage"), "marriage"),
                Vital::Death => (tr("Death"), "death"),
                Vital::Burial => (tr("Burial"), "burial"),
            };
            VitalLine {
                age: (vital == Vital::Death).then(|| age.clone()).flatten(),
                icon,
                kind,
                event: event_line(db, &event, handle, None),
            }
        })
        .collect()
}

/// A family as the sheet shows it to one of its children, `except`.
fn parent_family(db: &dyn ReadDb, family: &Family, except: &str) -> ParentFamily {
    ParentFamily {
        handle: family.handle.clone().unwrap_or_default(),
        father: card_of(db, family.get_father_handle()),
        mother: card_of(db, family.get_mother_handle()),
        marriage: marriage_text(db, family),
        siblings: children(db, family, Some(except)),
    }
}

/// The grandparents, through the main parents' family of the person and of each parent.
fn grandparents(db: &dyn ReadDb, person: &Person) -> Vec<Grandparents> {
    use crate::person::home_link::Side;
    let Some(parents) = person
        .get_main_parents_family_handle()
        .and_then(|h| db.get_family_from_handle(h).ok())
    else {
        return Vec::new();
    };
    [
        (Side::Father, parents.get_father_handle()),
        (Side::Mother, parents.get_mother_handle()),
    ]
    .into_iter()
    .filter_map(|(side, handle)| {
        let handle = handle?;
        let parent = db.get_person_from_handle(handle).ok()?;
        let family = parent.get_main_parents_family_handle()?;
        let family = db.get_family_from_handle(family).ok()?;
        let family = parent_family(db, &family, handle);
        Some(Grandparents { side, family })
    })
    .collect()
}

impl PersonSheet {
    /// The relationship to the home person, as `get_one_relationship` words it, and the home person.
    pub fn relationship(&self) -> Option<(&str, &PersonCard)> {
        match &self.home_link {
            crate::person::home_link::HomeLink::Related {
                relationship, home, ..
            } => Some((relationship, home)),
            _ => None,
        }
    }

    /// Every media the sheet shows: the person's, the first page of each record, then their next pages.
    pub fn all_media(&self) -> Vec<MediaLine> {
        let records = self.records.iter().map(|r| &r.line);
        let more = self.records.iter().flat_map(|r| &r.more).map(|(l, _)| l);
        self.media
            .iter()
            .chain(records)
            .chain(more)
            .cloned()
            .collect()
    }

    /// What the document view goes through from the media at `index` of [`Self::all_media`], and its place there: a record opens with its own pages only, as its neighbours are other records; one of the person's own media opens among them.
    pub fn viewer(&self, index: usize) -> (Vec<MediaLine>, usize) {
        match index
            .checked_sub(self.media.len())
            .and_then(|i| self.records.get(i))
        {
            Some(record) => {
                let more = record.more.iter().map(|(line, _)| line);
                let pages = std::iter::once(&record.line).chain(more);
                (pages.cloned().collect(), 0)
            }
            None => (self.media.clone(), index),
        }
    }

    /// The sheet of the person `handle`.
    pub fn build(db: &dyn ReadDb, handle: &str) -> Option<Self> {
        let person = db.get_person_from_handle(handle).ok()?;
        let displayer = display_name::displayer();
        let primary = person.get_primary_name();
        let given = primary.get_first_name().to_owned();
        let surname = displayer.primary_surname(primary);
        let surnames = primary.get_surname();
        let suffix = primary.get_suffix().to_owned();
        drop(displayer);
        let card = card(db, &person);

        let home = db
            .get_default_handle()
            .filter(|h| !h.is_empty())
            .and_then(|h| db.get_person_from_handle(&h).ok());
        let sosa = home.as_ref().and_then(|home| {
            sosa_number(db, home, handle).map(|number| Sosa {
                number,
                of: self::card(db, home),
            })
        });
        let names = std::iter::once((primary, true))
            .chain(person.get_alternate_names().iter().map(|n| (n, false)))
            .map(|(name, primary)| NameLine {
                type_name: name_type(name),
                name: display_name::displayer()
                    .display_name(Some(name))
                    .unwrap_or_default(),
                primary,
                listed: !primary
                    || !name.date.is_empty()
                    || !name.citation_list.is_empty()
                    || crate::person::name_form::type_says_something(name),
                date: if name.date.is_empty() {
                    String::new()
                } else {
                    saga_date::datehandler::display(&name.date)
                },
                source: citations(db, &name.citation_list)
                    .into_iter()
                    .next()
                    .map(|c| c.text)
                    .unwrap_or_default(),
            })
            .collect();

        let vitals = vitals(db, &person, handle);
        let headline = |icon: &str| {
            use saga_model::eventtype::EventType;
            let vital = vitals.iter().find(|v| v.icon == icon)?;
            let event = db.get_event_from_handle(&vital.event.handle).ok()?;
            let exact = [EventType::BIRTH, EventType::DEATH].contains(&event.get_type().value());
            Some(crate::person::life::headline(
                icon == "death",
                exact,
                &event.date,
                &vital.event,
                vital.age.as_deref(),
                person.get_gender(),
            ))
        };
        let (birth_text, death_text) = (headline("birth"), headline("death"));

        let mut events: Vec<EventLine> = person
            .get_event_ref_list()
            .iter()
            .filter_map(|event_ref| {
                let event = db.get_event_from_handle(event_ref.r#ref.as_deref()?).ok()?;
                let role = event_ref.get_role();
                let role = (!role.is_primary()).then(|| role.to_string());
                Some(event_line(db, &event, handle, role))
            })
            .collect();
        let families: Vec<Family> = person
            .get_family_handle_list()
            .iter()
            .filter_map(|h| db.get_family_from_handle(h).ok())
            .collect();
        for family in &families {
            for event_ref in family.get_event_ref_list() {
                if let Some(event) = event_ref
                    .r#ref
                    .as_deref()
                    .and_then(|h| db.get_event_from_handle(h).ok())
                {
                    events.push(event_line(db, &event, handle, None));
                }
            }
        }
        // Gramps' person editor lists the events in the order of the person's references; the sheet is a timeline, sorted by date, events without a date last, in that order otherwise.
        events.sort_by_key(|e| (e.sort_value == 0, e.sort_value));

        let associations = person
            .get_person_ref_list()
            .iter()
            .enumerate()
            .filter_map(|(index, person_ref)| {
                Some(Association {
                    index,
                    relation: person_ref.get_relation().to_owned(),
                    person: card_of(db, person_ref.r#ref.as_ref())?,
                })
            })
            .collect();
        let media = person
            .media_list
            .iter()
            .filter_map(|media_ref| crate::records::lines::media_line(db, media_ref))
            .collect();
        let (media, records) = split_media(db, handle, &events, &families, media);
        let portrait = portrait(db, &person);
        let todo = crate::todo::model::person_todo(db, &person);
        // The tasks are in their own panel.
        let notes = person
            .note_list
            .iter()
            .filter(|h| !todo.has_task(h))
            .filter_map(|h| db.get_note_from_handle(h).ok())
            .map(|note| note.get())
            .collect();

        let parents = person
            .get_parent_family_handle_list()
            .iter()
            .filter_map(|h| db.get_family_from_handle(h).ok())
            .map(|family| parent_family(db, &family, handle))
            .collect();
        let unions = families
            .iter()
            .map(|family| {
                let spouse = if family.get_father_handle().map(String::as_str) == Some(handle) {
                    family.get_mother_handle()
                } else {
                    family.get_father_handle()
                };
                Union {
                    handle: family.handle.clone().unwrap_or_default(),
                    spouse: card_of(db, spouse),
                    summary: spouse
                        .and_then(|h| db.get_person_from_handle(h).ok())
                        .map(|spouse| spouse_summary(db, &spouse)),
                    relationship: family.get_relationship().to_string(),
                    marriage: marriage_text(db, family),
                    children: children(db, family, None),
                }
            })
            .collect();

        let life = crate::person::life::timeline(db, &person, &families, &events, &records);
        let home_link = crate::person::home_link::link(
            db,
            home.as_ref(),
            &person,
            sosa.as_ref().map(|s| s.number),
        );

        Some(PersonSheet {
            grandparents: grandparents(db, &person),
            place_lines: crate::person::life::places(&events, &life),
            life,
            home_link,
            surnames,
            suffix,
            title: person.get_primary_name().get_title().trim().to_owned(),
            nick: person.get_primary_name().get_nick_name().trim().to_owned(),
            private: person.private,
            searchable: saga_calc::websearch::searchable(db, &person),
            tags: person
                .tag_list
                .iter()
                .filter_map(|h| db.get_tag_from_handle(h).ok())
                .map(|tag| {
                    (
                        tag.get_name().to_owned(),
                        crate::ui::colors::parse_color(tag.get_color()),
                    )
                })
                .collect(),
            attributes: person
                .attribute_list
                .iter()
                .map(|attribute| {
                    use saga_model::attribute::AttributeRoot;
                    AttributeLine {
                        kind: attribute.get_type().to_string(),
                        value: attribute.get_value().clone(),
                        sourced: !attribute.citation_list.is_empty(),
                    }
                })
                .collect(),
            birth_text,
            death_text,
            occupations: occupations(db, &person),
            saga_id: person.saga_id.clone().unwrap_or_default(),
            given,
            surname,
            gender_name: gender_name(person.get_gender()),
            card,
            sosa,
            names,
            vitals,
            todo,
            events,
            associations,
            portrait,
            media,
            records,
            notes,
            parents,
            half_siblings: half_siblings(db, &person),
            unions,
            places: crate::places::place_map::person_places(db, &person),
        })
    }
}
