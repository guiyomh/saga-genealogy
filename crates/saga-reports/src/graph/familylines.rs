//! Port of gramps/plugins/graph/gvfamilylines.py: the family lines graph (`familylines_graph`), the people of interest with their ancestors, their descendants and the families between them.
//!
//! The report makes Gramps' calls on a [`GVDoc`], in Gramps' order; Saga lays out and draws the graph from them, without Graphviz (`port/notes.md`, M8). `CacheProxyDb` only caches reads and is not ported.
//!
//! Deviations (`port/notes.md`, M8): Gramps keeps the people and families in Python sets, whose order (that of `pop` and of iteration) follows the hashes of the handles and changes with each process; Saga keeps them in insertion order and pops the oldest element ([`OrderedSet`]). The thumbnail of a person's image (`get_thumbnail_path(media_path_full(db, path), rectangle, size)`) needs the tree's file environment and Saga's thumbnail cache, so the caller gives it as a function.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::pyvalue::PyValue;
use saga_calc::symbols::Symbols;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_date::date::Date;
use saga_db::generic::DbError;
use saga_model::event::Event;
use saga_model::mediaref::Rect;
use saga_model::person::Person;
use saga_model::surnamebase::SurnameBase;

use crate::docgen::graphdoc::GVDoc;
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{find_spouse, place_name};
use crate::tr;

/// `SIZE_NORMAL` of gramps/gen/const.py.
pub const SIZE_NORMAL: i64 = 0;
/// `SIZE_LARGE` of gramps/gen/const.py.
pub const SIZE_LARGE: i64 = 1;

/// `_COLORS`.
fn colors() -> Vec<(&'static str, String)> {
    vec![
        ("outline", tr("B&W outline")),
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

/// `_CORNERS`.
fn corners() -> Vec<(&'static str, String)> {
    vec![
        ("", tr("None")),
        ("f", tr("Female")),
        ("m", tr("Male")),
        ("fm", tr("Both")),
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

fn report_error(err: impl std::fmt::Display) -> ReportError {
    ReportError::new(&err.to_string(), "")
}

/// A read that Gramps tests for `None`: an object a proxy hides (a handle error) is `None`.
fn optional<T>(result: Result<T, DbError>) -> Result<Option<T>, ReportError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(DbError::Handle(_)) => Ok(None),
        Err(err) => Err(report_error(err)),
    }
}

fn gramps_id(id: Option<&String>) -> String {
    id.cloned().unwrap_or_default()
}

/// A handle that is set: Python's truth of a handle.
fn set_handle(handle: Option<&String>) -> Option<&String> {
    handle.filter(|h| !h.is_empty())
}

/// `s.encode("iso-8859-1", "xmlcharrefreplace")`: how the report compares surnames.
fn encode_surname(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for ch in s.chars() {
        let code = u32::from(ch);
        if code < 256 {
            out.push(code as u8);
        } else {
            out.extend(format!("&#{code};").bytes());
        }
    }
    out
}

/// A Python `set` of handles as the report uses it, in insertion order: `pop` takes the oldest element (`port/notes.md`, M8).
#[derive(Debug, Clone, Default)]
pub struct OrderedSet {
    order: BTreeMap<u64, String>,
    index: HashMap<String, u64>,
    next: u64,
}

impl OrderedSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// `set(items)`.
    pub fn from_items<'a>(items: impl IntoIterator<Item = &'a String>) -> Self {
        let mut set = Self::new();
        for item in items {
            set.add(item);
        }
        set
    }

    /// `add`: an element already in the set keeps its place.
    pub fn add(&mut self, item: &str) {
        if !self.index.contains_key(item) {
            self.order.insert(self.next, item.to_owned());
            self.index.insert(item.to_owned(), self.next);
            self.next += 1;
        }
    }

    /// `pop`: the oldest element.
    pub fn pop(&mut self) -> Option<String> {
        let (_, item) = self.order.pop_first()?;
        self.index.remove(&item);
        Some(item)
    }

    /// `remove`.
    pub fn remove(&mut self, item: &str) {
        if let Some(seq) = self.index.remove(item) {
            self.order.remove(&seq);
        }
    }

    /// `clear`.
    pub fn clear(&mut self) {
        self.order.clear();
        self.index.clear();
    }

    /// `update`.
    pub fn update(&mut self, other: &OrderedSet) {
        for item in other.iter() {
            self.add(item);
        }
    }

    /// `item in set`.
    pub fn contains(&self, item: &str) -> bool {
        self.index.contains_key(item)
    }

    /// `len`.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// The elements in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = &String> {
        self.order.values()
    }
}

/// `FamilyLinesOptions`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FamilyLinesOptions;

