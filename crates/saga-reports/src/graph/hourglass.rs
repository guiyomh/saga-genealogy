//! Port of gramps/plugins/graph/gvhourglass.py: the hourglass graph (`hourglass_graph`), the ancestors and descendants of a centre person.
//!
//! The report makes Gramps' calls on a [`GVDoc`], in Gramps' order; Saga lays out and draws the graph from them, without Graphviz (`port/notes.md`, M8). `CacheProxyDb` only caches reads and is not ported.

use std::collections::{HashMap, HashSet};

use saga_calc::dbread::ReadDb;
use saga_calc::pyvalue::PyValue;
use saga_calc::symbols::Symbols;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_model::family::Family;
use saga_model::person::Person;

use crate::docgen::graphdoc::GVDoc;
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{find_marriage, find_spouse};
use crate::tr;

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
        ("o", tr("Center -> Others")),
        ("c", tr("Center <- Others")),
        ("co", tr("Center <-> Other")),
        ("", tr("Center - Other")),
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

/// `HourGlassOptions`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HourGlassOptions;

impl OptionsClass for HourGlassOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The Center person for the graph"));
        menu.add_option(&category_name, "pid", pid);

        let number = |label: &str| {
            MenuOption::number(
                label,
                PyValue::Int(10),
                PyValue::Int(0),
                PyValue::Int(15),
                PyValue::Int(1),
            )
        };
        let mut max_gen_d = number(&tr("Max Descendant Generations"));
        max_gen_d.set_help(&tr(
            "The number of generations of descendants to include in the graph",
        ));
        menu.add_option(&category_name, "maxdescend", max_gen_d);

        let mut max_gen_a = number(&tr("Max Ancestor Generations"));
        max_gen_a.set_help(&tr(
            "The number of generations of ancestors to include in the graph",
        ));
        menu.add_option(&category_name, "maxascend", max_gen_a);

        let mut arrow =
            MenuOption::enumerated_list(&tr("Arrowhead direction"), PyValue::Str("o".into()));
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

        let mut roundedcorners = MenuOption::boolean(&tr("Use rounded corners"), false);
        roundedcorners.set_help(&tr(
            "Use rounded corners to differentiate between women and men.",
        ));
        menu.add_option(&category_name, "roundcorners", roundedcorners);

        stdoptions::add_saga_id_option(menu, &category_name, true);

        let category_name = tr("Report Options (2)");
        stdoptions::add_name_format_option(menu, &category_name);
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

        let mut ahnentafelorder = MenuOption::boolean(&tr("Force Ahnentafel order"), false);
        ahnentafelorder.set_help(&tr("Force Sosa / Sosa-Stradonitz / Ahnentafel layout order for all ancestors, so that fathers are always on the left branch and mothers are on the right branch."));
        menu.add_option(&category_name, "ahnentafel", ahnentafelorder);

        let mut ahnentafelnumvisible = MenuOption::boolean(&tr("Ahnentafel number visible"), false);
        ahnentafelnumvisible.set_help(&tr("Show Sosa / Sosa-Stradonitz / Ahnentafel number."));
        menu.add_option(&category_name, "ahnentafelnum", ahnentafelnumvisible);

        let mut datesymbol = MenuOption::boolean(&tr("Show symbols for events"), false);
        datesymbol.set_help(&tr(
            "Show genealogical symbols for birth, marriage and death events.",
        ));
        menu.add_option(&category_name, "datesymbol", datesymbol);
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

/// `HourGlassReport`.
struct HourGlassReport<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    doc: &'a mut dyn GVDoc,
    used_people: HashSet<String>,
    /// The parents already linked to their family going down, by person then family.
    descendant_links: HashSet<(String, String)>,
    /// Families whose link to the father was made.
    family_father: HashSet<String>,
    /// Families whose link to the mother was made.
    family_mother: HashSet<String>,
    /// `__node_label`: the label of each person's node, with its father's and mother's node ids.
    node_label: HashMap<String, [String; 3]>,
    max_descend: i64,
    max_ascend: i64,
    colorize: String,
    colors: Colors,
    roundcorners: bool,
    ahnentafel: bool,
    ahnentafelnum: bool,
    datesymbol: bool,
    includeid: i64,
    arrowheadstyle: &'static str,
    arrowtailstyle: &'static str,
}

