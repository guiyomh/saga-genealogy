//! The panel of the media screen: the media selected, with its image, what can be done with it, its tags and who it illustrates; or the media ticked, for what is done to all of them.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, Role, SharedString, Stateful, div, img, px, rgb,
};
use gpui_component::input::Input;
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::records::list::model::{Detail, MediaPanel, Row, TagChoice};
use crate::records::list::view::media_bar::dot;
use crate::records::list::view::{ListEvent, ListView};
use crate::ui::form::{button, link};
use crate::ui::selectable::selectable;
use crate::ui::{fonts, theme};

/// The most small pictures the panel of the media ticked shows.
const PICTURES: usize = 12;

/// "Show in the Finder", with the name of the file manager of the system.
fn show_label() -> String {
    if cfg!(target_os = "macos") {
        tr("Show in Finder")
    } else if cfg!(windows) {
        tr("Show in Explorer")
    } else {
        tr("Show in its folder")
    }
}

/// The title of a part of the panel.
fn part(title: String) -> gpui::Div {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::MUTED))
        .child(title.to_uppercase())
}

/// The panel, on the right.
fn aside(label: String) -> Stateful<gpui::Div> {
    div()
        .id("list-detail")
        .role(Role::Complementary)
        .aria_label(label)
        .w(px(340.))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap_4()
        .p_5()
        .overflow_y_scroll()
        .bg(rgb(theme::PANEL))
        .border_l_1()
        .border_color(rgb(theme::LINE))
}

fn heading(title: String) -> gpui::Div {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::INK))
        .child(selectable("detail-title", title))
}

