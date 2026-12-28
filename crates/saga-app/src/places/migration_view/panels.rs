//! The map of the migrations: whose they are, the branches, the summary, the player.

use std::collections::{HashMap, HashSet};

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role, Window, div, px, rgb};
use gpui_component::input::Input;
use gpui_component::slider::Slider;
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::places::migration_view::{
    COLORS, MigrationEvent, MigrationView, Mode, card, dot, muted, title,
};
use crate::records::editor::choices::matches;
use crate::ui::form::{button, text_input};
use crate::ui::{fonts, theme};

impl MigrationView {
    pub(super) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.take().is_none() {
            let input = text_input(window, cx, "", tr("Name or ID"));
            input.update(cx, |state, cx| state.focus(window, cx));
            self.search = Some(input);
        }
        cx.notify();
    }

    pub(super) fn render_person(&self, cx: &mut Context<Self>) -> AnyElement {
        let found: Vec<(Handle, String)> = self
            .search
            .as_ref()
            .map(|input| {
                matches(&self.shown.people, input.read(cx).value().as_ref(), 8)
                    .into_iter()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        card()
            .child(title(tr("Ancestors of")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(if self.shown.name.is_empty() {
                                tr("No one chosen")
                            } else {
                                self.shown.name.clone()
                            }),
                    )
                    .child(
                        button("migrations-person", tr("Change…"), false)
                            .flex_none()
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_search(window, cx)),
                            ),
                    ),
            )
            .children(self.search.as_ref().map(Input::new))
            .children(found.into_iter().enumerate().map(|(i, (handle, name))| {
                div()
                    .id(("migrations-match", i))
                    .debug_selector(move || format!("migrations-match-{i}"))
                    .role(Role::ListBoxOption)
                    .aria_label(name.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_size(px(13.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(MigrationEvent::Choose(handle.clone()))
                    }))
                    .child(name)
            }))
            .into_any_element()
    }

    pub(super) fn render_modes(&self, cx: &mut Context<Self>) -> AnyElement {
        let mode = |id: &'static str, label: String, mode: Mode| {
            let on = self.mode == mode;
            button(id, label, false)
                .flex_1()
                .text_center()
                .font_weight(FontWeight::SEMIBOLD)
                .when(on, |d| {
                    d.border_color(rgb(theme::ACCENT))
                        .bg(rgb(theme::ACCENT_TINT))
                        .text_color(rgb(theme::ACCENT))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.set_mode(mode, cx)))
        };
        card()
            .child(title(tr("Display")))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(mode("migrations-journeys", tr("Journeys"), Mode::Journeys))
                    .child(mode("migrations-density", tr("Density"), Mode::Density)),
            )
            .child(muted(match self.mode {
                Mode::Journeys => tr(
                    "The thick line follows a branch from one home to the next, from father to father, down to the person. The thin lines are the moves of its other ancestors. Once branches have met, they share one line, in the colour of the father's.",
                ),
                Mode::Density => tr(
                    "The larger the spot, the more events of the ancestors took place there: births, marriages, deaths.",
                ),
            }))
            .into_any_element()
    }

    pub(super) fn render_branches(&self, cx: &mut Context<Self>) -> AnyElement {
        let branches = &self.shown.data.branches;
        let mut names: HashMap<&str, usize> = HashMap::new();
        for branch in branches {
            *names.entry(&branch.surname).or_default() += 1;
        }
        card()
            .child(title(
                tr("The branches in %d").replace("%d", &self.year.to_string()),
            ))
            .child(muted(tr(
                "One branch per grandparent. Click one to hide it.",
            )))
            .children(branches.iter().enumerate().map(|(i, branch)| {
                let on = !self.hidden.contains(&i);
                let color = COLORS[i % COLORS.len()];
                // Two branches of the same surname are told apart by their grandparent.
                let name = if branch.surname.is_empty() || names[branch.surname.as_str()] > 1 {
                    branch.name.clone()
                } else {
                    tr("%s branch").replace("%s", &branch.surname)
                };
                let place =
                    |stop: usize| self.shown.data.spots[branch.stops[stop].spot].name.clone();
                let home = if !on {
                    tr("Hidden")
                } else if let Some(stop) = branch.at(self.year) {
                    tr("%s, since %d")
                        .replace("%d", &branch.stops[stop].from.to_string())
                        .replace("%s", &place(stop))
                } else if let Some(first) = branch.stops.first() {
                    tr("No trace before %d").replace("%d", &first.from.to_string())
                } else {
                    tr("No dated event in a place of the map")
                };
                div()
                    .id(("migrations-branch", i))
                    .debug_selector(move || format!("migrations-branch-{i}"))
                    .role(Role::CheckBox)
                    .aria_label(format!("{name}, {home}"))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_1()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .when(!on, |d| d.opacity(0.55))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_branch(i, cx)))
                    .child(dot(16., color, on))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(muted(home)),
                    )
            }))
            .into_any_element()
    }

    pub(super) fn render_summary(&self) -> AnyElement {
        let year = self.year.to_string();
        let mut text = match self.events().values().sum::<usize>() {
            1 => tr("1 event of the ancestors on the map up to %d.").replace("%d", &year),
            count => tr("%s events of the ancestors on the map up to %d.")
                .replace("%d", &year)
                .replace("%s", &count.to_string()),
        };
        if self.mode == Mode::Journeys {
            text.push(' ');
            text.push_str(&tr(
                "A full circle marks where the branch lives that year, an empty circle a place it has left.",
            ));
        }
        let left_out = self
            .branches()
            .flat_map(|(_, b)| &b.left_out)
            .collect::<HashSet<_>>()
            .len();
        div()
            .flex_none()
            .p_4()
            .rounded(px(14.))
            .bg(rgb(theme::ACCENT_TINT))
            .flex()
            .flex_col()
            .gap_2()
            .text_size(px(13.))
            .child(text)
            .when(left_out > 0, |d| {
                d.child(
                    tr("Not on the map, for want of a date or of coordinates: %d. The tool \"Tidy the places\" looks for the coordinates.")
                        .replace("%d", &left_out.to_string()),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_player(
        &self,
        first: i64,
        last: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = if self.is_playing() {
            tr("Pause")
        } else {
            tr("Play")
        };
        let ticks = 6;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_4()
            .px_4()
            .py_3()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .child(
                button("migrations-play", label, true)
                    .min_w(px(100.))
                    .text_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_play(window, cx))),
            )
            .child(
                div()
                    .w(px(76.))
                    .flex_none()
                    .font_family(fonts::TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(28.))
                    .child(self.year.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        Slider::new(&self.slider)
                            .accessibility_label(tr("Year shown"))
                            .bg(rgb(theme::ACCENT))
                            .text_color(rgb(theme::PANEL)),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .children((0..=ticks).map(|i| {
                                let year = first + ((last - first) * i + ticks / 2) / ticks;
                                year.to_string()
                            })),
                    ),
            )
            .into_any_element()
    }
}