impl HourGlassReport<'_> {
    /// `traverse_down`.
    fn traverse_down(&mut self, person: &Person, generation: i64) -> Result<(), ReportError> {
        if generation > self.max_descend {
            return Ok(());
        }
        let (head, tail) = (self.arrowheadstyle, self.arrowtailstyle);
        for family_handle in person.get_family_handle_list() {
            let family = self.db.get_family_from_handle(family_handle)?;
            self.add_family(&family)?;
            let family_id = saga_id(family.saga_id.as_ref());
            self.link_to_family(person, &family_id);
            // Gramps leaves the spouse out (its bug 9628).
            if let Some(spouse) = find_spouse(person, Some(&family)) {
                let spouse = self.db.get_person_from_handle(&spouse)?;
                if !(self.node_label).contains_key(&saga_id(spouse.saga_id.as_ref())) {
                    self.add_person(&spouse, 0)?;
                }
                self.link_to_family(&spouse, &family_id);
            }
            for child_ref in family.get_child_ref_list() {
                let child_handle = child_ref.r#ref.clone().unwrap_or_default();
                // Avoid going down paths twice when descendant cousins marry.
                if self.used_people.insert(child_handle.clone()) {
                    let child = self.db.get_person_from_handle(&child_handle)?;
                    self.add_person(&child, 0)?;
                    self.doc.add_link(
                        &family_id,
                        &saga_id(child.saga_id.as_ref()),
                        "",
                        head,
                        tail,
                        "",
                    );
                    self.traverse_down(&child, generation + 1)?;
                }
            }
        }
        Ok(())
    }

    /// The link of a parent to their family, made once: cousins who marry are both met on the way down.
    fn link_to_family(&mut self, parent: &Person, family_id: &str) {
        let parent_id = saga_id(parent.saga_id.as_ref());
        let link = (parent_id, family_id.to_owned());
        if !self.descendant_links.contains(&link) {
            let (head, tail) = (self.arrowheadstyle, self.arrowtailstyle);
            self.doc.add_link(&link.0, family_id, "", head, tail, "");
            self.descendant_links.insert(link);
        }
    }

    /// `traverse_up`.
    fn traverse_up(
        &mut self,
        person: &Person,
        generation: i64,
        sosanumber: u128,
    ) -> Result<(), ReportError> {
        let fathersosanumber = sosanumber * 2;
        let mothersosanumber = fathersosanumber + 1;
        if generation > self.max_ascend {
            return Ok(());
        }
        let Some(family_handle) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
        else {
            return Ok(());
        };
        let (head, tail) = (self.arrowheadstyle, self.arrowtailstyle);
        let person_id = saga_id(person.saga_id.as_ref());
        let family = self.db.get_family_from_handle(family_handle)?;
        let family_id = saga_id(family.saga_id.as_ref());
        self.add_family(&family)?;
        self.doc
            .add_link(&family_id, &person_id, "", tail, head, "");
        let mut father_id = String::new();
        let mut mother_id = String::new();

        // The link from the family to the father.
        let father_handle = family
            .get_father_handle()
            .filter(|h| !h.is_empty())
            .cloned();
        if let Some(handle) = father_handle
            .as_ref()
            .filter(|_| !self.family_father.contains(family_handle))
        {
            // Only one father per family.
            self.family_father.insert(family_handle.clone());
            let father = self.db.get_person_from_handle(handle)?;
            self.add_person(&father, fathersosanumber)?;
            father_id = saga_id(father.saga_id.as_ref());
            self.doc
                .add_link(&father_id, &family_id, "", tail, head, "");
            if let Some(label) = self.node_label.get_mut(&person_id) {
                label[1] = father_id.clone();
            }
            // No need to go up if he is a father in another family.
            if self.used_people.insert(handle.clone()) {
                self.traverse_up(&father, generation + 1, fathersosanumber)?;
            }
        } else if self.family_father.contains(family_handle) && self.ahnentafelnum {
            let father = self
                .db
                .get_person_from_handle(father_handle.as_deref().unwrap_or_default())?;
            self.rewrite_sosa_number(&saga_id(father.saga_id.as_ref()), fathersosanumber);
        }

        // The link from the family to the mother.
        let mother_handle = family
            .get_mother_handle()
            .filter(|h| !h.is_empty())
            .cloned();
        if let Some(handle) = mother_handle
            .as_ref()
            .filter(|_| !self.family_mother.contains(family_handle))
        {
            // Only one mother per family.
            self.family_mother.insert(family_handle.clone());
            let mother = self.db.get_person_from_handle(handle)?;
            self.add_person(&mother, mothersosanumber)?;
            mother_id = saga_id(mother.saga_id.as_ref());
            self.doc
                .add_link(&mother_id, &family_id, "", tail, head, "");
            if let Some(label) = self.node_label.get_mut(&person_id) {
                label[2] = mother_id.clone();
            }
            // No need to go up if she is a mother in another family.
            if self.used_people.insert(handle.clone()) {
                self.traverse_up(&mother, generation + 1, mothersosanumber)?;
            }
        } else if self.family_mother.contains(family_handle) && self.ahnentafelnum {
            let mother = self
                .db
                .get_person_from_handle(mother_handle.as_deref().unwrap_or_default())?;
            self.rewrite_sosa_number(&saga_id(mother.saga_id.as_ref()), mothersosanumber);
        }

        if self.ahnentafel
            && mother_handle.is_some()
            && father_handle.is_some()
            && !father_id.is_empty()
            && !mother_id.is_empty()
        {
            self.doc
                .add_link(&father_id, &mother_id, "invis", "", "", "");
            self.doc.add_samerank(&father_id, &mother_id);
        }
        Ok(())
    }

    /// `rewrite_sosa_number`: add a Sosa number to the node of a person met again among the ancestors, and to the nodes of their ancestors.
    fn rewrite_sosa_number(&mut self, pid: &str, sosanumber: u128) {
        let Some(entry) = self.node_label.get_mut(pid) else {
            return;
        };
        entry[0] += &format!(" - #{sosanumber}");
        let [label, father, mother] = entry.clone();
        self.doc.rewrite_label(pid, &label);
        // Recursively for all the ancestors.
        if !father.is_empty() {
            self.rewrite_sosa_number(&father, sosanumber * 2);
        }
        if !mother.is_empty() {
            self.rewrite_sosa_number(&mother, sosanumber * 2 + 1);
        }
    }

    /// `add_person`: the node of a person, whose id is the person's Gramps id.
    fn add_person(&mut self, person: &Person, sosanumber: u128) -> Result<(), ReportError> {
        let p_id = saga_id(person.saga_id.as_ref());
        let name = html_escape(&self.locale.name_display.display(person)?);
        let symbols = self.datesymbol.then(Symbols::new);

        let birth_evt = get_birth_or_fallback(self.db, person, None)?;
        let mut birth = match &birth_evt {
            Some(evt) => self.get_date(&evt.event.date),
            None => String::new(),
        };
        if let (Some(symbols), Some(_)) = (&symbols, &birth_evt) {
            birth = format!(
                "{} {birth}",
                symbols.get_symbol_for_string(Symbols::SYMBOL_BIRTH)
            );
        }

        let death_evt = get_death_or_fallback(self.db, person, None)?;
        let mut death = match &death_evt {
            Some(evt) => self.get_date(&evt.event.date),
            None => String::new(),
        };
        if let (Some(symbols), Some(_)) = (&symbols, &death_evt) {
            death = format!(
                "{} {death}",
                symbols.get_death_symbol_fallback(Symbols::DEATH_SYMBOL_LATIN_CROSS)
            );
        }

        if !death.is_empty() && !self.datesymbol {
            death = format!(" – {death}");
        } else if !death.is_empty() && !birth.is_empty() {
            death = format!(" {death}");
        }

        let mut label = match self.includeid {
            // No ID.
            0 => format!("{name} \\n({birth}{death})"),
            // On the same line.
            1 => format!("{name} ({p_id})\\n({birth}{death})"),
            // On a line of its own.
            2 => format!("{name} \\n({birth}{death})\\n({p_id})"),
            _ => String::new(),
        };
        if self.ahnentafelnum && sosanumber != 0 {
            label += &format!("\\n #{sosanumber}");
        }
        let label = label.replace('"', "\\\"");

        let (shape, style, color, fill) = self.get_gender_style(person);
        self.doc
            .add_node(&p_id, &label, shape, &color, &style, &fill, "", false);
        // The node's label, its father's node id and its mother's node id.
        self.node_label
            .insert(p_id, [label, String::new(), String::new()]);
        Ok(())
    }

    /// `add_family`: the node of a family, whose id is the family's Gramps id.
    fn add_family(&mut self, family: &Family) -> Result<(), ReportError> {
        let family_id = saga_id(family.saga_id.as_ref());
        let mut label = String::new();
        if let Some(marriage) = find_marriage(self.db, family)? {
            label = self.get_date(&marriage.date);
        }
        match (self.includeid, label.is_empty()) {
            // On the same line.
            (1, false) => label = format!("{label} ({family_id})"),
            (1, true) => label = format!("({family_id})"),
            // On a line of its own.
            (2, false) => label = format!("{label}\\n({family_id})"),
            (2, true) => label = format!("({family_id})"),
            _ => {}
        }
        if self.datesymbol && !label.is_empty() {
            label = format!(
                "{} {label}",
                Symbols::new().get_symbol_for_string(Symbols::SYMBOL_MARRIAGE)
            );
        }
        let (mut color, mut fill, mut style) = ("", "", "solid");
        if self.colorize == "colored" {
            color = &self.colors.family;
        } else if self.colorize == "filled" {
            fill = &self.colors.family;
            style = "filled";
        }
        let (color, fill) = (color.to_owned(), fill.to_owned());
        self.doc.add_node(
            &family_id, &label, "ellipse", &color, style, &fill, "", false,
        );
        Ok(())
    }

    /// `get_gender_style`: the shape, style, colour and fill of a person's node.
    fn get_gender_style(&self, person: &Person) -> (&'static str, String, String, String) {
        let gender = person.get_gender();
        let mut shape = "box";
        let mut style = "solid".to_owned();
        let mut color = String::new();
        let mut fill = String::new();

        if gender == Person::FEMALE && self.roundcorners {
            style = "rounded".to_owned();
        } else if gender == Person::UNKNOWN {
            shape = "hexagon";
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

    /// `get_date`: a formatted date, escaped.
    fn get_date(&self, date: &saga_date::date::Date) -> String {
        html_escape(&self.locale.get_date(date))
    }
}

/// `HourGlassReport.__init__` (after the locale, the proxies and the name format) and `write_report`: the calls the report makes on `doc`. `database` is the report's database (behind the privacy and living proxies of the options), `locale` the report's locale.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    locale: &ReportLocale,
    doc: &mut dyn GVDoc,
) -> Result<(), ReportError> {
    let get_int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
    let get_bool = |name: &str| value_of(menu, name).truth();
    let get_str = |name: &str| value_of(menu, name).py_str();
    let pid = get_str("pid");
    let center_person = database.get_person_from_saga_id(&pid)?.ok_or_else(|| {
        ReportError::new(
            &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
            "",
        )
    })?;
    let arrow_str = get_str("arrow");
    let mut report = HourGlassReport {
        db: database,
        locale,
        doc,
        used_people: HashSet::new(),
        descendant_links: HashSet::new(),
        family_father: HashSet::new(),
        family_mother: HashSet::new(),
        node_label: HashMap::new(),
        max_descend: get_int("maxdescend"),
        max_ascend: get_int("maxascend"),
        colorize: get_str("color"),
        colors: Colors {
            male: get_str("colormales"),
            female: get_str("colorfemales"),
            other: get_str("colorother"),
            unknown: get_str("colorunknown"),
            family: get_str("colorfamilies"),
        },
        roundcorners: get_bool("roundcorners"),
        ahnentafel: get_bool("ahnentafel"),
        ahnentafelnum: get_bool("ahnentafelnum"),
        datesymbol: get_bool("datesymbol"),
        includeid: get_int("inc_id"),
        arrowheadstyle: if arrow_str.contains('o') {
            "normal"
        } else {
            "none"
        },
        arrowtailstyle: if arrow_str.contains('c') {
            "normal"
        } else {
            "none"
        },
    };
    report.add_person(&center_person, 1)?;
    report.traverse_up(&center_person, 1, 1)?;
    report.traverse_down(&center_person, 1)
}

