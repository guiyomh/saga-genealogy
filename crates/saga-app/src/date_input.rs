//! The date field of the editors, drawn after Gramps' date editor (gramps/gui/editors/editdate.py, `EditDate`): a menu for the kind of date, the calendar, then the day, a menu of the calendar's months and the year, twice for a compound date, and the date as the displayer writes it. Changing the calendar converts the date, as `EditDate.switch_calendar` does.
//!
//! The kinds the menu offers are the user's (see `port/notes.md`, M7): "Maybe" is a regular date of estimated quality, "From an age" one of calculated quality, and "Or" and "Between" are both Gramps' range. The span, "from" and "to" dates and text-only dates are kept: their kind is offered only when the date has it.

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, anchored, deferred, div,
    prelude::FluentBuilder, px, rgb, svg,
};
use gpui_component::input::{Input, InputState};
use saga_date::date::{Calendar, Date, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs};
use saga_date::datestrings::DateStrings;

use crate::editor::{text_input, value};
use crate::i18n::tr;
use crate::theme;

/// The kind of a date, as the menu offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Exact,
    About,
    Maybe,
    Before,
    After,
    Or,
    Between,
    FromAge,
    /// Gramps' span ("from … to …"), "from" and "to" dates: kept, offered only when the date has them.
    Span,
    From,
    To,
    /// A date Gramps keeps as text.
    Text,
}

impl Kind {
    /// The kinds the menu always offers, in its order.
    pub const OFFERED: [Kind; 8] = [
        Kind::Exact,
        Kind::About,
        Kind::Maybe,
        Kind::Before,
        Kind::After,
        Kind::Or,
        Kind::Between,
        Kind::FromAge,
    ];

    /// The kind of a date; a range is "Between".
    pub fn of(date: &Date) -> Kind {
        match date.get_modifier() {
            Modifier::None => match date.get_quality() {
                Quality::Estimated => Kind::Maybe,
                Quality::Calculated => Kind::FromAge,
                Quality::None => Kind::Exact,
            },
            Modifier::About => Kind::About,
            Modifier::Before => Kind::Before,
            Modifier::After => Kind::After,
            Modifier::Range => Kind::Between,
            Modifier::Span => Kind::Span,
            Modifier::From => Kind::From,
            Modifier::To => Kind::To,
            Modifier::TextOnly => Kind::Text,
        }
    }

    pub fn label(self) -> String {
        match self {
            Kind::Exact => tr("Exact"),
            Kind::About => tr("About"),
            Kind::Maybe => tr("Maybe"),
            Kind::Before => tr("Before"),
            Kind::After => tr("After"),
            Kind::Or => tr("Or"),
            Kind::Between => tr("Between"),
            Kind::FromAge => tr("From an age"),
            Kind::Span => tr("From … to …"),
            Kind::From => tr("From"),
            Kind::To => tr("To"),
            Kind::Text => tr("Text only"),
        }
    }

    pub fn modifier(self) -> Modifier {
        match self {
            Kind::Exact | Kind::Maybe | Kind::FromAge => Modifier::None,
            Kind::About => Modifier::About,
            Kind::Before => Modifier::Before,
            Kind::After => Modifier::After,
            Kind::Or | Kind::Between => Modifier::Range,
            Kind::Span => Modifier::Span,
            Kind::From => Modifier::From,
            Kind::To => Modifier::To,
            Kind::Text => Modifier::TextOnly,
        }
    }

    /// The quality a kind chosen in the menu gives.
    pub fn quality(self) -> Quality {
        match self {
            Kind::Maybe => Quality::Estimated,
            Kind::FromAge => Quality::Calculated,
            _ => Quality::None,
        }
    }

    /// Whether the kind has a second date.
    pub fn compound(self) -> bool {
        matches!(self, Kind::Or | Kind::Between | Kind::Span)
    }