/// `limit_changed`: the maximum numbers of ancestors and descendants are available when they are limited.
fn limit_changed(menu: &mut Menu) {
    let parents = value_of(menu, "limitparents").truth();
    let children = value_of(menu, "limitchildren").truth();
    menu.set_available("maxparents", parents);
    menu.set_available("maxchildren", children);
}

/// `images_changed`: the thumbnails' location and size are available when images are included.
fn images_changed(menu: &mut Menu) {
    let images = value_of(menu, "incimages").truth();
    menu.set_available("imageonside", images);
    menu.set_available("imagesize", images);
}

/// `include_dates_changed`: "years only" is available when dates are included.
fn include_dates_changed(menu: &mut Menu) {
    let dates = value_of(menu, "incdates").truth();
    menu.set_available("justyears", dates);
}

impl OptionsClass for FamilyLinesOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut followpar =
            MenuOption::boolean(&tr("Follow parents to determine \"family lines\""), true);
        followpar.set_help(&tr(
            "Parents and their ancestors will be considered when determining \"family lines\".",
        ));
        menu.add_option(&category_name, "followpar", followpar);

        let mut followchild =
            MenuOption::boolean(&tr("Follow children to determine \"family lines\""), true);
        followchild.set_help(&tr(
            "Children will be considered when determining \"family lines\".",
        ));
        menu.add_option(&category_name, "followchild", followchild);

        let mut remove_extra_people =
            MenuOption::boolean(&tr("Try to remove extra people and families"), true);
        remove_extra_people.set_help(&tr("People and families not directly related to people of interest will be removed when determining \"family lines\"."));
        menu.add_option(&category_name, "removeextra", remove_extra_people);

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
        color.set_help(&tr("Males will be shown with blue, females with red, unless otherwise set above for filled. If the sex of an individual is unknown it will be shown with gray."));
        menu.add_option(&category_name, "color", color);

        let mut roundedcorners =
            MenuOption::enumerated_list(&tr("Rounded corners"), PyValue::Str(String::new()));
        for (value, name) in corners() {
            roundedcorners.add_item(PyValue::Str(value.to_owned()), &name);
        }
        roundedcorners.set_help(&tr(
            "Use rounded corners e.g. to differentiate between women and men.",
        ));
        menu.add_option(&category_name, "useroundedcorners", roundedcorners);

        stdoptions::add_gramps_id_option(menu, &category_name, true);

        let category_name = tr("Report Options (2)");
        stdoptions::add_name_format_option(menu, &category_name);
        stdoptions::add_private_data_option(menu, &category_name, false);
        stdoptions::add_living_people_option(
            menu,
            &category_name,
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_localization_option(menu, &category_name);
        stdoptions::add_date_format_option(menu, &category_name, "trans");

        let mut use_subgraphs = MenuOption::boolean(&tr("Use subgraphs"), true);
        use_subgraphs.set_help(&tr("Subgraphs can help Graphviz position spouses together, but with non-trivial graphs will result in longer lines and larger graphs."));
        menu.add_option(&category_name, "usesubgraphs", use_subgraphs);

        let category_name = tr("People of Interest");
        let mut person_list = MenuOption::person_list(&tr("People of interest"));
        person_list.set_help(&tr(
            "People of interest are used as a starting point when determining \"family lines\".",
        ));
        menu.add_option(&category_name, "gidlist", person_list);

        let number = || {
            MenuOption::number(
                "",
                PyValue::Int(50),
                PyValue::Int(10),
                PyValue::Int(9999),
                PyValue::Int(1),
            )
        };
        let mut limit_parents = MenuOption::boolean(&tr("Limit the number of ancestors"), false);
        limit_parents.set_help(&tr("Whether to limit the number of ancestors."));
        menu.add_option(&category_name, "limitparents", limit_parents);
        menu.connect("limitparents", Signal::ValueChanged, Rc::new(limit_changed));

        let mut max_parents = number();
        max_parents.set_help(&tr("The maximum number of ancestors to include."));
        menu.add_option(&category_name, "maxparents", max_parents);

        let mut limit_children = MenuOption::boolean(&tr("Limit the number of descendants"), false);
        limit_children.set_help(&tr("Whether to limit the number of descendants."));
        menu.add_option(&category_name, "limitchildren", limit_children);
        menu.connect(
            "limitchildren",
            Signal::ValueChanged,
            Rc::new(limit_changed),
        );

        let mut max_children = number();
        max_children.set_help(&tr("The maximum number of descendants to include."));
        menu.add_option(&category_name, "maxchildren", max_children);

        let category_name = tr("Include");
        let mut include_dates = MenuOption::boolean(&tr("Include dates"), true);
        include_dates.set_help(&tr("Whether to include dates for people and families."));
        menu.add_option(&category_name, "incdates", include_dates);
        menu.connect(
            "incdates",
            Signal::ValueChanged,
            Rc::new(include_dates_changed),
        );

        let mut justyears = MenuOption::boolean(&tr("Limit dates to years only"), false);
        justyears.set_help(&tr("Prints just dates' year, neither month or day nor date approximation or interval are shown."));
        menu.add_option(&category_name, "justyears", justyears);

        let mut include_places = MenuOption::boolean(&tr("Include places"), true);
        include_places.set_help(&tr(
            "Whether to include placenames for people and families.",
        ));
        menu.add_option(&category_name, "incplaces", include_places);

        let mut include_num_children =
            MenuOption::boolean(&tr("Include the number of children"), true);
        include_num_children.set_help(&tr(
            "Whether to include the number of children for families with more than 1 child.",
        ));
        menu.add_option(&category_name, "incchildcnt", include_num_children);

        let mut include_images =
            MenuOption::boolean(&tr("Include thumbnail images of people"), true);
        include_images.set_help(&tr("Whether to include thumbnail images of people."));
        menu.add_option(&category_name, "incimages", include_images);
        menu.connect("incimages", Signal::ValueChanged, Rc::new(images_changed));

        let mut image_location =
            MenuOption::enumerated_list(&tr("Thumbnail location"), PyValue::Int(0));
        image_location.add_item(PyValue::Int(0), &tr("Above the name"));
        image_location.add_item(PyValue::Int(1), &tr("Beside the name"));
        image_location.set_help(&tr(
            "Where the thumbnail image should appear relative to the name",
        ));
        menu.add_option(&category_name, "imageonside", image_location);

        let mut image_size =
            MenuOption::enumerated_list(&tr("Thumbnail size"), PyValue::Int(SIZE_NORMAL));
        image_size.add_item(PyValue::Int(SIZE_NORMAL), &tr("Normal"));
        image_size.add_item(PyValue::Int(SIZE_LARGE), &tr("Large"));
        image_size.set_help(&tr("Size of the thumbnail image"));
        menu.add_option(&category_name, "imagesize", image_size);

        let category_name = tr("Family Colors");
        let mut surname_color = MenuOption::surname_color(&tr("Family colors"));
        surname_color.set_help(&tr("Colors to use for various family lines."));
        menu.add_option(&category_name, "surnamecolors", surname_color);

        let category_name = tr("Individuals");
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

        limit_changed(menu);
        images_changed(menu);
        // Saga's own.
        crate::drawreport::chartstyle::add_civil_lights(menu);
    }
}

