//! The places list (D13): port of the columns, texts and sort keys of gramps/gui/views/treemodels/placemodel.py (`PlaceBaseModel`, `PlaceTreeModel` for the hierarchy, `PlaceListModel` for the list), of the columns, default columns and actions of gramps/plugins/lib/libplaceview.py (`PlaceBaseView`), gramps/plugins/view/placetreeview.py and placelistview.py, and of the fields of gramps/gui/filters/sidebar/_placesidebarfilter.py (`PlaceSidebarFilter.get_filter`).
//!
//! The hierarchy puts each place under the place of its first reference (`PlaceTreeModel.add_row`), or at the top when that place is missing. The map tab of the mockup is not built (no map in v1).
//!
//! Saga additions (`port/notes.md`, M7, batch 10, and M9, "Several places at once"): the quick filters (to tidy, unused, without coordinates), the "Used by" column, the rows ticked and what is done with them (`crate::places::places_view`), and the detail panel (the enclosing places, the other names, the places it encloses, what uses it).

use std::collections::HashMap;

use saga_calc::filters::{GenericFilter, Namespace};
use saga_calc::tool::normalizeplaces::is_flat;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_usecases::places::Uses;

use crate::i18n::{gramps, tr};
use crate::records::event_list::PlaceTexts;
use crate::records::list::model::{Column, Detail, DetailLine, DetailSection, ListModel, Row};
use crate::records::list::texts::{
    TypeTexts, backlink_section, change_key, change_text, citation_section, field_text, flags,
    note_section, private_text, tag_map, tag_names,
};
use crate::records::note_list::type_xml;
use crate::ui::empty_state::EmptyState;

/// The model of the places list: tab 0 the hierarchy, tab 1 the flat list, tab 2 the map, tab 3 the migrations.
#[derive(Default)]
pub struct PlaceList {
    tab: usize,
    /// The places "Tidy the places" looks at, and those that nothing uses, counted by the last load.
    to_tidy: usize,
    unused: usize,
    /// The groups of places that look alike, and those set aside as different places.
    alike: (usize, usize),
}

/// The model of this list: the rail entry is enabled.
pub fn model() -> Option<Box<dyn ListModel>> {
    Some(Box::new(PlaceList::default()))
}

/// `coord_formats` of gramps/gen/utils/place.py.
const COORD_FORMATS: [&str; 5] = ["DEG", "DEG-:", "D.D4", "D.D8", "RT90"];

/// `PlaceBaseModel.column_latitude` (`lat`) or `column_longitude`: the coordinate in the format of the preferences, "Error in format" when it does not convert.
pub fn coordinate(value: &str, lat: bool) -> String {
    if value.is_empty() {
        return String::new();
    }
    let format = saga_calc::config::config()
        .get("preferences.coord-format")
        .ok()
        .and_then(|v| v.as_int())
        .and_then(|i| COORD_FORMATS.get(i as usize).copied())
        .unwrap_or("DEG");
    let pair = if lat {
        saga_calc::utils_place::conv_lat_lon(value, "0", format).map(|r| r.pair().0)
    } else {
        saga_calc::utils_place::conv_lat_lon("0", value, format).map(|r| r.pair().1)
    };
    match pair {
        Ok(Some(text)) if !text.is_empty() => text,
        _ => tr("Error in format"),
    }
}

/// `PlaceBaseModel.sort_latitude` and `sort_longitude`: the ISO-DMS form.
pub fn coordinate_key(value: &str, lat: bool) -> String {
    if value.is_empty() {
        return String::new();
    }
    let iso = if lat {
        saga_calc::utils_place::conv_lat_lon(value, "0", "ISO-DMS")
    } else {
        saga_calc::utils_place::conv_lat_lon("0", value, "ISO-DMS")
    };
    match iso.map(|r| r.pair().0) {
        Ok(Some(text)) if !text.is_empty() => text,
        _ => tr("Error in format"),
    }
}

