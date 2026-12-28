//! The history of the world on the timeline (`crate::person::history`).

use gpui::{App, FontWeight, Role, SharedString, div, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::person::history;
use crate::person::sheet::components::actions::HistoryFrame;
use crate::tools::components::progress::history_progress;
use crate::ui::text::{small_text, text_action};
use crate::ui::{colors, theme};

/// The colours of history on the timeline: ochre, apart from the green of the person's own events.
pub(crate) const HISTORY_INK: u32 = 0x7d5a14;

const HISTORY_TINT: u32 = 0xf7f1e3;

/// A line of history: what took place in the countries and regions of the person while they lived.
pub(crate) fn history_content(
    line: &history::HistoryLine,
    frame: &HistoryFrame,
) -> impl IntoElement {
    let open = frame.open == Some(line.id.as_str());
    let selector = format!("history-{}", line.id);
    div()
        .px_3()
        .py_1p5()
        .rounded(px(8.))
        .bg(rgb(HISTORY_TINT))
        .flex()
        .flex_col()
        .child(
            div()
                .id(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .role(Role::Button)
                .aria_label(line.title.clone())
                .cursor_pointer()
                .flex()
                .flex_col()
                .on_click((frame.open_line)(line.id.clone()))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_baseline()
                        .gap_x_2()
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(22.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(HISTORY_INK))
                                .child(line.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(colors::MUTED_2))
                                .child(line.scope.clone()),
                        ),
                )
                .children(line.summary.clone().map(|summary| {
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(rgb(colors::TEXT_2))
                        .child(summary)
                })),
        )
        .when(open, |d| d.child(history_panel(line, frame)))
}

/// The panel of a line of history: its dates, what took place near the person, its article, and how to hide it.
fn history_panel(line: &history::HistoryLine, frame: &HistoryFrame) -> gpui::Div {
    let link = line.link.clone();
    div()
        .flex()
        .flex_col()
        .gap_1()
        .pt_2()
        .mt_2()
        .border_t_1()
        .border_color(rgb(0xe6dcc3))
        .text_size(px(13.))
        .text_color(rgb(colors::TEXT_2))
        .child(line.dates.clone())
        .children(line.local.iter().map(|(year, title)| {
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .w(px(36.))
                        .flex_none()
                        .text_color(rgb(colors::MUTED_2))
                        .child(year.clone()),
                )
                .child(div().min_w_0().child(title.clone()))
        }))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x_3()
                .pt_1()
                .child(text_action(
                    SharedString::from(format!("history-{}-read", line.id)),
                    tr("Read on Wikipedia ↗"),
                    Box::new(move |_, _, cx: &mut App| cx.open_url(&link)),
                ))
                .child(text_action(
                    SharedString::from(format!("history-{}-hide", line.id)),
                    tr("Hide this event"),
                    (frame.hide)(line.id.clone()),
                )),
        )
}

/// Under the timeline: what was not searched yet, with the button that asks Wikidata, and where the history shown comes from.
pub(crate) fn history_foot(frame: &HistoryFrame) -> Option<gpui::Div> {
    let data = frame.data?;
    let mut foot = div().flex().flex_col().gap_2().pt_1();
    let mut any = false;
    if let Some((progress, stopping)) = &frame.searching {
        any = true;
        foot = foot.child(
            div()
                .debug_selector(|| "sheet-history-searching".to_owned())
                .px_4()
                .py_3()
                .rounded(px(10.))
                .bg(rgb(HISTORY_TINT))
                .child(history_progress(
                    "sheet-history",
                    progress,
                    *stopping,
                    (frame.stop)(),
                )),
        );
    } else if !data.missing_names.is_empty() || (data.asked.is_none() && !data.missing.is_empty()) {
        any = true;
        let what = if data.missing_names.is_empty() {
            tr("The history of the world has not been searched yet.")
        } else {
            tr("The history of %s has not been searched yet.").replace("%s", &data.missing_names)
        };
        foot = foot.child(
            div()
                .debug_selector(|| "sheet-history-ask".to_owned())
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .px_4()
                .py_3()
                .rounded(px(10.))
                .bg(rgb(HISTORY_TINT))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(260.))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgb(theme::INK))
                                .child(what),
                        )
                        .child(small_text(tr(
                            "Saga sends Wikidata the code or the name of these places, never the name nor the dates of the person.",
                        ))),
                )
                .child(
                    div()
                        .id("sheet-history-search")
                        .debug_selector(|| "sheet-history-search".to_owned())
                        .role(Role::Button)
                        .flex_none()
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .bg(rgb(HISTORY_INK))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::PANEL))
                        .cursor_pointer()
                        .on_click((frame.search)(false))
                        .child(tr("Search the history of these places")),
                ),
        );
    }
    if let Some(error) = &frame.error {
        any = true;
        foot = foot.child(
            small_text(tr("The search stopped: %s").replace("%s", error))
                .debug_selector(|| "sheet-history-error".to_owned()),
        );
    }
    if let Some(asked) = &data.asked
        && frame.searching.is_none()
    {
        any = true;
        let text = if data.known_names.is_empty() {
            tr("History of the world from Wikidata, searched on %(date)s.")
        } else {
            tr("History of %(places)s from Wikidata, searched on %(date)s.")
                .replace("%(places)s", &data.known_names)
        }
        .replace("%(date)s", asked);
        foot = foot.child(
            div()
                .debug_selector(|| "sheet-history-source".to_owned())
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_2()
                .child(small_text(text))
                .child(text_action(
                    "sheet-history-again",
                    tr("Search again"),
                    (frame.search)(true),
                )),
        );
    }
    any.then_some(foot)
}
