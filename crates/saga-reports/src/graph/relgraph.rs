//! Port of gramps/plugins/graph/gvrelgraph.py: the relationship graph (`rel_graph`), the people a filter chooses with their families.
//!
//! The report makes Gramps' calls on a [`GVDoc`], in Gramps' order; Saga lays out and draws the graph from them, without Graphviz (`port/notes.md`, M8). `CacheProxyDb` only caches reads and is not ported.
//!
//! Deviations (`port/notes.md`, M8): the options read the database through a lookup of a person by Gramps ID ([`PersonOfId`]), given when they are made, as Gramps' `RelGraphOptions` keeps the database; the thumbnails of gramps/gen/utils/thumbnails.py belong to Saga's interface, so the report takes the path of a person's thumbnail from its caller ([`Thumbnail`]); the option `advrelinfo`, which Gramps adds when Python runs without `-O` (`__debug__`), is always there; the filter's matches and `find_parents` come sorted, where Gramps gives them in the order of a Python `set`.

use std::collections::HashSet;
use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::pyvalue::PyValue;
use saga_calc::relationship::{RelationshipCalculator, get_relationship_calculator};
use saga_calc::utils_db::{find_parents, get_birth_or_fallback, get_death_or_fallback};
use saga_date::date::Date;
use saga_model::baseobj::Handle;
use saga_model::childreftype::ChildRefType;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::mediaref::Rect;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use crate::docgen::graphdoc::GVDoc;
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::get_person_filters;
use crate::tr;

/// `_COLORS`.
fn colors() -> Vec<(&'static str, String)> {
    vec![
        ("outlined", tr("B&W outline")),
        ("colored", tr("Colored outline")),
        ("filled", tr("Color fill")),
    ]
}

/// `_ARROWS`.
fn arrows() -> Vec<(&'static str, String)> {
    vec![
        ("d", tr("Descendants <- Ancestors")),
        ("a", tr("Descendants -> Ancestors")),
        ("da", tr("Descendants <-> Ancestors")),
        ("", tr("Descendants - Ancestors")),
    ]
}

fn value_of(menu: &Menu, name: &str) -> PyValue {
    menu.get_option_by_name(name)
        .map(|o| o.get_value().clone())
        .unwrap_or(PyValue::None)
}

/// `html.escape(s)`: `&`, `<`, `>`, `"` and `'`.
fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

fn saga_id(id: Option<&String>) -> String {
    id.cloned().unwrap_or_default()
}

/// What `RelGraphOptions` reads of its database (`self.__db`): the person of a Gramps ID, `None` when there is none.
pub type PersonOfId = Rc<dyn Fn(&str) -> Option<Person>>;

/// What the report does with a person's first media, when it is an image: `find_file(get_thumbnail_path(media_path_full(db, media.get_path()), rectangle=media_ref.get_rectangle()))`, the path of its thumbnail, "" when there is none. It receives the media's path as stored and the reference's region.
pub type Thumbnail<'a> = &'a dyn Fn(&str, Option<Rect>) -> String;

/// `RelGraphOptions`.
#[derive(Clone)]
pub struct RelGraphOptions {
    person_of_id: PersonOfId,
}

impl RelGraphOptions {
    /// `RelGraphOptions(name, dbase)`: the options read the database through `person_of_id`.
    pub fn new(person_of_id: PersonOfId) -> Self {
        RelGraphOptions { person_of_id }
    }

    /// `__update_filters`: the filters of the centre person, named in the option's name format.
    fn update_filters(menu: &mut Menu, person_of_id: &PersonOfId) {
        let gid = value_of(menu, "pid").py_str();
        let person = person_of_id(&gid);
        let nfv = value_of(menu, "name_format").as_int().unwrap_or(0);
        // `get_person_filters(person, include_single=False, name_format=nfv)`: the name in the format `nfv`.
        let name = person.as_ref().map(|person| {
            let mut displayer = saga_calc::display_name::displayer();
            let real_format = displayer.get_default_format();
            displayer.set_default_format(nfv);
            let name = displayer.display(person).unwrap_or_default();
            displayer.set_default_format(real_format);
            name
        });
        let pid = person.as_ref().map(|p| saga_id(p.saga_id.as_ref()));
        let filter_list = get_person_filters(name.as_deref().zip(pid.as_deref()), false);
        menu.set_filters("filter", filter_list);
    }

    /// `__filter_changed`: the centre person is needed by every filter but "Entire Database".
    fn filter_changed(menu: &mut Menu) {
        if menu
            .get_option_by_name("increlname")
            .is_some_and(|o| o.get_value().truth())
        {
            menu.set_available("pid", true);
        }
        let filter_value = value_of(menu, "filter");
        if filter_value.as_int() == Some(0) {
            // "Entire Database" (as "include_single=False").
            menu.set_available("pid", false);
        } else {
            // The other filters need a center person (assume custom ones too).
            menu.set_available("pid", true);
        }
    }

    /// `__image_changed`: the image's location only matters with images.
    fn image_changed(menu: &mut Menu) {
        let include = value_of(menu, "includeImages").truth();
        menu.set_available("imageOnTheSide", include);
    }

    /// `__show_relships_changed`.
    fn show_relships_changed(menu: &mut Menu) {
        if menu.get_option_by_name("advrelinfo").is_some() {
            let show = value_of(menu, "increlname").truth();
            menu.set_available("advrelinfo", show);
        }
        Self::filter_changed(menu);
    }
}