impl PlaceList {
    fn row(
        db: &DbGeneric,
        display: &saga_calc::display_place::PlaceDisplay,
        tags: &HashMap<Handle, String>,
        types: &mut TypeTexts,
        place: &Place,
    ) -> Option<Row> {
        let handle = place.handle.clone()?;
        let uses = Uses::of(db, &handle);
        let tests = [
            is_flat(place, uses.places > 0),
            uses.total() == 0,
            place.lat.is_empty() || place.long.is_empty(),
        ];
        Some(Row {
            cells: vec![
                place.name.get_value().to_owned(),
                display
                    .display(db, Some(place), None, -1)
                    .unwrap_or_default(),
                place.get_saga_id().cloned().unwrap_or_default(),
                types.get(&place.place_type),
                place.code.clone(),
                coordinate(&place.lat, true),
                coordinate(&place.long, false),
                private_text(place.private),
                tag_names(tags, &place.tag_list),
                change_text(place.change),
                uses.text(),
            ],
            keys: vec![
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                coordinate_key(&place.lat, true),
                coordinate_key(&place.long, false),
                String::new(),
                String::new(),
                change_key(place.change),
                format!("{:08}", uses.total()),
            ],
            flags: flags(&tests),
            handle,
            ..Row::default()
        })
    }
}

/// The rows in depth-first order, each under the place of its first reference when that place exists; places caught in a loop of references are put at the top.
pub fn hierarchy(mut rows: Vec<Row>, parents: &HashMap<Handle, Handle>) -> Vec<Row> {
    let index: HashMap<Handle, usize> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r.handle.clone(), i))
        .collect();
    let mut children: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut roots = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        match parents.get(&row.handle).and_then(|p| index.get(p)) {
            Some(&p) if p != i => children.entry(p).or_default().push(i),
            _ => roots.push(i),
        }
    }
    let mut order = Vec::with_capacity(rows.len());
    let mut seen = vec![false; rows.len()];
    let mut depth = vec![0; rows.len()];
    let mut parent: Vec<Option<usize>> = vec![None; rows.len()];
    let visit = |start: usize,
                 order: &mut Vec<usize>,
                 seen: &mut Vec<bool>,
                 depth: &mut Vec<usize>,
                 parent: &mut Vec<Option<usize>>| {
        let mut stack = vec![start];
        while let Some(i) = stack.pop() {
            if seen[i] {
                continue;
            }
            seen[i] = true;
            order.push(i);
            if let Some(kids) = children.get(&i) {
                for &k in kids.iter().rev() {
                    if !seen[k] {
                        depth[k] = depth[i] + 1;
                        parent[k] = Some(i);
                        stack.push(k);
                    }
                }
            }
        }
    };
    for &r in &roots {
        visit(r, &mut order, &mut seen, &mut depth, &mut parent);
    }
    for i in 0..rows.len() {
        if !seen[i] {
            visit(i, &mut order, &mut seen, &mut depth, &mut parent);
        }
    }
    let handles: Vec<Handle> = rows.iter().map(|r| r.handle.clone()).collect();
    for (i, row) in rows.iter_mut().enumerate() {
        row.depth = depth[i];
        row.parent = parent[i].map(|p| handles[p].clone());
        row.has_children = children
            .get(&i)
            .is_some_and(|kids| kids.iter().any(|&k| parent[k] == Some(i)));
    }
    let mut slots: Vec<Option<Row>> = rows.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

impl ListModel for PlaceList {
    fn title(&self) -> String {
        gramps("Places")
    }

    fn tabs(&self) -> Vec<String> {
        vec![tr("Hierarchy"), tr("List"), tr("Map"), tr("Migrations")]
    }

    fn tab(&self) -> usize {
        self.tab
    }

    fn set_tab(&mut self, tab: usize) {
        self.tab = tab.min(3);
    }

    fn key(&self) -> ObjKey {
        ObjKey::Place
    }

