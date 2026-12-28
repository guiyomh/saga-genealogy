//! The panels of what is shown and of what is entered.

use gpui::prelude::*;
use gpui::{AnyElement, Context, div};
use saga_model::SagaType;

use crate::i18n::tr;
use crate::preferences::components::form::{check, choices, heading, hint, input_row, row};
use crate::preferences::formats::{calendars, numbered};
use crate::preferences::panels::{
    AGE_PRECISIONS, ID_FORMATS, LEAP_DAYS, LIMITS, Panel, RESEARCHER, STATUS_BARS, SURNAME_STYLES,
    TEXTS,
};
use crate::preferences::settings::{date_format, get_bool, get_int};
use crate::preferences::view::Preferences;

impl Preferences {
    pub(super) fn render_data(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let names: Vec<(i64, String)> = {
            let nd = saga_calc::display_name::displayer();
            nd.get_name_format(false, false, true)
                .into_iter()
                .map(|(num, name, _, _)| (num, name))
                .collect()
        };
        let name_format = get_int("preferences.name-format");
        let name_items = names
            .iter()
            .map(|(num, name)| (name.clone(), *num == name_format))
            .collect();
        let nums: Vec<i64> = names.iter().map(|(n, _)| *n).collect();
        let preview = self.tree.as_ref().and_then(|t| t.home.clone());
        let dates = saga_date::datehandler::get_date_formats(saga_i18n::glocale().as_ref());
        let date_format = date_format().unwrap_or_default();
        let today = saga_date::datehandler::display(&saga_date::date::Date::from_ymd(1867, 4, 22));
        let places: Vec<String> = saga_calc::display_place::displayer()
            .get_formats()
            .iter()
            .map(|f| f.name.clone())
            .collect();
        let place_format = get_int("preferences.place-format") as usize;
        let pat = get_bool("preferences.patronimic-surname");
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Display Options")))
            .child(row(
                tr("Name format"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-name-format",
                        name_items,
                        cx,
                        move |this, i, cx| this.set_name_format(nums[i], cx),
                    ))
                    .when_some(preview, |d, (_, name)| {
                        d.child(hint(format!("{} : {name}", tr("Home person"))))
                    })
                    .when(self.tree.is_some(), |d| {
                        d.child(
                            crate::ui::form::link("pref-name-edit", format!("{}…", tr("Edit")))
                                .debug_selector(|| "pref-name-edit".to_owned())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_name_editor(window, cx)
                                })),
                        )
                    })
                    .children(self.render_name_editor(cx))
                    .child(
                        check(
                            "pref-pat-surname".into(),
                            tr("Consider single pa/matronymic as surname"),
                            pat,
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.set_pat_as_surname(!pat, cx)),
                        ),
                    ),
            ))
            .child(row(
                tr("Date format"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-date-format",
                        dates
                            .into_iter()
                            .enumerate()
                            .map(|(i, name)| (name, i == date_format))
                            .collect(),
                        cx,
                        |this, i, cx| this.set_date_format(i, cx),
                    ))
                    .child(hint(today)),
            ))
            .child(row(
                tr("Place format"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-place-format",
                        places
                            .into_iter()
                            .enumerate()
                            .map(|(i, name)| (name, i == place_format))
                            .collect(),
                        cx,
                        |this, i, cx| this.set_place_format(i, cx),
                    ))
                    .child(
                        crate::ui::form::link("pref-place-edit", format!("{}…", tr("Edit")))
                            .debug_selector(|| "pref-place-edit".to_owned())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_place_editor(window, cx)
                            })),
                    )
                    .children(self.render_place_editor(cx)),
            ))
            .child(row(
                tr("Coordinates format"),
                choices(
                    "pref-coord-format",
                    saga_reports::report::stdoptions::coord_formats_desc()
                        .into_iter()
                        .enumerate()
                        .map(|(i, text)| (text, i as i64 == get_int("preferences.coord-format")))
                        .collect(),
                    cx,
                    |this, i, cx| this.set_number("preferences.coord-format", i as i64, cx),
                ),
            ))
            .child(row(
                tr("Age display precision"),
                choices(
                    "pref-age-precision",
                    numbered(
                        &AGE_PRECISIONS,
                        get_int("preferences.age-display-precision") - 1,
                    ),
                    cx,
                    |this, i, cx| {
                        this.set_number("preferences.age-display-precision", i as i64 + 1, cx)
                    },
                ),
            ))
            .child(row(
                tr("Calendar on reports"),
                choices(
                    "pref-calendar-report",
                    calendars("preferences.calendar-format-report"),
                    cx,
                    |this, i, cx| {
                        this.set_number("preferences.calendar-format-report", i as i64, cx)
                    },
                ),
            ))
            .child(row(
                tr("Show leap day anniversaries"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-february-29",
                        numbered(&LEAP_DAYS, get_int("preferences.february-29")),
                        cx,
                        |this, i, cx| this.set_number("preferences.february-29", i as i64, cx),
                    ))
                    .child(hint(tr("For non leap years, anniversaries are displayed on either February 28, March 1 or not at all in Gregorian calendars"))),
            ))
            .child(row(
                tr("Status bar"),
                choices(
                    "pref-statusbar",
                    numbered(
                        &STATUS_BARS,
                        i64::from(get_int("interface.statusbar") > 1),
                    ),
                    cx,
                    |this, i, cx| this.set_number("interface.statusbar", 2 * i as i64, cx),
                ),
            ))
            .into_any_element()
    }

    /// "Input Options" of Gramps' data panel: what Saga proposes when something new is entered.
    pub(super) fn render_input(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let guessing = get_int("behavior.surname-guessing") as usize;
        let relation = saga_model::config::family_relation_type();
        let relations = [0, 1, 2, 3].map(|code| {
            (
                saga_model::familyreltype::FamilyRelType::from_value(code).to_string(),
                code == relation,
            )
        });
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Input Options")))
            .child(row(
                tr("Calendar on input"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-calendar-input",
                        calendars("preferences.calendar-format-input"),
                        cx,
                        |this, i, cx| {
                            this.set_number("preferences.calendar-format-input", i as i64, cx)
                        },
                    ))
                    .child(hint(tr(
                        "For the new dates; a date already entered keeps its calendar.",
                    ))),
            ))
            .child(row(
                tr("Surname guessing"),
                choices(
                    "pref-surname-guessing",
                    SURNAME_STYLES
                        .iter()
                        .enumerate()
                        .map(|(i, s)| (tr(s), i == guessing))
                        .collect(),
                    cx,
                    |this, i, cx| this.set_surname_guessing(i, cx),
                ),
            ))
            .child(row(
                tr("Default family relationship"),
                choices(
                    "pref-family-relation",
                    relations.to_vec(),
                    cx,
                    |this, i, cx| this.set_family_relation(i as i32, cx),
                ),
            ))
            .into_any_element()
    }

    pub(super) fn render_fields(&mut self, panel: Panel) -> AnyElement {
        let (title, list, width): (String, &[(&str, &str)], f32) = match panel {
            Panel::Limits => (tr("Calculation limits"), &LIMITS, 120.),
            Panel::IdFormats => (tr("ID Formats"), &ID_FORMATS, 200.),
            Panel::Text => (tr("Conditional Text Replacements"), &TEXTS, 320.),
            _ => (tr("Researcher"), &RESEARCHER, 420.),
        };
        let mut body = div().flex().flex_col().child(heading(title));
        for (label, key) in list {
            body = body.child(input_row(label, self.field(key), width));
        }
        if panel == Panel::IdFormats {
            body = body.child(hint(tr(
                "The formats apply to the open tree at once, to the IDs given from now on.",
            )));
        }
        body.into_any_element()
    }
}
