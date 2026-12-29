//! The boxes of the ancestors, the lines between them and what is written beside.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Role, SharedString,
    div, px, rgb,
};
use gpui_component::tooltip::Tooltip;

use crate::i18n::{gramps, tr};
use crate::person::sheet::components::sources::{sourcing_color, sourcing_label};
use crate::tree::pedigree::Pedigree;
use crate::tree::tree_view::layout::{PHOTO, Slot, elbow};
use crate::tree::tree_view::{CHEVRON, TreeEdit, TreeEvent, TreeView, chevron};
use crate::ui::{colors, fonts, theme};

impl TreeView {
    pub(super) fn render_box(
        &self,
        index: usize,
        slot: Slot,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pedigree = self.pedigree.as_ref()?;
        let item = pedigree.boxes[index].as_ref()?;
        let z = self.zoom;
        let selected = self
            .preview
            .as_ref()
            .is_some_and(|p| p.card.handle == item.card.handle);
        let root = index == 0;
        let handle = item.card.handle.clone();
        let card = item.card.clone();
        let generation = Pedigree::generation_of(index);
        let photo = self.photo_of(item);
        let tag = item.tag_color.filter(|_| self.settings.show_tags);
        let vertical = self.settings.vertical;
        let title_size = match generation {
            0 => 16.,
            1 => 15.,
            2 => 14.,
            _ => 13.,
        };
        // The narrow boxes of a vertical tree write smaller the years that have signs, "1840 / 1845 – > 1921", and cut what is still too long: the tooltip has the dates.
        let letters = item.card.years.chars().count() as f32;
        let years_size = if vertical {
            ((slot.w - 30.) / letters.max(1.) / 0.53).clamp(9., 12.)
        } else {
            12.
        };
        let years = div()
            .max_w_full()
            .flex()
            .items_center()
            .gap(px(5. * z))
            .text_size(px(years_size * z))
            .text_color(rgb(colors::MUTED_2))
            .whitespace_nowrap()
            .children(theme::gender_icon(item.card.gender).map(|icon| {
                gpui::svg()
                    .path(crate::ui::assets::icon(icon))
                    .size(px(12. * z))
                    .flex_none()
                    .text_color(rgb(theme::gender_color(item.card.gender)))
            }))
            .child(
                div()
                    .min_w_0()
                    .text_ellipsis()
                    .child(item.card.years.clone()),
            );
        // One line of the name, cut when it is too long.
        let name_line = |text: String, size: f32| {
            div()
                .font_family(fonts::TITLE)
                .text_size(px(size * z))
                .text_color(rgb(theme::INK))
                .whitespace_nowrap()
                .text_ellipsis()
                .child(text)
        };
        let words = div().min_w_0().flex().flex_col();
        let words = if vertical {
            // The given name above the surname: the boxes are narrow.
            let line = |text: &str, size: f32, weight: FontWeight| {
                name_line(text.to_owned(), size)
                    .w_full()
                    .text_center()
                    .line_height(px((size + 4.) * z))
                    .font_weight(weight)
            };
            words
                .w_full()
                .items_center()
                .child(line(&item.given, 12., FontWeight::MEDIUM))
                .child(line(&item.surname, title_size, FontWeight::SEMIBOLD))
                .child(years)
        } else {
            words
                .flex_1()
                .child(
                    name_line(item.card.name.clone(), title_size).font_weight(FontWeight::SEMIBOLD),
                )
                .child(years)
        };
        let dot = div()
            .size(px(7. * z))
            .flex_none()
            .rounded_full()
            .bg(rgb(sourcing_color(item.sourcing)))
            .when(vertical, |d| d.absolute().right(px(6. * z)).top(px(6. * z)));
        Some(
            div()
                .id(SharedString::from(format!("box-{index}")))
                .debug_selector(move || format!("box-{index}"))
                .role(Role::Button)
                .aria_label(format!(
                    "{} {}, {}",
                    item.card.name,
                    item.card.years,
                    sourcing_label(item.sourcing)
                ))
                .when_some(item.card.dates.clone(), |d, dates| {
                    d.tooltip(move |window, cx| Tooltip::new(dates.clone()).build(window, cx))
                })
                .absolute()
                .left(px(slot.x * z))
                .top(px(slot.y * z))
                .w(px(slot.w * z))
                .h(px(slot.h * z))
                .flex()
                .items_center()
                .when(vertical, |d| {
                    d.flex_col().justify_center().gap(px(2. * z)).px(px(6. * z))
                })
                .when(!vertical, |d| d.gap(px(8. * z)).px(px(10. * z)))
                .rounded(px(12. * z))
                .bg(rgb(item.fill))
                .border(px(if root || selected { 2. } else { 1. }))
                .border_color(rgb(if root || selected {
                    theme::ACCENT
                } else {
                    item.border
                }))
                .overflow_hidden()
                .cursor_pointer()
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
                // "Show tags": the colour of the person's first tag, as a band on the left.
                .children(tag.map(|color| {
                    div()
                        .debug_selector(move || format!("box-{index}-tag"))
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(6. * z))
                        .bg(rgb(color))
                }))
                // "Show images": the person's picture.
                .children(photo.map(|path| {
                    let side = if vertical {
                        PHOTO - 4.
                    } else {
                        (slot.h - 14.).max(20.)
                    } * z;
                    div()
                        .debug_selector(move || format!("box-{index}-photo"))
                        .size(px(side))
                        .flex_none()
                        .rounded(px(6. * z))
                        .overflow_hidden()
                        .bg(rgb(0xefe8da))
                        .child(
                            gpui::img(path)
                                .size_full()
                                .object_fit(gpui::ObjectFit::Cover),
                        )
                }))
                .child(words)
                .child(dot)
                .into_any_element(),
        )
    }

    /// A Saga addition: a chevron beside each box of the last generation whose person has parents, which centres the tree on that person to show them. Gramps has only two "Jump to father/mother" arrows for the active person (`PedigreeView.rebuild`).
    pub(super) fn render_more_ancestors(
        &self,
        slots: &[Slot],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        let last = pedigree.generations - 1;
        let vertical = self.settings.vertical;
        let z = self.zoom;
        slots
            .iter()
            .enumerate()
            .filter(|(index, _)| Pedigree::generation_of(*index) == last)
            .filter_map(|(index, slot)| {
                let item = pedigree.boxes[index].as_ref().filter(|b| b.has_parents)?;
                let handle = item.card.handle.clone();
                let (left, top) = if vertical {
                    (slot.mid_x() - CHEVRON / 2., slot.y - CHEVRON - 4.)
                } else {
                    (slot.right() + 4., slot.mid_y() - CHEVRON / 2.)
                };
                Some(
                    chevron(
                        SharedString::from(format!("more-ancestors-{index}")),
                        tr("Show the ancestors of %s").replace("%s", &item.card.name),
                        if vertical { "▴" } else { "▸" },
                        z,
                    )
                    .left(px(left * z))
                    .top(px(top * z))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.click_box(&handle, 2, cx);
                    }))
                    .into_any_element(),
                )
            })
            .collect()
    }

    /// The lines from each person to their parents: to the middle of the gap, along between the parents, then to each. A parent who is not a birth parent has a dashed line. The line of the person searched for is drawn over the others.
    pub(super) fn render_lines(&self, slots: &[Slot]) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        let z = self.zoom;
        let vertical = self.settings.vertical;
        let line = |at: Slot, color: u32, dashed: bool| {
            let d = div()
                .absolute()
                .left(px(at.x * z))
                .top(px(at.y * z))
                .w(px(at.w * z))
                .h(px(at.h * z));
            if dashed {
                let d = if at.w > at.h {
                    d.border_t_2()
                } else {
                    d.border_l_2()
                };
                d.border_dashed()
                    .border_color(rgb(0x8a939b))
                    .into_any_element()
            } else {
                d.bg(rgb(color)).into_any_element()
            }
        };
        let mut lines = Vec::new();
        for parent in 1..slots.len() {
            let birth = match &pedigree.boxes[parent] {
                Some(b) => b.birth,
                None if self.is_unknown(parent) => true,
                None => continue,
            };
            let [stem, bar, branch] = elbow(slots[(parent - 1) / 2], slots[parent], vertical, 2.);
            lines.push(line(stem, 0xc4ccc8, false));
            lines.push(line(bar, 0xc4ccc8, false));
            lines.push(line(branch, 0xc4ccc8, !birth));
        }
        for parent in self.marked_line() {
            if parent > 0 {
                for stroke in elbow(slots[(parent - 1) / 2], slots[parent], vertical, 3.) {
                    lines.push(line(stroke, theme::ACCENT, false));
                }
            }
        }
        lines
    }

    /// A halo around the person searched for.
    pub(super) fn render_halo(&self, slots: &[Slot]) -> Option<AnyElement> {
        let at = slots.get(*self.marked_line().first()?)?.inflate(5.);
        let z = self.zoom;
        Some(
            div()
                .debug_selector(|| "tree-halo".to_owned())
                .absolute()
                .left(px(at.x * z))
                .top(px(at.y * z))
                .w(px(at.w * z))
                .h(px(at.h * z))
                .rounded(px(16. * z))
                .bg(rgb(0xb9d6d1))
                .into_any_element(),
        )
    }

    /// "Show unknown people": an empty box for each missing parent of a shown person, as Gramps draws it; a click adds that parent when the tree can be changed.
    pub(super) fn render_unknown(&self, slots: &[Slot], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        let z = self.zoom;
        let writable = self.writable;
        (1..slots.len().min(pedigree.boxes.len()))
            .filter(|&p| self.is_unknown(p))
            .filter_map(|p| {
                let child = pedigree.boxes[(p - 1) / 2].as_ref()?.card.handle.clone();
                let edit = TreeEdit::parent_at(p);
                let label = match edit {
                    TreeEdit::Father => tr("Add the father"),
                    _ => tr("Add the mother"),
                };
                let slot = slots[p];
                let id = format!("unknown-{p}");
                Some(
                    div()
                        .id(SharedString::from(id.clone()))
                        .debug_selector(move || id.clone())
                        .role(Role::Button)
                        .aria_label(if writable { label } else { gramps("Unknown") })
                        .absolute()
                        .left(px(slot.x * z))
                        .top(px(slot.y * z))
                        .w(px(slot.w * z))
                        .h(px(slot.h * z))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(12. * z))
                        .border(px(1.))
                        .border_dashed()
                        .border_color(rgb(0xb8c0c6))
                        .text_size(px(12. * z))
                        .text_color(rgb(0x9aa5ad))
                        .child(gramps("Unknown"))
                        .when(writable, |d| {
                            d.cursor_pointer()
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.emit(TreeEvent::Edit(child.clone(), edit));
                                }))
                        })
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// "Show marriage data": the date of each shown couple's marriage, written on the line between them.
    pub(super) fn render_marriages(&self, slots: &[Slot]) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        if !self.settings.show_marriage {
            return Vec::new();
        }
        let z = self.zoom;
        (0..slots.len().min(pedigree.boxes.len()))
            .filter_map(|index| {
                let date = pedigree.boxes[index].as_ref()?.parents_marriage.clone()?;
                let father = 2 * index + 1;
                if father >= slots.len() {
                    return None;
                }
                let slot = slots[index];
                let [_, bar, _] = elbow(slot, slots[father], self.settings.vertical, 2.);
                let label = div()
                    .px(px(4. * z))
                    .rounded(px(4. * z))
                    .bg(rgb(theme::BG))
                    .child(format!("⚭ {date}"));
                Some(
                    div()
                        .debug_selector(move || format!("marriage-{index}"))
                        .absolute()
                        // On the line above the person of a vertical tree, beside it otherwise.
                        .map(|d| {
                            if self.settings.vertical {
                                d.left(px((slot.mid_x() - 80.) * z))
                                    .top(px((bar.y - 8.) * z))
                                    .w(px(160. * z))
                                    .flex()
                                    .justify_center()
                            } else {
                                d.left(px((bar.x + 5.) * z))
                                    .top(px((slot.mid_y() - 8.) * z))
                            }
                        })
                        .text_size(px(11. * z))
                        .text_color(rgb(colors::MUTED_2))
                        .whitespace_nowrap()
                        .child(label)
                        .into_any_element(),
                )
            })
            .collect()
    }
}