    /// `PlaceBaseView.COLUMNS` in the order of `columns.rank`, with `columns.visible` and `columns.size`, then "Used by", a Saga addition.
    fn columns(&self) -> Vec<Column> {
        vec![
            Column::new(gramps("Name"), None),
            Column::hidden(gramps("Title"), Some(250.)),
            Column::new(gramps("ID"), Some(75.)),
            Column::new(gramps("Type"), Some(110.)),
            Column::new(gramps("Code"), Some(100.)),
            Column::hidden(gramps("Latitude"), Some(150.)),
            Column::hidden(gramps("Longitude"), Some(150.)),
            Column::hidden(gramps("Private"), Some(40.)),
            Column::hidden(gramps("Tags"), Some(100.)),
            Column::hidden(tr("Last Changed"), Some(150.)),
            Column::new(tr("Used by"), Some(215.)),
        ]
    }

    fn filters(&self) -> Vec<String> {
        vec![
            tr("All types"),
            tr("To tidy (%d)").replace("%d", &self.to_tidy.to_string()),
            tr("Unused (%d)").replace("%d", &self.unused.to_string()),
            tr("Without coordinates"),
        ]
    }

    fn checkable(&self) -> bool {
        self.tab < 2
    }

    fn checks_alone(&self) -> bool {
        true
    }

    fn places_to_tidy(&self) -> Option<usize> {
        Some(self.to_tidy)
    }

    fn places_alike(&self) -> (usize, usize) {
        self.alike
    }

    fn hierarchy(&self) -> bool {
        self.tab == 0
    }

