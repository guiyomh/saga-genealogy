//! The siblings, the other spouses and the children around the active person.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Role, SharedString,
    div, px, rgb,
};

use crate::i18n::{gramps, tr};
use crate::person::sheet::model::PersonCard;
use crate::tree::pedigree::Pedigree;
use crate::tree::tree_view::layout::{KIN_ROW, KinPlaces, Slot, kin_places};
use crate::tree::tree_view::{CHEVRON, TreeView, chevron};
use crate::ui::{colors, theme};

impl TreeView {
    /// The place of the family around the person's box.
    pub(super) fn kin_places(&self, pedigree: &Pedigree, root: Slot) -> KinPlaces {
        let (siblings, spouses) = if self.settings.extended {
            (pedigree.siblings.len(), pedigree.spouses.len())
        } else {
            (0, 0)
        };
        kin_places(
            root,
            self.settings.vertical,
            pedigree.children.len(),
            siblings,
            spouses,
        )
    }

    /// Saga's extended style: the person's brothers and sisters above their box, their spouses with the marriage dates under it.
    pub(super) fn render_kin(&self, root: Slot, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        if !self.settings.extended {
            return Vec::new();
        }
        let z = self.zoom;
        let row = |id: String, card: &PersonCard, note: String, cx: &mut Context<Self>| {
            let handle = card.handle.clone();
            let menu_card = card.clone();
            let selector = id.clone();
            div()
                .id(SharedString::from(id))
                .debug_selector(move || selector.clone())
                .role(Role::Button)
                .aria_label(format!("{} {}", card.name, card.years))
                .h(px((KIN_ROW - 4.) * z))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6. * z))
                .px(px(8. * z))
                .rounded(px(8. * z))
                .bg(rgb(theme::PANEL))
                .border_l(px(3. * z))
                .border_color(rgb(theme::gender_color(card.gender)))
                .text_size(px(13. * z))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.click_box(&handle, event.click_count(), cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_menu(menu_card.clone(), event.position, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(card.name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(colors::MUTED_2))
                        .child(note),
                )
        };
        let header = |text: String| {
            div()
                .h(px(18. * z))
                .text_size(px(11. * z))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors::MUTED_2))
                .child(text)
        };
        let places = self.kin_places(pedigree, root);
        let mut out = Vec::new();
        if !pedigree.siblings.is_empty() {
            let mut column = div()
                .absolute()
                .left(px(places.siblings.x * z))
                .top(px(places.siblings.y * z))
                .w(px(places.siblings.w * z))
                .flex()
                .flex_col()
                .gap(px(4. * z))
                .child(header(format!(
                    "{} · {}",
                    tr("Siblings").to_uppercase(),
                    pedigree.siblings.len()
                )));
            for (i, sibling) in pedigree.siblings.iter().enumerate() {
                column = column.child(row(
                    format!("tree-sibling-{i}"),
                    sibling,
                    sibling.years.clone(),
                    cx,
                ));
            }
            out.push(column.into_any_element());
        }
        if !pedigree.spouses.is_empty() {
            let mut column = div()
                .absolute()
                .left(px(places.spouses.x * z))
                .top(px(places.spouses.y * z))
                .w(px(places.spouses.w * z))
                .flex()
                .flex_col()
                .gap(px(4. * z))
                .child(header(format!(
                    "{} · {}",
                    tr("Spouses").to_uppercase(),
                    pedigree.spouses.len()
                )));
            for (i, spouse) in pedigree.spouses.iter().enumerate() {
                let note = spouse
                    .marriage
                    .as_ref()
                    .map_or_else(|| spouse.card.years.clone(), |d| format!("⚭ {d}"));
                column = column.child(row(format!("tree-spouse-{i}"), &spouse.card, note, cx));
            }
            out.push(column.into_any_element());
        }
        out
    }

    /// The children of the person at the centre, at `at`: in rows, or in a column.
    pub(super) fn render_children(
        &self,
        at: Slot,
        rows: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pedigree = self.pedigree.as_ref()?;
        if pedigree.children.is_empty() {
            return None;
        }
        let z = self.zoom;
        // A column on the left of the person, or rows under them.
        let mut column = div()
            .absolute()
            .left(px(at.x * z))
            .top(px(at.y * z))
            .w(px(at.w * z))
            .flex()
            .gap(px(4. * z))
            .map(|d| {
                if rows {
                    d.flex_wrap().justify_center()
                } else {
                    d.flex_col()
                }
            })
            .child(
                div()
                    .text_size(px(11. * z))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors::MUTED_2))
                    .when(rows, |d| d.w_full().text_center())
                    .child(format!(
                        "{} · {}",
                        gramps("Children").to_uppercase(),
                        pedigree.children.len()
                    )),
            );
        for (c, child) in pedigree.children.iter().enumerate() {
            let handle = child.handle.clone();
            let more_handle = child.handle.clone();
            let card = child.clone();
            let descendants = pedigree.child_has_children.get(c).copied().unwrap_or(false);
            let given = child
                .name
                .split_once(", ")
                .map_or(child.name.as_str(), |(_, g)| g)
                .to_owned();
            let year = child.birth_year.clone();
            column = column.child(
                div()
                    .id(SharedString::from(format!("tree-child-{c}")))
                    .role(Role::Button)
                    .aria_label(format!("{} {}", child.name, child.years))
                    .debug_selector({
                        let id = format!("tree-child-{c}");
                        move || id.clone()
                    })
                    .relative()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(4. * z))
                    .px(px(8. * z))
                    .py(px(4. * z))
                    .rounded(px(8. * z))
                    .bg(rgb(theme::PANEL))
                    .border_l(px(3. * z))
                    .border_color(rgb(theme::gender_color(child.gender)))
                    .text_size(px(13. * z))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        this.click_box(&handle, event.click_count(), cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_menu(card.clone(), event.position, cx);
                            cx.stop_propagation();
                        }),
                    )
                    // A long given name wraps instead of being cut.
                    .when(rows, |d| d.max_w(px(240. * z)))
                    .child(div().min_w_0().when(!rows, |d| d.flex_1()).child(given))
                    .child(
                        div()
                            .flex_none()
                            .text_color(rgb(colors::MUTED_2))
                            .child(year),
                    )
                    // A Saga addition: a chevron on the left of a child who has children, which centres the tree on them.
                    .when(descendants, |d| {
                        d.child(
                            chevron(
                                SharedString::from(format!("more-descendants-{c}")),
                                tr("Show the descendants of %s").replace("%s", &child.name),
                                if rows { "▾" } else { "◂" },
                                z,
                            )
                            // On its left in the column; after the year in the rows.
                            .map(|d| {
                                if rows {
                                    d.relative().flex_none()
                                } else {
                                    d.left(px(-(CHEVRON + 6.) * z)).top(px(((KIN_ROW
                                        - 4.
                                        - CHEVRON)
                                        / 2.)
                                        * z))
                                }
                            })
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.click_box(&more_handle, 2, cx);
                                },
                            )),
                        )
                    }),
            );
        }
        Some(column.into_any_element())
    }
}