impl OptionsClass for RelGraphOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut filter = MenuOption::filter(&tr("Filter"), 0);
        filter.set_help(&tr("Determines what people are included in the graph"));
        menu.add_option(&category_name, "filter", filter);
        menu.connect(
            "filter",
            Signal::ValueChanged,
            Rc::new(Self::filter_changed),
        );

        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category_name, "pid", pid);
        let person_of_id = self.person_of_id.clone();
        menu.connect(
            "pid",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &person_of_id)),
        );

        let mut arrow =
            MenuOption::enumerated_list(&tr("Arrowhead direction"), PyValue::Str("d".into()));
        for (value, name) in arrows() {
            arrow.add_item(PyValue::Str(value.to_owned()), &name);
        }
        arrow.set_help(&tr("Choose the direction that the arrows point."));
        menu.add_option(&category_name, "arrow", arrow);

        let mut color =
            MenuOption::enumerated_list(&tr("Graph coloring"), PyValue::Str("filled".into()));
        for (value, name) in colors() {
            color.add_item(PyValue::Str(value.to_owned()), &name);
        }
        color.set_help(&tr("Males will be shown with blue, females with red.  If the sex of an individual is unknown it will be shown with gray."));
        menu.add_option(&category_name, "color", color);

        // See bug report #2180.
        let mut roundedcorners = MenuOption::boolean(&tr("Use rounded corners"), false);
        roundedcorners.set_help(&tr(
            "Use rounded corners to differentiate between women and men.",
        ));
        menu.add_option(&category_name, "useroundedcorners", roundedcorners);

        // See bug report #11112.
        let mut hexagons = MenuOption::boolean(&tr("Use hexagons"), false);
        hexagons.set_help(&tr(
            "Use hexagons to differentiate those of unknown gender.",
        ));
        menu.add_option(&category_name, "usehexagons", hexagons);

        stdoptions::add_saga_id_option(menu, &category_name, true);

        let category_name = tr("Report Options (2)");

        stdoptions::add_name_format_option(menu, &category_name);
        let person_of_id = self.person_of_id.clone();
        menu.connect(
            "name_format",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &person_of_id)),
        );

        Self::update_filters(menu, &self.person_of_id);

        stdoptions::add_private_data_option(menu, &category_name, true);
        stdoptions::add_living_people_option(
            menu,
            &category_name,
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_localization_option(menu, &category_name);
        stdoptions::add_date_format_option(menu, &category_name, "trans");

        let category_name = tr("Include");

        let mut event_choice =
            MenuOption::enumerated_list(&tr("Dates and/or Places"), PyValue::Int(0));
        for (value, description) in [
            (0, "Do not include any dates or places"),
            (1, "Include (birth, marriage, death) dates, but no places"),
            (2, "Include (birth, marriage, death) dates, and places"),
            (
                3,
                "Include (birth, marriage, death) dates, and places if no dates",
            ),
            (4, "Include (birth, marriage, death) years, but no places"),
            (5, "Include (birth, marriage, death) years, and places"),
            (6, "Include (birth, marriage, death) places, but no dates"),
            (
                7,
                "Include (birth, marriage, death) dates and places on same line",
            ),
        ] {
            event_choice.add_item(PyValue::Int(value), &tr(description));
        }
        event_choice.set_help(&tr("Whether to include dates and/or places"));
        menu.add_option(&category_name, "event_choice", event_choice);

        let mut show_family_leaves = MenuOption::boolean(&tr("Show all family nodes"), true);
        show_family_leaves.set_help(&tr(
            "Show family nodes even if the output contains only one member of the family.",
        ));
        menu.add_option(&category_name, "show_family_leaves", show_family_leaves);

        let mut url = MenuOption::boolean(&tr("Include URLs"), false);
        url.set_help(&tr("Include a URL in each graph node so that PDF and imagemap files can be generated that contain active links to the files generated by the 'Narrated Web Site' report."));
        menu.add_option(&category_name, "url", url);

        let mut show_relships =
            MenuOption::boolean(&tr("Include relationship to center person"), false);
        show_relships.set_help(&tr(
            "Whether to show every person's relationship to the center person",
        ));
        menu.add_option(&category_name, "increlname", show_relships);
        menu.connect(
            "increlname",
            Signal::ValueChanged,
            Rc::new(Self::show_relships_changed),
        );

        let mut include_images =
            MenuOption::boolean(&tr("Include thumbnail images of people"), false);
        include_images.set_help(&tr("Whether to include thumbnails of people."));
        menu.add_option(&category_name, "includeImages", include_images);
        menu.connect(
            "includeImages",
            Signal::ValueChanged,
            Rc::new(Self::image_changed),
        );

        let mut image_on_side =
            MenuOption::enumerated_list(&tr("Thumbnail Location"), PyValue::Int(0));
        image_on_side.add_item(PyValue::Int(0), &tr("Above the name"));
        image_on_side.add_item(PyValue::Int(1), &tr("Beside the name"));
        image_on_side.set_help(&tr(
            "Where the thumbnail image should appear relative to the name",
        ));
        menu.add_option(&category_name, "imageOnTheSide", image_on_side);

        let mut occupation =
            MenuOption::enumerated_list(&tr("Include occupation"), PyValue::Int(0));
        occupation.add_item(PyValue::Int(0), &tr("Do not include any occupation"));
        occupation.add_item(
            PyValue::Int(1),
            &tr("Include description of most recent occupation"),
        );
        occupation.add_item(
            PyValue::Int(2),
            &tr("Include date, description and place of all occupations"),
        );
        occupation.set_help(&tr("Whether to include the last occupation"));
        menu.add_option(&category_name, "occupation", occupation);

        // Gramps adds it when Python runs without `-O` (`__debug__`), as it always does.
        let mut show_ga_gb =
            MenuOption::boolean(&tr("Include relationship debugging numbers also"), false);
        show_ga_gb.set_help(&tr(
            "Whether to include 'Ga' and 'Gb' also, to debug the relationship calculator",
        ));
        menu.add_option(&category_name, "advrelinfo", show_ga_gb);

        let category_name = tr("Graph Style");
        let mut add_color = |name: &str, label: &str, value: &str, help: &str| {
            let mut option = MenuOption::color(&tr(label), value);
            option.set_help(&tr(help));
            menu.add_option(&category_name, name, option);
        };
        add_color(
            "colormales",
            "Males",
            "#e0e0ff",
            "The color to use to display men.",
        );
        add_color(
            "colorfemales",
            "Females",
            "#ffe0e0",
            "The color to use to display women.",
        );
        add_color(
            "colorother",
            "Other",
            "#94ef9e",
            "The color to use to display people who are neither men nor women.",
        );
        add_color(
            "colorunknown",
            "Unknown",
            "#e0e0e0",
            "The color to use when the gender is unknown.",
        );
        add_color(
            "colorfamilies",
            "Families",
            "#ffffe0",
            "The color to use to display families.",
        );

        let mut dashed = MenuOption::boolean(
            &tr("Indicate non-birth relationships with dotted lines"),
            true,
        );
        dashed.set_help(&tr(
            "Non-birth relationships will show up as dotted lines in the graph.",
        ));
        menu.add_option(&category_name, "dashed", dashed);

        let mut showfamily = MenuOption::boolean(&tr("Show family nodes"), true);
        showfamily.set_help(&tr(
            "Families will show up as ellipses, linked to parents and children.",
        ));
        menu.add_option(&category_name, "showfamily", showfamily);

        let mut use_subgraphs =
            MenuOption::enumerated_list(&tr("Parent grouping"), PyValue::Int(0));
        use_subgraphs.add_item(PyValue::Int(0), &tr("Normal"));
        use_subgraphs.add_item(PyValue::Int(1), &tr("Parents together"));
        use_subgraphs.add_item(PyValue::Int(2), &tr("Parents offset"));
        use_subgraphs.set_help(&tr("In the 'Normal' setting parents will be located to keep most lines short.\nThe 'Parents together' setting can help position spouses next to each other, but with non-trivial graphs will result in longer lines and larger graphs.\nThe Parents offset setting will also try to put spouses near each other, however they will be offset from each other.  This will tend to make graphs with many people in a generation more square."));
        menu.add_option(&category_name, "usesubgraphs", use_subgraphs);
        // Saga's own.
        crate::drawreport::chartstyle::add_civil_lights(menu);
    }
}

