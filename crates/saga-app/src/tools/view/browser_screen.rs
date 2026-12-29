//! The screens of "Link the browser", a Saga addition (`port/notes.md`, M9), in the Tools section (`crate::tools::view`): the code to type in the extension, then the person it sends, beside the user's tree. `crate::tools::browser` holds what is shown.

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, ClipboardItem, Context, FontWeight, Role, SharedString, Window, div, prelude::*,
    px, rgb,
};
use gpui_component::input::Input;
use gpui_component::tooltip::Tooltip;
use saga_calc::tool::comparetrees::{Offer, Row};
use saga_db::storage::PersonListRow;
use saga_usecases::comparetrees::source_title;
use saga_usecases::received::{Does, Known, Relative, Whom, image};

use crate::i18n::tr;
use crate::media::thumbnails::{SIZE_NORMAL, Thumbnails};
use crate::person::identity::Identity;
use crate::tools::browser::{
    Done, ReceivedModel, Say, does_text, gender_fits, is_ticked, origin_text, sayings,
};
use crate::tools::compare::{added_label, alike_text, field_label, hints};
use crate::tools::components::parts::{banner, card, small};
use crate::tools::model::ToolId;
use crate::tools::steps::ToolRequest;
use crate::tools::view::browser_state::Picking;
use crate::tools::view::compare_screen::{RULE, WARNING, cell, footer, table_header, title};
use crate::tools::view::{ToolsEvent, ToolsView, TreeInfo};
use crate::ui::checkbox::checkbox;
use crate::ui::form::{button, link, value};
use crate::ui::picture::thumbnail;
use crate::ui::selectable::selectable;
use crate::ui::text::muted;
use crate::ui::theme;

/// The records listed to choose from.
const LISTED: usize = 50;

/// One of the two answers to "What to do with this person?".
fn choice(
    id: &'static str,
    text: String,
    under: Vec<String>,
    on: bool,
) -> gpui::Stateful<gpui::Div> {
    let ring = if on { theme::ACCENT } else { 0xb9c2bd };
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::RadioButton)
        .aria_selected(on)
        .aria_label(
            std::iter::once(&text)
                .chain(&under)
                .cloned()
                .collect::<Vec<_>>()
                .join(". "),
        )
        .flex()
        .items_start()
        .gap_3()
        .max_w_full()
        .cursor_pointer()
        .child(
            div()
                .mt(px(2.))
                .size(px(18.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(rgb(ring))
                .when(on, |d| {
                    d.child(div().size(px(9.)).rounded_full().bg(rgb(theme::ACCENT)))
                }),
        )
        .child(
            div()
                .min_w_0()
                .child(div().text_size(px(15.)).child(text))
                .children(under.into_iter().map(muted)),
        )
}

/// A line of one of the two tables.
fn line(cells: [gpui::Div; 4]) -> gpui::Div {
    let mut row = div()
        .flex()
        .items_start()
        .px_2()
        .py_2()
        .border_b_1()
        .border_color(rgb(RULE))
        .text_size(px(14.));
    for cell in cells {
        row = row.child(cell);
    }
    row
}

fn text_or_nothing(id: String, text: &str) -> gpui::Div {
    if text.is_empty() {
        cell(2)
            .text_color(rgb(theme::MUTED))
            .child(tr("No information"))
    } else {
        cell(2).child(selectable(id, text.to_owned()))
    }
}

/// The details of a person of the user's tree, shown while the pointer is on them.
fn details(identity: &Identity) -> gpui::Div {
    let mut column = div()
        .debug_selector(|| "identity-details".to_owned())
        .flex()
        .flex_col()
        .gap_2()
        .max_w(px(460.))
        .py_1()
        .text_size(px(13.))
        .child(
            div()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(identity.name.clone()),
                )
                .child(muted(identity.summary())),
        );
    for (title, lines) in &identity.details {
        column = column.child(
            div()
                .flex()
                .gap_3()
                .child(muted(title.clone()).w(px(90.)).flex_none())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .children(lines.iter().map(|line| div().child(line.clone()))),
                ),
        );
    }
    column
}

/// Give an element the details of a person as its tooltip.
fn with_details(
    element: gpui::Stateful<gpui::Div>,
    identity: Option<Rc<Identity>>,
) -> gpui::Stateful<gpui::Div> {
    element.when_some(identity, |d, identity| {
        d.tooltip(move |window, cx| {
            let identity = Rc::clone(&identity);
            Tooltip::element(move |_, _| details(&identity)).build(window, cx)
        })
    })
}

