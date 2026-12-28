//! What the pages that edit a record share: the lines of a form, the parts that fold, the events (`crate::records::event_block`) and the visibility.

pub mod blocks;
pub mod parts;

use gpui::{
    AnyElement, App, Context, EventEmitter, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, rgb,
};

use crate::i18n::tr;
use crate::records::editor::frame::EditorEvent;
use crate::records::event_block::{EventPage, Light};
use crate::records::form_page::parts::{NARROW, PRIVATE, PRIVATE_TINT, action, hint, icon, wrap};
use crate::ui::form::{button, error_banner};
use crate::ui::{colors, fonts, theme};

/// A part of a page, in the list beside it.
pub struct Entry {
    pub section: usize,
    pub title: String,
    /// For an event.
    pub light: Option<Light>,
}

impl Entry {
    pub fn new(section: usize, title: String) -> Self {
        Entry {
            section,
            title,
            light: None,
        }
    }
}

/// A page that edits a record in place of what shows it: a bar with Cancel and Save, the parts of the form in one card that scrolls, and the list of the parts beside it.
pub trait FormPage: EventPage + EventEmitter<EditorEvent> {
    /// What its elements are named after.
    const ID: &'static str;

    fn title(&self) -> String;
    fn error(&self) -> Option<&(String, String)>;
    fn is_private(&self) -> bool;
    fn set_private(&mut self, private: bool, cx: &mut Context<Self>);
    /// What the link before the bar says.
    fn back_label(&self) -> String;
    /// Whether the page holds something the tree does not.
    fn is_changed(&self, cx: &App) -> bool;
    /// Whether "Save and add another" is offered.
    fn adds_another(&self) -> bool;
    fn focus(&self) -> &FocusHandle;
    fn scroll(&self) -> &ScrollHandle;
    /// Show a part of the page.
    fn go_to(&mut self, section: usize, cx: &mut Context<Self>);
    /// The parts of the page.
    fn entries(&self, cx: &App) -> Vec<Entry>;