/// The colours of the options: `self.colors`.
struct Colors {
    male: String,
    female: String,
    other: String,
    unknown: String,
    family: String,
}

/// The strings of `get_event_strings`: the dates, places and types of the birth (or its fallback) and of the death (or its fallback).
struct EventStrings {
    b_date: String,
    d_date: String,
    b_place: String,
    d_place: String,
    b_type: Option<EventType>,
    d_type: Option<EventType>,
}

/// `RelGraphReport`.
struct RelGraphReport<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    doc: &'a mut dyn GVDoc,
    thumbnail: Thumbnail<'a>,
    includeid: i64,
    includeurl: bool,
    includeimg: bool,
    imgpos: i64,
    use_roundedcorners: bool,
    use_hexagons: bool,
    adoptionsdashed: bool,
    show_families: bool,
    show_family_leaves: bool,
    use_subgraphs: i64,
    event_choice: i64,
    occupation: i64,
    use_html_output: bool,
    colorize: String,
    colors: Colors,
    arrowheadstyle: &'static str,
    arrowtailstyle: &'static str,
    center_person: Person,
    increlname: bool,
    rel_calc: Option<RelationshipCalculator>,
    advrelinfo: bool,
    /// `self.persons`: the people of the graph.
    persons: HashSet<Handle>,
}

/// `list.sort(key=lambda x: x.get_date_object())`: Python sorts with `Date.__lt__` (`match` with `<`), which is no total order; for the few events of a person, Python's sort is a binary insertion sort (`binarysort` of CPython's `listobject.c`), stable.
fn sort_by_date(events: &mut Vec<Event>) {
    for start in 1..events.len() {
        let pivot = events[start].date.clone();
        let (mut l, mut r) = (0, start);
        while l < r {
            let p = l + (r - l) / 2;
            if pivot.lt(&events[p].date) {
                r = p;
            } else {
                l = p + 1;
            }
        }
        let item = events.remove(start);
        events.insert(l, item);
    }
}

