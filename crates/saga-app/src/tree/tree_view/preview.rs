//! The preview of a person, at the right of the tree.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role, SharedString, div, px, rgb};

use crate::i18n::{gramps, tr};
use crate::person::card::PersonCard;
use crate::person::sheet::model::PersonSheet;
use crate::tree::tree_view::{TreeEvent, TreeView};
use crate::ui::text::caption;
use crate::ui::{colors, fonts, theme};

impl TreeView {
    pub fn set_preview(&mut self, preview: Option<PersonSheet>, cx: &mut Context<Self>) {
        self.preview = preview;
        cx.notify();
    }

    pub fn preview(&self) -> Option<&PersonSheet> {
        self.preview.as_ref()
    }

    pub(super) fn render_preview(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.preview.as_ref()?;
        let handle = sheet.card.handle.clone();
        let centre = handle.clone();
        let at_centre = self.slot_of(&handle) == Some(0);
        // A person as a small card, as in the children's column: the gender bar, the name, the years; a click previews them.
        let person = |id: String, card: &PersonCard, cx: &mut Context<Self>| {
            let handle = card.handle.clone();
            div()
                .id(SharedString::from(id))
                .role(Role::Link)
                .aria_label(format!("{} {}", card.name, card.years))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2p5()
                .py_1p5()
                .rounded(px(8.))
                .bg(rgb(theme::BG))
                .border_l(px(3.))
                .border_color(rgb(theme::gender_color(card.gender)))
                .text_size(px(13.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(TreeEvent::Preview(Some(handle.clone())));
                }))
                .child(
                    div()
                        .min_w_0()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(rgb(theme::INK))
                        .child(card.name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(card.years.clone()),
                )
        };
        let label = |text: String| {
            div()
                .text_size(px(12.))
                .text_color(rgb(colors::MUTED_2))
                .child(text)
        };
        let section = |title: String| div().flex().flex_col().gap_2().child(caption(title));

        let mut facts = section(tr("Facts"));
        for vital in &sheet.vitals {
            let date = if vital.event.date.is_empty() {
                "—".to_owned()
            } else {
                vital.event.date.clone()
            };
            facts = facts.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_baseline()
                            .gap_3()
                            .text_size(px(14.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(vital.kind.clone()),
                            )
                            .child(
                                div()
                                    .text_color(rgb(if vital.event.date.is_empty() {
                                        colors::MUTED_2
                                    } else {
                                        theme::INK
                                    }))
                                    .child(date),
                            ),
                    )
                    .when(!vital.event.place.is_empty(), |d| {
                        d.child(label(vital.event.place.clone()))
                    }),
            );
        }

        let mut family = section(gramps("Family"));
        for (f, parents) in sheet.parents.iter().enumerate() {
            let mut block = div().flex().flex_col().gap_1().child(label(tr("Parents")));
            for (p, parent) in [&parents.father, &parents.mother]
                .into_iter()
                .flatten()
                .enumerate()
            {
                block = block.child(person(format!("pv-par{f}-{p}"), parent, cx));
            }
            family = family.child(block);
        }
        for (u, union) in sheet.unions.iter().enumerate() {
            let mut block = div().flex().flex_col().gap_1();
            if let Some(spouse) = &union.spouse {
                block =
                    block
                        .child(label(tr("Spouse")))
                        .child(person(format!("pv-sp{u}"), spouse, cx));
            }
            if !union.children.is_empty() {
                let mut children = div().flex().flex_col().gap_1().pl_3().child(label(format!(
                    "{} · {}",
                    gramps("Children"),
                    union.children.len()
                )));
                for (c, child) in union.children.iter().enumerate() {
                    children = children.child(person(format!("pv-ch{u}-{c}"), child, cx));
                }
                block = block.child(children);
            }
            family = family.child(block);
        }

        let mut sources = section(tr("Sources"));
        for vital in &sheet.vitals {
            let missing = vital.event.citations.is_empty();
            let text = if missing {
                tr("No source: to be researched")
            } else {
                vital
                    .event
                    .citations
                    .iter()
                    .map(|c| c.text.clone())
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            sources = sources.child(
                div()
                    .flex()
                    .gap_2()
                    .items_start()
                    .text_size(px(13.))
                    .child(
                        div()
                            .mt(px(6.))
                            .size(px(7.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(if missing { colors::NONE } else { theme::ACCENT })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(vital.kind.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .line_clamp(2)
                                    .text_ellipsis()
                                    .text_color(rgb(if missing {
                                        colors::NONE_TEXT
                                    } else {
                                        colors::TEXT_2
                                    }))
                                    .child(text),
                            ),
                    ),
            );
        }
        let rule = || div().h(px(1.)).bg(rgb(0xeceeec));
        Some(
            div()
                .id("tree-preview")
                .role(Role::Complementary)
                .aria_label(sheet.card.name.clone())
                .w(px(340.))
                .flex_none()
                .h_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_4()
                .p_5()
                .bg(rgb(theme::PANEL))
                .border_l_1()
                .border_color(rgb(theme::LINE))
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .items_start()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .font_family(fonts::TITLE)
                                        .text_size(px(19.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(sheet.card.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgb(colors::MUTED_2))
                                        .child(format!("{} · {}", sheet.card.years, sheet.saga_id)),
                                )
                                .children(sheet.relationship().map(|(text, of)| {
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(colors::MUTED_2))
                                        .child(format!("{text} {} {}", tr("of"), of.name))
                                })),
                        )
                        .child(
                            div()
                                .id("preview-close")
                                .role(Role::Button)
                                .aria_label(tr("Close the preview"))
                                .size(px(30.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(8.))
                                .bg(rgb(0xf1f3f1))
                                .cursor_pointer()
                                .on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(TreeEvent::Preview(None))),
                                )
                                .child("×"),
                        ),
                )
                .child(
                    div()
                        .id("preview-open")
                        .role(Role::Button)
                        .aria_label(tr("Open the sheet"))
                        .py_2()
                        .flex()
                        .justify_center()
                        .rounded(px(10.))
                        .bg(rgb(theme::ACCENT))
                        .text_color(rgb(theme::PANEL))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(TreeEvent::OpenSheet(handle.clone()))
                        }))
                        .child(tr("Open the sheet")),
                )
                .when(!at_centre, |d| {
                    d.child(
                        div()
                            .id("preview-centre")
                            .debug_selector(|| "preview-centre".to_owned())
                            .role(Role::Button)
                            .aria_label(tr("Centre the tree on this person"))
                            .mt(px(-8.))
                            .py_1p5()
                            .flex()
                            .justify_center()
                            .rounded(px(10.))
                            .border_1()
                            .border_color(rgb(0xd5dadf))
                            .text_size(px(13.))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(TreeEvent::Activate(centre.clone()))
                            }))
                            .child(tr("Centre the tree on this person")),
                    )
                })
                .child(rule())
                .child(facts)
                .child(rule())
                .child(family)
                .child(rule())
                .child(sources)
                .into_any_element(),
        )
    }
}
