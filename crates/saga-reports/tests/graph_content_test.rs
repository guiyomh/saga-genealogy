//! What the graph reports say of a small invented family: dates that are not sure keep saying so, a date written in words is shown, and the hourglass graph shows both parents of each descendant.

mod common;

use std::rc::Rc;

use common::invented::tree;
use saga_calc::pyvalue::PyValue;
use saga_chart::tree::{Spacing, TreeChart, layout};
use saga_db::DbGeneric;
use saga_reports::docgen::graphdoc::{GVOptions, RecordingGvDoc};
use saga_reports::graph::familylines::{self, FamilyLinesOptions};
use saga_reports::graph::hourglass::{self, HourGlassOptions};
use saga_reports::graph::relgraph::{self, RelGraphOptions};
use saga_reports::menu::Menu;
use saga_reports::report::options::ReportOptions;
use serde_json::Value;

/// The calls of a report, and what it says of one person.
struct Drawn(Vec<Value>);

impl Drawn {
    fn new(doc: &RecordingGvDoc) -> Self {
        let calls = serde_json::to_value(&doc.calls).unwrap();
        Drawn(calls.as_array().unwrap().clone())
    }

    fn label(&self, id: &str) -> String {
        let is_node = |call: &&Value| call[0] == "add_node" && call[1] == id;
        let node = self.0.iter().find(is_node).expect("drawn");
        node[2].as_str().unwrap().replace('\u{a0}', " ")
    }

    /// The links, as "from > to", sorted.
    fn links(&self) -> Vec<String> {
        let links = self.0.iter().filter(|call| call[0] == "add_link");
        let text = |link: &Value| {
            format!(
                "{} > {}",
                link[1].as_str().unwrap(),
                link[2].as_str().unwrap()
            )
        };
        let mut links: Vec<String> = links.map(text).collect();
        links.sort();
        links
    }
}

/// The family of Jean, who was born and died on these dates.
fn jean(birth: &str, death: &str) -> Rc<DbGeneric> {
    tree(&[("Jean", "Rose", &["Paul"])], &[("Jean", birth, death)])
}

/// What the relationship graph says of Jean, with this choice of dates.
fn in_relationship_graph(db: &Rc<DbGeneric>, dates: i64) -> String {
    let people = db.clone();
    let class = RelGraphOptions::new(Rc::new(move |id: &str| {
        people.get_person_from_saga_id(id).ok().flatten()
    }));
    let mut options = ReportOptions::menu_report("rel_graph", "Example", &class);
    GVOptions.add_menu_options(&mut options.menu);
    options.menu.set_value("pid", PyValue::Str("Jean".into()));
    options.menu.set_value("filter", PyValue::Int(0));
    options.menu.set_value("event_choice", PyValue::Int(dates));
    let mut doc = RecordingGvDoc::default();
    relgraph::run(&**db, &options.menu, &[], &|_, _| String::new(), &mut doc).unwrap();
    Drawn::new(&doc).label("Jean")
}

const WHOLE_DATES: i64 = 1;
const YEARS: i64 = 4;

#[test]
fn the_relationship_graph_says_what_is_not_sure_of_a_year() {
    for (birth, death, shown) in [
        ("1850-03-12", "1911", "(1850 – 1911)"),
        ("about 1850", "after 1911", "(~ 1850 – &gt; 1911)"),
        ("before 1850-03-12", "", "(&lt; 1850 – )"),
        (
            "estimated 1850",
            "between 1911 and 1914",
            "(~ 1850 – 1911 / 1914)",
        ),
    ] {
        let label = in_relationship_graph(&jean(birth, death), YEARS);
        assert!(label.contains(shown), "{birth}, {death}: {label}");
    }
}

#[test]
fn the_relationship_graph_shows_a_date_written_in_words() {
    let db = jean("in the spring", "1911");
    let label = in_relationship_graph(&db, WHOLE_DATES);
    assert!(label.contains("(in the spring – 1911)"), "{label}");
    // There is no year in it.
    let label = in_relationship_graph(&db, YEARS);
    assert!(label.contains("( – 1911)"), "{label}");
}

