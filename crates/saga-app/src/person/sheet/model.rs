//! The person sheet, as data: what the sheet shows of a person, read from the tree, without GPUI. One page, in the order of the design the user approved on 2026-12-25 ("D"; `port/notes.md`, M9).
//!
//! It gathers what Gramps' person editor (gramps/gui/editors/editperson.py) shows in its tabs and its relationship view (gramps/plugins/view/relview.py) shows of the families, on one page: the vital events, the parents with the siblings and the grandparents, each union with its spouse and children, in Gramps' family order, every event with its date, place, description, role, other participants and citations, the media, the names, the associations and the notes. The timeline (`crate::person::life`), the Sosa number, the link with the home person (`crate::person::home_link`) and the civil status completeness are Saga's additions (`port/notes.md`, M7 and M9).

use saga_model::person::Gender;
use std::collections::{HashSet, VecDeque};

use saga_calc::ReadDb;
use saga_calc::display_name;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback, get_marriage_or_fallback};
use saga_model::baseobj::Handle;
use saga_model::datebase::{DateBase, get_date};
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::labels::{gender_name, place_of, years};

use crate::i18n::{gramps, tr};

/// A person as the sheet links to them: name, years and gender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonCard {
    pub handle: Handle,
    pub name: String,
    pub years: String,
    /// The year of birth alone, "?" when only the death is known; empty when neither is.
    pub birth_year: String,
    pub gender: Gender,
}

/// A citation of an event: the source title and page, and Gramps' confidence level (0, very low, to 4, very high).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationLine {
    pub text: String,
    pub confidence: i64,
    /// The web links of its notes (their `LINK` tags), which open the record (a Saga addition, for the links "Normalise sources from web links" puts there).
    pub links: Vec<String>,
}

/// An event of the person or of one of their families.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventLine {
    pub handle: Handle,
    pub type_name: String,
    pub date: String,
    /// The date in words, for the civil status (`crate::ui::date_input::written`); empty without a date.
    pub date_words: String,
    /// For a date in another calendar than the Gregorian one: that calendar, and the Gregorian date it is, in words.
    pub gregorian: Option<(String, String)>,
    pub sort_value: i64,
    pub place: String,
    pub description: String,
    /// The person's role, when it is not the primary one (or the family one for a family event).
    pub role: Option<String>,
    /// The other people the event names, with their role.
    pub participants: Vec<(PersonCard, String)>,
    pub citations: Vec<CitationLine>,
}

/// How well the vital events are sourced: the dots of the list and the civil status badge of the sheet (Saga's addition).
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
    pub type_name: String,
    pub name: String,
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

/// A media object of the person or family, with the region of the reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLine {
    pub handle: Handle,
    pub title: String,
    pub path: String,
    pub mime: String,
    pub rect: Option<saga_model::mediaref::Rect>,
}

/// A media object of the events shown, or of their citations: the image of a record, most often (a Saga addition).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordMedia {
    pub line: MediaLine,
    /// The events it is about, "Birth, 1855-06-21", in the order of the sheet.
    pub events: Vec<String>,
    /// Where it is in the source, "view 4, record no. 5": the page of its first citation; empty for a media of an event only.
    pub page: String,
    /// The next pages of the same record, each with its place in the source.
    pub more: Vec<(MediaLine, String)>,
    /// The handles of `events`, and the source of the first citation: what tells the pages of one record.
    pub about: (Vec<Handle>, Option<Handle>),
}

impl RecordMedia {
    /// The line under its image: its events, then the places of its pages in the source, each written once.
    pub fn note(&self) -> String {
        let pages = std::iter::once(&self.page).chain(self.more.iter().map(|(_, page)| page));
        let mut parts: Vec<&str> = Vec::new();
        for part in self.events.iter().chain(pages) {
            if !part.is_empty() && !parts.contains(&part.as_str()) {
                parts.push(part);
            }
        }
        parts.join(" · ")
    }
}

