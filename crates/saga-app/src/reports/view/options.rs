//! The options of a report, drawn by kind.

use std::collections::HashMap;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Role, SharedString, anchored, deferred, div, px, rgb};
use gpui_component::input::{Input, Textarea};
use saga_calc::pyvalue::PyValue;
use saga_reports::menu::{MenuOption, OptionKind};

use crate::i18n::tr;
use crate::reports::components::form::{check, row};
use crate::reports::model as reports;
use crate::reports::view::ReportsView;
use crate::reports::view::picker::{Pick, Picking};
use crate::ui::form::{button, chip, link};
use crate::ui::{assets, theme};

impl ReportsView {
    pub(super) fn render_option(
        &self,
        name: &str,
        option: &MenuOption,
        labels: &HashMap<String, String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let available = option.get_available();
        let widget = match &option.kind {
            OptionKind::Boolean => {
                let on = option.get_value().truth();
                let key = name.to_owned();
                return row(
                    None,
                    check(
                        format!("option-{name}"),
                        reports::wording(option.get_label()),
                        on,
                    )
                    .when(available, |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.apply(&key, PyValue::Bool(!on), cx)
                        }))
                    })
                    .into_any_element(),
                    &reports::wording(option.get_help()),
                    available,
                );
            }
            OptionKind::EnumeratedList(_)
            | OptionKind::Filter { .. }
            | OptionKind::Style { .. } => self.render_choices(name, option, available, cx),
            OptionKind::String | OptionKind::Number { .. } => self.render_field(name),
            OptionKind::Color => div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .size(px(22.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .bg(rgb(crate::preferences::settings::parse_hex(
                            &option.get_value().py_str(),
                        )
                        .unwrap_or(0xffffff))),
                )
                .child(self.render_field(name))
                .into_any_element(),
            OptionKind::Text => div()
                .w_full()
                .children(self.texts.get(name).map(Textarea::new))
                .into_any_element(),
            OptionKind::Person | OptionKind::Family | OptionKind::Media | OptionKind::Note => {
                let text = labels
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| option.get_value().py_str());
                let key = name.to_owned();
                let change = match option.kind {
                    OptionKind::Person => tr("Choose another person…"),
                    OptionKind::Family => tr("Choose another family…"),
                    _ => tr("Change…"),
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_3()
                            .child(div().min_w_0().text_size(px(14.)).child(text))
                            .when(available, |d| {
                                d.child(
                                    button(format!("option-{name}-change"), change, false)
                                        .max_w_full()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.start_picking(
                                                Picking::One(key.clone()),
                                                window,
                                                cx,
                                            )
                                        })),
                                )
                            }),
                    )
                    .children(self.render_picker(name, cx))
                    .into_any_element()
            }
            OptionKind::PersonList | OptionKind::PlaceList | OptionKind::SurnameColor => {
                self.render_list_option(name, option, labels, available, cx)
            }
            OptionKind::BooleanList { descriptions } => {
                let ticks = reports::boolean_list(option.get_value(), descriptions.len());
                let mut line = div().flex().flex_col().gap_1();
                for (i, description) in descriptions.iter().enumerate() {
                    let key = name.to_owned();
                    let ticks = ticks.clone();
                    line =
                        line.child(
                            check(format!("option-{name}-{i}"), description.clone(), ticks[i])
                                .when(available, |d| {
                                    d.on_click(cx.listener(move |this, _, _, cx| {
                                        let mut ticks = ticks.clone();
                                        ticks[i] = !ticks[i];
                                        this.apply(&key, reports::boolean_list_value(&ticks), cx)
                                    }))
                                }),
                        );
                }
                line.into_any_element()
            }
            OptionKind::Destination { .. } => self.render_field(name),
        };
        row(
            Some(reports::wording(option.get_label())),
            widget,
            &reports::wording(option.get_help()),
            available,
        )
    }

    fn render_field(&self, name: &str) -> AnyElement {
        div()
            .w(px(260.))
            .children(self.fields.get(name).map(Input::new))
            .into_any_element()
    }

    /// A row of choices, or a drop-down when there are more than four.
    fn render_choices(
        &self,
        name: &str,
        option: &MenuOption,
        available: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let items: Vec<(PyValue, String)> = option
            .get_items(false)
            .iter()
            .map(|(value, text)| (value.clone(), reports::wording(text)))
            .collect();
        let value = option.get_value();
        if items.len() <= 4 {
            let mut line = div().flex().flex_wrap().gap_2();
            for (i, (item, text)) in items.into_iter().enumerate() {
                let on = item.py_eq(value);
                let key = name.to_owned();
                let id = format!("option-{name}-{i}");
                line =
                    line.child(
                        chip(id.clone(), text, on)
                            .debug_selector(move || id)
                            // A long text (a filter named after a family) goes over lines, inside its card.
                            .max_w_full()
                            .rounded(px(16.))
                            .when(available, |d| {
                                d.on_click(cx.listener(move |this, _, _, cx| {
                                    this.apply(&key, item.clone(), cx)
                                }))
                            }),
                    );
            }
            return line.into_any_element();
        }
        let current = items
            .iter()
            .find(|(item, _)| item.py_eq(value))
            .map(|(_, text)| text.clone())
            .unwrap_or_else(|| value.py_str());
        let entries = items
            .into_iter()
            .map(|(item, text)| {
                let on = item.py_eq(value);
                let key = name.to_owned();
                let pick: Pick =
                    std::rc::Rc::new(move |this, cx| this.apply(&key, item.clone(), cx));
                (text, on, pick)
            })
            .collect();
        self.drop_down(&format!("option-{name}"), current, entries, available, cx)
    }

    /// A drop-down: a button showing `current`, which opens the list of `entries` (their text, whether it is the current one, what a click does); `id` names the button, its list (`{id}-menu`) and its entries (`{id}-item-{i}`).
    pub(super) fn drop_down(
        &self,
        id: &str,
        current: String,
        entries: Vec<(String, bool, Pick)>,
        available: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = id;
        let open = self.open_menu.as_deref() == Some(name);
        let key = name.to_owned();
        let selector = name.to_owned();
        let button = div()
            .id(SharedString::from(name.to_owned()))
            .debug_selector(move || selector.clone())
            .role(Role::ComboBox)
            .aria_label(current.clone())
            .w(px(320.))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .h(px(36.))
            .px_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .text_size(px(14.))
            .when(available, |d| {
                d.cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_menu = if this.open_menu.as_deref() == Some(key.as_str()) {
                            None
                        } else {
                            Some(key.clone())
                        };
                        cx.notify();
                    }))
            })
            .child(div().truncate().child(current))
            .child(
                gpui::svg()
                    .path(assets::icon("chevron-down"))
                    .size(px(14.))
                    .flex_none()
                    .text_color(rgb(theme::MUTED)),
            );
        let mut anchor = div().relative().child(button);
        if open {
            let mut list = div()
                .id(SharedString::from(format!("{name}-menu")))
                .occlude()
                .min_w(px(320.))
                .max_h(px(360.))
                .overflow_y_scroll()
                .p_1()
                .flex()
                .flex_col()
                .rounded(px(10.))
                .bg(rgb(theme::PANEL))
                .border_1()
                .border_color(rgb(theme::LINE))
                .shadow_lg()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.open_menu = None;
                    cx.notify();
                }));
            for (i, (text, on, pick)) in entries.into_iter().enumerate() {
                let id = format!("{name}-item-{i}");
                let selector = id.clone();
                list = list.child(
                    div()
                        .id(SharedString::from(id))
                        .debug_selector(move || selector.clone())
                        .role(Role::ListBoxOption)
                        .aria_label(text.clone())
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .text_size(px(14.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_menu = None;
                            pick(this, cx)
                        }))
                        .child(
                            div()
                                .w(px(14.))
                                .text_color(rgb(theme::ACCENT))
                                .child(if on { "✓" } else { "" }),
                        )
                        .child(text),
                );
            }
            anchor = anchor.child(
                div().absolute().top_full().left_0().child(
                    deferred(
                        anchored()
                            .anchor(gpui::Anchor::TopLeft)
                            .snap_to_window()
                            .child(div().mt_1().child(list)),
                    )
                    .with_priority(1),
                ),
            );
        }
        anchor.into_any_element()
    }

    fn render_list_option(
        &self,
        name: &str,
        option: &MenuOption,
        labels: &HashMap<String, String>,
        available: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let surnames = matches!(option.kind, OptionKind::SurnameColor);
        let items: Vec<(String, String)> = if surnames {
            reports::surname_colors(option.get_value())
        } else {
            reports::id_list(option.get_value())
                .into_iter()
                .map(|gid| {
                    let label = labels
                        .get(&format!("{name}\u{0}{gid}"))
                        .cloned()
                        .unwrap_or_else(|| gid.clone());
                    (gid, label)
                })
                .collect()
        };
        let mut list = div().flex().flex_col().gap_1();
        for (i, (key_text, text)) in items.into_iter().enumerate() {
            let key = name.to_owned();
            let item = key_text.clone();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().text_size(px(14.)).child(if surnames {
                        key_text.clone()
                    } else {
                        text.clone()
                    }))
                    .when(surnames, |d| {
                        d.child(
                            div()
                                .size(px(18.))
                                .rounded(px(5.))
                                .border_1()
                                .border_color(rgb(theme::LINE))
                                .bg(rgb(crate::preferences::settings::parse_hex(&text)
                                    .unwrap_or(0xffffff))),
                        )
                        .child(
                            div().w(px(120.)).children(
                                self.surname_fields
                                    .get(&(name.to_owned(), key_text.clone()))
                                    .map(Input::new),
                            ),
                        )
                    })
                    .when(available, |d| {
                        d.child(
                            link(format!("option-{name}-remove-{i}"), tr("Remove")).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.remove_from_list(&key, &item, cx)
                                }),
                            ),
                        )
                    }),
            );
        }
        let key = name.to_owned();
        list.when(available, |d| {
            d.child(
                link(format!("option-{name}-add"), tr("Add")).on_click(cx.listener(
                    move |this, _, window, cx| {
                        let picking = if surnames {
                            Picking::Surname(key.clone())
                        } else {
                            Picking::Add(key.clone())
                        };
                        this.start_picking(picking, window, cx)
                    },
                )),
            )
        })
        .children(self.render_picker(name, cx))
        .into_any_element()
    }
}
