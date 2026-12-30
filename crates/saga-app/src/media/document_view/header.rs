//! The document view: the bar over the image.

use gpui::prelude::*;
use gpui::{Context, FontWeight, Role, SharedString, div, px, rgb};

use crate::i18n::tr;
use crate::media::document_view::{
    DocumentEvent, DocumentView, DrawTarget, GROUND_LINE, GROUND_MUTED, GROUND_TEXT, HEADER,
};
use crate::ui::fonts;

impl DocumentView {
    pub(super) fn tool(
        id: &'static str,
        label: String,
        glyph: impl Into<SharedString>,
        on: bool,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .h(px(36.))
            .min_w(px(36.))
            .px_2()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.))
            .text_color(rgb(GROUND_TEXT))
            .text_size(px(15.))
            .cursor_pointer()
            .when(on, |d| d.bg(rgb(0x2b3835)))
            .hover(|d| d.bg(rgb(0x2b3835)))
            .child(glyph.into())
    }

    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let separator = || div().w(px(1.)).h(px(24.)).bg(rgb(0x33403d));
        let percent = format!("{} %", (self.current_scale() * 100.).round());
        div()
            .h(px(HEADER))
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .border_b_1()
            .border_color(rgb(GROUND_LINE))
            .text_color(rgb(GROUND_TEXT))
            .child(
                Self::tool("document-close", tr("Close"), "×", false)
                    .text_size(px(20.))
                    .on_click(cx.listener(|this, _, _, cx| this.leave(DocumentEvent::Close, cx))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.document.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(GROUND_MUTED))
                            .child(self.document.path.clone()),
                    ),
            )
            .child(div().flex_1())
            .when(
                self.writable && self.portrait.as_ref() == Some(&self.document.handle),
                |d| {
                    d.child(
                        Self::tool(
                            "document-change-portrait",
                            tr("Change the portrait"),
                            tr("Change the portrait"),
                            false,
                        )
                        .debug_selector(|| "document-change-portrait".to_owned())
                        .flex_none()
                        .border_1()
                        .border_color(rgb(GROUND_LINE))
                        .text_size(px(13.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.leave(DocumentEvent::ChangePortrait, cx)
                        })),
                    )
                },
            )
            .when(matches!(self.drawing, Some(DrawTarget::Rest(_))), |d| {
                d.child(
                    div()
                        .text_size(px(13.))
                        .child(tr("Draw the rest of the frame")),
                )
                .child(
                    crate::ui::form::link("document-other-image", tr("It is on another image…"))
                        .text_size(px(13.))
                        .text_color(rgb(0x9fd8d0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cards
                                .update(cx, |cards, cx| cards.choose_other_images(cx))
                        })),
                )
                .child(separator())
            })
            .when(self.strip.len() > 1, |d| {
                d.child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(GROUND_MUTED))
                        .child(format!("{} / {}", self.index + 1, self.strip.len())),
                )
                .child(separator())
            })
            .child(
                div()
                    .id("document-tools")
                    .role(Role::Toolbar)
                    .aria_label(tr("Image tools"))
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .child(
                        Self::tool("document-zoom-out", tr("Zoom out"), "−", false)
                            .on_click(cx.listener(|this, _, _, cx| this.zoom_out(cx))),
                    )
                    .child(
                        div()
                            .w(px(56.))
                            .text_center()
                            .text_size(px(13.))
                            .child(percent),
                    )
                    .child(
                        Self::tool("document-zoom-in", tr("Zoom in"), "+", false)
                            .on_click(cx.listener(|this, _, _, cx| this.zoom_in(cx))),
                    )
                    .child(
                        Self::tool(
                            "document-fit",
                            tr("Fit to window"),
                            "⤢",
                            self.scale.is_none(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
                    )
                    .child(
                        Self::tool("document-rotate", tr("Rotate"), "↻", self.turns != 0)
                            .on_click(cx.listener(|this, _, _, cx| this.rotate(cx))),
                    )
                    .child(
                        Self::tool(
                            "document-bw",
                            tr("Black and white"),
                            tr("B/W"),
                            self.black_and_white,
                        )
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_black_and_white(cx))),
                    ),
            )
    }
}
