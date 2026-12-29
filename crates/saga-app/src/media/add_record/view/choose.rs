//! "Add a record", the first step: where the image comes from.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, ExternalPaths, FontWeight, Role, SharedString, div, px, rgb, rgba,
};
use gpui_component::input::Input;

use crate::i18n::tr;
use crate::media::add_record::model::{Images, Preview};
use crate::media::add_record::view::{AddRecord, AddRecordEvent, Step};
use crate::ui::form::{button, error_banner, label};
use crate::ui::text::muted;
use crate::ui::{fonts, theme};

/// The green of the zone files are dropped on.
const ZONE: u32 = 0xf3f8f6;

impl AddRecord {
    pub(super) fn render_choose(&self, cx: &mut Context<Self>) -> AnyElement {
        let (title, who) = self.heading();
        let tile = |id: &'static str, title: String, text: String, on: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(title.clone())
                .flex_1()
                .min_w(px(180.))
                .p_4()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(if on { theme::ACCENT } else { theme::LINE }))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(muted(text))
        };
        let zone = div()
            .id("add-record-drop")
            .debug_selector(|| "add-record-drop".to_owned())
            .role(Role::Button)
            .aria_label(tr("Drop the image of the record here"))
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .py(px(36.))
            .px_5()
            .rounded(px(14.))
            .border_2()
            .border_dashed()
            .border_color(rgb(0x9fb8b2))
            .bg(rgb(ZONE))
            .cursor_pointer()
            .drag_over::<ExternalPaths>(|style, _, _, _| style.bg(rgb(theme::ACCENT_TINT)))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.choose_files(paths.paths().to_vec(), window, cx)
            }))
            .on_click(cx.listener(|this, _, window, cx| this.pick_files(window, cx)))
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ACCENT))
                    .child(tr("Drop the image of the record here")),
            )
            .child(muted(tr("or click to choose it: an image or a PDF")));
        let mut card = div()
            .id("add-record-choose")
            .w(gpui::relative(0.92))
            .max_w(px(780.))
            .max_h(gpui::relative(0.92))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .p(px(28.))
            .rounded(px(16.))
            .bg(rgb(theme::PANEL))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_family(fonts::TITLE)
                                    .text_size(px(22.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(muted(who)),
                    )
                    .child(
                        button("add-record-cancel", tr("Cancel"), false)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(AddRecordEvent::Close))),
                    ),
            )
            .children(error_banner(&self.error))
            .child(zone)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        tile(
                            "add-record-link",
                            tr("Paste a link"),
                            tr("The address of the record at the archives"),
                            self.step == Step::Link,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.go_to(Step::Link, cx);
                            this.link_input.update(cx, |s, cx| s.focus(window, cx));
                        })),
                    )
                    .child(
                        tile(
                            "add-record-tree",
                            tr("Choose in the tree"),
                            tr("An image you have already"),
                            self.step == Step::Tree,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.go_to(Step::Tree, cx);
                            this.query.update(cx, |s, cx| s.focus(window, cx));
                        })),
                    )
                    .child(
                        tile(
                            "add-record-no-image",
                            tr("Without an image"),
                            tr("The source only"),
                            false,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.show(Images::None, Preview::default(), Vec::new(), window, cx)
                        })),
                    ),
            );
        if self.step == Step::Link {
            card = card.child(self.render_link(cx));
        }
        if self.step == Step::Tree {
            card = card.child(self.render_tree_images(cx));
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x16201f52))
            .child(card)
            .into_any_element()
    }

    /// Another way to give the image: a download under way is forgotten.
    fn go_to(&mut self, step: Step, cx: &mut Context<Self>) {
        self.downloading = false;
        self.error = None;
        self.step = step;
        cx.notify();
    }

    fn render_link(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.downloading;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(label(tr("The address of the record at the archives")))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&self.link_input)))
                    .child(
                        button("add-record-use-link", tr("Continue"), !busy)
                            .flex_none()
                            .when(busy, |d| d.opacity(0.45))
                            .on_click(cx.listener(|this, _, window, cx| this.use_link(window, cx))),
                    ),
            )
            .when(busy, |d| {
                let text = tr("Downloading the image…");
                d.child(
                    muted(text.clone())
                        .id("add-record-downloading")
                        .role(Role::Status)
                        .aria_label(text),
                )
            })
    }

    fn render_tree_images(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let images = self.found.iter().enumerate().map(|(i, image)| {
            let handle = image.line.handle.clone();
            let count = match image.records {
                0 => tr("No record on this image"),
                1 => tr("1 record on this image"),
                n => tr("%d records on this image").replace("%d", &n.to_string()),
            };
            div()
                .id(SharedString::from(format!("add-record-image-{i}")))
                .debug_selector(move || format!("add-record-image-{i}"))
                .role(Role::Button)
                .aria_label(image.line.title.clone())
                .w(px(220.))
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_tree_image(&handle, window, cx)
                }))
                .child(crate::ui::picture::thumbnail(
                    self.thumbs.get(&image.line.handle).cloned(),
                    202.,
                    110.,
                ))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(image.line.title.clone()),
                )
                .child(muted(count))
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(label(tr("Look for an image of the tree")))
            .child(Input::new(&self.query))
            .when(self.found.is_empty(), |d| {
                d.child(muted(tr("No image has this name.")))
            })
            .child(div().flex().flex_wrap().gap_3().children(images))
    }
}
