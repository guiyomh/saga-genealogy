//! Port of gramps/plugins/drawreport/fanchart.py: the fan chart (`fan_chart`).
//!
//! The selection and content are Gramps': the ancestors (`apply_filter`), the text of each wedge (`get_info`), the title, which wedges are drawn (`draw_empty`), and the angles of the wedges and of their text (`write_report`, `draw_circular`, `draw_radial`, with `flip_text` and `radial`), recorded as [`Fan`]. The drawing is Saga's (`port/notes.md`, M8): [`chart`] turns the fan into a `saga_chart` fan chart, whose text is sized with the real fonts rather than by `get_optimized_style_sheet`, whose rings have Saga's widths, and whose colours come from the style chosen (`saga_chart::fan::FanStyle`). The light of each person's civil status is Saga's addition.

use saga_calc::dbread::ReadDb;
use saga_calc::pyvalue::PyValue;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_chart::fan::{FanChart, LineRole, TextFlow, Wedge};
use saga_chart::style::Accent;
use saga_date::date::{Calendar, Date};
use saga_model::person::Person;
use saga_model::surnamebase::SurnameBase;

use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark};
use crate::docgen::{
    FONT_SANS_SERIF, FontStyle, GraphicsStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet,
};
use crate::drawreport::ancestortree::{report_error, value_of};
use crate::drawreport::chartstyle::{CivilLights, fan_style_of};
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::get_person_mark;
use crate::tr;

pub const FULL_CIRCLE: i64 = 0;
pub const HALF_CIRCLE: i64 = 1;
pub const QUAR_CIRCLE: i64 = 2;
pub const OVERHANG: i64 = 3;

pub const BACKGROUND_WHITE: i64 = 0;
pub const BACKGROUND_GEN: i64 = 1;

pub const RADIAL_UPRIGHT: i64 = 0;
pub const RADIAL_ROUNDABOUT: i64 = 1;

/// `FanChartOptions.max_generations`.
const MAX_GENERATIONS: i64 = 11;

/// `background_colors` of `make_default_style`.
const BACKGROUND_COLORS: [(u8, u8, u8); 11] = [
    (255, 63, 0),
    (255, 175, 15),
    (255, 223, 87),
    (255, 255, 111),
    (159, 255, 159),
    (111, 215, 255),
    (79, 151, 255),
    (231, 23, 255),
    (231, 23, 221),
    (210, 170, 124),
    (189, 153, 112),
];

/// `FanChartOptions`.
pub struct FanChartOptions;

fn enumerated(label: &str, value: i64, items: &[(i64, String)], help: &str) -> MenuOption {
    let mut option = MenuOption::enumerated_list(label, PyValue::Int(value));
    for (v, d) in items {
        option.add_item(PyValue::Int(*v), d);
    }
    option.set_help(help);
    option
}

