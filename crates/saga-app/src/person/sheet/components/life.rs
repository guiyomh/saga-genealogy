//! "Their life": the events on a line of time.

use gpui::{FontWeight, ObjectFit, Role, SharedString, div, img, prelude::*, px, rgb};
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::person::history;
use crate::person::life::{LifeLine, LifeWhat};
use crate::person::sheet::components::actions::{FamilyEdit, HistoryFrame, SheetEdit};
use crate::person::sheet::components::history::{HISTORY_INK, history_content, history_foot};
use crate::person::sheet::components::layout::{edit_button, part};
use crate::person::sheet::components::media::MediaNav;
use crate::person::sheet::components::people::{participants_line, person_link};
use crate::person::sheet::components::sources::{event_sources, lacks_record};
use crate::person::sheet::model::PersonSheet;
use crate::ui::checkbox::checkbox;
use crate::ui::click::Navigate;
use crate::ui::picture::icon;
use crate::ui::selectable::selectable;
use crate::ui::text::{small_text, text_action};
use crate::ui::{colors, theme};

/// "Their life": the events on a line of time, those of the close family among them when `with_family`, and those of history when it is shown.
pub(crate) fn render_life(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    media: Option<&MediaNav>,
    edit: Option<&SheetEdit>,
    (with_family, toggle_family): (bool, Navigate),
    history: HistoryFrame,
    search: Option<&dyn Fn(Option<Handle>) -> Navigate>,
) -> impl IntoElement {
    let mut actions = vec![
        checkbox("sheet-with-family", tr("With their family"), with_family)
            .flex_none()
            .on_click(toggle_family)
            .into_any_element(),
    ];
    let HistoryFrame { shown, toggle, .. } = history;
    let history = HistoryFrame {
        toggle: Box::new(|_, _, _| {}),
        ..history
    };
    actions.push(
        checkbox("sheet-with-history", tr("With history"), shown)
            .flex_none()
            .on_click(toggle)
            .into_any_element(),
    );
    if let Some(edit) = edit {
        actions.push(
            text_action("sheet-event-add", tr("+ Event"), (edit.event)(None)).into_any_element(),
        );
    }
    let mut life = part("sheet-life", tr("Their life"), actions);
    let mut lines: Vec<LifeRow> = sheet
        .life
        .iter()
        .enumerate()
        .filter(|(_, line)| with_family || matches!(line.what, LifeWhat::Own { .. }))
        .map(|(index, line)| LifeRow::Event(index, line))
        .collect();
    if lines.is_empty() {
        return life.child(small_text(tr("No event is recorded.")));
    }
    if let Some(data) = history.data.filter(|_| shown) {
        // A line of history goes before the first event that comes after its start; the events without a date stay last.
        for line in &data.lines {
            let at = lines
                .iter()
                .position(|row| match row {
                    LifeRow::Event(_, event) => event.sort == 0 || event.sort > line.sort,
                    LifeRow::History(other) => other.sort > line.sort,
                })
                .unwrap_or(lines.len());
            lines.insert(at, LifeRow::History(line));
        }
    }
    let last = lines.len() - 1;
    let mut list = div().flex().flex_col();
    for (n, row) in lines.into_iter().enumerate() {
        let own =
            matches!(row, LifeRow::Event(_, line) if matches!(line.what, LifeWhat::Own { .. }));
        let past = matches!(row, LifeRow::History(_));
        // The middle of the mark, where the line of time starts and stops.
        let middle = if own { 18. } else { 11. };
        let mark = match &row {
            LifeRow::Event(_, line) => match &line.what {
                LifeWhat::Own { icon: name, .. } => div()
                    .size(px(36.))
                    .rounded_full()
                    .bg(rgb(theme::ACCENT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(name, 18., theme::PANEL)),
                LifeWhat::Relative { .. } => div()
                    .mt(px(5.))
                    .ml(px(12.))
                    .size(px(12.))
                    .rounded_full()
                    .bg(rgb(theme::PANEL))
                    .border_2()
                    .border_color(rgb(0x9aa5a0)),
            },
            LifeRow::History(_) => div()
                .mt(px(6.))
                .ml(px(13.))
                .size(px(10.))
                .rounded(px(2.))
                .bg(rgb(HISTORY_INK)),
        };
        let rail = div()
            .relative()
            .w(px(36.))
            .flex_none()
            .child(
                div()
                    .absolute()
                    .left(px(17.))
                    .w(px(2.))
                    .bg(rgb(colors::RULE))
                    .top(px(if n == 0 { middle } else { 0. }))
                    .map(|d| {
                        if n == last {
                            d.h(px(if n == 0 { 0. } else { middle }))
                        } else {
                            d.bottom_0()
                        }
                    }),
            )
            .child(mark);
        let (selector, year, age, content) = match &row {
            LifeRow::Event(index, line) => {
                let content = match &line.what {
                    what @ LifeWhat::Own { .. } => own_event(sheet, what, nav, media, edit, search)
                        .pt_1()
                        .into_any_element(),
                    LifeWhat::Relative { text, person, when } => div()
                        .flex()
                        .flex_wrap()
                        .gap_x_1()
                        .text_size(px(14.))
                        .line_height(px(22.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(text.clone())
                        .child(person_link(
                            SharedString::from(format!("life{index}-person")),
                            person,
                            nav,
                        ))
                        .children(when.as_ref().map(|when| {
                            div()
                                .debug_selector(move || format!("life{index}-when"))
                                .child(format!("· {when}"))
                        }))
                        .into_any_element(),
                };
                (
                    format!("life{index}"),
                    line.year.clone(),
                    line.age.clone(),
                    content,
                )
            }
            LifeRow::History(line) => (
                format!("life-history-{}", line.id),
                line.years.clone(),
                line.age.clone(),
                history_content(line, &history).into_any_element(),
            ),
        };
        let year_color = match (own, past) {
            (true, _) => theme::INK,
            (_, true) => HISTORY_INK,
            _ => colors::MUTED_2,
        };
        list = list.child(
            div()
                .id(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .role(Role::ListItem)
                .flex()
                .gap_4()
                .child(
                    div()
                        .w(px(108.))
                        .flex_none()
                        .flex()
                        .flex_col()
                        .items_end()
                        .whitespace_nowrap()
                        .text_right()
                        .pb_2p5()
                        .when(own, |d| d.pt_1())
                        .child(
                            div()
                                .text_size(px(if own { 16. } else { 14. }))
                                .line_height(px(22.))
                                .when(own, |d| d.font_weight(FontWeight::SEMIBOLD))
                                .text_color(rgb(year_color))
                                .child(year),
                        )
                        .children(age.map(|age| {
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(rgb(colors::MUTED_2))
                                .child(age)
                        })),
                )
                .child(rail)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pb(px(if own { 24. } else { 16. }))
                        .child(content),
                ),
        );
    }
    life = life.child(list);
    if shown {
        life = life.children(history_foot(&history));
    }
    life
}

/// A line of "Their life": an event of the person or of their family, or one of history.
enum LifeRow<'a> {
    Event(usize, &'a LifeLine),
    History(&'a history::HistoryLine),
}

/// An event of the person or of one of their families on the timeline.
fn own_event(
    sheet: &PersonSheet,
    line: &LifeWhat,
    nav: &dyn Fn(Handle) -> Navigate,
    media: Option<&MediaNav>,
    edit: Option<&SheetEdit>,
    search: Option<&dyn Fn(Option<Handle>) -> Navigate>,
) -> gpui::Div {
    let LifeWhat::Own {
        event: index,
        family,
        spouse,
        records,
        ..
    } = line
    else {
        return div();
    };
    let event = &sheet.events[*index];
    let key = format!("ev{index}");
    let mut title = div()
        .flex()
        .flex_wrap()
        .gap_x_1()
        .text_size(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::INK))
        .child(selectable(format!("{key}-type"), event.type_name.clone()));
    if let Some(spouse) = spouse {
        let selector = format!("{key}-spouse");
        title =
            title
                .child(tr("with"))
                .child(
                    div()
                        .debug_selector(move || selector.clone())
                        .child(person_link(
                            SharedString::from(format!("{key}-spouse")),
                            spouse,
                            nav,
                        )),
                );
    }
    if let Some(role) = &event.role {
        title = title.child(
            div()
                .font_weight(FontWeight::NORMAL)
                .text_color(rgb(colors::MUTED_2))
                .child(format!("({role})")),
        );
    }
    let date = if event.date_words.is_empty() {
        event.date.clone()
    } else {
        event.date_words.clone()
    };
    let gregorian = event
        .gregorian
        .as_ref()
        .map(|(calendar, gregorian)| format!("{calendar} · {gregorian}"));
    let when = [Some(date), gregorian, Some(event.place.clone())]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let edit_with = || {
        edit.map(|edit| match family {
            // A family event is edited with its family, as Gramps' EditFamily does.
            Some(family) => (edit.family)(FamilyEdit::Event(family.clone(), event.handle.clone())),
            None => (edit.event)(Some(event.handle.clone())),
        })
    };
    let text = |id: &str, text: String| {
        div()
            .text_size(px(14.))
            .text_color(rgb(colors::TEXT_2))
            .child(selectable(format!("{key}-{id}"), text))
    };
    let images = records
        .iter()
        .filter_map(|r| {
            let nav = media?;
            let path = (nav.thumb)(&sheet.records[*r].line)?;
            let selector = format!("{key}-image{r}");
            Some(
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .role(Role::Button)
                    .aria_label(sheet.records[*r].line.title.clone())
                    .flex_none()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .cursor_pointer()
                    // Its place in `PersonSheet::all_media`, after the person's own.
                    .on_click((nav.open)(sheet.media.len() + r))
                    .child(
                        img(path)
                            .h(px(96.))
                            .max_w(px(190.))
                            .object_fit(ObjectFit::Cover),
                    ),
            )
        })
        .collect::<Vec<_>>();
    div()
        .flex()
        .flex_wrap()
        .items_start()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w(px(220.))
                .flex()
                .flex_col()
                .gap_0p5()
                .child(title)
                .when(!when.is_empty(), |d| d.child(text("when", when)))
                .when(!event.description.is_empty(), |d| {
                    d.child(text("description", event.description.clone()))
                })
                .children(participants_line(event, &key, nav))
                // The record of an event they only witnessed is not theirs.
                .children(event_sources(
                    &key,
                    event,
                    search.filter(|_| event.role.is_none()),
                    edit.filter(|_| event.role.is_none())
                        .map(|edit| edit.is_record),
                )),
        )
        .children(images)
        .when(lacks_record(event), |d| {
            d.children(edit.map(|edit| {
                let on_click = (edit.record)(event.handle.clone());
                let selector = format!("{key}-add-source");
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .role(Role::Button)
                    .aria_label(tr("+ Record"))
                    .flex_none()
                    .px_3()
                    .py_1()
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(0xd5dadf))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::INK))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(on_click)
                    .child(tr("+ Record"))
            }))
        })
        .children(edit_with().map(|on_click| {
            edit_button(
                SharedString::from(format!("{key}-edit")),
                tr("Edit event"),
                on_click,
            )
        }))
}