    /// The word between the two dates of a compound kind.
    pub fn joiner(self) -> String {
        match self {
            Kind::Or => tr("or"),
            Kind::Span => tr("to"),
            _ => tr("and"),
        }
    }
}

/// The calendars, in the order of `Date.CALENDARS`.
pub fn calendar_label(calendar: Calendar) -> String {
    calendar.ui_name(saga_i18n::glocale().as_ref())
}

/// The month names of a calendar, the first one empty ("no month"): `CAL_TO_MONTHS_NAMES` of editdate.py, with the long Gregorian names where Gramps has the short ones.
pub fn month_names(calendar: Calendar) -> Vec<String> {
    let strings = DateStrings::new(saga_i18n::glocale().as_ref());
    let list = match calendar {
        Calendar::Hebrew => &strings.hebrew,
        Calendar::French => &strings.french,
        Calendar::Persian => &strings.persian,
        Calendar::Islamic => &strings.islamic,
        Calendar::Gregorian | Calendar::Julian | Calendar::Swedish => &strings.long_months,
    };
    let mut names: Vec<String> = list.iter().map(ToString::to_string).collect();
    if names.first().is_none_or(|n| !n.is_empty()) {
        names.insert(0, String::new());
    }
    names
}

/// A date in words, whatever the display format: "19 frimaire an 13", "between 1750 and 1755", with its quality when it has one.
pub fn written(date: &Date) -> String {
    if date.get_modifier() == Modifier::TextOnly {
        return date.get_text().to_owned();
    }
    let calendar = date.get_calendar();
    let months = month_names(calendar);
    let part = |d: &Dmy| {
        let year = match (d.year, calendar) {
            (0, _) => String::new(),
            (y, Calendar::French) => tr("year %s").replace("%s", &y.to_string()),
            (y, _) => y.to_string(),
        };
        [
            number(d.day),
            months.get(d.month as usize).cloned().unwrap_or_default(),
            year,
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
    };
    let start = part(&date.get_start_date());
    let lower = |s: String| s.to_lowercase();
    let kind = Kind::of(date);
    let text = match date.get_modifier() {
        Modifier::None => start,
        Modifier::Range => format!(
            "{} {start} {} {}",
            lower(Kind::Between.label()),
            kind.joiner(),
            part(&date.get_stop_date())
        ),
        Modifier::Span => format!(
            "{} {start} {} {}",
            lower(Kind::From.label()),
            kind.joiner(),
            part(&date.get_stop_date())
        ),
        _ => format!("{} {start}", lower(kind.label())),
    };
    match date.get_quality() {
        Quality::None => text,
        quality => format!(
            "{text} ({})",
            lower(crate::datefield::quality_label(quality))
        ),
    }
}

/// The day of the week of a date known to the day.
pub fn weekday(date: &Date) -> Option<String> {
    let day = date.get_start_date();
    if Kind::of(date) != Kind::Exact || day.day == 0 || day.month == 0 || day.year == 0 {
        return None;
    }
    let sdn = date.get_calendar().to_sdn(day.year, day.month, day.day);
    let strings = DateStrings::new(saga_i18n::glocale().as_ref());
    // The names start with an empty one, then Sunday.
    let index = usize::try_from((sdn + 1).rem_euclid(7) + 1).ok()?;
    strings.long_days.get(index).map(ToString::to_string)
}

/// For a valid date in another calendar than the Gregorian one: the calendar's name, and the Gregorian date it is, in words.
pub fn gregorian(date: &Date) -> Option<(String, String)> {
    let calendar = date.get_calendar();
    if calendar == Calendar::Gregorian
        || date.is_empty()
        || date.get_modifier() == Modifier::TextOnly
        || !date.get_year_valid()
    {
        return None;
    }
    let mut gregorian = date.clone();
    gregorian.convert_calendar(Calendar::Gregorian, true);
    Some((calendar_label(calendar), written(&gregorian)))
}

/// The preview of a date: in words, with its calendar and, for another calendar than the Gregorian one, the Gregorian date it is.
pub fn preview(date: &Date) -> String {
    let calendar = date.get_calendar();
    if calendar == Calendar::Gregorian || date.get_modifier() == Modifier::TextOnly {
        return written(date);
    }
    let mut gregorian = date.clone();
    gregorian.convert_calendar(Calendar::Gregorian, true);
    format!(
        "{} ({}) · {}",
        written(date),
        calendar_label(calendar),
        tr("that is %s in the Gregorian calendar").replace("%s", &written(&gregorian))
    )
}

/// What the field holds, apart from its widgets: `EditDate.build_date_from_ui`.
#[derive(Debug, Clone, PartialEq)]
pub struct Fields {
    pub kind: Kind,
    pub quality: Quality,
    pub calendar: Calendar,
    pub newyear: NewYear,
    pub start: Dmy,
    pub stop: Dmy,
    pub text: String,
}

impl Fields {
    pub fn of(date: &Date) -> Fields {
        Fields {
            kind: Kind::of(date),
            quality: date.get_quality(),
            calendar: date.get_calendar(),
            newyear: date.get_new_year(),
            start: date.get_start_date(),
            stop: if date.is_compound() {
                date.get_stop_date()
            } else {
                Date::EMPTY
            },
            text: date.get_text().to_owned(),
        }
    }

    /// Whether no part of the date is given.
    pub fn is_empty(&self) -> bool {
        let empty = |d: &Dmy| d.day == 0 && d.month == 0 && d.year == 0;
        if self.kind == Kind::Text {
            self.text.trim().is_empty()
        } else {
            empty(&self.start) && (!self.kind.compound() || empty(&self.stop))
        }
    }

    /// The date, as `EditDate.revalidate` sets it; an empty field is the empty date. `Err` when the date does not exist in its calendar.
    pub fn build(&self) -> Result<Date, saga_date::date::DateError> {
        let mut date = Date::new();
        if self.is_empty() {
            return Ok(date);
        }
        if self.kind == Kind::Text {
            date.set_as_text(self.text.clone());
            return Ok(date);
        }
        let value = if self.kind.compound() {
            DateVal::compound(
                self.start.day,
                self.start.month,
                self.start.year,
                self.start.slash,
                self.stop.day,
                self.stop.month,
                self.stop.year,
                self.stop.slash,
            )
        } else {
            DateVal::single(
                self.start.day,
                self.start.month,
                self.start.year,
                self.start.slash,
            )
        };
        date.set(SetArgs {
            quality: Some(self.quality),
            modifier: Some(self.kind.modifier()),
            calendar: Some(self.calendar),
            value: Some(value),
            text: None,
            newyear: self.newyear,
        })?;
        Ok(date)
    }

    /// The fields after choosing a kind in the menu.
    pub fn with_kind(&self, kind: Kind) -> Fields {
        Fields {
            kind,
            quality: kind.quality(),
            ..self.clone()
        }
    }

    /// The fields after choosing a calendar: the date converted into it when it is valid (`EditDate.switch_calendar`), else only the calendar changed.
    pub fn with_calendar(&self, calendar: Calendar) -> Fields {
        match self.build() {
            Ok(mut date)
                if !self.is_empty() && self.kind != Kind::Text && date.get_year_valid() =>
            {
                date.convert_calendar(calendar, true);
                Fields {
                    kind: self.kind,
                    quality: self.quality,
                    ..Fields::of(&date)
                }
            }
            _ => Fields {
                calendar,
                ..self.clone()
            },
        }
    }
}

/// Which menu of the field is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    Kind,
    Calendar,
    Month(bool),
}