    fn private_badge(&self) -> Option<gpui::Div> {
        self.is_private().then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_1p5()
                .px_2p5()
                .py_1()
                .rounded_full()
                .bg(rgb(PRIVATE_TINT))
                .text_size(px(13.))
                .text_color(rgb(PRIVATE))
                .child(icon("lock", 14., PRIVATE))
                .child(tr("Private"))
        })
    }

    /// "Public" or "Private": two sides, the chosen one lit, with its padlock.
    fn render_visibility(&self, cx: &mut Context<Self>) -> AnyElement {
        let sides = [
            (false, "lock-open", tr("Public"), theme::ACCENT),
            (true, "lock", tr("Private"), PRIVATE),
        ]
        .map(|(private, picture, text, color)| {
            let on = self.is_private() == private;
            let ink = if on { theme::PANEL } else { colors::MUTED_2 };
            let side = if private { "private" } else { "public" };
            let id = format!("{}-{side}", Self::ID);
            let selector = id.clone();
            div()
                .id(SharedString::from(id))
                .debug_selector(move || selector.clone())
                .role(Role::RadioButton)
                .aria_label(text.clone())
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .w(px(128.))
                .h(px(38.))
                .rounded(px(8.))
                .cursor_pointer()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(ink))
                .when(on, |d| d.bg(rgb(color)))
                .on_click(cx.listener(move |this, _, _, cx| this.set_private(private, cx)))
                .child(icon(picture, 17., ink))
                .child(text)
        });
        let sentence = if self.is_private() {
            tr("This record is left out of an export without private data.")
        } else {
            tr("This record is present in the exports without private data.")
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_4()
            .pt_5()
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .p_1()
                    .rounded(px(11.))
                    .bg(rgb(0xe6eae5))
                    .children(sides),
            )
            .child(hint(sentence).flex_1().min_w(px(220.)))
            .into_any_element()
    }

    /// The bar that stays above the form.
    fn render_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let status = if self.is_changed(cx) {
            tr("Changes not saved")
        } else {
            tr("No changes")
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .py_3()
            .child(action(
                format!("{}-back", Self::ID),
                self.back_label(),
                cx,
                |_, _, cx| cx.emit(EditorEvent::Dismiss),
            ))
            .child(hint(status).flex_1().text_right())
            .child(
                button("editor-cancel", tr("Cancel"), false)
                    .bg(rgb(theme::PANEL))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Cancel))),
            )
            .when(self.adds_another(), |d| {
                d.child(
                    button("editor-save-another", tr("Save and add another"), false)
                        .bg(rgb(theme::PANEL))
                        .on_click(
                            cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Save { another: true })),
                        ),
                )
            })
            .child(
                button("editor-save", tr("Save"), true).on_click(
                    cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Save { another: false })),
                ),
            )
    }

    /// "On this page": the parts, each with a click to it, and the light of the events.
    fn render_contents(&self, cx: &mut Context<Self>) -> gpui::Div {
        let entries = self.entries(cx).into_iter().map(|entry| {
            let Entry {
                section,
                title,
                light,
            } = entry;
            let (fill, ring, word) = match light {
                Some(Light::Sourced) => (theme::ACCENT, theme::ACCENT, tr("sourced")),
                Some(Light::Unsourced) => (colors::NONE, colors::NONE, tr("to be sourced")),
                Some(Light::Empty) => (theme::PANEL, colors::MUTED_2, tr("empty")),
                None => (theme::PANEL, theme::PANEL, String::new()),
            };
            div()
                .id(("page-contents", section))
                .debug_selector(move || format!("{}-contents-{section}", Self::ID))
                .role(Role::Link)
                .aria_label(title.clone())
                .flex()
                .items_center()
                .gap_2p5()
                .p_2()
                .rounded(px(7.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |this, _, _, cx| this.go_to(section, cx)))
                .child(
                    div()
                        .size(px(9.))
                        .flex_none()
                        .rounded_full()
                        .border_1()
                        .bg(rgb(fill))
                        .border_color(rgb(ring)),
                )
                .child(div().flex_1().min_w_0().child(title))
                .child(hint(word).text_size(px(12.)))
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(236.))
            .gap_0p5()
            .px_3()
            .py_4()
            .rounded(px(14.))
            .bg(rgb(theme::PANEL))
            .text_size(px(14.))
            .child(hint(tr("On this page")).px_2().pb_2())
            .children(entries)
    }

    /// The page with the parts of its form.
    fn render_page(
        &self,
        sections: Vec<AnyElement>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let error = error_banner(&self.error().cloned()).map(IntoElement::into_any_element);
        let narrow = window.viewport_size().width < px(NARROW);
        let title = wrap()
            .child(
                div()
                    .max_w_full()
                    .font_family(fonts::TITLE)
                    .text_size(px(26.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title()),
            )
            .children(self.private_badge());
        let mut sections = sections.into_iter();
        let first = sections.next();
        let form = div()
            .id("page-form")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(self.scroll())
            .flex()
            .flex_col()
            .gap(px(28.))
            .px_8()
            .py_6()
            .rounded(px(14.))
            .bg(rgb(theme::PANEL))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap_4()
                    .child(title)
                    .children(first),
            )
            .children(sections.map(|s| div().flex_none().child(s)));
        div()
            .id("editor")
            .debug_selector(|| "editor".to_owned())
            .role(Role::Form)
            .aria_label(self.title())
            .track_focus(self.focus())
            .flex()
            .flex_col()
            .size_full()
            .px_7()
            .pb_5()
            .bg(rgb(theme::BG))
            .text_color(rgb(theme::INK))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                let keys = &event.keystroke;
                if keys.key == "escape" {
                    cx.emit(EditorEvent::Dismiss);
                } else if keys.key == "enter" && (keys.modifiers.platform || keys.modifiers.control)
                {
                    cx.emit(EditorEvent::Save { another: false });
                }
            }))
            .child(self.render_bar(cx))
            .children(error.map(|e| div().flex_none().pb_3().child(e)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap_6()
                    .child(form)
                    .when(!narrow, |d| d.child(self.render_contents(cx))),
            )
            .into_any_element()
    }
}