#[test]
fn the_family_lines_graph_says_what_is_not_sure_of_a_year() {
    let db = jean("about 1850", "after 1911");
    let mut options =
        ReportOptions::menu_report("familylines_graph", "Example", &FamilyLinesOptions);
    GVOptions.add_menu_options(&mut options.menu);
    options
        .menu
        .set_value("gidlist", PyValue::Str("Jean".into()));
    options.menu.set_value("justyears", PyValue::Bool(true));
    let mut doc = RecordingGvDoc::default();
    familylines::run(&*db, &options.menu, &[], &|_, _, _| String::new(), &mut doc).unwrap();
    let label = Drawn::new(&doc).label("Jean");
    assert!(
        label.contains("~ 1850") && label.contains("&gt; 1911"),
        "{label}"
    );
}

fn hourglass_menu(center: &str, generations: i64) -> Menu {
    let mut options = ReportOptions::menu_report("hourglass_graph", "Example", &HourGlassOptions);
    GVOptions.add_menu_options(&mut options.menu);
    options.menu.set_value("pid", PyValue::Str(center.into()));
    options
        .menu
        .set_value("maxdescend", PyValue::Int(generations));
    options.menu
}

/// The links of an hourglass graph, and its drawing.
fn hourglass(db: &DbGeneric, center: &str, generations: i64) -> (Vec<String>, TreeChart) {
    let menu = hourglass_menu(center, generations);
    let mut doc = RecordingGvDoc::default();
    hourglass::run(db, &menu, &[], &mut doc).unwrap();
    let chart = hourglass::chart(db, &menu, &[]).unwrap();
    (Drawn::new(&doc).links(), chart)
}

/// The person each spouse is drawn beside.
fn beside(chart: &TreeChart) -> Vec<(&str, &str)> {
    let boxes = chart.boxes.iter();
    let spouses = boxes.filter_map(|one| Some((&*one.id, &*chart.boxes[one.attach?].id)));
    spouses.collect()
}

fn assert_no_overlap(chart: &TreeChart) {
    let theme = saga_chart::style::Theme::classique_saga();
    let rects = layout(chart, &theme, Spacing::of(&theme, 1.0));
    for (i, one) in rects.iter().enumerate() {
        let next = rects.iter().skip(i + 1);
        assert!(!next.clone().any(|other| one.overlaps(other)), "{i}");
    }
}

#[test]
fn the_hourglass_shows_the_spouses_going_down() {
    let db = tree(
        &[
            ("Jean", "Rose", &["Paul"]),
            ("Jean", "Zoe", &["Marc"]),
            ("Paul", "Anne", &["Luc"]),
            ("Old", "Ada", &["Jean"]),
        ],
        &[],
    );
    let (links, chart) = hourglass(&db, "Jean", 10);
    assert_eq!(
        links,
        [
            "Ada > F3",
            "Anne > F2",
            "F0 > Paul",
            "F1 > Marc",
            "F2 > Luc",
            "F3 > Jean",
            "Jean > F0",
            "Jean > F1",
            "Old > F3",
            "Paul > F2",
            "Rose > F0",
            "Zoe > F1",
        ]
    );
    assert_eq!(
        beside(&chart),
        [("Rose", "Jean"), ("Anne", "Paul"), ("Zoe", "Jean")]
    );
    assert_no_overlap(&chart);
}

#[test]
fn cousins_who_marry_are_drawn_and_linked_once() {
    let db = tree(
        &[
            ("Jean", "Rose", &["Paul", "Lise"]),
            ("Paul", "Anne", &["Luc"]),
            ("Max", "Lise", &["Eve"]),
            ("Luc", "Eve", &["Tom"]),
        ],
        &[],
    );
    for generations in [10, 3] {
        let (links, chart) = hourglass(&db, "Jean", generations);
        let mut once = links.clone();
        once.dedup();
        assert_eq!(links, once);
        assert_eq!(
            links.iter().filter(|link| link.ends_with("> F3")).count(),
            2
        );
        // Eve is beside nobody: she has her place under her parents.
        assert_eq!(
            beside(&chart),
            [("Rose", "Jean"), ("Anne", "Paul"), ("Max", "Lise")]
        );
        assert_no_overlap(&chart);
    }
}
