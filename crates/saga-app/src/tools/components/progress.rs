//! A search that runs, shown by the tools and by the sheet.

use gpui::{Role, SharedString, div, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::tools::model::places::LookupProgress;
use crate::ui::click::Navigate;
use crate::ui::form::button;
use crate::ui::text::muted;
use crate::ui::theme;

/// A search of history that runs, on the sheet and in the preloading tool, as "Normalise places" shows its lookup: where it stands, the bar, why it waits, and "Stop".
pub(crate) fn history_progress(
    id: &str,
    progress: &LookupProgress,
    stopping: bool,
    on_stop: Navigate,
) -> gpui::Div {
    let selector = format!("{id}-progress");
    let waits = progress.pause.is_some();
    div()
        .debug_selector(move || selector.clone())
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap_3()
                        .text_size(px(14.))
                        .child(
                            div()
                                .id(SharedString::from(format!("{id}-progress-title")))
                                .role(Role::Status)
                                .min_w_0()
                                .truncate()
                                .child(progress.title.clone()),
                        )
                        .child(muted(progress.counts.clone()).flex_none()),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-progress-bar")))
                        .role(Role::ProgressIndicator)
                        .h(px(6.))
                        .w_full()
                        .rounded_full()
                        .bg(rgb(theme::LINE))
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(rgb(if waits { 0xc9a227 } else { theme::ACCENT }))
                                .w(gpui::relative(progress.share)),
                        ),
                )
                .children(
                    progress
                        .pause
                        .clone()
                        .or_else(|| progress.working.clone())
                        .map(|text| muted(text).when(waits, |d| d.text_color(rgb(0x8a6d00)))),
                ),
        )
        .child(
            button(
                SharedString::from(format!("{id}-stop")),
                if stopping {
                    tr("Stopping…")
                } else {
                    tr("Stop")
                },
                false,
            )
            .flex_none()
            .when(stopping, |d| d.opacity(0.5))
            .on_click(on_stop),
        )
}
