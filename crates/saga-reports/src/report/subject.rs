//! Port of the `get_subject` of the options classes of Gramps' reports (gramps/plugins/textreport/, gramps/plugins/drawreport/): what a report of a book is about, as the list of the book shows it.
//!
//! Gramps writes the method in each options class; Saga has one function that says it for every book item. Its tables are checked against Gramps for every book item (`port/tools/oracle/book_fixture.py`, `subjects`).

use saga_calc::display_name;
use saga_calc::display_place;
use saga_calc::pyvalue::PyValue;
use saga_calc::utils_db::family_name;
use saga_db::DbGeneric;

use super::book::BookItem;
use crate::menu::Menu;
use crate::tr;

/// `option_class.get_subject()` of a book item, from the values of its menu ([`BookItem::apply_options`] gives it those the book keeps): the name of the person, family, filter or places, the title, the tag or the first line of the text; an empty text when there is nothing to name.
pub fn subject(db: &DbGeneric, item: &BookItem) -> String {
    let menu = &item.option_class.menu;
    match item.get_name().trim_end_matches(",BKI") {
        "ancestor_report"
        | "descend_report"
        | "det_ancestor_report"
        | "det_descendant_report"
        | "endofline_report"
        | "kinship_report"
        | "number_of_ancestors"
        | "ancestor_chart"
        | "descend_chart"
        | "fan_chart" => person(db, &text(menu, "pid")),
        "family_descend_chart" => family(db, &text(menu, "pid")),
        "birthday_report" | "family_group" | "indiv_complete" | "records" | "calendar"
        | "statistics_chart" | "timeline" => filter(menu),
        "place_report" => places(db, menu),
        "simple_book_title" => text(menu, "title"),
        "custom_text" => ["top", "mid", "bot"]
            .into_iter()
            .map(|name| first_line(menu, name))
            .find(|line| !line.is_empty())
            .unwrap_or_default(),
        "tag_report" => text(menu, "tag"),
        "summary" | "notelinkreport" => tr("Entire Database"),
        "table_of_contents" | "alphabetical_index" => tr("Entire Book"),
        _ => String::new(),
    }
}

fn text(menu: &Menu, name: &str) -> String {
    menu.get_option_by_name(name)
        .map(|option| option.get_value().py_str())
        .unwrap_or_default()
}

fn person(db: &DbGeneric, gid: &str) -> String {
    db.get_person_from_saga_id(gid)
        .ok()
        .flatten()
        .and_then(|person| display_name::displayer().display(&person).ok())
        .unwrap_or_default()
}

fn family(db: &DbGeneric, gid: &str) -> String {
    db.get_family_from_saga_id(gid)
        .ok()
        .flatten()
        .and_then(|family| family_name(&family, db, None).ok())
        .unwrap_or_default()
}

fn filter(menu: &Menu) -> String {
    menu.get_option_by_name("filter")
        .and_then(|option| option.get_filter())
        .map(|filter| filter.get_name().to_owned())
        .unwrap_or_default()
}

/// The filter's name, if it has one, then the places chosen one by one. A place that is no longer in the tree is left out; Gramps fails on it.
fn places(db: &DbGeneric, menu: &Menu) -> String {
    let format = match menu
        .get_option_by_name("place_format")
        .map(|o| o.get_value())
    {
        Some(PyValue::Int(format)) => *format,
        _ => -1,
    };
    let mut names = vec![filter(menu)];
    for gid in text(menu, "places").split_whitespace() {
        if let Some(place) = db.get_place_from_saga_id(gid).ok().flatten() {
            names.push(
                display_place::displayer()
                    .display(db, Some(&place), None, format)
                    .unwrap_or_default(),
            );
        }
    }
    names.retain(|name| !name.is_empty());
    names.join(" + ")
}

fn first_line(menu: &Menu, name: &str) -> String {
    match menu.get_option_by_name(name).map(|o| o.get_value()) {
        Some(PyValue::List(lines) | PyValue::Tuple(lines)) => {
            lines.first().map(PyValue::py_str).unwrap_or_default()
        }
        _ => String::new(),
    }
}