/// The date field.
pub struct DateInput {
    /// The prefix of the field's element ids.
    id: &'static str,
    kind: Kind,
    quality: Quality,
    calendar: Calendar,
    newyear: NewYear,
    slash: (bool, bool),
    text: String,
    start_day: Entity<InputState>,
    start_month: i64,
    start_year: Entity<InputState>,
    stop_day: Entity<InputState>,
    stop_month: i64,
    stop_year: Entity<InputState>,
    open: Option<Menu>,
    /// What the page adds after the preview: the day of the week, an age.
    pub note: String,
}

fn number(n: i64) -> String {
    if n == 0 { String::new() } else { n.to_string() }
}

fn parse_number(text: &str) -> i64 {
    text.trim().parse().unwrap_or(0)
}

impl DateInput {
    pub fn new(date: &Date, id: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut fields = Fields::of(date);
        // `EditDate`: the calendar of the preferences, for new dates only.
        if date.is_empty() {
            let wanted = crate::preferences::get_int("preferences.calendar-format-input");
            if let Some(calendar) = usize::try_from(wanted)
                .ok()
                .and_then(|i| Calendar::ALL.get(i))
            {
                fields.calendar = *calendar;
            }
        }
        DateInput {
            id,
            kind: fields.kind,
            quality: fields.quality,
            calendar: fields.calendar,
            newyear: fields.newyear,
            slash: (fields.start.slash, fields.stop.slash),
            text: fields.text,
            start_day: text_input(window, cx, &number(fields.start.day), tr("Day")),
            start_month: fields.start.month,
            start_year: text_input(window, cx, &number(fields.start.year), tr("Year")),
            stop_day: text_input(window, cx, &number(fields.stop.day), tr("Day")),
            stop_month: fields.stop.month,
            stop_year: text_input(window, cx, &number(fields.stop.year), tr("Year")),
            open: None,
            note: String::new(),
        }
    }

