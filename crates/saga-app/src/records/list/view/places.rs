//! What the list of places has more: the band of the places that look alike, the button that tidies them, the bar of those ticked.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::i18n::tr;
use crate::places::places_view::{Action, hint};
use crate::records::list::view::{ListEvent, ListView};
use crate::tools::model::ToolId;
use crate::ui::form::{button, link};
use crate::ui::theme;

impl ListView {
    /// The line that says how many groups of places look alike, and opens their page. It stays while places are ticked, so that the rows do not move.
    pub(crate) fn render_alike_line(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (count, set_aside) = self.model().places_alike();
        if count + set_aside == 0 || !self.has_checks() {
            return None;
        }
        let text = match count {
            // The page is still the way back to those set aside.
            0 => {
                tr("Groups set aside as different places: %d").replace("%d", &set_aside.to_string())
            }
            1 => tr("1 group of places seems to be the same place written otherwise."),
            n => tr("%d groups of places seem to be the same place written otherwise.")
                .replace("%d", &n.to_string()),
        };
        Some(
            div()
                .id("list-alike")
                .mx_6()
                .mb_3()
                .px_4()
                .py_2()
                .flex()
                .gap_3()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .text_size(px(13.))
                .child(div().flex_1().min_w_0().child(text))
                .child(
                    link("list-alike-open", tr("See them"))
                        .debug_selector(|| "list-alike-open".to_owned())
                        .flex_none()
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::AlikePlaces))),
                ),
        )
    }
}

impl ListView {
    /// "Tidy the places (12)", which opens the tool.
    pub(crate) fn render_tidy_places(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = self.model().places_to_tidy()?;
        if !self.has_checks() {
            return None;
        }
        let text = match count {
            0 => ToolId::NormalizePlaces.name(),
            n => format!("{} ({n})", ToolId::NormalizePlaces.name()),
        };
        Some(
            div()
                .id("list-tidy-places")
                .debug_selector(|| "list-tidy-places".to_owned())
                .role(Role::Button)
                .aria_label(text.clone())
                .px_3()
                .py_1p5()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .text_size(px(13.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::TidyPlaces)))
                .child(text)
                .into_any_element(),
        )
    }

    /// The bar of the places ticked: how many, what can be done with them, and why the rest cannot.
    pub(crate) fn render_places_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.model().places_to_tidy()?;
        let choice = &self.places_choice;
        if !self.has_checks() || choice.count() == 0 {
            return None;
        }
        let act = |id: &'static str, text: String, on: bool, action: Action| {
            let b = button(id, text, false).bg(rgb(theme::PANEL));
            if on {
                b.on_click(cx.listener(move |_, _, _, cx| cx.emit(ListEvent::Places(action))))
            } else {
                b.text_color(rgb(theme::MUTED))
                    .bg(rgb(theme::BG))
                    .cursor_default()
            }
        };
        let title = match choice.count() {
            1 => tr("1 place ticked"),
            n => tr("%d places ticked").replace("%d", &n.to_string()),
        };
        let delete = if choice.unused.is_empty() || choice.used.is_empty() {
            tr("Delete…")
        } else {
            tr("Delete the unused (%d)…").replace("%d", &choice.unused.len().to_string())
        };
        let mut hint = hint(choice);
        if choice.dated {
            hint = format!(
                "{hint} {}",
                tr(
                    "One of them is in another place at given dates: that is changed in its editor."
                )
            );
        }
        Some(
            div()
                .id("places-bar")
                .debug_selector(|| "places-bar".to_owned())
                .mx_6()
                .mb_3()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_2()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(theme::ACCENT))
                .bg(rgb(theme::ACCENT_TINT))
                .text_size(px(13.))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(div().mr_2().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(act(
                            "places-merge",
                            tr("Merge…"),
                            choice.can_merge(),
                            Action::Merge,
                        ))
                        .child(act(
                            "places-delete",
                            delete,
                            !choice.unused.is_empty(),
                            Action::Delete,
                        ))
                        .child(act(
                            "places-put-in",
                            tr("Put in…"),
                            !choice.dated,
                            Action::PutIn,
                        ))
                        .child(div().flex_1())
                        .child(
                            link("places-untick", tr("Untick all"))
                                .debug_selector(|| "places-untick".to_owned())
                                .on_click(cx.listener(|this, _, _, cx| this.clear_checks(cx))),
                        ),
                )
                .child(div().text_color(rgb(theme::MUTED)).child(hint))
                .into_any_element(),
        )
    }
}