/// The hourglass graph as Gramps makes it: the report's locale (`set_locale`), its date format, the privacy and living proxies, the name format, then [`write_report`]. `name_formats` are the tree's name formats.
pub fn run(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[saga_calc::display_name::NameFormat],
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
        write_report(db, menu, locale, &mut *doc)
    })
}

/// `rank_dir` as a direction of growth: Graphviz ranks the oldest generation first, so the descendants grow the way the graph goes.
fn direction(menu: &Menu) -> saga_chart::style::Direction {
    use saga_chart::style::Direction;
    match value_of(menu, "rank_dir").py_str().as_str() {
        "BT" => Direction::Up,
        "LR" => Direction::Right,
        "RL" => Direction::Left,
        _ => Direction::Down,
    }
}

/// The graph as a Saga tree chart: the centre person, the descendants' half growing the graph's way and the ancestors' half mirrored, each family a box between parents and children. Every link of the report points from the older generation to the younger one; the ancestors are the nodes that lead to the centre person, the descendants those it leads to. Each spouse of a descendant stands beside them. A person reached twice (pedigree collapse) is drawn once, from the first path, with every link. Gramps' ranking hints (`add_samerank`, the invisible links of "Sort by Ahnentafel") only order Graphviz's ranks and are not used.
pub fn graph_chart(
    graph: &crate::graph::GraphCollector,
    database: &dyn ReadDb,
    menu: &Menu,
) -> saga_chart::tree::TreeChart {
    use saga_chart::style::{Accent, LineKind};
    use saga_chart::tree::{BoxKind, ChartBox, Corner, Layout, Link, TreeChart};

    let n = graph.nodes.len();
    let edges: Vec<(usize, usize)> = graph
        .edges
        .iter()
        .filter(|e| e.style != "invis")
        .filter_map(|e| Some((*graph.index.get(&e.from)?, *graph.index.get(&e.to)?)))
        .collect();
    let mut column = vec![0usize; n];
    let mut parent: Vec<Option<usize>> = vec![None; n];
    let mut mirrored = vec![false; n];
    let mut reached = vec![false; n];
    if n > 0 {
        reached[0] = true;
        // The descendants first, then the ancestors, each breadth first from the centre person.
        for side in [false, true] {
            let mut queue = std::collections::VecDeque::from([0usize]);
            while let Some(node) = queue.pop_front() {
                for (a, b) in &edges {
                    let (near, far) = if side { (*b, *a) } else { (*a, *b) };
                    if near == node && !reached[far] {
                        reached[far] = true;
                        parent[far] = Some(node);
                        column[far] = column[node] + 1;
                        mirrored[far] = side;
                        queue.push_back(far);
                    }
                }
            }
        }
    }
    // A spouse who descends from nobody here stands beside the person whose family was reached.
    let mut attach = vec![None; n];
    for (spouse, family) in &edges {
        let Some(person) = parent[*family].filter(|_| !reached[*spouse]) else {
            continue;
        };
        reached[*spouse] = true;
        attach[*spouse] = Some(person);
        column[*spouse] = column[person];
    }
    let boxes = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| {
            let kind = if node.shape == "ellipse" {
                BoxKind::Family
            } else {
                let gender = database
                    .get_person_from_saga_id(&node.id)
                    .ok()
                    .flatten()
                    .map(|p| p.gender);
                BoxKind::Person(match gender {
                    Some(Person::MALE) => Accent::Male,
                    Some(Person::FEMALE) => Accent::Female,
                    _ => Accent::Unknown,
                })
            };
            ChartBox {
                id: node.id.clone(),
                column: column[i],
                parent: parent[i],
                attach: attach[i],
                mirrored: mirrored[i],
                kind,
                lines: node.lines(),
                label: None,
                slot: i as f32,
                image: None,
            }
        })
        .collect();
    // Each link from the box nearer the centre person to the farther one.
    let links = edges
        .iter()
        .map(|(a, b)| {
            let (from, to) = if mirrored[*a] || mirrored[*b] {
                (*b, *a)
            } else {
                (*a, *b)
            };
            Link {
                from: vec![from],
                to: vec![to],
                kind: LineKind::Birth,
            }
        })
        .collect();
    let note: Vec<String> = match value_of(menu, "note") {
        PyValue::List(items) | PyValue::Tuple(items) => items.iter().map(PyValue::py_str).collect(),
        PyValue::Str(s) => vec![s],
        _ => Vec::new(),
    };
    let note = (note.iter().any(|l| !l.trim().is_empty())).then(|| {
        let corner = if value_of(menu, "noteloc").py_str() == "b" {
            Corner::BottomLeft
        } else {
            Corner::TopLeft
        };
        (note, corner)
    });
    TreeChart {
        boxes,
        links,
        title: None,
        note,
        layout: Layout::Tidy,
        direction: direction(menu),
    }
}

/// [`run`] on a [`GraphCollector`](crate::graph::GraphCollector), and the chart Saga draws.
pub fn chart(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[saga_calc::display_name::NameFormat],
) -> Result<saga_chart::tree::TreeChart, ReportError> {
    let mut graph = crate::graph::GraphCollector::default();
    run(database, menu, name_formats, &mut graph)?;
    Ok(graph_chart(&graph, database, menu))
}
