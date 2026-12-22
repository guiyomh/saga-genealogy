//! The view models of the find duplicates screen (D10) and of the merges of two people (D11) and two families (D11 bis), without GPUI.
//!
//! D10 follows gramps/plugins/tool/finddupes.py (`DuplicatePeopleTool.on_merge_ok_clicked`, `DuplicatePeopleToolMatches.redraw`) over `saga_calc::tool::finddupes::DuplicatePeople`. D11 follows gramps/gui/merge/mergeperson.py (`MergePerson.__init__`, `on_handle1_toggled`, `display`, `cb_merge`) over `saga_calc::merge::MergePersonQuery`, and D11 bis gramps/gui/merge/mergefamily.py (`MergeFamily.__init__`, `on_handle1_toggled`, `cb_merge`) over `saga_calc::merge::MergeFamilyQuery`.
//!
//! Saga additions (`port/notes.md`, M7, batch 12): the "why this pair" comparison of D10, the pairs sorted by score, and the "Add?" rows of D11 and D11 bis, where an item of the object that goes can be left out of the merge: it is removed from a copy of that object before the query runs, so it is not combined and stays in the tree, unlinked.

use std::collections::HashSet;

use saga_calc::ReadDb;
use saga_calc::display_name;
use saga_calc::merge::{MergeError, MergeFamilyQuery, MergePersonQuery};
use saga_calc::soundex::soundex;
use saga_calc::tool::finddupes::{DuplicatePeople, get_surnames};
use saga_db::DbTxn;
use saga_db::generic::{DbError, DbGeneric};
use saga_model::baseobj::{Equivalence, Handle};
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::secondaryobj::SecondaryObject;

use crate::edit::{SaveError, Warning};
use crate::i18n::{gramps, tr};
use crate::sheet::{gender_name, place_of, years};

/// One of the two objects of a merge: the first or the second, as Gramps' `handle_btn1` and `handle_btn2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    First,
    Second,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::First => Side::Second,
            Side::Second => Side::First,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Side::First => 0,
            Side::Second => 1,
        }
    }
}

fn person_name(person: &Person) -> String {
    display_name::displayer()
        .display(person)
        .unwrap_or_default()
}

fn gid<T: BasicPrimaryObject>(obj: &T) -> String {
    obj.get_gramps_id().cloned().unwrap_or_default()
}

fn handle<T: saga_model::tableobj::TableObject>(obj: &T) -> Handle {
    obj.handle().cloned().unwrap_or_default()
}

fn get_person(db: &dyn ReadDb, handle: Option<&Handle>) -> Option<Person> {
    handle
        .filter(|h| !h.is_empty())
        .and_then(|h| db.get_person_from_handle(h).ok())
}

/// `MergePerson.get_event_info`: "date, place", the date or the place alone, or nothing.
pub fn event_info(db: &dyn ReadDb, handle: Option<&Handle>) -> String {
    let Some(event) = handle
        .filter(|h| !h.is_empty())
        .and_then(|h| db.get_event_from_handle(h).ok())
    else {
        return String::new();
    };
    event_text(db, &event)
}

fn event_text(db: &dyn ReadDb, event: &Event) -> String {
    let date = saga_model::datebase::get_date(event);
    let place = place_of(db, event);
    match (date.is_empty(), place.is_empty()) {
        (false, false) => format!("{date}, {place}"),
        (false, true) => date,
        _ => place,
    }
}

/// `name_displayer.display(person) [gramps_id]`, the text of a person in Gramps' merge dialogs, `" []"` for nobody.
fn person_text(person: Option<&Person>) -> String {
    match person {
        Some(p) => format!("{} [{}]", person_name(p), gid(p)),
        None => " []".to_owned(),
    }
}

// ---- D10: find duplicates ------------------------------------------

/// The thresholds of the options dialog, `_val2label`, in its order (Low first, the one Gramps selects).
pub fn thresholds() -> Vec<(f64, String)> {
    saga_calc::tool::finddupes::THRESHOLDS
        .iter()
        .map(|(value, label)| (*value, tr(label)))
        .collect()
}

/// A person of a pair: name, Gramps ID, and a summary line (years, birth place).
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub handle: Handle,
    pub name: String,
    pub gramps_id: String,
    pub summary: String,
}

/// A line of the "why this pair" panel: what the score compares, for each person, and whether the two read the same.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub what: String,
    pub first: String,
    pub second: String,
    pub same: bool,
}

/// A pair of possible duplicates.
#[derive(Debug, Clone, PartialEq)]
pub struct DuplicatePair {
    pub score: f64,
    pub first: Candidate,
    pub second: Candidate,
    pub why: Vec<Comparison>,
}

impl DuplicatePair {
    /// The rating as Gramps' list shows it, `"%5.2f"` without its padding.
    pub fn rating(&self) -> String {
        format!("{:.2}", self.score)
    }
}