impl OptionsClass for FanChartOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category_name, "pid", pid);

        let mut max_gen = MenuOption::number(
            &tr("Generations"),
            PyValue::Int(5),
            PyValue::Int(1),
            PyValue::Int(MAX_GENERATIONS),
            PyValue::Int(1),
        );
        max_gen.set_help(&tr("The number of generations to include in the report"));
        menu.add_option(&category_name, "maxgen", max_gen);

        let circle = enumerated(
            &tr("Type of graph"),
            HALF_CIRCLE,
            &[
                (FULL_CIRCLE, tr("full circle")),
                (HALF_CIRCLE, tr("half circle")),
                (OVERHANG, tr("overhang")),
                (QUAR_CIRCLE, tr("quarter circle")),
            ],
            &tr(
                "The form of the graph: full circle, half circle, half circle with overhang or quarter circle.",
            ),
        );
        menu.add_option(&category_name, "circle", circle);

        let background = enumerated(
            &tr("Background color"),
            BACKGROUND_GEN,
            &[
                (BACKGROUND_WHITE, tr("white")),
                (BACKGROUND_GEN, tr("generation dependent")),
            ],
            &tr("Background color is either white or generation dependent"),
        );
        menu.add_option(&category_name, "background", background);

        let radial = enumerated(
            &tr("Orientation of radial texts"),
            RADIAL_UPRIGHT,
            &[
                (RADIAL_UPRIGHT, tr("upright")),
                (RADIAL_ROUNDABOUT, tr("roundabout")),
            ],
            &tr("Print radial texts upright or roundabout"),
        );
        menu.add_option(&category_name, "radial", radial);

        let mut draw_empty = MenuOption::boolean(&tr("Draw empty boxes"), true);
        draw_empty.set_help(&tr("Draw the background although there is no information"));
        menu.add_option(&category_name, "draw_empty", draw_empty);

        let mut same_style =
            MenuOption::boolean(&tr("Use one font style for all generations"), true);
        same_style.set_help(&tr(
            "You can customize font and color for each generation in the style editor",
        ));
        menu.add_option(&category_name, "same_style", same_style);

        let mut flip_text = MenuOption::boolean(
            &tr("Flip names that are on the bottom half of the fan"),
            true,
        );
        flip_text.set_help(&tr(
            "Flip names for generations 2, 3 and 4 i.e. those found in circles",
        ));
        menu.add_option(&category_name, "flip_text", flip_text);

        let mut exclude_title = MenuOption::boolean(&tr("Exclude the title of the chart"), false);
        exclude_title.set_help(&tr("Exclude the title to make more room for the chart"));
        menu.add_option(&category_name, "exclude_title", exclude_title);

        let category_name = tr("Report Options (2)");
        stdoptions::add_private_data_option(menu, &category_name, true);
        stdoptions::add_living_people_option(
            menu,
            &category_name,
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_localization_option(menu, &category_name);

        crate::drawreport::chartstyle::add_fan_style_options(menu);
    }

    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let mut f_style = FontStyle::new();
        f_style.set_size(18.0);
        f_style.set_bold(1);
        f_style.set_type_face(FONT_SANS_SERIF);
        let mut p_style = ParagraphStyle::new();
        p_style.set_font(&f_style);
        p_style.set_alignment(PARA_ALIGN_CENTER);
        p_style.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("FC-Title", &p_style);

        let mut f_style = FontStyle::new();
        f_style.set_size(9.0);
        f_style.set_type_face(FONT_SANS_SERIF);
        let mut p_style = ParagraphStyle::new();
        p_style.set_font(&f_style);
        p_style.set_alignment(PARA_ALIGN_CENTER);
        p_style.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("FC-Text", &p_style);

        for i in 0..MAX_GENERATIONS {
            let mut f_style = FontStyle::new();
            f_style.set_size(9.0);
            f_style.set_type_face(FONT_SANS_SERIF);
            let mut p_style = ParagraphStyle::new();
            p_style.set_font(&f_style);
            p_style.set_alignment(PARA_ALIGN_CENTER);
            p_style.set_description(
                &tr("The style used for the text display of generation \"%d\"").replacen(
                    "%d",
                    &i.to_string(),
                    1,
                ),
            );
            default_style.add_paragraph_style(&format!("FC-Text{i:02}"), &p_style);
        }

        let mut g_style = GraphicsStyle::new();
        g_style.set_paragraph_style("FC-Title");
        default_style.add_draw_style("FC-Graphic-title", &g_style);

        for (i, color) in BACKGROUND_COLORS.iter().enumerate() {
            let mut g_style = GraphicsStyle::new();
            g_style.set_paragraph_style(&format!("FC-Text{i:02}"));
            g_style.set_fill_color(*color);
            default_style.add_draw_style(&format!("FC-Graphic{i:02}"), &g_style);
        }
    }
}

/// A wedge of the fan, in the order Gramps draws them: generation by generation, from the father's side.
#[derive(Debug, Clone, PartialEq)]
pub struct FanWedge {
    pub generation: usize,
    /// The index in `self.map`: `2^generation - 1` for the first wedge of a generation.
    pub index: usize,
    /// The graphics style, `FC-GraphicNN`.
    pub style: String,
    /// The person, `None` for an empty wedge.
    pub handle: Option<String>,
    /// The person's gender, for the colours.
    pub accent: Accent,
    /// The lines of text (`self.text[index]`), empty for an empty wedge.
    pub text: Vec<String>,
    pub mark: Option<IndexMark>,
    /// Whether Gramps draws the wedge: it has a person, or `draw_empty`.
    pub drawn: bool,
    /// The angles of the wedge, in degrees clockwise from the x axis.
    pub start: f64,
    pub end: f64,
    /// The radii of the wedge, in Gramps' `block_size` units.
    pub inner: f64,
    pub outer: f64,
    /// The angle of the text (`rotate_text`).
    pub text_angle: f64,
    /// Whether the text is in a ring of `draw_circular`, and the centre person of a full circle, whose text Gramps puts on the centre.
    pub circular: bool,
    pub centred: bool,
}

