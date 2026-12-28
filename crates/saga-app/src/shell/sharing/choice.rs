//! The window that shows what two people changed in the same record, for the user to choose what to keep.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role as AriaRole, div, px, rgb};
use saga_db::clock::hour_of_today;

use crate::i18n::tr;
use crate::sharing::conflicts::{label, record_name, text};
use crate::sharing::parts::{dialog, spacer};
use crate::shell::Workspace;
use crate::shell::sharing::dialogs::{main_button, show};
use crate::ui::theme;

impl Workspace {
    /// Both versions of each thing two people changed.
    pub(crate) fn render_choice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (choice, db) = (self.choice()?, &self.tree()?.db);
        let name = choice
            .conflicts
            .iter()
            .find_map(|(c, _)| record_name(db, c));
        let by = choice.by.clone().unwrap_or_else(|| tr("Someone"));
        let title = match name {
            Some(name) => tr("%(who)s has also changed %(what)s")
                .replace("%(who)s", &by)
                .replace("%(what)s", &name),
            None => tr("%s has also changed this record").replace("%s", &by),
        };
        let rows = choice.conflicts.iter().enumerate().map(|(i, (c, theirs))| {
            let other = match hour_of_today(c.time) {
                Some(hour) => tr("%(who)s, at %(hour)s")
                    .replace("%(who)s", &by)
                    .replace("%(hour)s", &hour),
                None => by.clone(),
            };
            let version = |value| text(db, c, value).unwrap_or_else(|| tr("Another version"));
            let label = label(db, c);
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(label.clone()),
                )
                .child(
                    div()
                        .id(("collaboration-conflict", i))
                        .role(AriaRole::RadioGroup)
                        .aria_label(label)
                        .flex()
                        .gap_3()
                        .child(card(i, false, !theirs, tr("You"), version(&c.mine), cx))
                        .child(card(i, true, *theirs, other, version(&c.theirs), cx)),
                )
        });
        let rows = div()
            .id("collaboration-conflicts")
            .max_h(px(380.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .children(rows);
        let back = crate::start::lock_dialog::button(
            "collaboration-cancel",
            tr("Back to what I typed"),
            false,
            false,
        );
        Some(dialog(
            title,
            tr(
                "Nothing is lost: choose what to keep. The rest of your changes and theirs is kept.",
            ),
            680.,
            vec![rows.into_any_element()],
            None,
            vec![
                back.on_click(show(cx, None)).into_any_element(),
                spacer(),
                main_button(tr("Save these choices"), cx),
            ],
        ))
    }
}

/// One of two versions: whose it is, and what it says.
pub(crate) fn card(
    index: usize,
    theirs: bool,
    chosen: bool,
    who: String,
    text: String,
    cx: &mut Context<Workspace>,
) -> impl IntoElement {
    let side = if theirs { "theirs" } else { "mine" };
    let id = format!("collaboration-keep-{side}-{index}");
    let (border, ground) = if chosen {
        (theme::ACCENT, 0xeef6f4)
    } else {
        (0xb9c1bb, theme::PANEL)
    };
    div()
        .id(gpui::SharedString::from(id.clone()))
        .debug_selector(move || id)
        .role(AriaRole::RadioButton)
        .aria_label(format!("{who}: {text}"))
        .aria_selected(chosen)
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(border))
        .bg(rgb(ground))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.choose(index, theirs, cx)))
        .child(
            div()
                .size(px(18.))
                .flex_none()
                .rounded_full()
                .border_1()
                .border_color(rgb(border))
                .flex()
                .items_center()
                .justify_center()
                .when(chosen, |d| {
                    d.child(div().size(px(10.)).rounded_full().bg(rgb(theme::ACCENT)))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(who),
                )
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .line_clamp(4)
                        .child(text),
                ),
        )
}
