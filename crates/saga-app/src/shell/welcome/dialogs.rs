//! The dialogs over the window: a locked tree, About, a failed import.

use gpui::prelude::*;
use gpui::{AnyElement, App, ClipboardItem, Context, FontWeight, Role, div, px, rgb};

use crate::i18n::tr;
use crate::shell::Workspace;
use crate::shell::welcome::{Dialog, act};
use crate::start::{about, lock_dialog};
use crate::ui::{fonts, theme};

/// The dialog over the window, if one is shown.
pub fn render_dialog(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<AnyElement> {
    let dialog = ws.dialog(cx)?;
    Some(match dialog {
        Dialog::Lock(question) => lock_dialog::render(
            &question,
            act(cx, |this, window, cx| this.answer_lock(false, window, cx)),
            act(cx, |this, window, cx| this.answer_lock(true, window, cx)),
        )
        .into_any_element(),
        Dialog::ImportFailed(failed) => {
            let details = failed.details();
            crate::start::exchange_view::render_failed(
                &failed,
                Box::new(move |_, _, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(details.clone()))
                }),
                act(cx, |this, _, cx| this.show_dialog(None, cx)),
                act(cx, |this, window, cx| {
                    this.show_dialog(None, cx);
                    this.import_dialog(window, cx);
                }),
            )
            .into_any_element()
        }
        Dialog::About(info) => {
            let text = info.info_text();
            about::render(
                &info,
                Box::new(move |_, _, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                }),
                act(cx, |this, _, cx| this.show_dialog(None, cx)),
                |url| Box::new(move |_, _, cx: &mut App| cx.open_url(url)),
            )
            .into_any_element()
        }
        Dialog::Update(update) => ws.render_update_dialog(&update, cx),
        Dialog::Information { name, lines } => {
            let title = tr("Database Information");
            let body = div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_size(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(format!("{title} · {name}")),
                )
                .child(lock_dialog::details(&lines))
                .child(
                    div().flex().child(div().flex_1()).child(
                        lock_dialog::button("info-ok", tr("OK"), true, false)
                            .on_click(act(cx, |this, _, cx| this.show_dialog(None, cx))),
                    ),
                );
            lock_dialog::frame("tree-information", title, Role::Dialog, 560., body)
                .into_any_element()
        }
    })
}
