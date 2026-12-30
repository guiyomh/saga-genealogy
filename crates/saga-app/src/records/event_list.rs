//! The events list (D12): port of the columns, texts and sort keys of gramps/gui/views/treemodels/eventmodel.py (`EventModel`), of the columns, default columns and actions of gramps/plugins/view/eventview.py (`EventView`), and of the fields of gramps/gui/filters/sidebar/_eventsidebarfilter.py (`EventSidebarFilter.get_filter`).
//!
//! Gramps computes the main participants and the place of a row when GTK draws it, and caches them; Saga's list computes every row at once, so `load` reads the people and the families once to find the primary participants of every event (what `get_participant_from_event(db, handle, all_=True)` of gramps/gen/utils/db.py gives each event, in the same order: the people by handle, then the families by handle), and displays each place once when its names and its enclosing places have no dates (`PlaceDisplay.display_event` then gives the same text whatever the event's date).
//!
//! Saga additions (`port/notes.md`, M7, batch 10): the quick filters (births, marriages, deaths, without source) and the detail panel (participants with their roles, citations, notes).

use std::collections::HashMap;

use saga_calc::filters::{GenericFilter, Namespace};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;

use crate::i18n::{gramps, tr};
use crate::records::list::model::{Column, Detail, DetailLine, DetailSection, ListModel, Row};
use crate::records::list::texts::{
    TypeTexts, change_key, change_text, citation_section, date_cells, field_text, flags,
    note_section, obj_key, private_text, tag_map, tag_names,
};
use crate::records::note_list::type_xml;
use crate::ui::empty_state::EmptyState;

/// The model of the events list.
#[derive(Default)]
pub struct EventList;

/// The model of this list: the rail entry is enabled.
pub fn model() -> Option<Box<dyn ListModel>> {
    Some(Box::new(EventList))
}

/// The places of a tree, read once, with the text of those that do not depend on a date.
pub struct PlaceTexts {
    places: HashMap<Handle, Place>,
    order: Vec<Handle>,
    undated: HashMap<Handle, bool>,
    texts: HashMap<Handle, String>,
}

impl PlaceTexts {
    pub fn new(db: &DbGeneric) -> Self {
        let mut places = HashMap::new();
        let mut order = Vec::new();
        for place in db.iter_places().filter_map(Result::ok) {
            if let Some(handle) = place.handle.clone() {
                order.push(handle.clone());
                places.insert(handle, place);
            }
        }
        PlaceTexts {
            places,
            order,
            undated: HashMap::new(),
            texts: HashMap::new(),
        }
    }

    pub fn place(&self, handle: &str) -> Option<&Place> {
        self.places.get(handle)
    }

    /// The places in the tree's order.
    pub fn places(&self) -> impl Iterator<Item = &Place> {
        self.order.iter().filter_map(|h| self.places.get(h))
    }

    /// The place and the places that enclose it, by the first reference, have no dated name and no dated reference: `get_location_list` then reads the same names at any date.
    fn is_undated(&mut self, handle: &str) -> bool {
        if let Some(&known) = self.undated.get(handle) {
            return known;
        }
        let mut chain = vec![handle.to_owned()];
        let mut result = true;
        let mut current = handle.to_owned();
        while let Some(place) = self.places.get(&current) {
            if place
                .get_all_names()
                .iter()
                .any(|n| !n.get_date_object().is_empty())
                || place
                    .placeref_list
                    .iter()
                    .any(|r| !r.get_date_object().is_empty())
            {
                result = false;
                break;
            }
            let Some(parent) = place.placeref_list.first().and_then(|r| r.r#ref.clone()) else {
                break;
            };
            if let Some(&known) = self.undated.get(&parent) {
                result = known;
                break;
            }
            if chain.contains(&parent) {
                break;
            }
            chain.push(parent.clone());
            current = parent;
        }
        for h in chain {
            self.undated.insert(h, result);
        }
        result
    }

    /// `place_displayer.display_event(db, event)` (`EventModel.column_place`), once per place when it does not depend on the date.
    pub fn event_place(
        &mut self,
        db: &DbGeneric,
        display: &saga_calc::display_place::PlaceDisplay,
        event: &Event,
    ) -> String {
        if event.place.is_empty() {
            return String::new();
        }
        if self.is_undated(&event.place) {
            if let Some(text) = self.texts.get(&event.place) {
                return text.clone();
            }
            let text = display
                .display_event(db, Some(event), -1)
                .unwrap_or_default();
            self.texts.insert(event.place.clone(), text.clone());
            return text;
        }
        display
            .display_event(db, Some(event), -1)
            .unwrap_or_default()
    }
}