/// Why this record: what is alike.
fn why(known: &Known) -> String {
    let mut parts = vec![alike_text(&known.alike)];
    if !known.sure {
        parts.push(tr("Saga is not sure: check that it is the same person"));
    }
    parts.retain(|text| !text.is_empty());
    parts.join(" · ")
}

impl ToolsView {
    fn tick_received(&mut self, change: impl FnOnce(&mut ReceivedModel), cx: &mut Context<Self>) {
        if let Some(model) = &mut self.browser.model {
            change(model);
            cx.notify();
        }
    }

    /// "Link the browser".
    pub(crate) fn render_browser(
        &mut self,
        info: &TreeInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tool = ToolId::Browser;
        if self.browser.is_stale() && self.running.is_none() {
            let (this, whom) = (cx.entity(), self.browser.whom());
            window.defer(cx, move |_, cx| {
                this.update(cx, |this, cx| {
                    this.request(vec![ToolRequest::ReceivedPlan(whom)], cx)
                })
            });
        }
        let mut column = div().flex().flex_col().gap_4();
        if self.running.as_ref().is_some_and(|r| r.tool == tool) {
            return column
                .child(self.render_heading(tool, None))
                .children(self.render_progress())
                .into_any_element();
        }
        if self.browser.model.is_none() {
            column = column.child(self.render_heading(tool, None));
        }
        column = column.children(self.error_banner(tool));
        if let Some(done) = &self.browser.done {
            column = column.child(self.render_received_done(done, cx));
        }
        match &self.browser.model {
            Some(model) => column.child(self.render_received(model, info, cx)),
            None => column.child(self.render_browser_link(cx)),
        }
        .into_any_element()
    }