/// The thumbnail of a person's image, as the report gets it: `get_thumbnail_path(media_path_full(db, path), rectangle=rectangle, size=size)`, given the media's path as stored.
pub type Thumbnail<'a> = &'a dyn Fn(&str, Option<Rect>, i64) -> String;

/// `FamilyLinesReport`.
struct FamilyLinesReport<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    doc: &'a mut dyn GVDoc,
    thumbnail: Thumbnail<'a>,
    people: OrderedSet,
    families: OrderedSet,
    deleted_people: i64,
    deleted_families: i64,
    followpar: bool,
    followchild: bool,
    removeextra: bool,
    colormales: String,
    colorfemales: String,
    colorother: String,
    colorunknown: String,
    colorfamilies: String,
    limitparents: bool,
    maxparents: i64,
    limitchildren: bool,
    maxchildren: i64,
    incimages: bool,
    imageonside: i64,
    imagesize: i64,
    useroundedcorners: String,
    usesubgraphs: bool,
    incdates: bool,
    just_years: bool,
    incplaces: bool,
    incchildcount: bool,
    includeid: i64,
    arrowheadstyle: &'static str,
    arrowtailstyle: &'static str,
    interest_set: OrderedSet,
    surnamecolors: HashMap<Vec<u8>, String>,
    colorize: String,
}