/// The main participants of every event (`get_participant_from_event` with `all_`): the people whose reference to the event has a primary role, by handle, then the families whose reference has the family role, by handle.
pub fn participants(db: &DbGeneric) -> HashMap<Handle, String> {
    let mut people: HashMap<Handle, Vec<(Handle, String)>> = HashMap::new();
    {
        let displayer = saga_calc::display_name::displayer();
        for person in db.iter_people().filter_map(Result::ok) {
            let Some(handle) = person.handle.clone() else {
                continue;
            };
            let mut name = None;
            for event_ref in &person.event_ref_list {
                let Some(event) = &event_ref.r#ref else {
                    continue;
                };
                if !event_ref.get_role().is_primary() {
                    continue;
                }
                let name = name
                    .get_or_insert_with(|| displayer.display(&person).unwrap_or_default())
                    .clone();
                let list = people.entry(event.clone()).or_default();
                if !list.iter().any(|(h, _)| h == &handle) {
                    list.push((handle.clone(), name));
                }
            }
        }
    }
    let mut families: HashMap<Handle, Vec<(Handle, String)>> = HashMap::new();
    for family in db.iter_families().filter_map(Result::ok) {
        let Some(handle) = family.handle.clone() else {
            continue;
        };
        let mut name = None;
        for event_ref in &family.event_ref_list {
            let Some(event) = &event_ref.r#ref else {
                continue;
            };
            if !event_ref.get_role().is_family() {
                continue;
            }
            let name = name
                .get_or_insert_with(|| {
                    saga_calc::utils_db::family_name(&family, db, None).unwrap_or_default()
                })
                .clone();
            let list = families.entry(event.clone()).or_default();
            if !list.iter().any(|(h, _)| h == &handle) {
                list.push((handle.clone(), name));
            }
        }
    }
    let mut out: HashMap<Handle, String> = HashMap::new();
    for (event, mut list) in people {
        list.sort();
        out.insert(
            event,
            list.into_iter()
                .map(|(_, n)| n)
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    for (event, mut list) in families {
        list.sort();
        let names = list
            .into_iter()
            .map(|(_, n)| n)
            .collect::<Vec<_>>()
            .join(", ");
        out.entry(event)
            .and_modify(|p| {
                p.push_str(", ");
                p.push_str(&names);
            })
            .or_insert(names);
    }
    out
}

/// The quick filters' event types, after "All types".
const TYPES: [i32; 3] = [EventType::BIRTH, EventType::MARRIAGE, EventType::DEATH];

impl ListModel for EventList {
    fn title(&self) -> String {
        gramps("Events")
    }

    fn key(&self) -> ObjKey {
        ObjKey::Event
    }

    /// `EventView.COLUMNS` in the order of `columns.rank`, with `columns.visible` and `columns.size`.
    fn columns(&self) -> Vec<Column> {
        vec![
            Column::new(gramps("Type"), Some(110.)),
            Column::new(tr("Main Participants"), None),
            Column::new(gramps("Date"), Some(150.)),
            Column::new(gramps("Place"), Some(200.)),
            Column::new(gramps("Description"), Some(200.)),
            Column::new(gramps("ID"), Some(75.)),
            Column::hidden(gramps("Private"), Some(40.)),
            Column::hidden(gramps("Tags"), Some(100.)),
            Column::hidden(tr("Last Changed"), Some(150.)),
        ]
    }

    fn filters(&self) -> Vec<String> {
        vec![
            tr("All types"),
            tr("Births"),
            tr("Marriages"),
            tr("Deaths"),
            tr("Without source"),
        ]
    }

    fn load(&mut self, db: &DbGeneric) -> Vec<Row> {
        let started = std::time::Instant::now();
        let tags = tag_map(db);
        let who = participants(db);
        let participants_ms = started.elapsed().as_millis();
        let mut places = PlaceTexts::new(db);
        let mut types = TypeTexts::default();
        let display = saga_calc::display_place::displayer();
        let rows: Vec<Row> = db
            .iter_events()
            .filter_map(Result::ok)
            .filter_map(|event| {
                let handle = event.handle.clone()?;
                let (date, date_key) = date_cells(event.get_date_object());
                let value = event.r#type.value();
                let mut tests = TYPES.map(|t| t == value).to_vec();
                tests.push(event.citation_list.is_empty());
                Some(Row {
                    cells: vec![
                        types.get(&event.r#type),
                        who.get(&handle).cloned().unwrap_or_default(),
                        date,
                        places.event_place(db, &display, &event),
                        event.description.clone(),
                        event.get_saga_id().cloned().unwrap_or_default(),
                        private_text(event.private),
                        tag_names(&tags, &event.tag_list),
                        change_text(event.change),
                    ],
                    keys: vec![
                        String::new(),
                        String::new(),
                        date_key,
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        change_key(event.change),
                    ],
                    flags: flags(&tests),
                    handle,
                    ..Row::default()
                })
            })
            .collect();
        log::info!(
            "events list: participants in {participants_ms} ms, {} rows in {} ms",
            rows.len(),
            started.elapsed().as_millis()
        );
        rows
    }

    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail> {
        let event = db.get_event_from_handle(handle).ok()?;
        let place = saga_calc::display_place::displayer()
            .display_event(db, Some(&event), -1)
            .unwrap_or_default();
        let mut fields = Vec::new();
        let date = saga_date::datehandler::display(event.get_date_object());
        if !date.is_empty() {
            fields.push((gramps("Date"), date));
        }
        if !place.is_empty() {
            fields.push((gramps("Place"), place));
        }
        if !event.description.is_empty() {
            fields.push((gramps("Description"), event.description.clone()));
        }
        let mut lines = Vec::new();
        {
            let displayer = saga_calc::display_name::displayer();
            for (class, h) in db.find_backlink_handles(handle, Some(&["Person"])) {
                let Ok(person) = db.get_person_from_handle(&h) else {
                    continue;
                };
                for event_ref in &person.event_ref_list {
                    if event_ref.r#ref.as_deref() == Some(handle) {
                        lines.push(DetailLine {
                            links: Vec::new(),
                            text: displayer.display(&person).unwrap_or_default(),
                            note: event_ref.get_role().to_string(),
                            target: obj_key(&class).map(|k| (k, h.clone())),
                        });
                    }
                }
            }
        }
        for (_, h) in db.find_backlink_handles(handle, Some(&["Family"])) {
            let Ok(family) = db.get_family_from_handle(&h) else {
                continue;
            };
            for event_ref in &family.event_ref_list {
                if event_ref.r#ref.as_deref() == Some(handle) {
                    lines.push(DetailLine {
                        links: Vec::new(),
                        text: saga_calc::utils_db::family_name(&family, db, None)
                            .unwrap_or_default(),
                        note: event_ref.get_role().to_string(),
                        target: Some((ObjKey::Family, h.clone())),
                    });
                }
            }
        }
        let mut sections = vec![DetailSection {
            title: tr("Participants"),
            count: Some(lines.len()),
            lines,
        }];
        sections.extend(citation_section(db, &event.citation_list));
        sections.extend(note_section(db, &event.note_list));
        Some(Detail {
            record: None,
            media: None,
            map: None,
            links: Vec::new(),
            download: None,
            image: None,
            kind: gramps("Event"),
            id: event.get_saga_id().cloned().unwrap_or_default(),
            title: event.r#type.to_string(),
            subtitle: event.description.clone(),
            fields,
            sections,
        })
    }

    fn new_label(&self) -> Option<String> {
        Some(tr("+ Event"))
    }

    fn empty(&self) -> EmptyState {
        EmptyState {
            title: tr("No event yet"),
            text: tr("Births, marriages, deaths and every other event of the tree appear here."),
            action: Some(tr("+ Event")),
            steps: Vec::new(),
        }
    }

    /// `EventSidebarFilter`'s fields: ID, Description, Type, Participants, Date, Place, Note, Tag, Custom filter.
    fn rule_fields(&self) -> Vec<String> {
        vec![
            gramps("ID"),
            gramps("Description"),
            gramps("Type"),
            tr("Participants"),
            gramps("Date"),
            gramps("Place"),
            gramps("Note"),
            gramps("Tag"),
            tr("Custom filter"),
        ]
    }

    /// `EventSidebarFilter.get_filter`: `RegExpIdOf`, `HasEvent([type, date, place, description, participants])`, `HasNoteRegexp`, `HasTag`, `MatchesFilter`.
    fn rule_filter(&self, rules: &[(usize, String)]) -> Option<GenericFilter> {
        use saga_calc::filters::rules::event;
        if rules.is_empty() {
            return None;
        }
        let v = |f| field_text(rules, f);
        let mut filter = GenericFilter::new(Namespace::Event);
        if !v(0).is_empty() {
            filter.add_rule(event::REG_EXP_ID_OF.new_rule(vec![v(0)], false, false));
        }
        filter.add_rule(event::HAS_EVENT.new_rule(
            vec![type_xml::<EventType>(&v(2)), v(4), v(5), v(1), v(3)],
            false,
            false,
        ));
        if !v(6).is_empty() {
            filter.add_rule(event::HAS_NOTE_REGEXP.new_rule(vec![v(6)], false, false));
        }
        if !v(7).is_empty() {
            filter.add_rule(event::HAS_TAG.new_rule(vec![v(7)], false, false));
        }
        if !v(8).is_empty() {
            filter.add_rule(event::MATCHES_FILTER.new_rule(vec![v(8)], false, false));
        }
        Some(filter)
    }
}
