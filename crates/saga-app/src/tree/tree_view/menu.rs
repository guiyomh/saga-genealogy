//! The action menu of a box.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, Pixels, Point, Role, anchored, deferred, div, px, rgb,
};

use crate::i18n::{menu_label, tr};
use crate::person::sheet::model::PersonCard;
use crate::tree::tree_view::{TreeEdit, TreeEvent, TreeView};
use crate::ui::{colors, theme};

impl TreeView {
    /// The person of the open action menu.
    pub fn menu(&self) -> Option<&PersonCard> {
        self.menu.as_ref().map(|(card, _)| card)
    }

    /// Open the action menu on a person.
    pub fn open_menu(&mut self, card: PersonCard, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.menu = Some((card, at));
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
    }

    pub(super) fn render_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (card, at) = self.menu.clone()?;
        let kin = self
            .pedigree
            .as_ref()
            .and_then(|p| p.kin_of(&card.handle))
            .unwrap_or_default();
        let item = |id: &'static str, label: String, enabled: bool| {
            div()
                .id(id)
                .debug_selector(|| id.to_owned())
                .role(Role::MenuItem)
                .aria_label(label.clone())
                .px_3()
                .py_1p5()
                .rounded(px(7.))
                .text_size(px(13.))
                .text_color(rgb(if enabled { theme::INK } else { 0x9aa5ad }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(label)
        };
        let open = card.handle.clone();
        let centre = card.handle.clone();
        let home = card.handle.clone();
        let menu = div()
            .id("tree-menu")
            .role(Role::Menu)
            .aria_label(card.name.clone())
            .w(px(250.))
            .flex()
            .flex_col()
            .p_1p5()
            .rounded(px(12.))
            .bg(rgb(theme::PANEL))
            .border_1()
            .border_color(rgb(theme::LINE))
            .shadow_lg()
            // Drawn over the tree: a click on the menu must not reach the surface, which closes the menu on mouse down, nor the cards under it.
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_menu(cx)))
            .child(
                div()
                    .px_3()
                    .py_1()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors::MUTED_2))
                    .child(card.name.clone()),
            )
            .child(
                item("menu-open", tr("Open the sheet"), true).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.menu = None;
                        cx.emit(TreeEvent::OpenSheet(open.clone()));
                    },
                )),
            )
            .child(
                item("menu-centre", tr("Centre the tree on this person"), true).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        cx.emit(TreeEvent::Activate(centre.clone()));
                    }),
                ),
            )
            .child(
                item("menu-home", menu_label("Set _Home Person"), self.writable).when(
                    self.writable,
                    |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            cx.emit(TreeEvent::SetHome(home.clone()));
                        }))
                    },
                ),
            )
            .child(div().my_1().h(px(1.)).bg(rgb(0xeceeec)))
            .children(
                [
                    ("menu-edit", tr("Edit the person"), TreeEdit::Person, true),
                    (
                        "menu-father",
                        tr("Add the father"),
                        TreeEdit::Father,
                        !kin.father,
                    ),
                    (
                        "menu-mother",
                        tr("Add the mother"),
                        TreeEdit::Mother,
                        !kin.mother,
                    ),
                    (
                        "menu-sibling",
                        tr("Add a brother or sister"),
                        TreeEdit::Sibling,
                        kin.parents,
                    ),
                    ("menu-spouse", tr("Add a spouse"), TreeEdit::Spouse, true),
                    ("menu-child", tr("Add a child"), TreeEdit::Child, true),
                ]
                .into_iter()
                .map(|(id, text, edit, possible)| {
                    let handle = card.handle.clone();
                    // A father or mother the person already has is not added again; a sibling needs a parent family.
                    let enabled = self.writable && possible;
                    item(id, text, enabled).when(enabled, |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            cx.emit(TreeEvent::Edit(handle.clone(), edit));
                        }))
                    })
                }),
            );
        Some(
            deferred(anchored().position(at).snap_to_window().child(menu))
                .with_priority(1)
                .into_any_element(),
        )
    }
}
