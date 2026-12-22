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

/// Add `theme`, `box_shape`, `branch_shape`, `growth`, `monochrome`, and the tiling options `overlap` and `assembly`, to `menu`; `growth` defaults to `direction`.
pub fn add_chart_style_options(menu: &mut Menu, direction: Direction) {
    menu.add_option(
        CATEGORY,
        "theme",
        choice(
            "Theme",
            "The look of the chart",
            "classique",
            &[("classique", "Classique Saga"), ("moderne", "Moderne")],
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
            ],
        ),
    );
    let growth = match direction {
        Direction::Right => "right",
        Direction::Left => "left",
        Direction::Up => "up",
        Direction::Down => "down",
    };
    menu.add_option(
        CATEGORY,
        "growth",
        choice(
            "Growth",
            "The direction in which generations follow each other",
            growth,
            &[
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
        _ => Theme::classique_saga(),
    };
    match str_value(menu, "box_shape").as_str() {
        "rectangle" => theme.box_shape = BoxShape::Rectangle,
        "rounded" => theme.box_shape = BoxShape::RoundedRectangle,
        "pill" => theme.box_shape = BoxShape::Pill,
        "text" => theme.box_shape = BoxShape::TextOnly,
        _ => {}
    }
    match str_value(menu, "branch_shape").as_str() {
        "straight" => theme.branch_shape = BranchShape::Straight,
        "elbow" => theme.branch_shape = BranchShape::Elbow,
        "rounded" => theme.branch_shape = BranchShape::RoundedElbow,
        "curved" => theme.branch_shape = BranchShape::Curved,
        _ => {}
    }
    let mono = menu
        .get_option_by_name("monochrome")
        .is_some_and(|o| o.get_value().truth());
    if mono { theme.monochrome() } else { theme }
}

/// The direction of growth the options choose.
pub fn direction_of(menu: &Menu, default: Direction) -> Direction {
    match str_value(menu, "growth").as_str() {
        "right" => Direction::Right,
        "left" => Direction::Left,
        "up" => Direction::Up,
        "down" => Direction::Down,
        _ => default,
    }
}