/// A tag, set (`on`) or not.
fn tag_chip(id: String, tag: &TagChoice, on: bool) -> Stateful<gpui::Div> {
    let selector = id.clone();
    div()
        .id(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .aria_label(tag.name.clone())
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .py_1()
        .rounded_full()
        .border_1()
        .border_color(rgb(if on { theme::ACCENT } else { theme::LINE }))
        .when(on, |d| d.bg(rgb(theme::ACCENT_TINT)))
        .text_size(px(13.))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(dot(tag.color))
        .child(tag.name.clone())
}

impl ListView {
    /// Every tag of the tree, those of the media of the panel (`own`) marked: a click sets one or takes it off. Under them, the name of a new one.
    fn render_tag_choices(
        &self,
        own: impl Fn(&Handle) -> bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chips = self.model.tags().iter().enumerate().map(|(at, tag)| {
            let on = own(&tag.handle);
            let name = tag.name.clone();
            tag_chip(format!("detail-tag-{at}"), tag, on)
                .role(Role::CheckBox)
                .on_click(cx.listener(move |this, _, _, cx| this.tag(name.clone(), !on, cx)))
        });
        let chips: Vec<_> = chips.collect();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().flex_wrap().gap_2().children(chips))
            .child(Input::new(&self.media.new_tag))
            .into_any_element()
    }

    /// The tags of the media selected: a click shows the media that have it. "+ Tag" gives the others.
    fn render_tags_of(&self, tags: &[Handle], cx: &mut Context<Self>) -> AnyElement {
        let mut body = div().flex().flex_col().gap_2().child(part(gramps("Tags")));
        if self.media.tagging && self.writable {
            return body
                .child(self.render_tag_choices(|tag| tags.contains(tag), cx))
                .child(link("detail-tags-done", tr("Finish")).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.media.tagging = false;
                        cx.notify();
                    },
                )))
                .into_any_element();
        }
        let own = self.model.tags().iter().enumerate();
        let own = own.filter(|(_, tag)| tags.contains(&tag.handle));
        let chips: Vec<_> = own
            .map(|(at, tag)| {
                let handle = tag.handle.clone();
                tag_chip(format!("detail-tag-{at}"), tag, false)
                    .role(Role::Button)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.set_tags([handle.clone()].into());
                        cx.notify();
                    }))
            })
            .collect();
        if chips.is_empty() && !self.writable {
            return div().into_any_element();
        }
        body = body.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(chips)
                .when(self.writable, |d| {
                    d.child(link("detail-tags-edit", tr("+ Tag")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.media.tagging = true;
                            cx.notify();
                        },
                    )))
                }),
        );
        body.into_any_element()
    }

    /// What can be done with the media: look at it, show its file, get its image, open its page.
    fn render_media_actions(
        &self,
        media: &MediaPanel,
        handle: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let send = |id: &'static str, text: String, event: ListEvent, cx: &mut Context<Self>| {
            button(id, text, false).on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
        };
        let own = handle.to_owned();
        let running = self.batch.as_ref().is_some_and(|b| b.running);
        let mut actions = Vec::new();
        if let Some(asked) = media.web.filter(|_| self.writable && !running) {
            let text = if asked && media.picture.is_none() {
                tr("Try again")
            } else {
                tr("Download this image")
            };
            let event = ListEvent::DownloadWebImage(own.clone());
            actions.push(send("media-fetch", text, event, cx));
        }
        if media.picture.is_some() {
            let event = ListEvent::View(own.clone());
            actions.push(send("media-view", tr("View large"), event, cx));
        }
        if media.file.is_some() {
            let event = ListEvent::ShowFiles(vec![own]);
            actions.push(send("media-show", show_label(), event, cx));
        }
        if let Some((url, archive)) = media.page.clone() {
            let text = if archive {
                tr("Open the archive's page")
            } else {
                tr("Open the web page")
            };
            actions.push(
                button("media-page", format!("{text} ↗"), false)
                    .on_click(move |_, _, cx| cx.open_url(&url)),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children(actions)
            .into_any_element()
    }

    /// The image, which opens large; without one, why.
    fn render_media_picture(
        &self,
        media: &MediaPanel,
        handle: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(path) = media.picture.clone() {
            let handle = handle.to_owned();
            return div()
                .id("detail-image")
                .debug_selector(|| "detail-image".to_owned())
                .role(Role::Button)
                .aria_label(tr("View large"))
                .w_full()
                .h(px(240.))
                .flex_none()
                .rounded(px(10.))
                .overflow_hidden()
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::HOVER))
                .cursor_pointer()
                .child(img(path).size_full().object_fit(ObjectFit::Contain))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(ListEvent::View(handle.clone()))))
                .into_any_element();
        }
        let (why, hint) = media.missing.clone().unwrap_or_default();
        div()
            .flex_none()
            .p_4()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .rounded(px(10.))
            .border_1()
            .border_dashed()
            .border_color(rgb(theme::MUTED))
            .bg(rgb(theme::HOVER))
            .text_size(px(13.))
            .text_center()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(why))
            .when(!hint.is_empty(), |d| {
                d.child(div().text_color(rgb(theme::MUTED)).child(hint))
            })
            .into_any_element()
    }

    /// Who and what the media illustrates, each with a link to its page.
    fn render_uses(&self, media: &MediaPanel, cx: &mut Context<Self>) -> AnyElement {
        let lines = media.uses.iter().enumerate().map(|(at, one)| {
            let (key, handle) = one.target.clone();
            let selector = format!("detail-use-{at}");
            div()
                .id(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .role(Role::Link)
                .aria_label(format!("{} {}", one.who, one.what))
                .flex()
                .flex_wrap()
                .gap_2()
                .text_size(px(13.))
                .cursor_pointer()
                .child(
                    div()
                        .text_color(rgb(theme::ACCENT))
                        .hover(|d| d.underline())
                        .child(one.who.clone()),
                )
                .child(div().text_color(rgb(theme::MUTED)).child(one.what.clone()))
                .on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(ListEvent::Open(key, handle.clone()))),
                )
        });
        let lines: Vec<_> = lines.collect();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(part(tr("Illustrates")))
            .when(lines.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(tr("Nothing in the tree uses it.")),
                )
            })
            .children(lines)
            .into_any_element()
    }

    /// The panel of a media object.
    pub(super) fn render_media(
        &self,
        detail: &Detail,
        media: &MediaPanel,
        handle: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fields = detail.fields.iter().enumerate().map(|(f, (label, value))| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(part(label.clone()))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::INK))
                        .child(selectable(format!("detail-field-{f}"), value.clone())),
                )
        });
        let fields: Vec<_> = fields.collect();
        aside(media.name.clone())
            .child(self.render_media_picture(media, handle, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(heading(media.name.clone()))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(format!("{} · {}", media.note, detail.id)),
                    ),
            )
            .child(self.render_media_actions(media, handle, cx))
            .child(self.render_tags_of(&media.tags, cx))
            .child(self.render_uses(media, cx))
            .children(fields)
            .children(self.render_sections(detail, cx))
            .children(self.render_actions(handle, cx))
            .into_any_element()
    }

    /// The panel of the media ticked: what is chosen there is for all of them.
    pub(super) fn render_ticked_media(&self, cx: &mut Context<Self>) -> AnyElement {
        let ticked: Vec<&Row> = self
            .state
            .rows
            .iter()
            .filter(|row| self.state.checked.contains(&row.handle))
            .collect();
        let title = match ticked.len() {
            1 => tr("1 media ticked"),
            n => tr("%d media ticked").replace("%d", &n.to_string()),
        };
        let pictures = ticked.iter().filter_map(|row| row.thumb.clone());
        let pictures: Vec<_> = pictures
            .take(PICTURES)
            .map(|path| {
                div()
                    .w(px(66.))
                    .h(px(52.))
                    .rounded(px(6.))
                    .overflow_hidden()
                    .child(img(path).size_full().object_fit(ObjectFit::Cover))
            })
            .collect();
        let all_have = |tag: &Handle| {
            ticked.iter().all(|row| {
                let card = row.card.as_ref();
                card.is_some_and(|card| card.tags.contains(tag))
            })
        };
        let handles: Vec<Handle> = ticked.iter().map(|row| row.handle.clone()).collect();
        let shown = handles.clone();
        aside(title.clone())
            .child(
                div().flex().flex_col().gap_1().child(heading(title)).child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(tr("What you choose here is for all of them.")),
                ),
            )
            .child(div().flex().flex_wrap().gap_2().children(pictures))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(part(tr("Tag them")))
                    .child(self.render_tag_choices(all_have, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(button("media-show", show_label(), false).on_click(
                        cx.listener(move |_, _, _, cx| {
                            cx.emit(ListEvent::ShowFiles(shown.clone()))
                        }),
                    ))
                    .child(
                        button("media-delete-ticked", tr("Delete…"), false).on_click(cx.listener(
                            move |_, _, _, cx| cx.emit(ListEvent::DeleteMedia(handles.clone())),
                        )),
                    )
                    .child(
                        link("media-untick", tr("Untick all"))
                            .on_click(cx.listener(|this, _, _, cx| this.clear_checks(cx))),
                    ),
            )
            .into_any_element()
    }
}
