//! Saga's chart style options, which Gramps does not have: the theme, the shapes of boxes and branches, the direction of growth, black and white, and the overlap and assembly marks of a chart printed over several sheets. They are added to the menu of each chart in their own category, so a Gramps command line still works and may also choose them (`port/notes.md`, M8). Their texts are Saga's, in English until Saga has its own catalogue.

use saga_calc::pyvalue::PyValue;
use saga_chart::style::{BoxShape, BranchShape, Direction, Theme};

use crate::menu::{Menu, MenuOption};

/// The category of the chart style options.
pub const CATEGORY: &str = "Chart style";

fn choice(label: &str, help: &str, value: &str, items: &[(&str, &str)]) -> MenuOption {
    let mut option = MenuOption::enumerated_list(label, PyValue::Str(value.to_owned()));
    for (v, d) in items {
        option.add_item(PyValue::Str((*v).to_owned()), d);
    }
    option.set_help(help);
    option
}

/// Add `theme`, `box_shape`, `branch_shape`, `growth`, `monochrome`, `portraits`, and the tiling options `overlap` and `assembly`, to `menu`; `growth` defaults to the theme's, which is `direction` unless the theme has its own.
pub fn add_chart_style_options(menu: &mut Menu, direction: Direction) {
    menu.add_option(
        CATEGORY,
        "theme",
        choice(
            "Theme",
            "The look of the chart",
            "classique",
            &[
                ("classique", "Classique Saga"),
                ("moderne", "Moderne"),
                ("medaillons", "Médaillons"),
                ("arbre-vivant", "Arbre vivant"),
                ("registre", "Registre"),
            ],
        ),
    );
    menu.add_option(
        CATEGORY,
        "box_shape",
        choice(
            "Box shape",
            "The outline of the boxes",
            "theme",
            &[
                ("theme", "The theme's"),
                ("rectangle", "Rectangle"),
                ("rounded", "Rounded rectangle"),
                ("pill", "Pill"),
                ("text", "Text only"),
                ("medallion", "Medallion"),
                ("leaf", "Leaf"),
                ("double", "Double rule"),
            ],
        ),
    );
    menu.add_option(
        CATEGORY,
        "branch_shape",
        choice(
            "Branch shape",
            "The lines between generations",
            "theme",
            &[
                ("theme", "The theme's"),
                ("straight", "Straight"),
                ("elbow", "Elbow"),
                ("rounded", "Rounded elbow"),
                ("curved", "Curved"),
                ("organic", "Organic"),
            ],
        ),
    );
    let report_growth = match direction {
        Direction::Right => "left to right",
        Direction::Left => "right to left",
        Direction::Up => "bottom to top",
        Direction::Down => "top to bottom",
    };
    menu.add_option(
        CATEGORY,
        "growth",
        choice(
            "Growth",
            &format!("The direction in which generations follow each other; the theme's is {report_growth} unless the theme has its own (Arbre vivant grows from bottom to top)"),
            "theme",
            &[
                ("theme", "The theme's"),
                ("right", "Left to right"),
                ("left", "Right to left"),
                ("up", "Bottom to top"),
                ("down", "Top to bottom"),
            ],
        ),
    );
    let mut mono = MenuOption::boolean("Black and white", false);
    mono.set_help("Draw without colours, for a black and white printer");
    menu.add_option(CATEGORY, "monochrome", mono);
    let mut portraits = MenuOption::boolean("Portraits", false);
    portraits.set_help("Show each person's first image, or the part of it their media reference marks, in their box");
    menu.add_option(CATEGORY, "portraits", portraits);
    let mut overlap = MenuOption::number(
        "Overlap of sheets (mm)",
        PyValue::Float(15.0),
        PyValue::Float(0.0),
        PyValue::Float(50.0),
        PyValue::Float(1.0),
    );
    overlap.set_help("When the chart is printed over several sheets, the strip two neighbouring sheets both print, to glue them");
    menu.add_option(CATEGORY, "overlap", overlap);
    let mut assembly = MenuOption::boolean("Assembly marks and plan", true);
    assembly.set_help("When the chart is printed over several sheets, crop marks, glue strips and labels on each sheet, and a first page with the assembly plan");
    menu.add_option(CATEGORY, "assembly", assembly);
}

/// The style options of the fan chart, which has no boxes or branches: `theme` (Éventail by default) and `monochrome`.
pub fn add_fan_style_options(menu: &mut Menu) {
    menu.add_option(
        CATEGORY,
        "theme",
        choice(
            "Theme",
            "The look of the chart",
            "eventail",
            &[
                ("eventail", "Éventail"),
                ("classique", "Classique Saga"),
                ("moderne", "Moderne"),
            ],
        ),
    );
    let mut mono = MenuOption::boolean("Black and white", false);
    mono.set_help("Draw without colours, for a black and white printer");
    menu.add_option(CATEGORY, "monochrome", mono);
}