/// What `FanChart.write_report` draws, without its coordinates: the title and its index mark, and the wedges.
#[derive(Debug, Clone, PartialEq)]
pub struct Fan {
    pub title: Option<(String, IndexMark)>,
    pub max_generations: usize,
    pub wedges: Vec<FanWedge>,
}

/// `get_info(person_handle, generation)`: the lines of a wedge.
fn get_info(
    database: &dyn ReadDb,
    locale: &ReportLocale,
    circle: i64,
    person_handle: &str,
    generation: usize,
) -> Result<Vec<String>, ReportError> {
    let person = database
        .get_person_from_handle(person_handle)
        .map_err(report_error)?;
    let p_pn = person.get_primary_name();
    let calendar = saga_calc::config::config()
        .get("preferences.calendar-format-report")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let calendar = Calendar::ALL
        .get(calendar as usize)
        .copied()
        .unwrap_or_default();
    // `self._get_date(Date(date.to_calendar(self.calendar).get_year()))`, with a `*` when the event is a fallback; Gramps' test `bth == 0` compares a string with 0, and never holds.
    let year_of = |date: &Date, is_regular: bool| {
        let mut converted = date.clone();
        converted.convert_calendar(calendar, true);
        let mut text = locale.get_date(&Date::from_year(converted.get_year()));
        if !is_regular {
            text.push('*');
        }
        text
    };
    let bth = match get_birth_or_fallback(database, &person, None).map_err(report_error)? {
        Some(birth) => year_of(&birth.event.date, birth.event.get_type().is_birth()),
        None => String::new(),
    };
    let dth = match get_death_or_fallback(database, &person, None).map_err(report_error)? {
        Some(death) => year_of(&death.event.date, death.event.get_type().is_death()),
        None => String::new(),
    };
    let val = match (bth.is_empty(), dth.is_empty()) {
        (false, false) => format!("{bth} - {dth}"),
        (false, true) => format!("* {bth}"),
        (true, false) => format!("+ {dth}"),
        (true, true) => String::new(),
    };
    let first = p_pn.get_first_name().to_owned();
    let surname = p_pn.get_surname();
    let name = if !first.is_empty() && !surname.is_empty() {
        format!("{first} {surname}")
    } else {
        format!("{first}{surname}")
    };
    let joined = || {
        if !name.is_empty() && !val.is_empty() {
            format!("{name}{}{val}", locale.tr(", "))
        } else {
            format!("{name}{val}")
        }
    };
    let quarter = !matches!(circle, FULL_CIRCLE | HALF_CIRCLE | OVERHANG);
    Ok(match generation {
        g if g > 7 => vec![joined()],
        7 if quarter => vec![joined()],
        7 => vec![name.clone(), val.clone()],
        6 if quarter => vec![name.clone(), val.clone()],
        _ => vec![first, surname, val],
    })
}

/// `get_radial_radius(size, generation, circle)`, in `size` units.
fn radial_radius(generation: usize, circle: i64) -> (f64, f64) {
    let g = generation as f64;
    match circle {
        FULL_CIRCLE => (g * 2.0 - 5.0, g * 2.0 - 3.0),
        HALF_CIRCLE | OVERHANG => (g * 2.0 - 3.0, g * 2.0 - 1.0),
        _ => (g * 2.0 - 2.0, g * 2.0),
    }
}