    fn load(&mut self, db: &DbGeneric) -> Vec<Row> {
        let tags = tag_map(db);
        let places = PlaceTexts::new(db);
        let display = saga_calc::display_place::displayer();
        let mut types = TypeTexts::default();
        let rows: Vec<Row> = places
            .places()
            .filter_map(|p| Self::row(db, &display, &tags, &mut types, p))
            .collect();
        drop(display);
        let count = |filter: usize| rows.iter().filter(|r| r.flags & (1 << filter) != 0).count();
        (self.to_tidy, self.unused) = (count(1), count(2));
        self.alike = (
            saga_usecases::places::alike(db).map_or(0, |groups| groups.len()),
            saga_usecases::places::distinct(db).len(),
        );
        if self.tab != 0 {
            return rows;
        }
        let parents: HashMap<Handle, Handle> = places
            .places()
            .filter_map(|p| Some((p.handle.clone()?, p.placeref_list.first()?.r#ref.clone()?)))
            .collect();
        hierarchy(rows, &parents)
    }

    /// The "Map" tab: the places that have coordinates, titled as Gramps displays a place.
    fn map_places(
        &self,
        db: &DbGeneric,
    ) -> Option<HashMap<Handle, crate::places::place_map::MapPlace>> {
        if self.tab != 2 {
            return None;
        }
        let display = saga_calc::display_place::displayer();
        Some(crate::places::place_map::collect(db, |place| {
            display
                .display(db, Some(place), None, -1)
                .unwrap_or_default()
        }))
    }

    fn shows_migrations(&self) -> bool {
        self.tab == 3
    }

    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail> {
        let place = db.get_place_from_handle(handle).ok()?;
        let display = saga_calc::display_place::displayer();
        let title = display
            .display(db, Some(&place), None, -1)
            .unwrap_or_default();
        let mut fields = Vec::new();
        let mut enclosed = Vec::new();
        for placeref in &place.placeref_list {
            let Some(parent) = placeref
                .r#ref
                .as_deref()
                .and_then(|h| db.get_place_from_handle(h).ok())
            else {
                continue;
            };
            enclosed.push(DetailLine {
                links: Vec::new(),
                text: parent.name.get_value().to_owned(),
                note: saga_date::datehandler::display(placeref.get_date_object()),
                target: parent.handle.clone().map(|h| (ObjKey::Place, h)),
            });
        }
        drop(display);
        let names: Vec<String> = place
            .alt_names
            .iter()
            .map(|n| {
                if n.get_language().is_empty() {
                    n.get_value().to_owned()
                } else {
                    format!("{} ({})", n.get_value(), n.get_language())
                }
            })
            .collect();
        if !names.is_empty() {
            fields.push((tr("Other names"), names.join(", ")));
        }
        if !place.code.is_empty() {
            fields.push((gramps("Code"), place.code.clone()));
        }
        if !place.lat.is_empty() || !place.long.is_empty() {
            fields.push((
                tr("Coordinates"),
                format!(
                    "{} · {}",
                    coordinate(&place.lat, true),
                    coordinate(&place.long, false)
                ),
            ));
        }
        let map = crate::places::osm_map::decimal(&place.lat, &place.long);
        let mut sections = Vec::new();
        if !enclosed.is_empty() {
            sections.push(DetailSection {
                title: tr("Enclosed By"),
                count: None,
                lines: enclosed,
            });
        }
        let encloses = backlink_section(db, tr("Encloses"), handle, Some(&["Place"]));
        if !encloses.lines.is_empty() {
            sections.push(encloses);
        }
        sections.push(backlink_section(
            db,
            tr("Used by"),
            handle,
            Some(&[
                "Person",
                "Family",
                "Event",
                "Source",
                "Citation",
                "Media",
                "Repository",
                "Note",
            ]),
        ));
        sections.extend(citation_section(db, &place.citation_list));
        sections.extend(note_section(db, &place.note_list));
        Some(Detail {
            record: None,
            media: None,
            map,
            links: Vec::new(),
            download: None,
            image: None,
            kind: gramps("Place"),
            id: place.get_saga_id().cloned().unwrap_or_default(),
            title: place.name.get_value().to_owned(),
            subtitle: format!("{} · {title}", place.place_type),
            fields,
            sections,
        })
    }

    fn new_label(&self) -> Option<String> {
        Some(tr("+ Place"))
    }

    fn empty(&self) -> EmptyState {
        EmptyState {
            title: tr("No place yet"),
            text: tr("Places are where events happen, from a country down to a house."),
            action: Some(tr("+ Place")),
            steps: Vec::new(),
        }
    }

    /// `PlaceSidebarFilter`'s text fields: ID, Name, Type, Code, Enclosed By, Note, Tag, Custom filter. "Within" (an area around the active place) is not offered.
    fn rule_fields(&self) -> Vec<String> {
        vec![
            gramps("ID"),
            gramps("Name"),
            gramps("Type"),
            gramps("Code"),
            tr("Enclosed By"),
            gramps("Note"),
            gramps("Tag"),
            tr("Custom filter"),
        ]
    }

    /// `PlaceSidebarFilter.get_filter`: `RegExpIdOf`, `IsEnclosedBy([id, "0"])`, `HasData([name, type, code])`, `HasNoteRegexp`, `HasTag`, `MatchesFilter`.
    fn rule_filter(&self, rules: &[(usize, String)]) -> Option<GenericFilter> {
        use saga_calc::filters::rules::place;
        if rules.is_empty() {
            return None;
        }
        let v = |f| field_text(rules, f);
        let mut filter = GenericFilter::new(Namespace::Place);
        if !v(0).is_empty() {
            filter.add_rule(place::REG_EXP_ID_OF.new_rule(vec![v(0)], false, false));
        }
        if !v(4).is_empty() {
            filter.add_rule(place::isenclosedby::CLASS.new_rule(
                vec![v(4), "0".to_owned()],
                false,
                false,
            ));
        }
        filter.add_rule(place::hasdata::CLASS.new_rule(
            vec![v(1), type_xml::<PlaceType>(&v(2)), v(3)],
            false,
            false,
        ));
        if !v(5).is_empty() {
            filter.add_rule(place::HAS_NOTE_REGEXP.new_rule(vec![v(5)], false, false));
        }
        if !v(6).is_empty() {
            filter.add_rule(place::HAS_TAG.new_rule(vec![v(6)], false, false));
        }
        if !v(7).is_empty() {
            filter.add_rule(place::MATCHES_FILTER.new_rule(vec![v(7)], false, false));
        }
        Some(filter)
    }
}