fn str_value(menu: &Menu, name: &str) -> String {
    menu.get_option_by_name(name)
        .and_then(|o| o.get_value().as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The theme the options choose, with its shapes replaced by the chosen ones.
pub fn theme_of(menu: &Menu) -> Theme {
    let mut theme = match str_value(menu, "theme").as_str() {
        "moderne" => Theme::moderne(),
        "eventail" => Theme::eventail(),
        "medaillons" => Theme::medaillons(),
        "arbre-vivant" => Theme::arbre_vivant(),
        "registre" => Theme::registre(),
        _ => Theme::classique_saga(),
    };
    match str_value(menu, "box_shape").as_str() {
        "rectangle" => theme.box_shape = BoxShape::Rectangle,
        "rounded" => theme.box_shape = BoxShape::RoundedRectangle,
        "pill" => theme.box_shape = BoxShape::Pill,
        "text" => theme.box_shape = BoxShape::TextOnly,
        "medallion" => theme.box_shape = BoxShape::Medallion,
        "leaf" => theme.box_shape = BoxShape::Leaf,
        "double" => theme.box_shape = BoxShape::DoubleRule,
        _ => {}
    }
    match str_value(menu, "branch_shape").as_str() {
        "straight" => theme.branch_shape = BranchShape::Straight,
        "elbow" => theme.branch_shape = BranchShape::Elbow,
        "rounded" => theme.branch_shape = BranchShape::RoundedElbow,
        "curved" => theme.branch_shape = BranchShape::Curved,
        "organic" => theme.branch_shape = BranchShape::Organic,
        _ => {}
    }
    let mono = menu
        .get_option_by_name("monochrome")
        .is_some_and(|o| o.get_value().truth());
    if mono { theme.monochrome() } else { theme }
}

/// The direction of growth the options choose: the theme's own, or `default`, for "The theme's".
pub fn direction_of(menu: &Menu, default: Direction) -> Direction {
    match str_value(menu, "growth").as_str() {
        "right" => Direction::Right,
        "left" => Direction::Left,
        "up" => Direction::Up,
        "down" => Direction::Down,
        _ => theme_of(menu).growth.unwrap_or(default),
    }
}

/// The portrait of a person for a chart, when the `portraits` option is set: the first of their media that is an image, cut to the region of its reference. `image_of` reads a media file from its path as the media stores it.
pub fn portrait(
    database: &dyn saga_calc::dbread::ReadDb,
    menu: &Menu,
    handle: Option<&str>,
    image_of: &dyn Fn(&str) -> Option<saga_chart::scene::Image>,
) -> Option<saga_chart::scene::Image> {
    let on = menu
        .get_option_by_name("portraits")
        .is_some_and(|o| o.get_value().truth());
    if !on {
        return None;
    }
    let person = database.get_person_from_handle(handle?).ok()?;
    let media_ref = person.media_list.first()?;
    let media = database
        .get_media_from_handle(media_ref.r#ref.as_deref()?)
        .ok()?;
    if !media.get_mime_type().starts_with("image") {
        return None;
    }
    let mut image = image_of(media.get_path())?;
    image.region = media_ref.get_rectangle();
    Some(image)
}

/// Give each person box of `chart` its [`portrait`]; `handles` are the boxes' people, in the order of the boxes.
pub fn add_portraits<'a>(
    chart: &mut saga_chart::tree::TreeChart,
    handles: impl Iterator<Item = Option<&'a str>>,
    database: &dyn saga_calc::dbread::ReadDb,
    menu: &Menu,
    image_of: &dyn Fn(&str) -> Option<saga_chart::scene::Image>,
) {
    for (b, handle) in chart.boxes.iter_mut().zip(handles) {
        if matches!(b.kind, saga_chart::tree::BoxKind::Person(_)) {
            b.image = portrait(database, menu, handle, image_of);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        let mut menu = Menu::new();
        add_chart_style_options(&mut menu, Direction::Right);
        menu
    }

    #[test]
    fn the_themes_and_their_shapes() {
        let mut menu = menu();
        for (id, shape) in [
            ("medaillons", BoxShape::Medallion),
            ("arbre-vivant", BoxShape::Leaf),
            ("registre", BoxShape::DoubleRule),
        ] {
            menu.set_value("theme", PyValue::Str(id.to_owned()));
            let theme = theme_of(&menu);
            assert_eq!((theme.id, theme.box_shape), (id, shape));
        }
        menu.set_value("branch_shape", PyValue::Str("organic".to_owned()));
        menu.set_value("box_shape", PyValue::Str("double".to_owned()));
        menu.set_value("monochrome", PyValue::Bool(true));
        let theme = theme_of(&menu);
        assert_eq!(theme.branch_shape, BranchShape::Organic);
        assert_eq!(theme.box_shape, BoxShape::DoubleRule);
        assert!(theme.mono);
    }

    #[test]
    fn growth_follows_the_theme_unless_chosen() {
        let mut menu = menu();
        assert_eq!(str_value(&menu, "growth"), "theme");
        assert_eq!(direction_of(&menu, Direction::Right), Direction::Right);
        menu.set_value("theme", PyValue::Str("arbre-vivant".to_owned()));
        assert_eq!(direction_of(&menu, Direction::Right), Direction::Up);
        menu.set_value("growth", PyValue::Str("left".to_owned()));
        assert_eq!(direction_of(&menu, Direction::Right), Direction::Left);
    }
}