/// `FanChart.__init__`, `apply_filter` and `write_report`, up to the drawing: the ancestors, the text of each wedge, the title and the angles. `usable` is the usable width and height of the page in centimetres (the overhang depends on them); `two_line_title` says whether the title is too wide for one line, which Gramps measures with its own metrics.
pub fn make_fan(
    database: &dyn ReadDb,
    menu: &Menu,
    locale: &ReportLocale,
    usable: (f64, f64),
    two_line_title: &dyn Fn(&str) -> bool,
) -> Result<Fan, ReportError> {
    let get_int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
    let max_generations = get_int("maxgen").max(0) as usize;
    let circle = get_int("circle");
    let radial = get_int("radial");
    let draw_empty = value_of(menu, "draw_empty").truth();
    let flip_text = value_of(menu, "flip_text").truth();
    let exclude_title = value_of(menu, "exclude_title").truth();
    let pid = value_of(menu, "pid").py_str();
    let center = database
        .get_person_from_saga_id(&pid)
        .map_err(report_error)?
        .ok_or_else(|| {
            ReportError::new(
                &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
                "",
            )
        })?;

    // `apply_filter`: index 1 is the centre person, 2i and 2i+1 the parents of i.
    let slots = 1usize << max_generations;
    let mut map: Vec<Option<String>> = vec![None; slots];
    let mut text: Vec<Vec<String>> = vec![Vec::new(); slots];
    let mut stack = vec![(center.handle.clone().unwrap_or_default(), 1usize)];
    // Depth first, father before mother, as Gramps recurses.
    while let Some((handle, index)) = stack.pop() {
        if handle.is_empty() || index >= slots {
            continue;
        }
        map[index - 1] = Some(handle.clone());
        text[index - 1] = get_info(database, locale, circle, &handle, index.ilog2() as usize)?;
        let person = database
            .get_person_from_handle(&handle)
            .map_err(report_error)?;
        if let Some(family_handle) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
        {
            let family = database
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;
            let mother = family.get_mother_handle().cloned().unwrap_or_default();
            let father = family.get_father_handle().cloned().unwrap_or_default();
            stack.push((mother, index * 2 + 1));
            stack.push((father, index * 2));
        }
    }

    let p_rn = center.get_primary_name().get_regular_name();
    let (usable_width, usable_height) = usable;
    let mut chart_height = usable_height;
    let title = if exclude_title {
        None
    } else {
        let fill = |template: &str| {
            template
                .replacen("%(generations)d", &max_generations.to_string(), 1)
                .replacen("%(person)s", &p_rn, 1)
        };
        let mut title = fill(&locale.tr("%(generations)d Generation Fan Chart for %(person)s"));
        let mut title_nb_lines = 1.0;
        if two_line_title(&title) {
            title = fill(&locale.tr("%(generations)d Generation Fan Chart for\n%(person)s"));
            title_nb_lines = 2.0;
        }
        // The title's height, `pt2cm(18) * lines * 1.5`, before Gramps shrinks the title to the page.
        chart_height -= crate::report::utils::pt2cm(18.0) * title_nb_lines * 1.5;
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        Some((title, mark))
    };

    let (max_angle, start_angle, max_circular) = match circle {
        FULL_CIRCLE => (360.0, 90.0, 5),
        HALF_CIRCLE => (180.0, 180.0, 3),
        OVERHANG => {
            let overhang_angle = if chart_height < usable_width && chart_height > usable_width / 2.0
            {
                let radius = usable_width / 2.0;
                ((chart_height - radius) / radius).asin().to_degrees()
            } else {
                25.0
            };
            (180.0 + 2.0 * overhang_angle, 180.0 - overhang_angle, 3)
        }
        _ => (90.0, 270.0, 2),
    };

    let mut wedges = Vec::new();
    let mut wedge = |generation: usize,
                     index: usize,
                     start: f64,
                     end: f64,
                     (inner, outer): (f64, f64),
                     text_angle: f64,
                     circular: bool|
     -> Result<(), ReportError> {
        let handle = map[index].clone();
        let (mut mark, mut accent) = (None, Accent::Unknown);
        if let Some(h) = &handle {
            let person = database.get_person_from_handle(h).map_err(report_error)?;
            mark = get_person_mark(database, Some(&person)).map_err(report_error)?;
            accent = match person.gender {
                Person::MALE => Accent::Male,
                Person::FEMALE => Accent::Female,
                _ => Accent::Unknown,
            };
        }
        wedges.push(FanWedge {
            generation,
            index,
            style: format!("FC-Graphic{generation:02}"),
            drawn: handle.is_some() || draw_empty,
            text: if handle.is_some() {
                text[index].clone()
            } else {
                Vec::new()
            },
            handle,
            accent,
            mark,
            start,
            end,
            inner,
            outer,
            text_angle,
            circular,
            centred: circular && generation == 0 && circle == FULL_CIRCLE,
        });
        Ok(())
    };

    // `draw_circular`.
    for generation in 0..max_circular.min(max_generations) {
        let segments = 1usize << generation;
        let delta = max_angle / segments as f64;
        let mut end_angle = start_angle;
        let mut text_angle = start_angle - 270.0 + delta / 2.0;
        let radii = (generation as f64, generation as f64 + 1.0);
        for index in segments - 1..2 * segments - 1 {
            let start = end_angle;
            end_angle = start + delta;
            let flip =
                flip_text && generation >= 2 && (start >= 360.0 || (90.0..180.0).contains(&start));
            let angle = if flip { text_angle + 180.0 } else { text_angle };
            wedge(generation, index, start, end_angle, radii, angle, true)?;
            text_angle += delta;
        }
    }
    // `draw_radial`.
    for generation in max_circular..max_generations {
        let segments = 1usize << generation;
        let delta = max_angle / segments as f64;
        let mut end_angle = start_angle;
        let mut text_angle = start_angle - delta / 2.0;
        let radii = radial_radius(generation, circle);
        for index in segments - 1..2 * segments - 1 {
            let start = end_angle;
            end_angle = start + delta;
            text_angle += delta;
            let upright = radial == RADIAL_UPRIGHT && (90.0..270.0).contains(&start);
            let angle = if upright {
                text_angle + 180.0
            } else {
                text_angle
            };
            wedge(generation, index, start, end_angle, radii, angle, false)?;
        }
    }

    Ok(Fan {
        title,
        max_generations,
        wedges,
    })
}