    pub fn fields(&self, cx: &App) -> Fields {
        Fields {
            kind: self.kind,
            quality: self.quality,
            calendar: self.calendar,
            newyear: self.newyear,
            start: Dmy::new(
                parse_number(&value(&self.start_day, cx)),
                self.start_month,
                parse_number(&value(&self.start_year, cx)),
                self.slash.0,
            ),
            stop: Dmy::new(
                parse_number(&value(&self.stop_day, cx)),
                self.stop_month,
                parse_number(&value(&self.stop_year, cx)),
                self.slash.1,
            ),
            text: self.text.clone(),
        }
    }

    /// The date the field gives. A date that does not exist in its calendar is kept as text, as the displayer writes its parts, so that nothing typed is lost.
    pub fn date(&self, cx: &App) -> Date {
        let fields = self.fields(cx);
        fields.build().unwrap_or_else(|_| {
            let mut date = Date::new();
            date.set_as_text(self.typed(&fields));
            date
        })
    }

    /// The parts of an invalid date, as typed.
    fn typed(&self, fields: &Fields) -> String {
        let months = month_names(fields.calendar);
        let part = |d: &Dmy| {
            [
                number(d.day),
                months.get(d.month as usize).cloned().unwrap_or_default(),
                number(d.year),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
        };
        if fields.kind.compound() {
            format!(
                "{} {} {} {}",
                fields.kind.label(),
                part(&fields.start),
                fields.kind.joiner(),
                part(&fields.stop)
            )
        } else {
            part(&fields.start)
        }
    }

    /// Show a date.
    pub fn set_date(&mut self, date: &Date, window: &mut Window, cx: &mut Context<Self>) {
        self.load(&Fields::of(date), window, cx);
    }

    /// Show the date a text gives, as the date parser reads it.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut date = Date::new();
        if !text.trim().is_empty() {
            saga_date::datehandler::set_date(&mut date, text);
        }
        self.set_date(&date, window, cx);
    }