impl RelGraphReport<'_> {
    /// `write_report`.
    fn write_report(
        &mut self,
        filter: &saga_calc::filters::GenericFilter,
    ) -> Result<(), ReportError> {
        let all = self.db.get_person_handles();
        let person_handles = filter.apply(self.db, Some(&all), false)?;
        // Hash people in a set for faster inclusion checking.
        self.persons = person_handles.iter().cloned().collect();

        let person_handles = self.sort_persons(&person_handles)?;

        if person_handles.len() > 1 {
            self.add_persons_and_families(&person_handles)?;
            self.add_child_links_to_families(&person_handles)?;
        }
        Ok(())
    }

    /// `sort_persons`: the people by close relations.
    fn sort_persons(&self, person_handle_list: &[Handle]) -> Result<Vec<Handle>, ReportError> {
        // First make a list of all persons who don't have any parents.
        let mut root_nodes = Vec::new();
        for person_handle in person_handle_list {
            let person = self.db.get_person_from_handle(person_handle)?;
            let mut has_parent = false;
            for parent_handle in find_parents(self.db, &person)? {
                if !self.persons.contains(&parent_handle) {
                    continue;
                }
                has_parent = true;
            }
            if !has_parent {
                root_nodes.push(person_handle.clone());
            }
        }

        // Now start from all root nodes we found and traverse their trees.
        let mut outlist = Vec::new();
        let mut p_done: HashSet<Handle> = HashSet::new();
        // Those who have already waited for their parents once.
        let mut waited: HashSet<Handle> = HashSet::new();
        // Everyone else comes after: in a loop, where someone is their own ancestor by mistake, nobody is without parents.
        for person_handle in root_nodes.iter().chain(person_handle_list) {
            let person_handle = person_handle.clone();
            let mut todolist = std::collections::VecDeque::from([person_handle]);
            while let Some(cur) = todolist.pop_front() {
                // Take the first person from the todo list and do a sanity check.
                if p_done.contains(&cur) {
                    continue;
                }
                if !self.persons.contains(&cur) {
                    p_done.insert(cur);
                    continue;
                }
                let person = self.db.get_person_from_handle(&cur)?;

                // First check whether both parents are added.
                let mut missing_parents = false;
                let again = !waited.insert(cur.clone());
                for parent_handle in find_parents(self.db, &person)? {
                    if parent_handle.is_empty() || p_done.contains(&parent_handle) {
                        continue;
                    }
                    if !self.persons.contains(&parent_handle) {
                        continue;
                    }
                    // A parent who waits for their own child would never be done.
                    if again && self.is_ancestor(&cur, &parent_handle)? {
                        continue;
                    }
                    todolist.push_front(parent_handle);
                    missing_parents = true;
                }

                // If one of the parents is still missing, wait for them.
                if missing_parents {
                    continue;
                }

                // Add the person to the sorted output.
                outlist.push(cur.clone());
                p_done.insert(cur.clone());

                // Add all spouses and children to the todo list.
                for fam_handle in person.get_family_handle_list() {
                    let Ok(family) = self.db.get_family_from_handle(fam_handle) else {
                        continue;
                    };
                    if let Some(father) = family.father_handle.as_ref().filter(|h| !h.is_empty()) {
                        if *father != cur {
                            todolist.push_front(father.clone());
                        }
                    }
                    if let Some(mother) = family.mother_handle.as_ref().filter(|h| !h.is_empty()) {
                        if *mother != cur {
                            todolist.push_front(mother.clone());
                        }
                    }
                    for child_ref in family.get_child_ref_list() {
                        todolist.push_back(child_ref.r#ref.clone().unwrap_or_default());
                    }
                }
            }
        }

        // Finally store the result (Gramps asserts that nobody was lost).
        if person_handle_list.len() != outlist.len() {
            return Err(ReportError::new("AssertionError", ""));
        }
        Ok(outlist)
    }

    /// Whether someone is among the ancestors shown of a person, or is that person.
    fn is_ancestor(&self, ancestor: &Handle, person: &Handle) -> Result<bool, ReportError> {
        let mut seen: HashSet<Handle> = HashSet::new();
        let mut to_visit = vec![person.clone()];
        while let Some(handle) = to_visit.pop() {
            if handle == *ancestor {
                return Ok(true);
            }
            if self.persons.contains(&handle) && seen.insert(handle.clone()) {
                let person = self.db.get_person_from_handle(&handle)?;
                to_visit.extend(find_parents(self.db, &person)?);
            }
        }
        Ok(false)
    }

    /// `add_child_links_to_families`: the links from parents to families or children.
    fn add_child_links_to_families(
        &mut self,
        person_handles: &[Handle],
    ) -> Result<(), ReportError> {
        // As in Python, the relations last read stay in scope from one family to the next.
        let mut frel: Option<ChildRefType> = None;
        let mut mrel: Option<ChildRefType> = None;
        for person_handle in person_handles {
            let person = self.db.get_person_from_handle(person_handle)?;
            let p_id = saga_id(person.saga_id.as_ref());
            for fam_handle in person.get_parent_family_handle_list() {
                let family = self.db.get_family_from_handle(fam_handle)?;
                let father_handle = family.father_handle.clone().filter(|h| !h.is_empty());
                let mother_handle = family.mother_handle.clone().filter(|h| !h.is_empty());
                let mut sibling = false;
                for child_ref in family.get_child_ref_list() {
                    let child = child_ref.r#ref.clone().unwrap_or_default();
                    if child == *person_handle {
                        frel = Some(child_ref.frel.clone());
                        mrel = Some(child_ref.mrel.clone());
                    } else if self.persons.contains(&child) {
                        sibling = true;
                    }
                }
                let unbound = || {
                    ReportError::new("UnboundLocalError: cannot access local variable 'frel'", "")
                };
                let in_graph =
                    |h: &Option<Handle>| h.as_ref().is_some_and(|h| self.persons.contains(h));
                let (father_in, mother_in) = (in_graph(&father_handle), in_graph(&mother_handle));
                if self.show_families && (father_in || mother_in || sibling) {
                    // Link to the family node if either parent is in the graph.
                    let (f, m) = (
                        frel.clone().ok_or_else(unbound)?,
                        mrel.clone().ok_or_else(unbound)?,
                    );
                    self.add_family_link(&p_id, &family, &f, &m);
                } else {
                    // Link to the parents' nodes directly, if they are in the graph.
                    if father_in {
                        let f = frel.clone().ok_or_else(unbound)?;
                        self.add_parent_link(
                            &p_id,
                            father_handle.as_deref().unwrap_or_default(),
                            &f,
                        )?;
                    }
                    if mother_in {
                        let m = mrel.clone().ok_or_else(unbound)?;
                        self.add_parent_link(
                            &p_id,
                            mother_handle.as_deref().unwrap_or_default(),
                            &m,
                        )?;
                    }
                }
            }
        }
        Ok(())
    }

    /// `add_family_link`: the link from a family to a child.
    fn add_family_link(
        &mut self,
        p_id: &str,
        family: &Family,
        frel: &ChildRefType,
        mrel: &ChildRefType,
    ) {
        let mut style = "solid";
        let mut adopted =
            frel.value() != ChildRefType::BIRTH || mrel.value() != ChildRefType::BIRTH;
        // If the birth relation to the father is NONE, meaning there is no father, and the one to the mother is BIRTH, then a solid line.
        if frel.value() == ChildRefType::NONE && mrel.value() == ChildRefType::BIRTH {
            adopted = false;
        }
        if adopted && self.adoptionsdashed {
            style = "dotted";
        }
        self.doc.add_link(
            &saga_id(family.saga_id.as_ref()),
            p_id,
            style,
            self.arrowheadstyle,
            self.arrowtailstyle,
            "",
        );
    }

    /// `add_parent_link`: the link from a parent to a child.
    fn add_parent_link(
        &mut self,
        p_id: &str,
        parent_handle: &str,
        rel: &ChildRefType,
    ) -> Result<(), ReportError> {
        let mut style = "solid";
        if rel.value() != ChildRefType::BIRTH && self.adoptionsdashed {
            style = "dotted";
        }
        let parent = self.db.get_person_from_handle(parent_handle)?;
        self.doc.add_link(
            &saga_id(parent.saga_id.as_ref()),
            p_id,
            style,
            self.arrowheadstyle,
            self.arrowtailstyle,
            "",
        );
        Ok(())
    }

    /// `add_persons_and_families`: the nodes of the people and of their families.
    fn add_persons_and_families(&mut self, person_handles: &[Handle]) -> Result<(), ReportError> {
        // Communicates with `get_person_label`.
        self.use_html_output = false;

        // The families whose node was made, so as not to make it twice.
        let mut families_done: HashSet<Handle> = HashSet::new();
        for person_handle in person_handles {
            // Determine per person whether to use an HTML label.
            if self.includeimg {
                self.use_html_output = true;
            }
            let person = self.db.get_person_from_handle(person_handle)?;
            let p_id = saga_id(person.saga_id.as_ref());
            // The person's node.
            let label = self.get_person_label(&person)?;
            let (shape, style, color, fill) = self.get_gender_style(&person);
            let mut url = String::new();
            if self.includeurl {
                let chars: Vec<char> = person_handle.chars().collect();
                let last = |i: usize| {
                    chars
                        .get(chars.len().wrapping_sub(i))
                        .copied()
                        .unwrap_or_default()
                };
                let dirpath = format!("ppl/{}/{}", last(1), last(2)).to_lowercase();
                url = format!("{dirpath}/{person_handle}.html");
            }
            self.doc
                .add_node(&p_id, &label, shape, &color, &style, &fill, &url, false);

            // The families where the person is a parent.
            if self.show_families {
                for fam_handle in person.get_family_handle_list() {
                    let Ok(family) = self.db.get_family_from_handle(fam_handle) else {
                        continue;
                    };
                    if !families_done.contains(fam_handle) {
                        if !self.show_family_leaves {
                            let mut family_members: HashSet<&Handle> = HashSet::new();
                            family_members.extend(family.father_handle.as_ref());
                            family_members.extend(family.mother_handle.as_ref());
                            family_members.extend(
                                family
                                    .child_ref_list
                                    .iter()
                                    .filter_map(|c| c.r#ref.as_ref()),
                            );
                            let shown = family_members
                                .iter()
                                .filter(|h| person_handles.contains(h))
                                .count();
                            if shown < 2 {
                                continue;
                            }
                        }
                        self.add_family(fam_handle)?;
                        families_done.insert(fam_handle.clone());
                    }
                    // Without subgraphs, each parent is linked to the family on its own. This gives Graphviz greater control over the layout of the whole graph but may leave spouses apart.
                    if self.use_subgraphs == 0 && families_done.contains(fam_handle) {
                        self.doc.add_link(
                            &p_id,
                            &saga_id(family.saga_id.as_ref()),
                            "",
                            self.arrowheadstyle,
                            self.arrowtailstyle,
                            "",
                        );
                    }
                }

                // The families where the person is a child, when a sibling is in the graph.
                for fam_handle in person.get_parent_family_handle_list() {
                    if families_done.contains(fam_handle) {
                        continue;
                    }
                    let Ok(family) = self.db.get_family_from_handle(fam_handle) else {
                        continue;
                    };
                    for child_ref in family.get_child_ref_list() {
                        let child = child_ref.r#ref.clone().unwrap_or_default();
                        if child != *person_handle && self.persons.contains(&child) {
                            // Gramps does not stop at the first sibling: the family's node is made again for each.
                            families_done.insert(fam_handle.clone());
                            self.add_family(fam_handle)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// `__add_family`: the node of a family, and the links from the spouses to it when they are grouped.
    fn add_family(&mut self, fam_handle: &str) -> Result<(), ReportError> {
        let Ok(fam) = self.db.get_family_from_handle(fam_handle) else {
            return Ok(());
        };
        let fam_id = saga_id(fam.saga_id.as_ref());

        let (mut m_type, mut m_date, mut m_place) =
            (None::<EventType>, String::new(), String::new());
        let (mut d_type, mut d_date, mut d_place) =
            (None::<EventType>, String::new(), String::new());
        for event_ref in &fam.event_ref_list {
            let Ok(event) = self
                .db
                .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())
            else {
                continue;
            };
            let role = event_ref.get_role().value();
            let family_role = role == EventRoleType::FAMILY || role == EventRoleType::PRIMARY;
            if event.r#type.value() == EventType::MARRIAGE && family_role {
                m_type = Some(event.r#type.clone());
                m_date = self.get_date_string(&event);
                if !(self.event_choice == 3 && !m_date.is_empty()) {
                    m_place = self.get_place_string(&event)?;
                }
                break;
            }
            if event.r#type.value() == EventType::DIVORCE && family_role {
                d_type = Some(event.r#type.clone());
                d_date = self.get_date_string(&event);
                if !(self.event_choice == 3 && !d_date.is_empty()) {
                    d_place = self.get_place_string(&event)?;
                }
                break;
            }
        }

        let mut labellines = Vec::new();
        if self.includeid == 2 {
            // The ID on a line of its own.
            labellines.push(format!("({fam_id})"));
        }
        if self.event_choice == 7 {
            for (e_type, e_date, e_place) in
                [(&m_type, &m_date, &m_place), (&d_type, &d_date, &d_place)]
            {
                if let Some(e_type) = e_type {
                    let mut line = e_type.get_abbreviation();
                    if !e_date.is_empty() {
                        line += &format!(" {e_date}");
                    }
                    if !e_date.is_empty() && !e_place.is_empty() {
                        labellines.push(line);
                        line = String::new();
                    }
                    if !e_place.is_empty() {
                        line += &format!(" {e_place}");
                    }
                    labellines.push(line);
                }
            }
        } else {
            if !m_date.is_empty() {
                labellines.push(format!("({m_date})"));
            }
            if !m_place.is_empty() {
                labellines.push(format!("({m_place})"));
            }
        }

        let label = labellines.join("\\n");
        let mut labellines = Vec::new();
        if self.includeid == 1 {
            // The ID on the same line.
            labellines.push(format!("({fam_id})"));
        }
        if !label.is_empty() {
            labellines.push(label);
        }
        let label = labellines.join(" ");

        let (mut color, mut fill, mut style) = (String::new(), String::new(), "solid");
        if self.colorize == "colored" {
            color = self.colors.family.clone();
        } else if self.colorize == "filled" {
            fill = self.colors.family.clone();
            style = "filled";
        }
        self.doc
            .add_node(&fam_id, &label, "ellipse", &color, style, &fill, "", false);

        // With subgraphs, both spouses are added here and Graphviz tries to place them together. (Gramps' TODO: a person who is a parent in more than one family may only be placed next to one of their spouses.)
        if self.use_subgraphs != 0 {
            self.doc.start_subgraph(&fam_id);
            let f_handle = fam.father_handle.clone().unwrap_or_default();
            let m_handle = fam.mother_handle.clone().unwrap_or_default();
            let (head, tail) = (self.arrowheadstyle, self.arrowtailstyle);
            if self.use_subgraphs == 2
                && self.persons.contains(&f_handle)
                && self.persons.contains(&m_handle)
            {
                let father = self.db.get_person_from_handle(&f_handle)?;
                let mother = self.db.get_person_from_handle(&m_handle)?;
                let count = |p: &Person| {
                    p.get_parent_family_handle_list()
                        .iter()
                        .filter(|h| self.db.get_family_from_handle(h).is_ok())
                        .count()
                };
                let (fcount, mcount) = (count(&father), count(&mother));
                let (first, second) = if fcount < mcount {
                    (&mother, &father)
                } else {
                    (&father, &mother)
                };
                self.doc.add_link(
                    &saga_id(first.saga_id.as_ref()),
                    &saga_id(second.saga_id.as_ref()),
                    "invis",
                    "none",
                    "none",
                    "",
                );
            }
            if self.persons.contains(&f_handle) {
                let father = self.db.get_person_from_handle(&f_handle)?;
                self.doc.add_link(
                    &saga_id(father.saga_id.as_ref()),
                    &fam_id,
                    "",
                    head,
                    tail,
                    "",
                );
            }
            if self.persons.contains(&m_handle) {
                let mother = self.db.get_person_from_handle(&m_handle)?;
                self.doc.add_link(
                    &saga_id(mother.saga_id.as_ref()),
                    &fam_id,
                    "",
                    head,
                    tail,
                    "",
                );
            }
            self.doc.end_subgraph();
        }
        Ok(())
    }

    /// `get_gender_style`: the shape, style, colour and fill of a person's node.
    fn get_gender_style(&self, person: &Person) -> (&'static str, String, String, String) {
        let gender = person.get_gender();
        let mut shape = "box";
        let mut style = "solid".to_owned();
        let mut color = String::new();
        let mut fill = String::new();

        if gender == Person::FEMALE && self.use_roundedcorners {
            style = "rounded".to_owned();
        } else if gender == Person::UNKNOWN && self.use_hexagons {
            shape = "hexagon";
        }

        if person.handle == self.center_person.handle && self.increlname {
            shape = "octagon";
        }

        let gender_color = match gender {
            Person::MALE => &self.colors.male,
            Person::FEMALE => &self.colors.female,
            Person::OTHER => &self.colors.other,
            _ => &self.colors.unknown,
        };
        if self.colorize == "colored" {
            color = gender_color.clone();
        } else if self.colorize == "filled" {
            style += ",filled";
            fill = gender_color.clone();
        }
        (shape, style, color, fill)
    }

    /// `get_person_label`: the label of a person's node, an HTML table when it shows a thumbnail.
    fn get_person_label(&mut self, person: &Person) -> Result<String, ReportError> {
        // See if there is an image to use for this person.
        let mut image_path = String::new();
        if self.use_html_output {
            if let Some(media_ref) = person.media_list.first() {
                let media = self
                    .db
                    .get_media_from_handle(media_ref.r#ref.as_deref().unwrap_or_default())?;
                if media.get_mime_type().starts_with("image") {
                    // `find_file` tests whether the thumbnail exists (imported data may lack its media files).
                    image_path = (self.thumbnail)(media.get_path(), media_ref.get_rectangle());
                }
            }
        }

        let mut label = String::new();
        let mut line_delimiter = "\\n";

        // With an image, the label is an HTML-like table of Graphviz (http://www.graphviz.org/info/shapes.html#html), closed at the end.
        if self.use_html_output && !image_path.is_empty() {
            line_delimiter = "<BR/>";
            label += "<TABLE BORDER=\"0\" CELLSPACING=\"2\" CELLPADDING=\"0\" ";
            label += "CELLBORDER=\"0\"><TR><TD></TD><TD>";
            label += &format!("<IMG SRC=\"{image_path}\"/></TD><TD></TD>");
            if self.imgpos == 0 {
                // Trick it into not stretching the image.
                label += "</TR><TR><TD COLSPAN=\"3\">";
            } else {
                label += "<TD>";
            }
        } else {
            // No HTML label for this person.
            self.use_html_output = false;
        }

        // At the very least, the label has the person's name.
        let p_name = self.locale.name_display.display(person)?;
        label += &html_escape(&p_name);
        let p_id = saga_id(person.saga_id.as_ref());
        if self.includeid == 1 {
            // On the same line.
            label += &format!(" ({p_id})");
        } else if self.includeid == 2 {
            // On a line of its own.
            label += &format!("{line_delimiter}({p_id})");
        }
        let mut strings = None;
        if self.event_choice != 0 {
            let s = self.get_event_strings(person)?;
            let any_date = !s.b_date.is_empty() || !s.d_date.is_empty();
            if [1, 2, 3, 4, 5].contains(&self.event_choice) && any_date {
                label += &format!("{line_delimiter}(");
                label += &s.b_date;
                label += " – ";
                label += &s.d_date;
                label += ")";
            }
            if [2, 3, 5, 6].contains(&self.event_choice)
                && (!s.b_place.is_empty() || !s.d_place.is_empty())
                && !(self.event_choice == 3 && any_date)
            {
                label += &format!("{line_delimiter}(");
                label += &s.b_place;
                label += " – ";
                label += &s.d_place;
                label += ")";
            }
            strings = Some(s);
        }
        if self.event_choice == 7 {
            let s = strings.as_ref().expect("event_choice is not 0");
            for (e_type, e_date, e_place) in [
                (&s.b_type, &s.b_date, &s.b_place),
                (&s.d_type, &s.d_date, &s.d_place),
            ] {
                if let Some(e_type) = e_type {
                    label += &format!("{line_delimiter}{}", e_type.get_abbreviation());
                    if !e_date.is_empty() {
                        label += &format!(" {e_date}");
                    }
                    if !e_place.is_empty() {
                        label += &format!(" {e_place}");
                    }
                }
            }
        }

        if self.increlname && self.center_person.handle != person.handle {
            // The relationship to the centre person.
            let locale = &self.locale.locale;
            let rel_calc = self.rel_calc.as_mut().expect("made with increlname");
            let (relationship, ga, gb) = rel_calc.get_one_relationship(
                self.db,
                Some(&self.center_person),
                person,
                Some(locale),
            )?;
            if !relationship.is_empty() {
                if self.advrelinfo {
                    label += &format!("{line_delimiter}({relationship} Ga={ga} Gb={gb})");
                } else {
                    label += &format!("{line_delimiter}({relationship})");
                }
            }
        }

        if self.occupation > 0 {
            let primary = EventRoleType::from_value(EventRoleType::PRIMARY);
            let mut events = Vec::new();
            for event_ref in person.get_primary_event_ref_list(&primary) {
                let event = self
                    .db
                    .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())?;
                if event.get_type().value() == EventType::OCCUPATION {
                    events.push(event);
                }
            }
            if !events.is_empty() {
                sort_by_date(&mut events);
                if self.occupation == 1 {
                    let occupation = events[events.len() - 1].get_description();
                    if !occupation.is_empty() {
                        label += &format!("{line_delimiter}({occupation})");
                    }
                } else if self.occupation == 2 {
                    for evt in &events {
                        let date = self.get_date_string(evt);
                        let place = self.get_place_string(evt)?;
                        let desc = evt.get_description();
                        if date.is_empty() && desc.is_empty() && place.is_empty() {
                            continue;
                        }
                        label += &format!("{line_delimiter}(");
                        if !date.is_empty() {
                            label += &date;
                            if !desc.is_empty() {
                                label += " ";
                            }
                        }
                        label += desc;
                        if !place.is_empty() {
                            if !date.is_empty() || !desc.is_empty() {
                                label += &self.locale.tr(", "); // Arabic OK
                            }
                            label += &place;
                        }
                        label += ")";
                    }
                }
            }
        }

        // Close the table, if there is one.
        if self.use_html_output {
            label += "</TD></TR></TABLE>";
            Ok(label)
        } else {
            // A label that is not HTML is enclosed in quotes: escape the others.
            Ok(label.replace('"', "\\\""))
        }
    }

    /// `get_event_strings`: the dates, places and types of the birth (or christening) and of the death (or burial).
    fn get_event_strings(&self, person: &Person) -> Result<EventStrings, ReportError> {
        let mut s = EventStrings {
            b_date: String::new(),
            d_date: String::new(),
            b_place: String::new(),
            d_place: String::new(),
            b_type: None,
            d_type: None,
        };
        if let Some(birth) = get_birth_or_fallback(self.db, person, None)? {
            s.b_type = Some(birth.event.r#type.clone());
            s.b_date = self.get_date_string(&birth.event);
            s.b_place = self.get_place_string(&birth.event)?;
        }
        if let Some(death) = get_death_or_fallback(self.db, person, None)? {
            s.d_type = Some(death.event.r#type.clone());
            s.d_date = self.get_date_string(&death.event);
            s.d_place = self.get_place_string(&death.event)?;
        }
        Ok(s)
    }

    /// `get_date_string`: the year alone, the whole date, or nothing, as the option chooses.
    fn get_date_string(&self, event: &Event) -> String {
        let event_date = &event.date;
        if event_date.get_year_valid() {
            if [4, 5].contains(&self.event_choice) {
                // The year, localized.
                return self.get_date(&Date::from_year(event_date.get_year()));
            } else if [1, 2, 3, 7].contains(&self.event_choice) {
                return self.get_date(event_date);
            }
        }
        String::new()
    }

    /// `get_place_string`: the place's name, or nothing, as the option chooses.
    fn get_place_string(&self, event: &Event) -> Result<String, ReportError> {
        if [2, 3, 5, 6, 7].contains(&self.event_choice) {
            let place =
                saga_calc::display_place::displayer().display_event(self.db, Some(event), -1)?;
            return Ok(html_escape(&place));
        }
        Ok(String::new())
    }

    /// `get_date`: a formatted date, escaped.
    fn get_date(&self, date: &Date) -> String {
        html_escape(&self.locale.get_date(date))
    }
}

/// `RelGraphReport.__init__` (after the locale, the proxies and the name format) and `write_report`: the calls the report makes on `doc`. `database` is the report's database (behind the privacy and living proxies of the options), `locale` the report's locale, `thumbnail` the path of a media's thumbnail.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    locale: &ReportLocale,
    thumbnail: Thumbnail<'_>,
    doc: &mut dyn GVDoc,
) -> Result<(), ReportError> {
    let get_int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
    let get_bool = |name: &str| value_of(menu, name).truth();
    let get_str = |name: &str| value_of(menu, name).py_str();

    let arrow_str = get_str("arrow");
    let filter = menu
        .get_option_by_name("filter")
        .and_then(|o| o.get_filter())
        .cloned()
        .ok_or_else(|| ReportError::new("IndexError: list index out of range", ""))?;

    let pid = get_str("pid");
    let center_person = database.get_person_from_saga_id(&pid)?.ok_or_else(|| {
        ReportError::new(
            &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
            "",
        )
    })?;

    let increlname = get_bool("increlname");
    let rel_calc = increlname.then(|| get_relationship_calculator(true, Some(&locale.locale)));

    let mut report = RelGraphReport {
        db: database,
        locale,
        doc,
        thumbnail,
        includeid: get_int("inc_id"),
        includeurl: get_bool("url"),
        includeimg: get_bool("includeImages"),
        imgpos: get_int("imageOnTheSide"),
        use_roundedcorners: get_bool("useroundedcorners"),
        use_hexagons: get_bool("usehexagons"),
        adoptionsdashed: get_bool("dashed"),
        show_families: get_bool("showfamily"),
        show_family_leaves: get_bool("show_family_leaves"),
        use_subgraphs: get_int("usesubgraphs"),
        event_choice: get_int("event_choice"),
        occupation: get_int("occupation"),
        use_html_output: false,
        colorize: get_str("color"),
        colors: Colors {
            male: get_str("colormales"),
            female: get_str("colorfemales"),
            other: get_str("colorother"),
            unknown: get_str("colorunknown"),
            family: get_str("colorfamilies"),
        },
        arrowheadstyle: if arrow_str.contains('d') {
            "normal"
        } else {
            "none"
        },
        arrowtailstyle: if arrow_str.contains('a') {
            "normal"
        } else {
            "none"
        },
        center_person,
        increlname,
        rel_calc,
        advrelinfo: get_bool("advrelinfo"),
        persons: HashSet::new(),
    };
    report.write_report(&filter)
}

/// The relationship graph as Gramps makes it: the report's locale (`set_locale`), its date format, the privacy and living proxies, the name format, then [`write_report`]. `name_formats` are the tree's name formats, `thumbnail` the path of a media's thumbnail.
pub fn run(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[saga_calc::display_name::NameFormat],
    thumbnail: Thumbnail<'_>,
    doc: &mut dyn GVDoc,
) -> Result<(), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        stdoptions::run_date_format_option(&mut base, menu);
        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");
        write_report(db, menu, locale, thumbnail, &mut *doc)
    })
}
