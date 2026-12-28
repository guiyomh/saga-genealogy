//! "Link with the home person".

use gpui::{FontWeight, SharedString, div, prelude::*, px, rgb};
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::person::home_link::{HomeLink, Side};
use crate::person::sheet::components::layout::part;
use crate::person::sheet::components::people::{person_link, person_row};
use crate::person::sheet::model::PersonSheet;
use crate::ui::click::Navigate;
use crate::ui::text::text_action;
use crate::ui::{colors, theme};

/// "Link with the home person": what the person is to them, then everyone from one to the other.
pub(crate) fn render_home_link(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    in_tree: Navigate,
) -> impl IntoElement {
    let section = part(
        "sheet-home-link",
        tr("Link with the home person"),
        vec![text_action("sheet-link-in-tree", tr("Show in the tree"), in_tree).into_any_element()],
    );
    let sentence = || {
        div()
            .flex()
            .flex_wrap()
            .gap_x_1()
            .text_size(px(14.))
            .text_color(rgb(colors::TEXT_2))
    };
    let (relationship, home, side, steps) = match &sheet.home_link {
        HomeLink::NoHome => {
            return section.child(sentence().child(tr("The tree has no home person yet.")));
        }
        HomeLink::Home => {
            return section.child(sentence().child(tr("This is the home person of the tree.")));
        }
        HomeLink::Unrelated(home) => {
            return section.child(
                sentence()
                    .child(tr("No relationship is known with the home person,"))
                    .child(person_link("link-home".into(), home, nav)),
            );
        }
        HomeLink::Related {
            relationship,
            home,
            side,
            steps,
        } => (relationship, home, side, steps),
    };
    let capital = |text: &str| {
        let mut letters = text.chars();
        letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect::<String>())
            .unwrap_or_default()
    };
    let last = steps.len().saturating_sub(1);
    let mut list = div().flex().flex_col();
    for (s, step) in steps.iter().enumerate() {
        let end = s == 0 || s == last;
        let selector = format!("link{s}");
        let relation = if s == last {
            tr("Home person of the tree")
        } else if step.common {
            format!(
                "{} · {}",
                capital(without_article(&step.relation)),
                tr("common ancestor")
            )
        } else {
            capital(without_article(&step.relation))
        };
        list = list.child(
            div()
                .debug_selector(move || selector.clone())
                .flex()
                .items_center()
                .gap_3()
                .pl_3()
                .pr_4()
                .rounded(px(8.))
                .when(s == 0, |d| d.bg(rgb(0xecf4f2)))
                .child(
                    div()
                        .relative()
                        .w(px(14.))
                        .min_h(px(40.))
                        .self_stretch()
                        .flex_none()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .absolute()
                                .left(px(6.))
                                .w(px(2.))
                                .bg(rgb(0xcfd6d2))
                                .top(gpui::relative(if s == 0 { 0.5 } else { 0. }))
                                .bottom(gpui::relative(if s == last { 0.5 } else { 0. })),
                        )
                        .child(
                            div()
                                .relative()
                                .size(px(14.))
                                .rounded_full()
                                .border_2()
                                .border_color(rgb(theme::ACCENT))
                                .bg(rgb(if end { theme::ACCENT } else { theme::PANEL })),
                        ),
                )
                .child(div().flex_1().min_w_0().child(person_row(
                    SharedString::from(format!("link{s}-person")),
                    &step.card,
                    nav,
                )))
                .child(
                    div()
                        .w(gpui::relative(0.3))
                        .text_size(px(13.))
                        .text_color(rgb(colors::TEXT_2))
                        .child(relation),
                )
                .child(
                    div()
                        .w(px(84.))
                        .flex_none()
                        .text_right()
                        .text_size(px(13.))
                        .text_color(rgb(colors::MUTED_2))
                        .children(step.sosa.map(|number| format!("Sosa {number}"))),
                ),
        );
    }
    section
        .child(
            sentence()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(capital(relationship)),
                )
                .child(tr("of the home person,"))
                .child(person_link("link-home".into(), home, nav))
                .children(side.map(|side| {
                    let side = match side {
                        Side::Father => tr("on their father's side"),
                        Side::Mother => tr("on their mother's side"),
                    };
                    format!("({side})")
                })),
        )
        .child(list)
}

/// A relationship without the article the French calculator puts before it, for a list: "le grand-père" is "grand-père" there.
fn without_article(relation: &str) -> &str {
    if !crate::i18n::current_language().starts_with("fr") {
        return relation;
    }
    ["le ", "la ", "l'", "l’"]
        .iter()
        .find_map(|article| relation.strip_prefix(article))
        .unwrap_or(relation)
}
