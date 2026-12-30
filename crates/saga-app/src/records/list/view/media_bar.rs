//! What the media screen has over its cards: the text filter, the menu of the tags, the order of the grid, and the line that says how many images are still on the web.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, SharedString, Window, div, px, rgb};
use gpui_component::VirtualListScrollHandle;
use gpui_component::input::{InputEvent, InputState};
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::media::media_list::TO_FETCH;
use crate::records::list::state::UNTAGGED;
use crate::records::list::view::{ListEvent, ListView};
use crate::ui::checkbox::tick;
use crate::ui::form::{link, small_button};
use crate::ui::{menu, theme};

/// The menu open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Menu {
    Tags,
    Order,
}

/// What the media screen has open.
pub(super) struct MediaControls {
    menu: Option<Menu>,
    /// The order of the grid.
    order: usize,
    /// The panel shows every tag, to set them.
    pub(super) tagging: bool,
    /// The name of a new tag.
    pub(super) new_tag: Entity<InputState>,
    pub(super) scroll: VirtualListScrollHandle,
}

impl MediaControls {
    pub(super) fn new(window: &mut Window, cx: &mut Context<ListView>) -> Self {
        let new_tag = cx.new(|cx| InputState::new(window, cx).placeholder(tr("New tag")));
        cx.subscribe_in(
            &new_tag,
            window,
            |this, state, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let name = state.read(cx).value().trim().to_owned();
                    if !name.is_empty() {
                        state.update(cx, |state, cx| state.set_value("", window, cx));
                        this.tag(name, true, cx);
                    }
                }
            },
        )
        .detach();
        MediaControls {
            menu: None,
            order: 0,
            tagging: false,
            new_tag,
            scroll: VirtualListScrollHandle::new(),
        }
    }
}

/// The dot of a tag, in its colour.
pub(super) fn dot(color: Option<u32>) -> gpui::Div {
    div()
        .size(px(9.))
        .flex_none()
        .rounded_full()
        .bg(rgb(color.unwrap_or(theme::MUTED)))
}

impl ListView {
    /// After a load: the grid follows its order, and what is chosen and gone is left.
    pub(super) fn sync_media(&mut self) {
        let orders = self.model.orders().len();
        self.state.order = (orders > 0).then(|| self.media.order.min(orders - 1));
        let tags = self.model.tags();
        self.state
            .tags
            .retain(|h| h == UNTAGGED || tags.iter().any(|tag| tag.handle == *h));
        let filters = self.model.filters();
        if filters.get(self.state.filter).is_some_and(String::is_empty) {
            self.state.filter = 0;
        }
    }

    /// A click on a media: the panel is about it, no longer about those ticked.
    pub(super) fn pick(&mut self, handle: &str, cx: &mut Context<Self>) {
        if !self.state.checked.is_empty() {
            self.clear_checks(cx);
        }
        self.select(handle, cx);
    }

    /// The media the panel is about: those ticked, else the one selected.
    pub(super) fn media_shown(&self) -> Vec<Handle> {
        if self.state.checked.is_empty() {
            self.selected.iter().cloned().collect()
        } else {
            self.checked_handles()
        }
    }

    /// Ask to set a tag on the media of the panel, or to take it off them.
    pub(super) fn tag(&mut self, name: String, on: bool, cx: &mut Context<Self>) {
        let media = self.media_shown();
        if !media.is_empty() {
            cx.emit(ListEvent::TagMedia { media, name, on });
        }
    }

    /// Follow this order of the grid (`ListModel::orders`).
    pub fn set_order(&mut self, order: usize, cx: &mut Context<Self>) {
        self.media.order = order;
        self.media.menu = None;
        self.sync_media();
        self.state.update();
        cx.notify();
    }

    fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.media.menu = (self.media.menu != Some(menu)).then_some(menu);
        cx.notify();
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.media.menu = None;
        cx.notify();
    }

    /// The text filter, the tags and the order.
    pub(super) fn render_media_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let orders = self.model.orders();
        let order = self.state.order.and_then(|at| orders.get(at).cloned());
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(self.render_text_filter())
            .child(self.render_tags_menu(cx))
            .child(div().flex_1())
            .children(order.map(|order| {
                let button = menu::button("list-order".to_owned(), order)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(Menu::Order, cx)));
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("Order by")),
                    )
                    .child(
                        div()
                            .relative()
                            .child(button)
                            .when(self.media.menu == Some(Menu::Order), |d| {
                                d.child(self.render_orders(orders, cx))
                            }),
                    )
            }))
    }

    fn render_orders(&self, orders: Vec<String>, cx: &mut Context<Self>) -> AnyElement {
        let items = orders
            .into_iter()
            .enumerate()
            .map(|(at, label)| {
                let item = menu::item(format!("list-order-{at}"), label)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_order(at, cx)));
                (self.state.order == Some(at), item.into_any_element())
            })
            .collect();
        let list = menu::list("list-orders".to_owned(), items)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_menu(cx)));
        menu::under(list)
    }

    /// "Tags": "Tag: Portrait" with one chosen, "Tags · 2" with several.
    fn render_tags_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = &self.state.tags;
        let name = |handle: &Handle| {
            let mut tags = self.model.tags().iter();
            tags.find(|tag| tag.handle == *handle)
                .map_or_else(|| tr("Without a tag"), |tag| tag.name.clone())
        };
        let mut handles = chosen.iter();
        let label = match (handles.next(), handles.next()) {
            (None, _) => gramps("Tags"),
            (Some(one), None) => tr("Tag: %s").replace("%s", &name(one)),
            _ => tr("Tags · %d").replace("%d", &chosen.len().to_string()),
        };
        let button = menu::button("list-tags".to_owned(), label)
            .when(!chosen.is_empty(), |d| {
                d.border_color(rgb(theme::ACCENT))
                    .bg(rgb(theme::ACCENT_TINT))
            })
            .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(Menu::Tags, cx)));
        div()
            .relative()
            .child(button)
            .when(self.media.menu == Some(Menu::Tags), |d| {
                d.child(menu::under(self.render_tags(cx)))
            })
    }

    fn render_tags(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let line = |at: usize, handle: Handle, name: String, color: Option<u32>, count: usize| {
            let on = self.state.tags.contains(&handle);
            let selector = format!("list-tag-{at}");
            div()
                .id(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .role(gpui::Role::CheckBox)
                .aria_label(name.clone())
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_1p5()
                .rounded_md()
                .text_size(px(14.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .child(tick(on))
                .child(dot(color))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::MUTED))
                        .child(count.to_string()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.toggle_tag(&handle);
                    cx.notify();
                }))
        };
        let tags = self.model.tags();
        let lines = tags.iter().enumerate().map(|(at, tag)| {
            line(
                at,
                tag.handle.clone(),
                tag.name.clone(),
                tag.color,
                tag.count,
            )
        });
        let lines: Vec<_> = lines
            .chain([line(
                tags.len(),
                UNTAGGED.to_owned(),
                tr("Without a tag"),
                Some(theme::LINE),
                self.model.untagged(),
            )])
            .collect();
        let records = self.model.records_to_tag();
        div()
            .id("list-tags-menu")
            .occlude()
            .w(px(300.))
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .rounded(px(10.))
            .bg(rgb(theme::PANEL))
            .border_1()
            .border_color(rgb(theme::LINE))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_menu(cx)))
            .child(
                div()
                    .id("list-tags-lines")
                    .max_h(px(320.))
                    .overflow_y_scroll()
                    .children(lines),
            )
            .child(
                div()
                    .px_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr(
                        "Shows the media that have at least one of the tags ticked.",
                    )),
            )
            .when(self.writable && records > 0, |d| {
                let text = tr("Tag the images of records (%d)").replace("%d", &records.to_string());
                d.child(
                    div()
                        .px_2()
                        .child(link("list-tag-records", text).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.close_menu(cx);
                                cx.emit(ListEvent::TagRecords);
                            },
                        ))),
                )
            })
            .child(
                div()
                    .px_2()
                    .flex()
                    .justify_between()
                    .child(
                        link("list-tags-none", tr("Untick all")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.set_tags(Default::default());
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        link("list-tags-close", tr("Close"))
                            .on_click(cx.listener(|this, _, _, cx| this.close_menu(cx))),
                    ),
            )
    }

    /// "12 images are still on the web, not on your computer.", with what shows them and what downloads them; nothing while a download runs, or says how it ended.
    pub(super) fn render_web_band(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = self.model.web_images();
        if count == 0 || self.batch.is_some() {
            return None;
        }
        let text = match count {
            1 => tr("1 image is still on the web, not on your computer."),
            n => tr("%d images are still on the web, not on your computer.")
                .replace("%d", &n.to_string()),
        };
        Some(
            div()
                .id("list-web")
                .mx_6()
                .mb_3()
                .px_4()
                .py_2()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .text_size(px(13.))
                .child(div().flex_1().min_w(px(220.)).child(text))
                .when(self.state.filter != TO_FETCH, |d| {
                    d.child(link("list-web-show", tr("See which")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.state.set_filter(TO_FETCH);
                            cx.notify();
                        },
                    )))
                })
                .when(self.writable, |d| {
                    d.child(
                        small_button("list-download-web", tr("Download the web images")).on_click(
                            cx.listener(|_, _, _, cx| cx.emit(ListEvent::DownloadWebImages)),
                        ),
                    )
                })
                .into_any_element(),
        )
    }
}