    /// The code, and the browsers that have a key.
    fn render_browser_link(&self, cx: &mut Context<Self>) -> gpui::Div {
        let column = div().flex().flex_col().gap_4().child(
            div()
                .text_size(px(15.))
                .child(ToolId::Browser.description()),
        );
        let Some(door) = &self.browser.door else {
            let error = self.browser.error.clone().unwrap_or_default();
            return column
                .child(banner(
                    true,
                    Some(tr("Saga cannot listen to the browser")),
                    format!(
                        "{} ({error})",
                        tr("Another Saga is perhaps open: close it, then try again.")
                    ),
                ))
                .child(div().flex().child(
                    button("browser-retry", tr("Try again"), true).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.show_browser_code(true, cx);
                            cx.notify();
                        },
                    )),
                ));
        };
        let browsers = door.browsers();
        let mut code_card = card("browser-code").max_w(px(760.));
        code_card = match door.code() {
            Some(code) => code_card
                .child(title(tr("The code to type in the extension"), 18.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .debug_selector(|| "browser-digits".to_owned())
                                .py_2()
                                .text_size(px(38.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(selectable(
                                    "digits",
                                    format!("{} {}", &code[..3], &code[3..]),
                                )),
                        )
                        .child(
                            small(
                                "browser-copy",
                                if self.browser.copied.as_ref() == Some(&code) {
                                    tr("Copied")
                                } else {
                                    tr("Copy")
                                },
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                                    this.browser.copied = Some(code.clone());
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .child(div().text_size(px(14.)).child(tr(
                    "In the browser, click the icon of the Saga extension, and type these six digits. Once for each browser.",
                )))
                .child(muted(tr(
                    "The code serves for ten minutes. Everything stays on this computer: nothing goes through the Internet.",
                ))),
            None => code_card
                .child(title(
                    if browsers.is_empty() {
                        tr("No browser is linked")
                    } else {
                        tr("Your browser is linked")
                    },
                    18.,
                ))
                .child(div().text_size(px(14.)).child(if browsers.is_empty() {
                    tr("The code is too old, or was typed wrongly too often: ask for another one.")
                } else {
                    tr("On the page of someone in an online tree, click the icon of the Saga extension, then send the person. They arrive here, and nothing is written in your tree before you agree.")
                }))
                .child(
                    div().flex().child(
                        button(
                            "browser-renew",
                            if browsers.is_empty() {
                                tr("Show a code")
                            } else {
                                tr("Link another browser")
                            },
                            browsers.is_empty(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.renew_browser_code(cx))),
                    ),
                ),
        };
        let mut list = card("browser-list").max_w(px(760.)).gap_2();
        for (index, browser) in browsers.iter().enumerate() {
            let one = browser.clone();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(15.))
                            .child(browser.name.clone()),
                    )
                    .child(
                        small(format!("browser-forget-{index}"), tr("Unlink"))
                            .aria_label(tr("Unlink %s").replace("%s", &browser.name))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(door) = &this.browser.door {
                                    door.forget(&one);
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        column
            .child(code_card)
            .when(!browsers.is_empty(), |d| d.child(list))
    }

    /// What was added, with the record and the button that takes it back.
    fn render_received_done(&self, done: &Done, cx: &mut Context<Self>) -> gpui::Div {
        let text = if done.created {
            tr("%s is in your tree.")
        } else {
            tr("The record of %s is completed.")
        };
        let added = tr("Added to your tree: %s.").replace("%s", &added_label(&done.added));
        let person = done.person.clone();
        banner(false, Some(text.replace("%s", &done.name)), added).child(
            div()
                .pt_1()
                .flex()
                .gap_2()
                .child(small("browser-show", tr("See the record")).on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(ToolsEvent::ShowPerson(person.clone()))),
                ))
                .child(
                    small("browser-undo", tr("Undo what was added"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ToolsEvent::Undo))),
                ),
        )
    }

    /// The person sent.
    fn render_received(
        &self,
        model: &ReceivedModel,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let waiting = self.browser.waiting.len();
        let mut origin = origin_text(&model.received.owner);
        if waiting > 0 {
            let more = crate::tools::compare::number(
                "%d other person waits",
                "%d other people wait",
                waiting,
            );
            origin = format!("{origin} · {more}");
        }
        let owner = &model.received.owner;
        let mut facts = div().flex().flex_col().child(table_header([
            String::new(),
            tr("Information"),
            tr("In your tree"),
            tr("In the online tree, written your way"),
        ]));
        for (index, row) in model.plan.facts.iter().enumerate() {
            facts = facts.child(self.render_received_fact(model, index, row, cx));
        }
        let mut family = div().flex().flex_col().child(table_header([
            String::new(),
            tr("Relationship"),
            tr("In your tree"),
            tr("In the online tree"),
        ]));
        for (index, relative) in model.plan.family.iter().enumerate() {
            family = family.child(self.render_received_relative(model, index, relative, cx));
            if matches!(&self.browser.picking, Some(Picking::Relative(h, _)) if *h == relative.theirs)
            {
                let records = self.render_received_records(Some(relative), cx);
                family = family.child(
                    div()
                        .px_5()
                        .py_3()
                        .border_b_1()
                        .border_color(rgb(RULE))
                        .child(records),
                );
            }
        }
        let table = |id: &'static str, name: String, rows: gpui::Div| {
            card(id)
                .p_0()
                .gap_0()
                .overflow_hidden()
                .child(div().px_5().pt_4().pb_3().child(title(name, 18.)))
                .child(rows)
        };
        let nothing = div()
            .px_5()
            .py_3()
            .child(muted(tr("The online tree says nothing more than yours.")));
        let create = model.plan.known.is_none();
        let enabled = !info.readonly && model.plan.adds(&model.ticks);
        let totals = model.plan.totals(&model.ticks);
        let mut total = added_label(&totals);
        if create {
            let name = tr("the record of %s").replace("%s", &model.plan.name);
            total = [name, total]
                .into_iter()
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
        }
        if total.is_empty() {
            total = if enabled {
                tr("a link between two people")
            } else {
                tr("nothing")
            };
        }
        let cited = if info.readonly {
            tr("Your tree is open for reading only.")
        } else {
            tr("Everything added cites “%s”, with a low confidence. Undo takes it all back.")
                .replace("%s", &source_title(owner))
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().child(muted(origin)).child(title(
                selectable("received-name", model.plan.name.clone()),
                26.,
            )))
            .child(self.render_received_whom(model, cx))
            .child(table(
                "received-facts",
                tr("What the online tree says"),
                if model.plan.facts.is_empty() {
                    nothing
                } else {
                    facts
                },
            ))
            .when(!model.plan.family.is_empty(), |d| {
                d.child(table("received-family", tr("Their family"), family))
            })
            .child(
                card("received-foot").p_0().child(
                    footer()
                        .border_t_0()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(tr("To add: %s").replace("%s", &total)),
                                )
                                .child(muted(cited)),
                        )
                        .child(
                            button("received-drop", tr("Keep nothing"), false)
                                .debug_selector(|| "received-drop".to_owned())
                                .flex_none()
                                .on_click(cx.listener(|this, _, _, cx| this.drop_received(cx))),
                        )
                        .child(
                            button(
                                "received-add",
                                if create {
                                    tr("Create the person")
                                } else {
                                    tr("Enrich the record")
                                },
                                true,
                            )
                            .debug_selector(|| "received-add".to_owned())
                            .flex_none()
                            .when(!enabled, |d| d.opacity(0.45))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if enabled {
                                        this.request(vec![ToolRequest::ReceivedAdd], cx);
                                    }
                                },
                            )),
                        ),
                ),
            )
    }

    /// "What to do with this person?"
    fn render_received_whom(
        &self,
        model: &ReceivedModel,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let create = model.plan.known.is_none();
        let mut answers = div()
            .id("received-whom-answers")
            .role(Role::RadioGroup)
            .flex()
            .flex_wrap()
            .flex_1()
            .min_w_0()
            .gap_x_8()
            .gap_y_3();
        if let Some(known) = &model.offered {
            let whom = Whom::Mine(known.person.clone());
            let identity = self.identity(&known.person, cx);
            let mut under: Vec<String> = identity
                .iter()
                .flat_map(|identity| [identity.summary(), identity.parents_text()])
                .collect();
            under.push(why(known));
            under.retain(|text| !text.is_empty());
            answers = answers.child(
                with_details(
                    choice(
                        "received-enrich",
                        tr("Enrich the record of %s").replace("%s", &known.name),
                        under,
                        !create,
                    ),
                    identity,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.request(vec![ToolRequest::ReceivedPlan(whom.clone())], cx)
                })),
            );
        }
        let under = if model.offered.is_some() {
            tr("if they are two people")
        } else {
            tr("Saga found nobody like them in your tree")
        };
        answers = answers.child(
            choice(
                "received-create",
                tr("Create a new person"),
                vec![under],
                create,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.request(vec![ToolRequest::ReceivedPlan(Whom::New)], cx)
            })),
        );
        let picking = self.browser.picking == Some(Picking::Person);
        card("received-whom")
            .child(title(tr("What to do with this person?"), 18.))
            .child(
                div().flex().items_center().gap_4().child(answers).child(
                    button("received-pick", tr("Choose another record…"), false)
                        .debug_selector(|| "received-pick".to_owned())
                        .flex_none()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if picking {
                                this.browser.picking = None;
                            } else {
                                this.browser.picking = Some(Picking::Person);
                                let filter = this.browser.filter.clone();
                                filter.update(cx, |state, cx| {
                                    state.set_value(String::new(), window, cx);
                                    state.focus(window, cx);
                                });
                            }
                            cx.notify();
                        })),
                ),
            )
            .when(picking, |d| d.child(self.render_received_records(None, cx)))
    }

    /// The records of the tree, to say which one the person is, or this relative.
    fn render_received_records(
        &self,
        relative: Option<&Relative>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let may_be = |row: &PersonListRow| {
            let fits = relative.is_none_or(|relative| gender_fits(relative, row.gender));
            match &self.browser.picking {
                Some(Picking::Relative(_, excluded)) => fits && !excluded.contains(&row.handle),
                _ => fits,
            }
        };
        let filter = value(&self.browser.filter, cx).to_lowercase();
        let people: Vec<(String, String)> = self
            .tree
            .tree(cx)
            .into_iter()
            .flat_map(|tree| &tree.people)
            .filter(|row| row.matches(&filter) && may_be(&row.row))
            .take(LISTED)
            .map(|row| (row.row.handle.clone(), row.label.clone()))
            .collect();
        let mut list = div()
            .id("received-records")
            .flex()
            .flex_col()
            .max_h(px(260.))
            .overflow_y_scroll();
        if people.is_empty() {
            list = list.child(muted(tr("Nobody in your tree matches.")));
        }
        for (index, (handle, label)) in people.into_iter().enumerate() {
            let whom = Whom::Mine(handle.clone());
            let request = match relative {
                Some(relative) => ToolRequest::ReceivedRelative(relative.theirs.clone(), whom),
                None => ToolRequest::ReceivedPlan(whom),
            };
            let identity = self.identity(&handle, cx);
            let (text, parents) = identity.as_ref().map_or_else(
                || (label.clone(), String::new()),
                |identity| {
                    let text = format!("{label} · {}", identity.summary());
                    (text, identity.parents_text())
                },
            );
            let row = with_details(
                div()
                    .id(SharedString::from(format!("received-record-{index}")))
                    .debug_selector(move || format!("received-record-{index}")),
                identity,
            );
            list = list.child(
                row.role(Role::Button)
                    .aria_label(format!("{text}. {parents}"))
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.request(vec![request.clone()], cx)),
                    )
                    .child(text)
                    .child(muted(parents)),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .max_w(px(380.))
                    .child(Input::new(&self.browser.filter)),
            )
            .child(list)
    }

    fn render_received_fact(
        &self,
        model: &ReceivedModel,
        index: usize,
        row: &Row,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let name = field_label(&row.field);
        let on = is_ticked(&model.ticks, row);
        let said = hints(row, &model.received.owner, false, &|_| false);
        let picture = image(&model.received, row).and_then(|path| {
            let thumbs = Thumbnails::from_config();
            let made = thumbs.get_thumbnail_path(&path.to_string_lossy(), None, None, SIZE_NORMAL);
            made.file().map(PathBuf::from)
        });
        let tick = match &row.offer {
            Offer::Take(id) => {
                let id = id.clone();
                Some(
                    checkbox(format!("received-fact-{index}"), String::new(), on)
                        .aria_label(tr("Take: %s").replace("%s", &name))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let id = id.clone();
                            this.tick_received(|model| model.toggle_row(id), cx)
                        })),
                )
            }
            _ => None,
        };
        line([
            cell(0).pt(px(2.)).flex().justify_center().children(tick),
            cell(1).font_weight(FontWeight::SEMIBOLD).child(name),
            text_or_nothing(format!("received-mine-text-{index}"), &row.mine),
            cell(3)
                .flex()
                .gap_3()
                .when_some(picture, |d, path| d.child(thumbnail(Some(path), 46., 56.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().when(!on, |d| d.text_color(rgb(theme::MUTED))).child(
                            selectable(format!("received-theirs-{index}"), row.theirs.clone()),
                        ))
                        .when(!said.note.is_empty(), |d| d.child(muted(said.note)))
                        .when(!said.warning.is_empty(), |d| {
                            d.child(muted(said.warning).text_color(rgb(WARNING)))
                        }),
                ),
        ])
    }

    fn render_received_relative(
        &self,
        model: &ReceivedModel,
        index: usize,
        relative: &Relative,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let on = match &relative.does {
            Does::Link(id) => model.ticks.rows.contains(id),
            Does::Create(person) => model.ticks.people.contains(person),
            _ => false,
        };
        let mine = match relative
            .mine
            .as_ref()
            .and_then(|handle| self.identity(handle, cx))
        {
            Some(identity) => cell(2).child(with_details(
                div()
                    .id(SharedString::from(format!("received-mine-{index}")))
                    .debug_selector(move || format!("received-mine-{index}"))
                    .child(identity.name.clone())
                    .child(muted(identity.summary())),
                Some(identity),
            )),
            None => text_or_nothing(String::new(), ""),
        };
        let tick = matches!(relative.does, Does::Link(_) | Does::Create(_)).then(|| {
            let does = relative.does.clone();
            checkbox(format!("received-relative-{index}"), String::new(), on)
                .aria_label(tr("Take %s").replace("%s", &relative.row.theirs))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let does = does.clone();
                    this.tick_received(
                        |model| match does {
                            Does::Link(id) => model.toggle_row(id),
                            Does::Create(person) => model.toggle_person(person),
                            _ => {}
                        },
                        cx,
                    )
                }))
        });
        let mut says = div().flex().flex_wrap().gap_x_4().gap_y_1().pt_1();
        for say in sayings(&relative.does) {
            let theirs = relative.theirs.clone();
            let is = |whom: Whom| ToolRequest::ReceivedRelative(theirs.clone(), whom);
            let (id, text, request) = match say {
                Say::Same => match &relative.mine {
                    Some(mine) => (
                        "same",
                        tr("They are the same person"),
                        Some(is(Whom::Mine(mine.clone()))),
                    ),
                    None => continue,
                },
                Say::New => ("new", tr("Create their record"), Some(is(Whom::New))),
                Say::Choose => ("choose", tr("Choose in your tree…"), None),
            };
            let id = format!("received-{id}-{index}");
            let selector = id.clone();
            says = says.child(
                link(id, text)
                    .debug_selector(move || selector.clone())
                    .on_click(cx.listener(move |this, _, window, cx| match &request {
                        Some(request) => this.request(vec![request.clone()], cx),
                        None => this.pick_relative(&theirs, window, cx),
                    })),
            );
        }
        line([
            cell(0).pt(px(2.)).flex().justify_center().children(tick),
            cell(1)
                .font_weight(FontWeight::SEMIBOLD)
                .child(field_label(&relative.row.field)),
            mine,
            cell(3)
                .child(relative.row.theirs.clone())
                .child(muted(does_text(&relative.does, on)))
                .child(says),
        ])
    }
}