impl FamilyLinesReport<'_> {
    fn person(&self, handle: &str) -> Result<Person, ReportError> {
        self.db.get_person_from_handle(handle).map_err(report_error)
    }

    fn family(&self, handle: &str) -> Result<saga_model::family::Family, ReportError> {
        self.db.get_family_from_handle(handle).map_err(report_error)
    }

    /// `begin_report`: the people and families of the report.
    fn begin_report(&mut self) -> Result<(), ReportError> {
        // Starting with the people of interest, we then add parents...
        self.people.clear();
        self.families.clear();
        if self.followpar {
            self.find_parents()?;
            if self.removeextra {
                self.remove_uninteresting_parents()?;
            }
        }
        // ...and/or with the people of interest we add their children.
        if self.followchild {
            self.find_children()?;
        }
        Ok(())
    }

    /// `write_report`.
    fn write_report(&mut self) -> Result<(), ReportError> {
        let tr = |msgid: &str| self.locale.tr(msgid);
        let mut comments = vec![
            format!(
                "# {} {}",
                tr("Number of people in database:"),
                self.db.get_number_of_people()
            ),
            format!(
                "# {} {}",
                tr("Number of people of interest:"),
                self.people.len()
            ),
            format!(
                "# {} {}",
                tr("Number of families in database:"),
                self.db.get_number_of_families()
            ),
            format!(
                "# {} {}",
                tr("Number of families of interest:"),
                self.families.len()
            ),
        ];
        if self.removeextra {
            comments.push(format!(
                "# {} {}",
                tr("Additional people removed:"),
                self.deleted_people
            ));
            comments.push(format!(
                "# {} {}",
                tr("Additional families removed:"),
                self.deleted_families
            ));
        }
        comments.push(format!("# {}", tr("Initial list of people of interest:")));
        for handle in self.interest_set.iter() {
            let person = self.person(handle)?;
            let gid = gramps_id(person.gramps_id.as_ref());
            let name = person.get_primary_name().get_regular_name();
            // Translators: needed for Arabic, ignore otherwise
            let id_n = tr("%(str1)s, %(str2)s")
                .replace("%(str1)s", &gid)
                .replace("%(str2)s", &name);
            comments.push(format!("# -> {id_n}"));
        }
        for comment in comments {
            self.doc.add_comment(&comment);
        }
        self.write_people()?;
        self.write_families()
    }

    /// `find_parents`.
    fn find_parents(&mut self) -> Result<(), ReportError> {
        // We need to start with all of our "people of interest".
        let mut ancestors_not_yet_processed = self.interest_set.clone();

        // Now we find all the immediate ancestors of our people of interest.
        while let Some(handle) = ancestors_not_yet_processed.pop() {
            if self.people.contains(&handle) {
                continue;
            }
            let person = self.person(&handle)?;
            // Remember this person!
            self.people.add(&handle);

            // A family between this person and someone else on the list links the spouses together.
            for family_handle in person.get_family_handle_list() {
                let Some(family) = optional(self.db.get_family_from_handle(family_handle))? else {
                    continue;
                };
                if let Some(spouse_handle) = find_spouse(&person, Some(&family))
                    && (self.people.contains(&spouse_handle)
                        || ancestors_not_yet_processed.contains(&spouse_handle))
                {
                    self.families.add(family_handle);
                }
            }

            // With a limit on the number of people, once reached, no more ancestors.
            if self.limitparents
                && self.maxparents < (ancestors_not_yet_processed.len() + self.people.len()) as i64
            {
                continue;
            }

            // Queue the parents of the person we're processing.
            for family_handle in person.get_parent_family_handle_list() {
                let family = self.family(family_handle)?;
                for parent_handle in [
                    set_handle(family.get_father_handle()),
                    set_handle(family.get_mother_handle()),
                ]
                .into_iter()
                .flatten()
                {
                    if optional(self.db.get_person_from_handle(parent_handle))?.is_some() {
                        ancestors_not_yet_processed.add(parent_handle);
                        self.families.add(family_handle);
                    }
                }
            }
        }
        Ok(())
    }

    /// `remove_uninteresting_parents`.
    fn remove_uninteresting_parents(&mut self) -> Result<(), ReportError> {
        // Start with all the people we've already identified.
        let mut unprocessed_parents = self.people.clone();

        while let Some(handle) = unprocessed_parents.pop() {
            let Some(person) = optional(self.db.get_person_from_handle(&handle))? else {
                continue;
            };

            let mut child_handle: Option<String> = None;
            let mut child_count = 0;
            let mut spouse_handle: Option<String> = None;
            let mut spouse_count = 0;
            let mut father_handle: Option<String> = None;
            let mut mother_handle: Option<String> = None;
            let mut spouse_father_handle: Option<String> = None;
            let mut spouse_mother_handle: Option<String> = None;
            // `None` is Gramps' `""`, a `str` never equal to an encoded surname.
            let mut spouse_surname: Option<Vec<u8>> = None;
            let surname = encode_surname(&person.get_primary_name().get_surname());

            // First we get the person's father and mother.
            for family_handle in person.get_parent_family_handle_list() {
                let family = self.family(family_handle)?;
                if let Some(h) = family
                    .get_father_handle()
                    .filter(|h| self.people.contains(h))
                {
                    father_handle = Some(h.clone());
                }
                if let Some(h) = family
                    .get_mother_handle()
                    .filter(|h| self.people.contains(h))
                {
                    mother_handle = Some(h.clone());
                }
            }

            // Now see how many spouses this person has.
            for family_handle in person.get_family_handle_list() {
                let family = self.family(family_handle)?;
                let Some(handle) =
                    find_spouse(&person, Some(&family)).filter(|h| self.people.contains(h))
                else {
                    continue;
                };
                spouse_count += 1;
                let spouse = self.person(&handle)?;
                spouse_handle = Some(handle);
                spouse_surname = Some(encode_surname(&spouse.get_primary_name().get_surname()));

                // See if the spouse has parents.
                if spouse_father_handle.is_none() && spouse_mother_handle.is_none() {
                    for family_handle in spouse.get_parent_family_handle_list() {
                        let family = self.family(family_handle)?;
                        if let Some(h) = family
                            .get_father_handle()
                            .filter(|h| self.people.contains(h))
                        {
                            spouse_father_handle = Some(h.clone());
                        }
                        if let Some(h) = family
                            .get_mother_handle()
                            .filter(|h| self.people.contains(h))
                        {
                            spouse_mother_handle = Some(h.clone());
                        }
                    }
                }
            }

            // Get the number of children that we think might be interesting.
            for family_handle in person.get_family_handle_list() {
                let family = self.family(family_handle)?;
                for child_ref in family.get_child_ref_list() {
                    if let Some(r) = child_ref.r#ref.as_ref().filter(|r| self.people.contains(r)) {
                        child_count += 1;
                        child_handle = Some(r.clone());
                    }
                }
            }

            // Look for reasons why this is a person we need to keep.
            // Many children of interest, many spouses of interest, parents, a spouse with parents.
            if child_count > 1
                || spouse_count > 1
                || father_handle.is_some()
                || mother_handle.is_some()
                || spouse_father_handle.is_some()
                || spouse_mother_handle.is_some()
            {
                continue;
            }
            // A person of interest, or the spouse of one.
            let own_handle = person.handle.clone().unwrap_or_default();
            if self.interest_set.contains(&own_handle)
                || spouse_handle
                    .as_ref()
                    .is_some_and(|h| self.interest_set.contains(h))
            {
                continue;
            }
            // The surname (or the spouse's surname) of a person of interest.
            let mut keep_this_person = false;
            for person_of_interest_handle in self.interest_set.iter() {
                let person_of_interest = self.person(person_of_interest_handle)?;
                let surname_of_interest =
                    encode_surname(&person_of_interest.get_primary_name().get_surname());
                if surname_of_interest == surname
                    || spouse_surname.as_ref() == Some(&surname_of_interest)
                {
                    keep_this_person = true;
                    break;
                }
            }
            if keep_this_person {
                continue;
            }
            // A special colour for this person or the spouse.
            if self.surnamecolors.contains_key(&surname)
                || spouse_surname
                    .as_ref()
                    .is_some_and(|s| self.surnamecolors.contains_key(s))
            {
                continue;
            }

            // If we get here then we can remove this person...
            self.deleted_people += 1;
            self.people.remove(&own_handle);

            // ...and any families to which this person belonged.
            for family_handle in person.get_family_handle_list() {
                if self.families.contains(family_handle) {
                    self.deleted_families += 1;
                    self.families.remove(family_handle);
                }
            }

            // Queue up the spouse and the child.
            if let Some(h) = set_handle(spouse_handle.as_ref()) {
                unprocessed_parents.add(h);
            }
            if let Some(h) = set_handle(child_handle.as_ref()) {
                unprocessed_parents.add(h);
            }
        }
        Ok(())
    }

    /// `find_children`.
    fn find_children(&mut self) -> Result<(), ReportError> {
        // We need to start with all of our "people of interest".
        let mut children_not_yet_processed = self.interest_set.clone();
        let mut children_to_include = OrderedSet::new();

        // Now we find all the children of our people of interest.
        while let Some(handle) = children_not_yet_processed.pop() {
            if children_to_include.contains(&handle) {
                continue;
            }
            let person = self.person(&handle)?;
            // Remember this person!
            children_to_include.add(&handle);

            // With a limit on the number of people, once reached, no more children.
            if self.limitchildren
                && self.maxchildren
                    < (children_not_yet_processed.len() + children_to_include.len()) as i64
            {
                continue;
            }

            // Iterate through this person's families.
            for family_handle in person.get_family_handle_list() {
                let family = self.family(family_handle)?;
                // Queue up any children from this person's family.
                for childref in family.get_child_ref_list() {
                    let child = self.person(childref.r#ref.as_deref().unwrap_or(""))?;
                    children_not_yet_processed.add(&child.handle.clone().unwrap_or_default());
                    self.families.add(family_handle);
                }
                // Include the spouse from this person's family.
                if let Some(spouse_handle) = find_spouse(&person, Some(&family)) {
                    children_to_include.add(&spouse_handle);
                    self.families.add(family_handle);
                }
            }
        }
        // Merge the people to include into the master set.
        self.people.update(&children_to_include);
        Ok(())
    }

    /// The date of an event, or its year only.
    fn event_date(&self, date: &Date) -> String {
        if self.just_years && date.get_year_valid() {
            // Localized year.
            self.get_date(&Date::from_year(date.get_year()))
        } else {
            self.get_date(date)
        }
    }

    /// `write_people`.
    fn write_people(&mut self) -> Result<(), ReportError> {
        self.doc.add_comment("");

        // With images, use the HTML style of .gv file.
        let use_html_output = self.incimages;

        // Get birth and death symbols.
        let symbols = Symbols::new();
        let death_idx = saga_calc::config::config()
            .get("utf8.death-symbol")
            .ok()
            .and_then(|v| v.as_int())
            .unwrap_or(0) as usize;
        let death_symbol = symbols.get_death_symbol_for_char(death_idx).to_owned();
        let birth_symbol = symbols
            .get_symbol_for_string(Symbols::SYMBOL_BIRTH)
            .to_owned();

        // Loop through all the people we need to output, sorted to enable a diff.
        let mut handles: Vec<String> = self.people.iter().cloned().collect();
        handles.sort();
        for handle in handles {
            let person = self.person(&handle)?;
            let name = self
                .locale
                .name_display
                .display(&person)
                .map_err(report_error)?;
            let p_id = gramps_id(person.gramps_id.as_ref());

            // Figure out what colour to use.
            let gender = person.get_gender();
            let mut colour = match gender {
                Person::MALE => self.colormales.clone(),
                Person::FEMALE => self.colorfemales.clone(),
                Person::OTHER => self.colorother.clone(),
                _ => self.colorunknown.clone(),
            };
            // Surname colours that match this person.
            let surname = encode_surname(&person.get_primary_name().get_surname());
            if let Some(c) = self.surnamecolors.get(&surname) {
                colour = c.clone();
            }

            // A birth/death or fallback event.
            let (bth_event, dth_event) = if self.incdates || self.incplaces {
                (
                    get_birth_or_fallback(self.db, &person, None).map_err(report_error)?,
                    get_death_or_fallback(self.db, &person, None).map_err(report_error)?,
                )
            } else {
                (None, None)
            };
            let date_place = |event: Option<&Event>| -> Result<(String, String), ReportError> {
                let Some(event) = event else {
                    return Ok((String::new(), String::new()));
                };
                let date = if self.incdates {
                    self.event_date(&event.date)
                } else {
                    String::new()
                };
                let place = if self.incplaces {
                    self.get_event_place(event)?
                } else {
                    String::new()
                };
                Ok((date, place))
            };
            let (birth_str, birthplace) = date_place(bth_event.as_ref().map(|e| &e.event))?;
            let (death_str, deathplace) = date_place(dth_event.as_ref().map(|e| &e.event))?;

            // An image for this person.
            let mut image_path = String::new();
            if self.incimages
                && let Some(media_ref) = person.media_list.first()
            {
                let media = self
                    .db
                    .get_media_from_handle(media_ref.r#ref.as_deref().unwrap_or(""))
                    .map_err(report_error)?;
                if media.get_mime_type().starts_with("image") {
                    image_path = (self.thumbnail)(
                        media.get_path(),
                        media_ref.get_rectangle(),
                        self.imagesize,
                    );
                }
            }

            // Put the label together.
            let mut label = String::new();
            let line_delimiter = if use_html_output { "<BR/>" } else { "\\n" };

            // With an image, an HTML table.
            if !image_path.is_empty() {
                label = format!(
                    "<TABLE BORDER=\"0\" CELLSPACING=\"2\" CELLPADDING=\"0\" CELLBORDER=\"0\"><TR><TD><IMG SRC=\"{image_path}\"/></TD>"
                );
                if self.imageonside == 0 {
                    label += "</TR><TR>";
                }
                label += "<TD>";
            }

            // At the very least, the person's name.
            label += &html_escape(&name);
            if self.includeid == 1 {
                // Same line.
                label += &format!(" ({p_id})");
            } else if self.includeid == 2 {
                // Own line.
                label += &format!("{line_delimiter}({p_id})");
            }

            for (symbol, date, place) in [
                (&birth_symbol, &birth_str, &birthplace),
                (&death_symbol, &death_str, &deathplace),
            ] {
                if !date.is_empty() || !place.is_empty() {
                    label += &format!("{line_delimiter}{symbol} ");
                    label += date;
                    if !date.is_empty() && !place.is_empty() {
                        label += " - ";
                    }
                    label += place;
                }
            }

            if !image_path.is_empty() {
                label += "</TD></TR></TABLE>";
            } else {
                // A non-HTML label is enclosed by "", so escape other ".
                label = label.replace('"', "\\\"");
            }

            let mut shape = "box";
            let mut style = "solid".to_owned();
            let mut border = colour.clone();
            let fill = if self.colorize == "outline" {
                // No colour in B&W outline.
                border = String::new();
                String::new()
            } else {
                colour
            };

            if (gender == Person::FEMALE && self.useroundedcorners.contains('f'))
                || (gender == Person::MALE && self.useroundedcorners.contains('m'))
            {
                style = "rounded".to_owned();
            } else if gender == Person::UNKNOWN {
                shape = "hexagon";
            }

            // Filling the entire node.
            if self.colorize == "filled" {
                style += ",filled";
                border = String::new();
            }

            self.doc.add_node(
                &p_id,
                &label,
                shape,
                &border,
                &style,
                &fill,
                "",
                use_html_output,
            );
        }
        Ok(())
    }

    /// `write_families`.
    fn write_families(&mut self) -> Result<(), ReportError> {
        self.doc.add_comment("");

        // Loop through all the families we need to output, sorted to enable a diff.
        let mut handles: Vec<String> = self.families.iter().cloned().collect();
        handles.sort();
        for family_handle in &handles {
            let family = self.family(family_handle)?;
            let fgid = gramps_id(family.gramps_id.as_ref());

            // A wedding date or placename.
            let mut wedding_date = String::new();
            let mut wedding_place = String::new();
            if self.incdates || self.incplaces {
                for event_ref in &family.event_ref_list {
                    let event = self
                        .db
                        .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                        .map_err(report_error)?;
                    let role = event_ref.get_role();
                    if event.get_type().is_marriage() && (role.is_family() || role.is_primary()) {
                        if self.incdates {
                            wedding_date = self.event_date(&event.date);
                        }
                        if self.incplaces {
                            wedding_place = self.get_event_place(&event)?;
                        }
                        break;
                    }
                }
            }

            // The number of children (if any).
            let mut children_str = String::new();
            if self.incchildcount {
                let child_count = family.get_child_ref_list().len() as i64;
                if child_count >= 1 {
                    // Translators: leave all/any {...} untranslated
                    children_str = self
                        .locale
                        .translation
                        .ngettext("{number_of} child", "{number_of} children", child_count)
                        .replace("{number_of}", &child_count.to_string());
                }
            }

            let mut label = String::new();
            let mut fgid_already = false;
            for part in [&wedding_date, &wedding_place] {
                if !part.is_empty() {
                    if !label.is_empty() {
                        label += "\\n";
                    }
                    label += part;
                    if self.includeid == 1 && !fgid_already {
                        // Same line.
                        label += &format!(" ({fgid})");
                        fgid_already = true;
                    }
                }
            }
            if self.includeid == 1 && label.is_empty() {
                label = format!("({fgid})");
                fgid_already = true;
            } else if self.includeid == 2 && label.is_empty() {
                // Own line.
                label = format!("({fgid})");
                fgid_already = true;
            } else if self.includeid == 2 && !label.is_empty() && !fgid_already {
                label += &format!("\\n({fgid})");
                fgid_already = true;
            }
            if !children_str.is_empty() {
                if !label.is_empty() {
                    label += "\\n";
                }
                label += &children_str;
                if self.includeid == 1 && !fgid_already {
                    // Same line.
                    label += &format!(" ({fgid})");
                }
            }

            let shape = "ellipse";
            let mut style = "solid".to_owned();
            let mut border = self.colorfamilies.clone();
            let mut fill = self.colorfamilies.clone();
            // No colour in B&W outline.
            if self.colorize == "outline" {
                border = String::new();
                fill = String::new();
            }
            // Filling the entire node.
            if self.colorize == "filled" {
                style += ",filled";
                border = String::new();
            }
            self.doc
                .add_node(&fgid, &label, shape, &border, &style, &fill, "", false);
        }

        // Link the parents and children to the families.
        let (head, tail) = (self.arrowheadstyle, self.arrowtailstyle);
        let families: Vec<String> = self.families.iter().cloned().collect();
        for family_handle in &families {
            let family = self.family(family_handle)?;
            let fgid = gramps_id(family.gramps_id.as_ref());
            let father_handle = set_handle(family.get_father_handle());
            let mother_handle = set_handle(family.get_mother_handle());

            self.doc.add_comment("");

            let subgraph = self.usesubgraphs && father_handle.is_some() && mother_handle.is_some();
            if subgraph {
                self.doc.start_subgraph(&fgid);
            }

            for (parent_handle, msgid) in
                [(father_handle, "father: %s"), (mother_handle, "mother: %s")]
            {
                if let Some(handle) = parent_handle.filter(|h| self.people.contains(h)) {
                    let parent = self.person(handle)?;
                    let rn = parent.get_primary_name().get_regular_name();
                    let comment = self.locale.tr(msgid).replacen("%s", &rn, 1);
                    self.doc.add_link(
                        &gramps_id(parent.gramps_id.as_ref()),
                        &fgid,
                        "",
                        head,
                        tail,
                        &comment,
                    );
                }
            }

            if subgraph {
                self.doc.end_subgraph();
            }

            // Link the children to the family.
            for childref in family.get_child_ref_list() {
                if let Some(r) = childref.r#ref.as_ref().filter(|r| self.people.contains(r)) {
                    let child = self.person(r)?;
                    let rn = child.get_primary_name().get_regular_name();
                    let comment = self.locale.tr("child: %s").replacen("%s", &rn, 1);
                    self.doc.add_link(
                        &fgid,
                        &gramps_id(child.gramps_id.as_ref()),
                        "",
                        head,
                        tail,
                        &comment,
                    );
                }
            }
        }
        Ok(())
    }

    /// `get_event_place`: the place of the event, escaped.
    fn get_event_place(&self, event: &Event) -> Result<String, ReportError> {
        if event.place.is_empty() {
            return Ok(String::new());
        }
        if optional(self.db.get_place_from_handle(&event.place))?.is_none() {
            return Ok(String::new());
        }
        let place_text = place_name(self.db, &event.place).map_err(report_error)?;
        Ok(html_escape(&place_text))
    }

    /// `get_date`: a formatted date, escaped.
    fn get_date(&self, date: &Date) -> String {
        html_escape(&self.locale.get_date(date))
    }
}