/// The widths of the rings Saga draws, in place of Gramps' radii, which give every ring of radial text twice the width of the inner rings and leave these too small for their names: a little wider for text along the radius, more where a person's text is on one line.
fn ring_edges(fan: &Fan) -> Vec<f32> {
    let mut edges = vec![0.0; fan.max_generations + 1];
    for generation in 0..fan.max_generations {
        let mut wedges = fan
            .wedges
            .iter()
            .filter(|w| w.generation == generation)
            .peekable();
        let radial = wedges.peek().is_some_and(|w| !w.circular);
        let one_line = generation > 5 && !wedges.any(|w| w.text.len() > 1);
        edges[generation + 1] = edges[generation]
            + match (radial, one_line) {
                (false, _) => 1.0,
                (true, false) => 1.3,
                (true, true) => 1.7,
            };
    }
    edges
}

/// What each line of a wedge says: `get_info` writes a given name, a surname and the years, then on the outer rings the full name and the years, then all on one line.
fn roles(lines: &[String]) -> Vec<(String, LineRole)> {
    let roles: &[LineRole] = match lines.len() {
        1 => &[LineRole::Name],
        2 => &[LineRole::Surname, LineRole::Dates],
        _ => &[LineRole::Name, LineRole::Surname, LineRole::Dates],
    };
    lines.iter().cloned().zip(roles.iter().copied()).collect()
}

/// The chart Saga draws, in the style the options choose: its wedges coloured, or white with coloured outlines (Gramps' "Background color"), the text as Gramps turns it, and the lights with their legend when they are asked for.
pub fn chart(fan: &Fan, menu: &Menu, lights: Option<&CivilLights>) -> FanChart {
    let edges = ring_edges(fan);
    let wedges: Vec<Wedge> = fan
        .wedges
        .iter()
        .map(|w| Wedge {
            id: w.handle.clone().unwrap_or_default(),
            ring: w.generation,
            place: w.index + 1 - (1 << w.generation),
            inner: edges[w.generation],
            outer: edges[w.generation + 1],
            start: w.start as f32,
            end: w.end as f32,
            drawn: w.drawn,
            accent: w.accent,
            lines: roles(&w.text),
            flow: if w.centred {
                TextFlow::Centre
            } else if w.circular {
                TextFlow::Circular
            } else {
                TextFlow::Radial
            },
            rotation: w.text_angle as f32,
            light: lights
                .zip(w.handle.as_deref())
                .and_then(|(l, h)| l.of_handle(h)),
        })
        .collect();
    FanChart {
        wedges,
        title: fan.title.as_ref().map(|(t, _)| t.clone()),
        style: fan_style_of(menu),
        white: value_of(menu, "background").as_int() == Some(BACKGROUND_WHITE),
        empty: None,
        legend: lights.map(|l| l.legend.clone()),
    }
}

/// `FanChart(database, options, user)` then `write_report`, up to the drawing: the report's locale (`trans`), its database behind the privacy and living proxies, and the fan. `usable` is the page's usable width and height in centimetres; `two_line_title` says whether a title is too wide for one line. Gramps also puts the database behind a `CacheProxyDb`, which changes nothing it reads.
pub fn run(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[saga_calc::display_name::NameFormat],
    usable: (f64, f64),
    two_line_title: &dyn Fn(&str) -> bool,
) -> Result<Fan, ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        let locale = base.locale.as_ref().expect("set above");
        make_fan(db, menu, locale, usable, two_line_title)
    })
}