    fn load(&mut self, fields: &Fields, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = fields.kind;
        self.quality = fields.quality;
        self.calendar = fields.calendar;
        self.newyear = fields.newyear;
        self.slash = (fields.start.slash, fields.stop.slash);
        self.text = fields.text.clone();
        self.start_month = fields.start.month;
        self.stop_month = fields.stop.month;
        for (state, n) in [
            (&self.start_day, fields.start.day),
            (&self.start_year, fields.start.year),
            (&self.stop_day, fields.stop.day),
            (&self.stop_year, fields.stop.year),
        ] {
            state.update(cx, |s, cx| s.set_value(number(n), window, cx));
        }
        self.open = None;
        cx.notify();
    }

    /// Choose a kind in the menu.
    pub fn set_kind(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let mut fields = self.fields(cx).with_kind(kind);
        if kind != Kind::Text && self.kind == Kind::Text {
            fields.text.clear();
        }
        self.load(&fields, window, cx);
    }

    /// Choose a calendar: the date is converted into it.
    pub fn set_calendar(
        &mut self,
        calendar: Calendar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fields = self.fields(cx).with_calendar(calendar);
        self.load(&fields, window, cx);
    }

    /// Choose the month of the first date, or of the second one.
    pub fn set_month(&mut self, stop: bool, month: i64, cx: &mut Context<Self>) {
        if stop {
            self.stop_month = month;
        } else {
            self.start_month = month;
        }
        self.open = None;
        cx.notify();
    }

    fn toggle(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.open = if self.open == Some(menu) {
            None
        } else {
            Some(menu)
        };
        cx.notify();
    }

    /// The button of a menu: its value and a chevron.
    fn menu_button(
        &self,
        key: &str,
        text: String,
        menu: Menu,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = format!("{}-{key}", self.id);
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .h(px(36.))
            .px_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .text_size(px(14.))
            .text_color(rgb(theme::INK))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(menu, cx)))
            .child(div().truncate().child(text))
            .child(
                svg()
                    .path(crate::assets::icon("chevron-down"))
                    .size(px(14.))
                    .flex_none()
                    .text_color(rgb(theme::MUTED)),
            )
    }

    /// An open menu: its items, under its button.
    fn menu_list(
        &self,
        key: &str,
        items: Vec<(bool, AnyElement)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut list = div()
            .id(SharedString::from(format!("{}-{key}-menu", self.id)))
            .occlude()
            .min_w(px(180.))
            .max_h(px(320.))
            .overflow_y_scroll()
            .p_1()
            .flex()
            .flex_col()
            .rounded(px(10.))
            .bg(rgb(theme::PANEL))
            .border_1()
            .border_color(rgb(theme::LINE))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.open = None;
                cx.notify();
            }));
        for (on, item) in items {
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(14.))
                            .text_color(rgb(theme::ACCENT))
                            .child(if on { "✓" } else { "" }),
                    )
                    .child(item),
            );
        }
        div()
            .absolute()
            .top_full()
            .left_0()
            .child(
                deferred(
                    anchored()
                        .anchor(gpui::Anchor::TopLeft)
                        .snap_to_window()
                        .child(div().mt_1().child(list)),
                )
                .with_priority(1),
            )
            .into_any_element()
    }

    /// An item of a menu.
    fn item(&self, id: String, label: String) -> gpui::Stateful<gpui::Div> {
        let selector = id.clone();
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector.clone())
            .flex_1()
            .px_2()
            .py_1()
            .rounded_md()
            .text_size(px(14.))
            .text_color(rgb(theme::INK))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .child(if label.is_empty() {
                "—".to_owned()
            } else {
                label
            })
    }

    fn kind_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut kinds = Kind::OFFERED.to_vec();
        if !kinds.contains(&self.kind) {
            kinds.push(self.kind);
        }
        let items = kinds
            .into_iter()
            .enumerate()
            .map(|(i, kind)| {
                let on = kind == self.kind;
                let item = self
                    .item(format!("{}-kind-{i}", self.id), kind.label())
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.set_kind(kind, window, cx)),
                    )
                    .into_any_element();
                (on, item)
            })
            .collect();
        self.menu_list("kind", items, cx)
    }

    fn calendar_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let items = Calendar::ALL
            .into_iter()
            .map(|calendar| {
                let on = calendar == self.calendar;
                let item = self
                    .item(
                        format!("{}-calendar-{}", self.id, calendar.code()),
                        calendar_label(calendar),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_calendar(calendar, window, cx)
                    }))
                    .into_any_element();
                (on, item)
            })
            .collect();
        self.menu_list("calendar", items, cx)
    }

    fn month_menu(&self, stop: bool, cx: &mut Context<Self>) -> AnyElement {
        let current = if stop {
            self.stop_month
        } else {
            self.start_month
        };
        let half = if stop { "stop" } else { "start" };
        let items = month_names(self.calendar)
            .into_iter()
            .enumerate()
            .map(|(m, name)| {
                let month = m as i64;
                let item = self
                    .item(format!("{}-{half}-month-{m}", self.id), name)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_month(stop, month, cx)))
                    .into_any_element();
                (month == current, item)
            })
            .collect();
        self.menu_list(&format!("{half}-month"), items, cx)
    }

    /// Day, month and year of one of the two dates.
    fn parts(&self, stop: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (day, month, year) = if stop {
            (&self.stop_day, self.stop_month, &self.stop_year)
        } else {
            (&self.start_day, self.start_month, &self.start_year)
        };
        let half = if stop { "stop" } else { "start" };
        let months = month_names(self.calendar);
        let name = months
            .get(month as usize)
            .filter(|n| !n.is_empty())
            .cloned()
            .unwrap_or_else(|| tr("Month"));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(64.)).child(Input::new(day)))
            .child(
                div()
                    .relative()
                    .w(px(170.))
                    .child(self.menu_button(&format!("{half}-month"), name, Menu::Month(stop), cx))
                    .when(self.open == Some(Menu::Month(stop)), |d| {
                        d.child(self.month_menu(stop, cx))
                    }),
            )
            .child(div().w(px(84.)).child(Input::new(year)))
    }
}