/// `FamilyLinesReport.__init__` (after the locale, the proxies and the name format), `begin_report` and `write_report`: the calls the report makes on `doc`. `database` is the report's database (behind the privacy and living proxies of the options), `locale` the report's locale, `thumbnail` the thumbnail of an image.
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
    // The people of interest, as handles.
    let gidlist = get_str("gidlist");
    if gidlist.is_empty() {
        return Err(ReportError::new(
            &tr("Empty report"),
            &tr("You did not specify anybody"),
        ));
    }
    let mut interest_set = OrderedSet::new();
    for gid in gidlist.split_whitespace() {
        // The option can be from another family tree, so the person can be missing.
        if let Some(person) = database
            .get_person_from_gramps_id(gid)
            .map_err(report_error)?
        {
            interest_set.add(person.handle.as_deref().unwrap_or(""));
        }
    }

    // The 'surnamecolors' string as a dictionary of names and colours.
    let mut surnamecolors = HashMap::new();
    let tmp = get_str("surnamecolors");
    // The new style delimiter (bug report #2162), else the old style one.
    let mut tmp: std::collections::VecDeque<&str> = if tmp.contains('\u{b0}') {
        tmp.split('\u{b0}').collect()
    } else {
        tmp.split(' ').collect()
    };
    while tmp.len() > 1 {
        let surname = encode_surname(tmp.pop_front().unwrap_or_default());
        let colour = tmp.pop_front().unwrap_or_default().to_owned();
        surnamecolors.insert(surname, colour);
    }

    let mut report = FamilyLinesReport {
        db: database,
        locale,
        doc,
        thumbnail,
        people: OrderedSet::new(),
        families: OrderedSet::new(),
        deleted_people: 0,
        deleted_families: 0,
        followpar: get_bool("followpar"),
        followchild: get_bool("followchild"),
        removeextra: get_bool("removeextra"),
        colormales: get_str("colormales"),
        colorfemales: get_str("colorfemales"),
        colorother: get_str("colorother"),
        colorunknown: get_str("colorunknown"),
        colorfamilies: get_str("colorfamilies"),
        limitparents: get_bool("limitparents"),
        maxparents: get_int("maxparents"),
        limitchildren: get_bool("limitchildren"),
        maxchildren: get_int("maxchildren"),
        incimages: get_bool("incimages"),
        imageonside: get_int("imageonside"),
        imagesize: get_int("imagesize"),
        useroundedcorners: get_str("useroundedcorners"),
        usesubgraphs: get_bool("usesubgraphs"),
        incdates: get_bool("incdates"),
        just_years: get_bool("justyears"),
        incplaces: get_bool("incplaces"),
        incchildcount: get_bool("incchildcnt"),
        includeid: get_int("inc_id"),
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
        interest_set,
        surnamecolors,
        colorize: get_str("color"),
    };
    report.begin_report()?;
    report.write_report()
}

/// The family lines graph as Gramps makes it: the report's locale (`set_locale`), its date format, the privacy and living proxies, the name format, then [`write_report`]. `name_formats` are the tree's name formats.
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