/// The candidate of a person.
pub fn candidate(db: &dyn ReadDb, person: &Person) -> Candidate {
    let birth_place = person
        .get_birth_ref()
        .and_then(|r| r.r#ref.as_ref())
        .and_then(|h| db.get_event_from_handle(h).ok())
        .map(|e| place_of(db, &e))
        .unwrap_or_default();
    let summary = [years(db, person), birth_place]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    Candidate {
        handle: handle(person),
        name: person_name(person),
        gramps_id: gid(person),
        summary,
    }
}

/// The names of the parents of the main parent family, "father and mother".
fn parents_text(db: &dyn ReadDb, person: &Person) -> String {
    let Some(family) = person
        .get_main_parents_family_handle()
        .and_then(|h| db.get_family_from_handle(h).ok())
    else {
        return String::new();
    };
    let names: Vec<String> = [family.get_father_handle(), family.get_mother_handle()]
        .into_iter()
        .filter_map(|h| get_person(db, h))
        .map(|p| person_name(&p))
        .collect();
    names.join(&format!(" {} ", tr("and")))
}

/// The names of the spouses, in the order of the person's families.
fn spouses_text(db: &dyn ReadDb, person: &Person) -> String {
    let me = handle(person);
    person
        .get_family_handle_list()
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .filter_map(|f| {
            let spouse = if f.get_father_handle() == Some(&me) {
                f.get_mother_handle()
            } else {
                f.get_father_handle()
            };
            get_person(db, spouse)
        })
        .map(|p| person_name(&p))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The "why this pair" lines: what `DuplicatePeople.compare_people` looks at (the names, with the soundex code of the surnames when the option is on, birth, death, parents, spouses), side by side. No part of the score is given per line: the score is the engine's alone (`port/notes.md`, M7, batch 12).
pub fn compare(db: &dyn ReadDb, p1: &Person, p2: &Person, use_soundex: bool) -> Vec<Comparison> {
    let line = |what: String, first: String, second: String| Comparison {
        same: first == second,
        what,
        first,
        second,
    };
    let mut lines = vec![line(tr("Name"), person_name(p1), person_name(p2))];
    if use_soundex {
        let code = |p: &Person| soundex(&get_surnames(p.get_primary_name()));
        lines.push(line(tr("Soundex code"), code(p1), code(p2)));
    }
    let birth = |p: &Person| event_info(db, p.get_birth_ref().and_then(|r| r.r#ref.as_ref()));
    let death = |p: &Person| event_info(db, p.get_death_ref().and_then(|r| r.r#ref.as_ref()));
    lines.push(line(tr("Birth"), birth(p1), birth(p2)));
    lines.push(line(tr("Death"), death(p1), death(p2)));
    lines.push(line(
        tr("Parents"),
        parents_text(db, p1),
        parents_text(db, p2),
    ));
    lines.push(line(
        tr("Spouses"),
        spouses_text(db, p1),
        spouses_text(db, p2),
    ));
    lines
}

/// `DuplicatePeopleTool.on_merge_ok_clicked` then `DuplicatePeopleToolMatches.redraw`: the pairs whose score reaches `thresh`, without the people of `removed` (Gramps' `dellist`), sorted by score, highest first (Saga: Gramps' list is sortable by any column).
pub fn find_duplicates(
    db: &dyn ReadDb,
    thresh: f64,
    use_soundex: bool,
    removed: &HashSet<Handle>,
) -> Result<Vec<DuplicatePair>, DbError> {
    let mut tool = DuplicatePeople::new(db);
    tool.use_soundex = use_soundex;
    tool.find_potentials(thresh)?;
    let mut pairs = Vec::new();
    for (score, p1key, p2key) in tool.matches() {
        if removed.contains(&p1key) || removed.contains(&p2key) {
            continue;
        }
        let (Ok(p1), Ok(p2)) = (
            db.get_person_from_handle(&p1key),
            db.get_person_from_handle(&p2key),
        ) else {
            continue;
        };
        pairs.push(DuplicatePair {
            score,
            first: candidate(db, &p1),
            second: candidate(db, &p2),
            why: compare(db, &p1, &p2, use_soundex),
        });
    }
    pairs.sort_by(|a, b| b.score.total_cmp(&a.score));
    Ok(pairs)
}

// ---- The "Add?" rows -------------------------------------------------

/// The kind of an item of the "Add?" rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Event,
    Citation,
    Media,
    Note,
    Address,
    Attribute,
    Url,
}

/// The rows of "Add?": events, sources (citations), media, and the rest (notes, addresses, attributes, links).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Events,
    Sources,
    Media,
    Other,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Events, Group::Sources, Group::Media, Group::Other];

    pub fn label(self) -> String {
        match self {
            Group::Events => tr("Events"),
            Group::Sources => tr("Sources"),
            Group::Media => gramps("Media"),
            Group::Other => tr("Notes and others"),
        }
    }
}

impl ItemKind {
    pub fn group(self) -> Group {
        match self {
            ItemKind::Event => Group::Events,
            ItemKind::Citation => Group::Sources,
            ItemKind::Media => Group::Media,
            _ => Group::Other,
        }
    }
}

/// An item of the object that goes: what it is, its place in its list, and whether it goes into the merge.
#[derive(Debug, Clone, PartialEq)]
pub struct AddItem {
    pub kind: ItemKind,
    /// Its index in its list of the object that goes.
    pub index: usize,
    pub label: String,
    /// The object that stays has it already (the same object, or one the merge combines with it): counted once, no choice.
    pub counted_once: bool,
    /// An event of the same type is on the other side: perhaps the same event.
    pub maybe_duplicate: bool,
    /// "+ Add" (the default, Gramps' merge) or "Ignore".
    pub add: bool,
}

/// The lists the "Add?" rows read, common to people and families.
struct Lists<'a> {
    events: &'a [saga_model::eventref::EventRef],
    citations: &'a [Handle],
    media: &'a [saga_model::mediaref::MediaRef],
    notes: &'a [Handle],
    attributes: &'a [saga_model::attribute::Attribute],
    addresses: &'a [saga_model::address::Address],
    urls: &'a [saga_model::url::Url],
}

impl<'a> Lists<'a> {
    fn of_person(p: &'a Person) -> Self {
        Lists {
            events: &p.event_ref_list,
            citations: &p.citation_list,
            media: &p.media_list,
            notes: &p.note_list,
            attributes: &p.attribute_list,
            addresses: &p.address_list,
            urls: &p.urls,
        }
    }

    fn of_family(f: &'a Family) -> Self {
        Lists {
            events: &f.event_ref_list,
            citations: &f.citation_list,
            media: &f.media_list,
            notes: &f.note_list,
            attributes: &f.attribute_list,
            addresses: &[],
            urls: &[],
        }
    }
}

fn found_in<T: SecondaryObject>(list: &[T], item: &T) -> bool {
    list.iter()
        .any(|x| x.is_equivalent(item) != Equivalence::Different)
}

fn event_label(db: &dyn ReadDb, handle: Option<&Handle>) -> (String, Option<String>) {
    let Some(event) = handle.and_then(|h| db.get_event_from_handle(h).ok()) else {
        return (String::new(), None);
    };
    let kind = event.get_type().to_string();
    let info = event_text(db, &event);
    let label = if info.is_empty() {
        kind.clone()
    } else {
        format!("{kind}, {info}")
    };
    (label, Some(kind))
}

fn citation_label(db: &dyn ReadDb, handle: &str) -> String {
    let Ok(citation) = db.get_citation_from_handle(handle) else {
        return String::new();
    };
    let title = citation
        .source_handle
        .as_ref()
        .and_then(|h| db.get_source_from_handle(h).ok())
        .map(|s| s.title)
        .unwrap_or_default();
    [title, citation.page]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn media_label(db: &dyn ReadDb, handle: Option<&Handle>) -> String {
    handle
        .and_then(|h| db.get_media_from_handle(h).ok())
        .map(|m| if m.desc.is_empty() { m.path } else { m.desc })
        .unwrap_or_default()
}

fn note_label(db: &dyn ReadDb, handle: &str) -> String {
    let text = db
        .get_note_from_handle(handle)
        .map(|n| n.get())
        .unwrap_or_default();
    let first = text.lines().next().unwrap_or_default().trim().to_owned();
    let short: String = first.chars().take(60).collect();
    let short = if short.len() < first.len() {
        format!("{short}…")
    } else {
        short
    };
    format!("{} “{short}”", gramps("Note"))
}

/// The labels of the items of an object, by group: the "Kept" column.
fn kept_labels(db: &dyn ReadDb, lists: &Lists) -> Vec<(Group, Vec<String>)> {
    let mut out: Vec<(Group, Vec<String>)> = Group::ALL.iter().map(|g| (*g, Vec::new())).collect();
    let mut push = |kind: ItemKind, label: String| {
        if let Some((_, v)) = out.iter_mut().find(|(g, _)| *g == kind.group()) {
            v.push(label);
        }
    };
    for r in lists.events {
        push(ItemKind::Event, event_label(db, r.r#ref.as_ref()).0);
    }
    for h in lists.citations {
        push(ItemKind::Citation, citation_label(db, h));
    }
    for m in lists.media {
        push(ItemKind::Media, media_label(db, m.r#ref.as_ref()));
    }
    for h in lists.notes {
        push(ItemKind::Note, note_label(db, h));
    }
    for a in lists.addresses {
        push(ItemKind::Address, address_label(a));
    }
    for a in lists.attributes {
        push(ItemKind::Attribute, a.to_string());
    }
    for u in lists.urls {
        push(ItemKind::Url, url_label(u));
    }
    out
}

fn address_label(a: &saga_model::address::Address) -> String {
    format!(
        "{} {}",
        tr("Address"),
        [
            &a.street, &a.city, &a.state, &a.country, &a.postal, &a.phone
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ")
    )
}

fn url_label(u: &saga_model::url::Url) -> String {
    if u.desc.is_empty() {
        u.path.clone()
    } else {
        format!("{} ({})", u.desc, u.path)
    }
}

/// The items of `goes` against `stays`.
fn add_items(db: &dyn ReadDb, goes: &Lists, stays: &Lists) -> Vec<AddItem> {
    let item = |kind, index, label, counted_once| AddItem {
        kind,
        index,
        label,
        counted_once,
        maybe_duplicate: false,
        add: true,
    };
    let kept_types: Vec<String> = stays
        .events
        .iter()
        .filter_map(|r| event_label(db, r.r#ref.as_ref()).1)
        .collect();
    let mut items = Vec::new();
    for (i, r) in goes.events.iter().enumerate() {
        let (label, kind) = event_label(db, r.r#ref.as_ref());
        let once = found_in(stays.events, r);
        let mut it = item(ItemKind::Event, i, label, once);
        it.maybe_duplicate = !once && kind.is_some_and(|k| kept_types.contains(&k));
        items.push(it);
    }
    for (i, h) in goes.citations.iter().enumerate() {
        let once = stays.citations.contains(h);
        items.push(item(ItemKind::Citation, i, citation_label(db, h), once));
    }
    for (i, m) in goes.media.iter().enumerate() {
        let once = found_in(stays.media, m);
        items.push(item(
            ItemKind::Media,
            i,
            media_label(db, m.r#ref.as_ref()),
            once,
        ));
    }
    for (i, h) in goes.notes.iter().enumerate() {
        let once = stays.notes.contains(h);
        items.push(item(ItemKind::Note, i, note_label(db, h), once));
    }
    for (i, a) in goes.addresses.iter().enumerate() {
        let once = found_in(stays.addresses, a);
        items.push(item(ItemKind::Address, i, address_label(a), once));
    }
    for (i, a) in goes.attributes.iter().enumerate() {
        let once = found_in(stays.attributes, a);
        items.push(item(ItemKind::Attribute, i, a.to_string(), once));
    }
    for (i, u) in goes.urls.iter().enumerate() {
        let once = found_in(stays.urls, u);
        items.push(item(ItemKind::Url, i, url_label(u), once));
    }
    items
}

/// The indexes of the ignored items of a kind, highest first, so that removing them one by one keeps the others' indexes.
fn ignored(items: &[AddItem], kind: ItemKind) -> Vec<usize> {
    let mut v: Vec<usize> = items
        .iter()
        .filter(|i| i.kind == kind && !i.add && !i.counted_once)
        .map(|i| i.index)
        .collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v
}

/// Remove the ignored items from a person, keeping `birth_ref_index` and `death_ref_index` on their events.
pub fn strip_person(person: &mut Person, items: &[AddItem]) {
    for i in ignored(items, ItemKind::Event) {
        person.event_ref_list.remove(i);
        let shift = |index: &mut i64| {
            let i = i as i64;
            if *index == i {
                *index = -1;
            } else if *index > i {
                *index -= 1;
            }
        };
        shift(&mut person.birth_ref_index);
        shift(&mut person.death_ref_index);
    }
    for i in ignored(items, ItemKind::Citation) {
        person.citation_list.remove(i);
    }
    for i in ignored(items, ItemKind::Media) {
        person.media_list.remove(i);
    }
    for i in ignored(items, ItemKind::Note) {
        person.note_list.remove(i);
    }
    for i in ignored(items, ItemKind::Address) {
        person.address_list.remove(i);
    }
    for i in ignored(items, ItemKind::Attribute) {
        person.attribute_list.remove(i);
    }
    for i in ignored(items, ItemKind::Url) {
        person.urls.remove(i);
    }
}

/// Remove the ignored items from a family.
pub fn strip_family(family: &mut Family, items: &[AddItem]) {
    for i in ignored(items, ItemKind::Event) {
        family.event_ref_list.remove(i);
    }
    for i in ignored(items, ItemKind::Citation) {
        family.citation_list.remove(i);
    }
    for i in ignored(items, ItemKind::Media) {
        family.media_list.remove(i);
    }
    for i in ignored(items, ItemKind::Note) {
        family.note_list.remove(i);
    }
    for i in ignored(items, ItemKind::Attribute) {
        family.attribute_list.remove(i);
    }
}

// ---- D11: merge two people -----------------------------------------

/// A line of the comparison of D11 and D11 bis: its label, the two values, whether they differ (coloured), and the side chosen when the user chooses (Gramps' radio buttons, sensitive only when the values differ).
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub what: String,
    pub first: String,
    pub second: String,
    pub differ: bool,
    pub choice: Option<Side>,
}

/// What the user chooses in D11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonField {
    Name,
    Gender,
    GrampsId,
}

/// The facts of a person that D11 shows, as `MergePerson.display` lists them.
#[derive(Debug, Clone, PartialEq)]
struct PersonFacts {
    name: String,
    gender: String,
    birth: String,
    death: String,
    parents: String,
    families: String,
    kept: Vec<(Group, Vec<String>)>,
}

/// The merge of two people (D11).
#[derive(Debug, Clone)]
pub struct PersonMerge {
    pub people: [Person; 2],
    facts: [PersonFacts; 2],
    /// The person kept, `handle_btn1` or `handle_btn2`.
    pub base: Side,
    pub name: Side,
    pub gender: Side,
    pub gramps_id: Side,
    /// The "Add?" items of each person, as the one that goes.
    items: [Vec<AddItem>; 2],
}

/// The outcome of a merge: the object kept, the transaction's description, and Gramps' warning when there is one.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    pub kept: Handle,
    pub message: String,
    pub warning: Option<Warning>,
}

/// `ErrorDialog(_("Cannot merge people"), str(err))`, or the database's error.
fn merge_error(err: MergeError) -> SaveError {
    match err {
        MergeError::Db(err) => SaveError::Db(err),
        other => SaveError::Dialog {
            title: tr("Cannot merge people"),
            text: other.to_string(),
        },
    }
}

fn families_text(db: &dyn ReadDb, person: &Person) -> String {
    let spouses = spouses_text(db, person);
    let children: usize = person
        .get_family_handle_list()
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .map(|f| f.get_child_ref_list().len())
        .sum();
    if spouses.is_empty() && children == 0 {
        return tr("None");
    }
    let children = match children {
        0 => String::new(),
        1 => tr("1 child"),
        n => tr("{n} children").replace("{n}", &n.to_string()),
    };
    [spouses, children]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

impl PersonMerge {
    /// `MergePerson(handle1, handle2)`: the first person is the base, and the first side chosen everywhere.
    pub fn new(db: &dyn ReadDb, handle1: &str, handle2: &str) -> Result<Self, DbError> {
        let p1 = db.get_person_from_handle(handle1)?;
        let p2 = db.get_person_from_handle(handle2)?;
        let facts = |p: &Person| PersonFacts {
            name: person_name(p),
            gender: gender_name(p.get_gender()),
            birth: event_info(db, p.get_birth_ref().and_then(|r| r.r#ref.as_ref())),
            death: event_info(db, p.get_death_ref().and_then(|r| r.r#ref.as_ref())),
            parents: parents_text(db, p),
            families: families_text(db, p),
            kept: kept_labels(db, &Lists::of_person(p)),
        };
        let facts = [facts(&p1), facts(&p2)];
        let items = [
            add_items(db, &Lists::of_person(&p1), &Lists::of_person(&p2)),
            add_items(db, &Lists::of_person(&p2), &Lists::of_person(&p1)),
        ];
        Ok(PersonMerge {
            people: [p1, p2],
            facts,
            base: Side::First,
            name: Side::First,
            gender: Side::First,
            gramps_id: Side::First,
            items,
        })
    }

    pub fn person(&self, side: Side) -> &Person {
        &self.people[side.index()]
    }

    /// The name shown for a side, with its ID: the base's radio button label, `name [gramps_id]`.
    pub fn title(&self, side: Side) -> String {
        format!(
            "{} [{}]",
            self.facts[side.index()].name,
            gid(self.person(side))
        )
    }

    /// `on_handle1_toggled`: the name, gender and ID follow the base.
    pub fn set_base(&mut self, side: Side) {
        self.base = side;
        self.name = side;
        self.gender = side;
        self.gramps_id = side;
    }

    /// Whether a field can be chosen: Gramps makes the buttons insensitive when both texts are the same.
    pub fn choosable(&self, field: PersonField) -> bool {
        let [a, b] = &self.people;
        match field {
            PersonField::Name => self.facts[0].name != self.facts[1].name,
            PersonField::Gender => self.facts[0].gender != self.facts[1].gender,
            PersonField::GrampsId => gid(a) != gid(b),
        }
    }

    pub fn choose(&mut self, field: PersonField, side: Side) {
        if !self.choosable(field) {
            return;
        }
        match field {
            PersonField::Name => self.name = side,
            PersonField::Gender => self.gender = side,
            PersonField::GrampsId => self.gramps_id = side,
        }
    }

    /// The lines of D11: name, gender and ID to choose, then what `MergePerson.display` shows (birth, death, parents, spouses and children).
    pub fn lines(&self) -> Vec<Line> {
        let [f1, f2] = &self.facts;
        let line = |what: String, first: &str, second: &str, choice: Option<Side>| Line {
            differ: first != second,
            what,
            first: first.to_owned(),
            second: second.to_owned(),
            choice,
        };
        let [a, b] = &self.people;
        let choice = |field, side| self.choosable(field).then_some(side);
        vec![
            line(
                tr("Name"),
                &f1.name,
                &f2.name,
                choice(PersonField::Name, self.name),
            ),
            line(
                tr("Gender"),
                &f1.gender,
                &f2.gender,
                choice(PersonField::Gender, self.gender),
            ),
            line(
                tr("Gramps ID"),
                &gid(a),
                &gid(b),
                choice(PersonField::GrampsId, self.gramps_id),
            ),
            line(tr("Birth"), &f1.birth, &f2.birth, None),
            line(tr("Death"), &f1.death, &f2.death, None),
            line(tr("Parents"), &f1.parents, &f2.parents, None),
            line(tr("Spouses and children"), &f1.families, &f2.families, None),
        ]
    }

    /// The items of the base, by group: the "Kept" column.
    pub fn kept(&self) -> &[(Group, Vec<String>)] {
        &self.facts[self.base.index()].kept
    }

    /// The "Add?" items of the person that goes.
    pub fn items(&self) -> &[AddItem] {
        &self.items[self.base.other().index()]
    }

    /// "+ Add" or "Ignore" for the item at `i` of `items()`.
    pub fn set_add(&mut self, i: usize, add: bool) {
        if let Some(item) = self.items[self.base.other().index()].get_mut(i) {
            if !item.counted_once {
                item.add = add;
            }
        }
    }

    /// `cb_merge` up to the query: the phoenix and the titanic with the name, gender and ID chosen swapped in, and the ignored items removed from the titanic (Saga).
    pub fn prepared(&self) -> (Person, Person) {
        let use_handle1 = self.base == Side::First;
        let mut phoenix = self.person(self.base).clone();
        let mut titanic = self.person(self.base.other()).clone();
        if (self.name == Side::First) ^ use_handle1 {
            std::mem::swap(&mut phoenix.primary_name, &mut titanic.primary_name);
        }
        if (self.gender == Side::First) ^ use_handle1 {
            phoenix.gender = titanic.gender;
        }
        if (self.gramps_id == Side::First) ^ use_handle1 {
            std::mem::swap(&mut phoenix.gramps_id, &mut titanic.gramps_id);
        }
        strip_person(&mut titanic, self.items());
        (phoenix, titanic)
    }

    /// The person after the merge, as `Person.merge` makes it, for the "After the merge" line.
    pub fn preview(&self) -> Person {
        let (mut phoenix, titanic) = self.prepared();
        phoenix.merge(&titanic);
        phoenix
    }

    /// `cb_merge`: `MergePersonQuery(database, phoenix, titanic).execute()`, one transaction "Merge Person"; Gramps' warning when the families were too complex to merge.
    pub fn execute(&self, db: &mut DbGeneric) -> Result<Merged, SaveError> {
        let (phoenix, titanic) = self.prepared();
        let kept = handle(&phoenix);
        let mut query = MergePersonQuery::new(db, phoenix, titanic).map_err(merge_error)?;
        let family_merge_ok = query.execute(true, None).map_err(merge_error)?;
        let message = db
            .get_undodb()
            .last_undo()
            .map(|t| t.get_description().to_owned())
            .unwrap_or_default();
        let warning = (!family_merge_ok).then(|| Warning {
            title: tr("Warning"),
            text: tr("The persons have been merged.\nHowever, the families for this merge were too complex to automatically handle.  We recommend that you go to Relationships view and see if additional manual merging of families is necessary."),
        });
        Ok(Merged {
            kept,
            message,
            warning,
        })
    }
}

// ---- D11 bis: merge two families -----------------------------------

/// What the user chooses in D11 bis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FamilyField {
    Father,
    Mother,
    Relationship,
    GrampsId,
}

#[derive(Debug, Clone, PartialEq)]
struct FamilyFacts {
    father: String,
    mother: String,
    relationship: String,
    marriage: String,
    children: String,
    kept: Vec<(Group, Vec<String>)>,
}

/// The merge of two families (D11 bis).
#[derive(Debug, Clone)]
pub struct FamilyMerge {
    pub families: [Family; 2],
    facts: [FamilyFacts; 2],
    pub base: Side,
    pub father: Side,
    pub mother: Side,
    pub relationship: Side,
    pub gramps_id: Side,
    father_choosable: bool,
    mother_choosable: bool,
    items: [Vec<AddItem>; 2],
}

/// `MergeFamily.__init__` for a parent: the side chosen and whether the user can change it.
fn parent_choice(text1: &str, text2: &str, id1: &str, id2: &str) -> (Side, bool) {
    // Neither parent, or only the first: the first, fixed.
    if id2.is_empty() {
        (Side::First, false)
    } else if id1.is_empty() {
        (Side::Second, false)
    } else {
        (Side::First, text1 != text2)
    }
}

impl FamilyMerge {
    /// `MergeFamily(handle1, handle2)`.
    pub fn new(db: &dyn ReadDb, handle1: &str, handle2: &str) -> Result<Self, DbError> {
        let f1 = db.get_family_from_handle(handle1)?;
        let f2 = db.get_family_from_handle(handle2)?;
        let facts = |f: &Family| {
            let father = get_person(db, f.get_father_handle());
            let mother = get_person(db, f.get_mother_handle());
            let marriage = saga_calc::utils_db::get_marriage_or_fallback(db, f, None)
                .ok()
                .flatten()
                .map(|found| event_text(db, &found.event))
                .unwrap_or_default();
            let children = f
                .get_child_ref_list()
                .iter()
                .filter_map(|r| get_person(db, r.r#ref.as_ref()))
                .map(|p| format!("{} [{}]", person_name(&p), gid(&p)))
                .collect::<Vec<_>>()
                .join(", ");
            FamilyFacts {
                father: person_text(father.as_ref()),
                mother: person_text(mother.as_ref()),
                relationship: f.r#type.to_string(),
                marriage,
                children,
                kept: kept_labels(db, &Lists::of_family(f)),
            }
        };
        let facts = [facts(&f1), facts(&f2)];
        let pid = |h: Option<&Handle>| get_person(db, h).map(|p| gid(&p)).unwrap_or_default();
        let (father, father_choosable) = parent_choice(
            &facts[0].father,
            &facts[1].father,
            &pid(f1.get_father_handle()),
            &pid(f2.get_father_handle()),
        );
        let (mother, mother_choosable) = parent_choice(
            &facts[0].mother,
            &facts[1].mother,
            &pid(f1.get_mother_handle()),
            &pid(f2.get_mother_handle()),
        );
        let items = [
            add_items(db, &Lists::of_family(&f1), &Lists::of_family(&f2)),
            add_items(db, &Lists::of_family(&f2), &Lists::of_family(&f1)),
        ];
        Ok(FamilyMerge {
            families: [f1, f2],
            facts,
            base: Side::First,
            father,
            mother,
            relationship: Side::First,
            gramps_id: Side::First,
            father_choosable,
            mother_choosable,
            items,
        })
    }

    pub fn family(&self, side: Side) -> &Family {
        &self.families[side.index()]
    }

    /// The base's radio button label: `"%s and %s [%s]"`.
    pub fn title(&self, side: Side) -> String {
        let f = &self.facts[side.index()];
        let strip = |s: &str| s.split(" [").next().unwrap_or_default().trim().to_owned();
        format!(
            "{} {} {} [{}]",
            strip(&f.father),
            tr("and"),
            strip(&f.mother),
            gid(self.family(side))
        )
    }

    /// `on_handle1_toggled`: a parent follows the base unless the base has none and the other has one.
    pub fn set_base(&mut self, side: Side) {
        self.base = side;
        let [a, b] = &self.facts;
        let (mine, other) = match side {
            Side::First => (a, b),
            Side::Second => (b, a),
        };
        if mine.father != " []" || other.father == " []" {
            self.father = side;
        }
        if mine.mother != " []" || other.mother == " []" {
            self.mother = side;
        }
        self.relationship = side;
        self.gramps_id = side;
    }

    pub fn choosable(&self, field: FamilyField) -> bool {
        let [a, b] = &self.facts;
        match field {
            FamilyField::Father => self.father_choosable,
            FamilyField::Mother => self.mother_choosable,
            FamilyField::Relationship => a.relationship != b.relationship,
            FamilyField::GrampsId => gid(&self.families[0]) != gid(&self.families[1]),
        }
    }

    pub fn choose(&mut self, field: FamilyField, side: Side) {
        if !self.choosable(field) {
            return;
        }
        match field {
            FamilyField::Father => self.father = side,
            FamilyField::Mother => self.mother = side,
            FamilyField::Relationship => self.relationship = side,
            FamilyField::GrampsId => self.gramps_id = side,
        }
    }

    pub fn lines(&self) -> Vec<Line> {
        let [f1, f2] = &self.facts;
        let line = |what: String, first: &str, second: &str, choice: Option<Side>| Line {
            differ: first != second,
            what,
            first: first.to_owned(),
            second: second.to_owned(),
            choice,
        };
        let choice = |field, side| self.choosable(field).then_some(side);
        vec![
            line(
                tr("Father"),
                &f1.father,
                &f2.father,
                choice(FamilyField::Father, self.father),
            ),
            line(
                tr("Mother"),
                &f1.mother,
                &f2.mother,
                choice(FamilyField::Mother, self.mother),
            ),
            line(
                tr("Relationship type"),
                &f1.relationship,
                &f2.relationship,
                choice(FamilyField::Relationship, self.relationship),
            ),
            line(
                tr("Gramps ID"),
                &gid(&self.families[0]),
                &gid(&self.families[1]),
                choice(FamilyField::GrampsId, self.gramps_id),
            ),
            line(tr("Marriage"), &f1.marriage, &f2.marriage, None),
            line(tr("Children"), &f1.children, &f2.children, None),
        ]
    }

    pub fn kept(&self) -> &[(Group, Vec<String>)] {
        &self.facts[self.base.index()].kept
    }

    pub fn items(&self) -> &[AddItem] {
        &self.items[self.base.other().index()]
    }

    pub fn set_add(&mut self, i: usize, add: bool) {
        if let Some(item) = self.items[self.base.other().index()].get_mut(i) {
            if !item.counted_once {
                item.add = add;
            }
        }
    }

    /// `cb_merge` up to the query: the phoenix with the relationship and ID chosen, the titanic, and the father and mother that stay.
    pub fn prepared(&self) -> (Family, Family, Option<Handle>, Option<Handle>) {
        let use_handle1 = self.base == Side::First;
        let mut phoenix = self.family(self.base).clone();
        let titanic = self.family(self.base.other()).clone();
        let mut phoenix_fh = phoenix.father_handle.clone();
        let mut phoenix_mh = phoenix.mother_handle.clone();
        if (self.father == Side::First) ^ use_handle1 {
            phoenix_fh = titanic.father_handle.clone();
        }
        if (self.mother == Side::First) ^ use_handle1 {
            phoenix_mh = titanic.mother_handle.clone();
        }
        if (self.relationship == Side::First) ^ use_handle1 {
            phoenix.r#type = titanic.r#type.clone();
        }
        if (self.gramps_id == Side::First) ^ use_handle1 {
            phoenix.gramps_id = titanic.gramps_id.clone();
        }
        (phoenix, titanic, phoenix_fh, phoenix_mh)
    }

    /// The warning of the mockup: the fathers, or the mothers, of the two families are different people and will be merged as `MergeFamilyQuery.merge_person` does.
    pub fn parents_warning(&self) -> Option<String> {
        let (phoenix, titanic, fh, mh) = self.prepared();
        let other = |chosen: &Option<Handle>, p: &Option<Handle>, t: &Option<Handle>| {
            if chosen == p { t.clone() } else { p.clone() }
        };
        let differ = |chosen: &Option<Handle>, other: &Option<Handle>| {
            chosen.as_ref().is_some_and(|h| !h.is_empty())
                && other.as_ref().is_some_and(|h| !h.is_empty())
                && chosen != other
        };
        let tf = other(&fh, &phoenix.father_handle, &titanic.father_handle);
        let tm = other(&mh, &phoenix.mother_handle, &titanic.mother_handle);
        match (differ(&fh, &tf), differ(&mh, &tm)) {
            (true, true) => Some(tr(
                "The two fathers and the two mothers are different people: they will be merged too.",
            )),
            (true, false) => Some(tr(
                "The two fathers are different people: they will be merged too.",
            )),
            (false, true) => Some(tr(
                "The two mothers are different people: they will be merged too.",
            )),
            (false, false) => None,
        }
    }

    /// The family after the merge, as `Family.merge` makes it, for the "After the merge" line (the parents' merge aside).
    pub fn preview(&self) -> Family {
        let (mut phoenix, mut titanic, _, _) = self.prepared();
        strip_family(&mut titanic, self.items());
        phoenix.merge(&titanic);
        phoenix
    }

    /// `cb_merge`: `MergeFamilyQuery(database, phoenix, titanic, phoenix_fh, phoenix_mh).execute()`, one transaction "Merge Family". With items ignored, `merge_with_ignored` runs the same steps and removes them from the titanic after it is read again.
    pub fn execute(&self, db: &mut DbGeneric) -> Result<Merged, SaveError> {
        let (phoenix, titanic, fh, mh) = self.prepared();
        let kept = handle(&phoenix);
        let items = self.items();
        let mut query = MergeFamilyQuery::new(db, phoenix, titanic, fh, mh).map_err(merge_error)?;
        if items.iter().any(|i| !i.add && !i.counted_once) {
            merge_with_ignored(&mut query, items).map_err(merge_error)?;
        } else {
            query.execute().map_err(merge_error)?;
        }
        let message = db
            .get_undodb()
            .last_undo()
            .map(|t| t.get_description().to_owned())
            .unwrap_or_default();
        Ok(Merged {
            kept,
            message,
            warning: None,
        })
    }
}

/// `MergeFamilyQuery.execute`, step by step, with the ignored items removed from the titanic once the parents' merge has read it again from the tree. `MergeFamilyQuery` has no `execute` within a caller's transaction, and reads the titanic again from the tree after merging the parents, so a copy stripped beforehand would be lost: this follows `MergeFamilyQuery::execute_in` of `saga-calc` (`port/notes.md`, M7, batch 12).
fn merge_with_ignored(query: &mut MergeFamilyQuery, items: &[AddItem]) -> Result<(), MergeError> {
    let msg = saga_i18n::glocale().sgettext("Merge Family", "");
    let mut trans = query.database.transaction_begin(&msg, false);
    match merge_with_ignored_in(query, items, &mut trans) {
        Ok(()) => {
            query.database.transaction_commit(&mut trans)?;
            Ok(())
        }
        Err(err) => {
            query.database.transaction_abort(&mut trans);
            Err(err)
        }
    }
}

fn merge_with_ignored_in(
    query: &mut MergeFamilyQuery,
    items: &[AddItem],
    trans: &mut DbTxn,
) -> Result<(), MergeError> {
    use saga_calc::merge::mergefamilyquery::Parent;
    let new_handle = handle(&query.phoenix);
    let old_handle = handle(&query.titanic);
    let person = |db: &DbGeneric, h: Option<&Handle>| -> Result<Option<Person>, MergeError> {
        match h.filter(|h| !h.is_empty()) {
            Some(h) => Ok(Some(db.get_person_from_handle(h)?)),
            None => Ok(None),
        }
    };

    query
        .database
        .commit_family(&mut query.phoenix, trans, None);
    if query.phoenix_fh != query.titanic_fh {
        let p = person(query.database, query.phoenix_fh.as_ref())?;
        let t = person(query.database, query.titanic_fh.as_ref())?;
        query.merge_person(p, t, Parent::Father, trans)?;
    }
    if query.phoenix_mh != query.titanic_mh {
        let p = person(query.database, query.phoenix_mh.as_ref())?;
        let t = person(query.database, query.titanic_mh.as_ref())?;
        query.merge_person(p, t, Parent::Mother, trans)?;
    }
    query.phoenix = query.database.get_family_from_handle(&new_handle)?;
    query.titanic = query.database.get_family_from_handle(&old_handle)?;
    // Saga: the items the user ignored stay out of the merge.
    strip_family(&mut query.titanic, items);

    let phoenix_father = person(query.database, query.phoenix_fh.as_ref())?;
    let phoenix_mother = person(query.database, query.phoenix_mh.as_ref())?;
    query.phoenix.merge(&query.titanic);
    query
        .database
        .commit_family(&mut query.phoenix, trans, None);
    for childref in query.titanic.get_child_ref_list().clone() {
        let mut child = query
            .database
            .get_person_from_handle(childref.r#ref.as_deref().unwrap_or_default())?;
        if child.parent_family_list.contains(&new_handle) {
            child.remove_handle_references("Family", std::slice::from_ref(&old_handle));
        } else {
            child.replace_handle_reference("Family", &old_handle, &new_handle);
        }
        query.database.commit_person(&mut child, trans, None);
    }
    if let Some(mut p) = phoenix_father {
        p.remove_family_handle(&old_handle);
        query.database.commit_person(&mut p, trans, None);
    }
    if let Some(mut p) = phoenix_mother {
        p.remove_family_handle(&old_handle);
        query.database.commit_person(&mut p, trans, None);
    }
    for (ref_obj, ref_handle) in query
        .database
        .find_backlink_handles(&old_handle, Some(&["Person", "Note"]))
    {
        if query.titanic_fh.as_ref() == Some(&ref_handle)
            || query.titanic_mh.as_ref() == Some(&ref_handle)
        {
            continue;
        }
        let commit = ref_handle != old_handle;
        match ref_obj.as_str() {
            "Person" => {
                let mut obj = query.database.get_person_from_handle(&ref_handle)?;
                if !obj.has_handle_reference("Family", &old_handle) {
                    return Err(MergeError::Assertion(format!(
                        "obj.has_handle_reference(\"Family\", {old_handle:?})"
                    )));
                }
                obj.replace_handle_reference("Family", &old_handle, &new_handle);
                if commit {
                    query.database.commit_person(&mut obj, trans, None);
                }
            }
            _ => {
                let mut obj = query.database.get_note_from_handle(&ref_handle)?;
                if !obj.has_handle_reference("Family", &old_handle) {
                    return Err(MergeError::Assertion(format!(
                        "obj.has_handle_reference(\"Family\", {old_handle:?})"
                    )));
                }
                obj.replace_handle_reference("Family", &old_handle, &new_handle);
                if commit {
                    query.database.commit_note(&mut obj, trans, None);
                }
            }
        }
    }
    query.database.remove_family(&old_handle, trans);
    Ok(())
}

// ---- "Merge with…" -----------------------------------------------------

/// The people the "Merge with…" search offers, "Name [ID]", without `except`.
pub fn people_choices(db: &dyn ReadDb, except: &str) -> Vec<(Handle, String)> {
    db.iter_person_handles()
        .filter(|h| h != except)
        .filter_map(|h| db.get_person_from_handle(&h).ok())
        .map(|p| (handle(&p), person_text(Some(&p))))
        .collect()
}

/// The families the "Merge with…" search offers, "Father and Mother [ID]", without `except`.
pub fn family_choices(db: &dyn ReadDb, except: &str) -> Vec<(Handle, String)> {
    db.iter_family_handles()
        .filter(|h| h != except)
        .filter_map(|h| db.get_family_from_handle(&h).ok())
        .map(|f| {
            let name = |h: Option<&Handle>| {
                get_person(db, h)
                    .map(|p| person_name(&p))
                    .unwrap_or_else(|| "?".to_owned())
            };
            let label = format!(
                "{} {} {} [{}]",
                name(f.get_father_handle()),
                tr("and"),
                name(f.get_mother_handle()),
                gid(&f)
            );
            (handle(&f), label)
        })
        .collect()
}