impl Render for DateInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = self.fields(cx);
        let preview = match fields.build() {
            Ok(date) if fields.is_empty() => (tr("No date"), false, date),
            Ok(date) => (preview(&date), false, date),
            Err(_) => (
                tr("This date does not exist in this calendar: it will be kept as text."),
                true,
                Date::new(),
            ),
        };
        let text_only = self.kind == Kind::Text;
        let mut row = div().flex().flex_wrap().items_center().gap_2().child(
            div()
                .relative()
                .w(px(160.))
                .child(self.menu_button("kind", self.kind.label(), Menu::Kind, cx))
                .when(self.open == Some(Menu::Kind), |d| {
                    d.child(self.kind_menu(cx))
                }),
        );
        if text_only {
            row = row.child(
                div()
                    .text_size(px(14.))
                    .text_color(rgb(theme::INK))
                    .child(self.text.clone()),
            );
        } else {
            row = row
                .child(
                    div()
                        .relative()
                        .w(px(150.))
                        .child(self.menu_button(
                            "calendar",
                            calendar_label(self.calendar),
                            Menu::Calendar,
                            cx,
                        ))
                        .when(self.open == Some(Menu::Calendar), |d| {
                            d.child(self.calendar_menu(cx))
                        }),
                )
                .child(self.parts(false, cx));
            if self.kind.compound() {
                row = row
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(rgb(theme::MUTED))
                            .child(self.kind.joiner()),
                    )
                    .child(self.parts(true, cx));
            }
        }
        let text = if preview.1 || preview.0.is_empty() || self.note.is_empty() {
            preview.0
        } else {
            format!("{} · {}", preview.0, self.note)
        };
        let preview_id = format!("{}-preview", self.id);
        div().flex().flex_col().gap_1().child(row).child(
            div()
                .id(SharedString::from(preview_id.clone()))
                .debug_selector(move || preview_id.clone())
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(if preview.1 { 0xb42318 } else { theme::ACCENT }))
                .child(text),
        )
    }
}