/// Join the pages of a record: the images that one source gives for the same events, in the order of their views. An image there twice, as two media objects of one file, is one page.
fn join_pages(records: Vec<RecordMedia>) -> Vec<RecordMedia> {
    let mut joined: Vec<Vec<RecordMedia>> = Vec::new();
    for record in records {
        let same = |pages: &&mut Vec<RecordMedia>| {
            record.about.1.is_some() && pages[0].about == record.about
        };
        match joined.iter_mut().find(same) {
            Some(pages) if pages.iter().any(|p| p.line.path == record.line.path) => {}
            Some(pages) => pages.push(record),
            None => joined.push(vec![record]),
        }
    }
    joined
        .into_iter()
        .filter_map(|mut pages| {
            pages.sort_by_key(|p| saga_calc::recordnumber::view(&p.page));
            let mut pages = pages.into_iter();
            let mut first = pages.next()?;
            first.more = pages.map(|p| (p.line, p.page)).collect();
            Some(first)
        })
        .collect()
}

/// Whether a media object is the image of a record: a citation refers to it.
fn is_record(db: &dyn ReadDb, media: &str) -> bool {
    !db.find_backlink_handles(media, Some(&["Citation"]))
        .is_empty()
}

/// The photo that stands for a person: their first media, when it is an image, as in Gramps' relationship view (`write_person`); the images of records are passed over, a frame drawn on one does not make it a portrait (a Saga addition).
pub fn portrait(db: &dyn ReadDb, person: &Person) -> Option<MediaLine> {
    person
        .media_list
        .iter()
        .filter(|r| r.r#ref.as_deref().is_some_and(|h| !is_record(db, h)))
        .find_map(|r| crate::media::document::media_line(db, r))
        .filter(crate::media::document::is_image)
}

/// The region the spouse has on the record of the couple's union: it stands for the person too (`saga_usecases::union_record`).
fn spouse_region(db: &dyn ReadDb, media: &str, person: &str) -> Option<saga_model::mediaref::Rect> {
    let spouse = saga_usecases::union_record::spouse_on_record(db, media, person)?;
    let spouse = db.get_person_from_handle(&spouse).ok()?;
    let mut on_media = spouse
        .media_list
        .iter()
        .filter(|r| r.r#ref.as_deref() == Some(media));
    on_media.find_map(|r| saga_usecases::media::valid_rectangle(r.get_rectangle()))
}

/// The media attached to the families themselves, neither to an event nor to a citation: both spouses have them on their sheet, under the name of the other.
fn add_union_media(
    db: &dyn ReadDb,
    families: &[Family],
    person: &str,
    records: &mut Vec<RecordMedia>,
) {
    for family in families {
        let spouse = [family.get_father_handle(), family.get_mother_handle()]
            .into_iter()
            .flatten()
            .find(|h| *h != person);
        let label = match card_of(db, spouse) {
            Some(spouse) => tr("Union with %s").replace("%s", &spouse.name),
            None => family.get_relationship().to_string(),
        };
        for media_ref in &family.media_list {
            let Some(line) = crate::media::document::media_line(db, media_ref) else {
                continue;
            };
            if records.iter().all(|r| r.line.handle != line.handle) {
                records.push(RecordMedia {
                    line,
                    events: vec![label.clone()],
                    page: String::new(),
                    more: Vec::new(),
                    about: (Vec::new(), None),
                });
            }
        }
    }
}

/// The media `own` of `person` and those of the events, of their citations and of the families, each on one side only: the media of a citation is a record, cropped to the person's region when they have one on it, else to the one of their spouse on the record of their union; one of an event or a family only, such as a photograph, stays with the person's own when it is there.
fn split_media(
    db: &dyn ReadDb,
    person: &str,
    events: &[EventLine],
    families: &[Family],
    mut own: Vec<MediaLine>,
) -> (Vec<MediaLine>, Vec<RecordMedia>) {
    let mut records = record_media(db, events);
    add_union_media(db, families, person, &mut records);
    records.retain_mut(|record| {
        let at = |line: &&MediaLine| line.handle == record.line.handle;
        if own.iter().any(|line| at(&line)) && !is_record(db, &record.line.handle) {
            return false;
        }
        let region = own.iter().filter(at).find_map(|line| line.rect);
        if let Some(rect) = region.or_else(|| spouse_region(db, &record.line.handle, person)) {
            record.line.rect = Some(rect);
        }
        true
    });
    own.retain(|line| records.iter().all(|r| r.line.handle != line.handle));
    (own, join_pages(records))
}

/// The media of the events and of their citations, each once, in the order of the events.
fn record_media(db: &dyn ReadDb, events: &[EventLine]) -> Vec<RecordMedia> {
    let mut records: Vec<RecordMedia> = Vec::new();
    for line in events {
        let Ok(event) = db.get_event_from_handle(&line.handle) else {
            continue;
        };
        let label = if line.date.is_empty() {
            line.type_name.clone()
        } else {
            format!("{}, {}", line.type_name, line.date)
        };
        let of_citations = event
            .citation_list
            .iter()
            .filter_map(|h| db.get_citation_from_handle(h).ok())
            .flat_map(|citation| {
                let page = citation.page.trim().to_owned();
                let source = citation.source_handle.clone();
                citation
                    .media_list
                    .into_iter()
                    .map(move |r| (r, page.clone(), source.clone()))
            });
        let of_event = event
            .media_list
            .iter()
            .map(|r| (r.clone(), String::new(), None));
        for (media_ref, page, source) in of_event.chain(of_citations) {
            let Some(media) = crate::media::document::media_line(db, &media_ref) else {
                continue;
            };
            match records.iter_mut().find(|r| r.line.handle == media.handle) {
                Some(record) => {
                    if !record.events.contains(&label) {
                        record.events.push(label.clone());
                    }
                    if !record.about.0.contains(&line.handle) {
                        record.about.0.push(line.handle.clone());
                    }
                    if record.about.1.is_none() {
                        record.about.1 = source;
                    }
                    if record.page.is_empty() {
                        record.page = page;
                    }
                }
                None => records.push(RecordMedia {
                    line: media,
                    events: vec![label.clone()],
                    page,
                    more: Vec::new(),
                    about: (vec![line.handle.clone()], source),
                }),
            }
        }
    }
    records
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
    /// The person's tags: name and colour (`crate::tree::pedigree::parse_color`).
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
    pub sourcing: Sourcing,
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
    pub unions: Vec<Union>,
    /// The families of the person's father, then mother, as children.
    pub grandparents: Vec<Grandparents>,
    /// The events on a timeline, with those of the close family.
    pub life: Vec<crate::person::life::LifeLine>,
    /// Every place of the events, with or without coordinates.
    pub place_lines: Vec<crate::person::life::PlaceLine>,
    pub home_link: crate::person::home_link::HomeLink,
    /// The places of the person's events and of the person's families' events that have coordinates: the sheet's map.
    pub places: Vec<crate::places::place_map::MapPlace>,
}

/// The years with the birth and death symbols, "* 1842  ✝ 1911", when the preferences say to use them (`utf8.in-use`); as they are otherwise.
fn with_symbols(years: String) -> String {
    use saga_calc::symbols::Symbols;
    if !crate::preferences::get_bool("utf8.in-use") {
        return years;
    }
    let Some((birth, death)) = years.split_once('–') else {
        return years;
    };
    let symbols = Symbols::new();
    let part = |symbol: &str, year: &str| {
        (year != "?").then(|| format!("{symbol} {year}").trim().to_owned())
    };
    [
        part(symbols.get_symbol_for_string(Symbols::SYMBOL_BIRTH), birth),
        part(crate::person::libformatting::death_symbol(&symbols), death),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("  ")
}

/// The card of a person.
pub fn card(db: &dyn ReadDb, person: &Person) -> PersonCard {
    let years = years(db, person);
    PersonCard {
        handle: person.handle.clone().unwrap_or_default(),
        name: display_name::displayer()
            .display(person)
            .unwrap_or_default(),
        birth_year: years.split('–').next().unwrap_or_default().to_owned(),
        years: with_symbols(years),
        gender: person.get_gender(),
    }
}

pub(crate) fn card_of(db: &dyn ReadDb, handle: Option<&Handle>) -> Option<PersonCard> {
    let handle = handle.filter(|h| !h.is_empty())?;
    db.get_person_from_handle(handle)
        .ok()
        .map(|person| card(db, &person))
}

pub(crate) fn citations(db: &dyn ReadDb, handles: &[Handle]) -> Vec<CitationLine> {
    handles
        .iter()
        .filter_map(|handle| db.get_citation_from_handle(handle).ok())
        .map(|citation| {
            let source = citation
                .get_reference_handle()
                .and_then(|h| db.get_source_from_handle(h).ok())
                .map(|source| source.get_title().clone())
                .unwrap_or_default();
            let page = citation.get_page();
            let text = match (source.is_empty(), page.is_empty()) {
                (false, false) => format!("{source}, {page}"),
                (false, true) => source,
                (true, _) => page.clone(),
            };
            let links = citation
                .note_list
                .iter()
                .filter_map(|h| db.get_note_from_handle(h).ok())
                .flat_map(|note| note_links(&note))
                .collect();
            CitationLine {
                text,
                confidence: citation.get_confidence_level(),
                links,
            }
        })
        .collect()
}

/// The web addresses a note's `LINK` tags point to: their value, or else the text they cover.
pub fn note_links(note: &saga_model::note::Note) -> Vec<String> {
    use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
    let chars: Vec<char> = note.text.string.chars().collect();
    let mut links = Vec::new();
    for tag in &note.text.tags {
        if tag.name.value() != StyledTextTagType::LINK {
            continue;
        }
        for &(start, end) in &tag.ranges {
            let link = match &tag.value {
                Some(StyleValue::Str(value)) if !value.is_empty() => value.clone(),
                _ => chars
                    .get(start.max(0) as usize..(end.max(0) as usize).min(chars.len()))
                    .map(|c| c.iter().collect())
                    .unwrap_or_default(),
            };
            if (link.starts_with("http://") || link.starts_with("https://"))
                && !links.contains(&link)
            {
                links.push(link);
            }
        }
    }
    links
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

/// An event as the sheet shows it, for `person` with `role`.
pub(crate) fn event_line(
    db: &dyn ReadDb,
    event: &Event,
    person_handle: &str,
    role: Option<String>,
) -> EventLine {
    let handle = event.handle.clone().unwrap_or_default();
    let mut participants = Vec::new();
    for (class, other) in db.find_backlink_handles(&handle, Some(&["Person"])) {
        if class != "Person" || other == person_handle {
            continue;
        }
        let Ok(other_person) = db.get_person_from_handle(&other) else {
            continue;
        };
        for event_ref in other_person.get_event_ref_list() {
            if event_ref.r#ref.as_deref() == Some(handle.as_str()) {
                participants.push((card(db, &other_person), event_ref.get_role().to_string()));
            }
        }
    }
    EventLine {
        handle,
        type_name: event.get_type().to_string(),
        date: get_date(event),
        date_words: if event.get_date_object().is_empty() {
            String::new()
        } else {
            crate::ui::date_input::written(event.get_date_object())
        },
        gregorian: crate::ui::date_input::gregorian(event.get_date_object()),
        sort_value: event.get_date_object().get_sort_value(),
        place: place_of(db, event),
        description: event.get_description().to_owned(),
        role,
        participants,
        citations: citations(db, &event.citation_list),
    }
}

pub(crate) fn marriage_text(db: &dyn ReadDb, family: &Family) -> String {
    let Some(found) = get_marriage_or_fallback(db, family, None).ok().flatten() else {
        return String::new();
    };
    let date = get_date(&found.event);
    let place = place_of(db, &found.event);
    match (date.is_empty(), place.is_empty()) {
        (true, true) => String::new(),
        (false, true) => date,
        (true, false) => place,
        (false, false) => format!("{date}, {place}"),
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

/// The Sosa number of `target` among the ancestors of `home` (1 for `home`, 2n for the father and 2n + 1 for the mother of n, through the main parents' family), the smallest when it occurs several times; `None` when `target` is not an ancestor, or beyond 120 generations.
pub fn sosa_number(db: &dyn ReadDb, home: &Person, target: &str) -> Option<u128> {
    let mut queue = VecDeque::from([(home.clone(), 1u128)]);
    let mut seen = HashSet::new();
    while let Some((person, number)) = queue.pop_front() {
        let handle = person.handle.clone().unwrap_or_default();
        if handle == target {
            return Some(number);
        }
        if !seen.insert((handle, number)) || number >= 1u128 << 120 {
            continue;
        }
        let Some(family) = person
            .get_main_parents_family_handle()
            .and_then(|h| db.get_family_from_handle(h).ok())
        else {
            continue;
        };
        for (parent, n) in [
            (family.get_father_handle(), number * 2),
            (family.get_mother_handle(), number * 2 + 1),
        ] {
            if let Some(parent) = parent.and_then(|h| db.get_person_from_handle(h).ok()) {
                queue.push_back((parent, n));
            }
        }
    }
    None
}

/// The civil status sourcing of a list of vital events.
pub fn sourcing_of<'a>(vitals: impl IntoIterator<Item = &'a EventLine>) -> Sourcing {
    let (mut cited, mut total) = (0, 0);
    for event in vitals {
        total += 1;
        if !event.citations.is_empty() {
            cited += 1;
        }
    }
    Sourcing::of_counts(cited, total)
}

/// What the person list shows of a person besides the name: the years and the civil status sourcing. Computed for the visible rows only.
pub fn list_extras(db: &dyn ReadDb, handle: &str) -> (String, Sourcing) {
    let Ok(person) = db.get_person_from_handle(handle) else {
        return (String::new(), Sourcing::None);
    };
    let sourcing = saga_calc::sourcing::sourcing(db, &person);
    (with_symbols(years(db, &person)), sourcing)
}

/// The age at death in words, at the precision of the preferences (`preferences.age-display-precision`), as `RelationshipView.write_person_event` writes it. In years alone, it is that of the timeline (`life::age`), which is not rounded up as `Span.format` does; a date that is open on one side keeps the words of `Span` ("more than").
fn age_at_death(db: &dyn ReadDb, person: &Person) -> Option<String> {
    let mut span = saga_calc::utils_db::get_age_span(db, person, true)
        .ok()
        .flatten()?;
    let precision = crate::preferences::get_int("preferences.age-display-precision").clamp(1, 3);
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
                type_name: name.get_type().to_string(),
                name: display_name::displayer()
                    .display_name(Some(name))
                    .unwrap_or_default(),
                primary,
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
        let sourcing = sourcing_of(vitals.iter().map(|v| &v.event));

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
            .filter_map(|media_ref| crate::media::document::media_line(db, media_ref))
            .collect();
        let (media, records) = split_media(db, handle, &events, &families, media);
        let portrait = portrait(db, &person);
        let notes = person
            .note_list
            .iter()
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
                        crate::tree::pedigree::parse_color(tag.get_color()),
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
            sourcing,
            events,
            associations,
            portrait,
            media,
            records,
            notes,
            parents,
            unions,
            places: crate::places::place_map::person_places(db, &person),
        })
    }
}
