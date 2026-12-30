//! The Tools section: "Import a trace", a Saga addition (`port/notes.md`, M9), as the mock-up the user approved on 2026-12-30: one card for each person of the trace, who they are in the tree, what is created, and the images. `crate::tools::model::trace` holds what is shown.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, Context, Entity, FontWeight, PathPromptOptions, Role, SharedString, Window, div,
    prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputState};
use saga_calc::tool::geneanet::years;
use saga_model::baseobj::Handle;
use saga_usecases::edit::SaveError;
use saga_usecases::trace::{Card, Fate, Kin, Trace, Who, add};

use crate::failure::Failure;
use crate::i18n::{fold, tr};
use crate::media::thumbnails::{SIZE_NORMAL, Thumbnails};
use crate::session::{ListRow, Tree};
use crate::tools::compare::{number, relation_of};
use crate::tools::components::parts::{banner, card, radio, small};
use crate::tools::model::ToolId;
use crate::tools::model::trace::{
    Mark, TraceModel, facts, footnote, image_text, kin_text, mark, relative_text, totals_text,
    with_years,
};
use crate::tools::steps::ToolRequest;
use crate::tools::view::compare_screen::RULE;
use crate::tools::view::{ToolsView, TreeInfo};
use crate::ui::checkbox::checkbox;
use crate::ui::form::{button, text_input, value};
use crate::ui::picture::thumbnail;
use crate::ui::text::muted;
use crate::ui::theme;

/// The people of the tree listed to choose from.
const LISTED: usize = 30;

/// The state of the tool.
pub struct TraceState {
    pub model: Option<TraceModel>,
    pub filter: Entity<InputState>,
    /// The years of the people looked at, for a search by year.
    years: RefCell<HashMap<Handle, (i64, i64)>>,
}

impl TraceState {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<ToolsView>) -> Self {
        TraceState {
            model: None,
            filter: text_input(window, cx, "", tr("Moreau 1877, I0123…")),
            years: RefCell::default(),
        }
    }

    /// Another tree is open.
    pub(crate) fn reset(&mut self) {
        self.model = None;
        self.years.get_mut().clear();
    }

    /// Who is who is to be said again. Whether a trace is shown, and whether the change is not the one it made.
    pub(crate) fn tree_changed(&mut self) -> (bool, bool) {
        self.years.get_mut().clear();
        match &mut self.model {
            Some(model) => {
                model.stale = true;
                (true, !std::mem::take(&mut model.just_added))
            }
            None => (false, false),
        }
    }

    /// Whether a person of the tree has all the words looked for: in their name, their ID or their years.
    fn matches(&self, tree: &Tree, row: &ListRow, words: &[&str]) -> bool {
        words.iter().all(|word| {
            let is_year = || {
                let year: i64 = word.parse().ok().filter(|_| word.len() == 4)?;
                let mut known = self.years.borrow_mut();
                let of = known.entry(row.row.handle.clone()).or_insert_with(|| {
                    let person = tree.db.get_person_from_handle(&row.row.handle);
                    person.map_or((0, 0), |person| years(&tree.db, &person))
                });
                Some(year != 0 && (of.0 == year || of.1 == year))
            };
            row.matches(word) || is_year().unwrap_or_default()
        })
    }
}

/// The picture of an image of the trace.
fn picture(path: Option<&Path>) -> Option<PathBuf> {
    let thumbs = Thumbnails::from_config();
    let made = thumbs.get_thumbnail_path(&path?.to_string_lossy(), None, None, SIZE_NORMAL);
    made.file().map(PathBuf::from)
}

/// The words beside a name: "For you to say", "Record to create"…
fn chip((mark, text): (Mark, String)) -> gpui::Div {
    let (back, ink) = match mark {
        Mark::Ask => (0xfdf0df, 0x7a3b08),
        Mark::Settled => (theme::ACCENT_TINT, 0x0b4f49),
        Mark::Aside => (0xeceeeb, 0x4d5660),
    };
    div()
        .flex_none()
        .px_3()
        .py_1()
        .rounded_full()
        .bg(rgb(back))
        .text_color(rgb(ink))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

/// The panel under an answer: the search, or what is created.
fn panel() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .px_4()
        .py_3()
        .rounded(px(10.))
        .bg(rgb(0xf7f8f5))
}

/// A line of a list of boxes: the box, its text, and what is said under it.
fn boxed(tick: AnyElement, text: String, under: String) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .gap_2()
        .min_w_0()
        .text_size(px(14.))
        .child(div().pt(px(2.)).flex_none().child(tick))
        .child(
            div()
                .min_w_0()
                .child(text)
                .when(!under.is_empty(), |d| d.child(muted(under))),
        )
}

/// The place of a box where there is nothing to tick.
fn no_box() -> AnyElement {
    div().size(px(16.)).flex_none().into_any_element()
}

impl ToolsView {
    /// "Choose the file…": the platform's file dialog, then the trace read.
    fn choose_trace(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Open"))),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    this.request(vec![ToolRequest::TraceRead(path)], cx)
                });
            }
        })
        .detach();
    }

    /// Run a step of the tool. The name of the change made to the tree, if any.
    pub(crate) fn run_trace(
        &mut self,
        tree: &mut Tree,
        request: &ToolRequest,
        cx: &mut Context<Self>,
    ) -> Result<Option<String>, Failure> {
        cx.notify();
        let tool = ToolId::Trace;
        match request {
            ToolRequest::TraceRead(file) => {
                let failed = |text: String| Failure(format!("{}: {text}", file.display()));
                let bytes = std::fs::read(file).map_err(|error| failed(error.to_string()))?;
                let trace = Trace::read(bytes)
                    .map_err(|error| failed(crate::tools::compare::failure(&error)))?;
                self.trace.model = Some(TraceModel::new(trace, tree));
                self.messages.remove(&tool);
                Ok(None)
            }
            ToolRequest::TracePlan => {
                if let Some(model) = &mut self.trace.model {
                    model.planned(tree);
                }
                Ok(None)
            }
            _ => {
                let model = self.trace.model.as_mut();
                let Some(model) = model.filter(|model| !tree.readonly && !model.stale) else {
                    return Ok(None);
                };
                let trace = model.trace.clone();
                match add(&mut tree.db, &trace, &model.plan, &model.ticks) {
                    Ok(None) => Ok(None),
                    Ok(Some(done)) => {
                        model.added(&done);
                        let title = tr("Added: %s").replace("%s", &totals_text(done.totals));
                        let text = tr("Undo takes it all back at once.");
                        self.messages.insert(tool, (title, text));
                        Ok(Some(done.name))
                    }
                    Err(SaveError::Dialog { title, text }) => {
                        Err(Failure(format!("{title}: {text}")))
                    }
                    Err(error) => Err(Failure(format!("{error:?}"))),
                }
            }
        }
    }

    fn change_trace(&mut self, change: impl FnOnce(&mut TraceModel), cx: &mut Context<Self>) {
        // The user goes on: what was added before is said no more.
        self.messages.remove(&ToolId::Trace);
        if let Some(model) = &mut self.trace.model {
            change(model);
            cx.notify();
        }
    }

    /// "Import a trace".
    pub(crate) fn render_trace(
        &mut self,
        info: &TreeInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tool = ToolId::Trace;
        let stale = self.trace.model.as_ref().is_some_and(|m| m.stale);
        if stale && self.running.is_none() {
            let this = cx.entity();
            window.defer(cx, move |_, cx| {
                this.update(cx, |this, cx| {
                    this.request(vec![ToolRequest::TracePlan], cx)
                })
            });
        }
        let column = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .children(
                self.messages
                    .get(&tool)
                    .map(|(title, text)| banner(false, Some(title.clone()), text.clone())),
            );
        let running = self.running.as_ref().filter(|r| r.tool == tool);
        let Some(model) = &self.trace.model else {
            let column = column.child(self.render_trace_intro(cx));
            return column
                .when(running.is_some(), |d| d.children(self.render_progress()))
                .into_any_element();
        };
        let cards = model.cards().into_iter();
        let cards: Vec<AnyElement> = cards
            .map(|card| self.render_trace_card(model, card, cx))
            .collect();
        let nothing = cards.is_empty().then(|| {
            card("trace-nothing").child(tr(
                "Your tree has all the people of this trace, and there is no image to add.",
            ))
        });
        column
            .child(self.render_trace_head(model, cx))
            .children(cards)
            .children(nothing)
            .child(self.render_trace_foot(model, info, cx))
            .into_any_element()
    }

    /// Before a trace is read: what the tool does, and the button that opens one.
    fn render_trace_intro(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        card("trace-intro")
            .child(div().text_size(px(15.)).child(ToolId::Trace.description()))
            .child(muted(tr(
                "Nothing is written until you click “Add to my tree”, and this tool asks nothing of the site.",
            )))
            .child(div().flex().child(
                button("trace-choose", tr("Choose the file…"), true)
                    .on_click(cx.listener(|this, _, _, cx| this.choose_trace(cx))),
            ))
    }

    /// How many people wait for an answer, whose tree it is, and the button that creates those who look like nobody.
    fn render_trace_head(&self, model: &TraceModel, cx: &mut Context<Self>) -> gpui::Div {
        let waiting = model.plan.waiting().count();
        let title = match waiting {
            0 => tr("Everyone has an answer"),
            count => number(
                "%d person waits for your answer",
                "%d people wait for your answer",
                count,
            ),
        };
        let people = number("%d person recorded", "%d people recorded", model.plan.total);
        let owner = &model.trace.owner;
        let origin = if owner.is_empty() {
            people
        } else {
            tr("Trace of the online tree “%(owner)s”, %(people)s")
                .replace("%(owner)s", owner)
                .replace("%(people)s", &people)
        };
        let origin = format!(
            "{origin}. {}",
            tr("Nothing is written before “Add to my tree”.")
        );
        let alone = model.plan.like_nobody().count();
        let all = number(
            "Create the one who looks like nobody",
            "Create the %d who look like nobody",
            alone,
        );
        let old = (!model.trace.can_create()).then(|| {
            banner(
                true,
                None,
                tr("An older extension saved this trace, with the images alone. To create people, record them again with the current one."),
            )
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(280.))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(muted(origin)),
                    )
                    .child(
                        button("trace-choose", tr("Open another trace…"), false)
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| this.choose_trace(cx))),
                    )
                    .when(alone > 0, |d| {
                        d.child(button("trace-create-all", all, false).flex_none().on_click(
                            cx.listener(|this, _, _, cx| {
                                this.change_trace(TraceModel::create_all, cx)
                            }),
                        ))
                    }),
            )
            .children(old)
    }

    fn render_trace_card(
        &self,
        model: &TraceModel,
        one: &Card,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let seen = one.seen;
        let picking = model.picking == Some(seen);
        let open = model.is_open(one);
        let gender = model.trace.gender(seen);
        let relation = one.relation.as_ref();
        let relation = relation.map(|(link, name)| relation_of(*link, gender, name));
        let count = match one.count {
            0 => tr("no image"),
            count => number("%d picture", "%d pictures", count),
        };
        let about: Vec<String> = relation.into_iter().chain([count]).collect();
        let name = with_years(&one.name, one.years);
        let head = div()
            .flex()
            .items_center()
            .gap_3()
            .child(thumbnail(picture(model.trace.file(seen, None)), 42., 50.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .child(muted(about.join(" · "))),
            )
            .child(chip(mark(one, picking)))
            .when(!open, |d| {
                d.child(
                    small(format!("trace-change-{seen}"), tr("Change…"))
                        .flex_none()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.change_trace(|model| model.change(seen), cx)
                        })),
                )
            });
        card(format!("trace-card-{seen}"))
            .role(Role::Group)
            .aria_label(name)
            .py_4()
            .child(head)
            .when(open, |d| {
                d.child(self.render_trace_question(model, one, cx))
            })
            .when(picking, |d| d.child(self.render_trace_picker(one, cx)))
            .when(!picking, |d| {
                d.children(self.render_trace_created(model, one, cx))
                    .children(self.render_trace_images(model, one, cx))
            })
            .into_any_element()
    }

    /// "Who is this in your tree?"
    fn render_trace_question(
        &self,
        model: &TraceModel,
        one: &Card,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let seen = one.seen;
        let mut offered = div().flex().flex_col().gap_2();
        let mut others = div().flex().flex_wrap().gap_x_8().gap_y_2();
        let picking = model.picking == Some(seen);
        let pick = if one.proposed.is_empty() {
            tr("Choose in my tree…")
        } else {
            tr("Choose someone else in my tree…")
        };
        others = others.child(
            radio(
                format!("trace-pick-{seen}"),
                pick,
                Vec::new(),
                String::new(),
                picking,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                let filter = this.trace.filter.clone();
                this.change_trace(|model| model.picking = Some(seen), cx);
                filter.update(cx, |state, cx| {
                    state.set_value(String::new(), window, cx);
                    state.focus(window, cx);
                });
            })),
        );
        for (index, answer) in model.answers(one).into_iter().enumerate() {
            let who = answer.who.clone();
            let id = match &who {
                Who::Mine(_) => format!("trace-is-{seen}-{index}"),
                Who::New => format!("trace-new-{seen}"),
                Who::Aside => format!("trace-aside-{seen}"),
            };
            let is_offered = matches!(who, Who::Mine(_));
            let choice = radio(id, answer.text, vec![answer.why], answer.differs, answer.on)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let who = who.clone();
                    this.change_trace(|model| model.answer(seen, who), cx)
                }));
            if is_offered {
                offered = offered.child(choice);
            } else {
                others = others.child(choice);
            }
        }
        div()
            .id(SharedString::from(format!("trace-question-{seen}")))
            .role(Role::RadioGroup)
            .aria_label(tr("Who is this in your tree?"))
            .flex()
            .flex_col()
            .gap_2()
            .child(muted(tr("Who is this in your tree?")))
            .when(!one.proposed.is_empty(), |d| d.child(offered))
            .child(others)
    }

    /// The people of the tree, the closest first, to say which one it is.
    fn render_trace_picker(&self, one: &Card, cx: &mut Context<Self>) -> gpui::Div {
        let seen = one.seen;
        let filter = fold(&value(&self.trace.filter, cx));
        let words: Vec<&str> = filter.split_whitespace().collect();
        let surname = fold(&self.trace_surname(seen));
        let is_near = |row: &ListRow| one.proposed.iter().any(|p| p.person == row.row.handle);
        let mut found: Vec<(bool, Handle, String)> = Vec::new();
        if let Some(tree) = self.tree.tree(cx) {
            let mut near: Vec<&ListRow> = Vec::new();
            let mut rest: Vec<&ListRow> = Vec::new();
            for row in &tree.people {
                let close = is_near(row);
                let wanted = if words.is_empty() {
                    close || (!surname.is_empty() && fold(&row.row.surname) == surname)
                } else {
                    self.trace.matches(tree, row, &words)
                };
                match (wanted, close) {
                    (false, _) => {}
                    (true, true) => near.push(row),
                    (true, false) if rest.len() < LISTED => rest.push(row),
                    (true, false) => {}
                }
            }
            let near = near.into_iter().map(|row| (true, row));
            let all = near.chain(rest.into_iter().map(|row| (false, row)));
            found = all
                .take(LISTED)
                .map(|(near, row)| (near, row.row.handle.clone(), row.label.clone()))
                .collect();
        }
        let said = match (found.len(), words.is_empty()) {
            (0, false) => tr("Nobody in your tree matches."),
            (_, true) => tr("The closest first. Type a name to look in the whole tree."),
            (LISTED, _) => {
                tr("The first %d: type more to find the others.").replace("%d", &LISTED.to_string())
            }
            (count, _) => number("%d person found", "%d people found", count),
        };
        let mut list = div()
            .id(SharedString::from(format!("trace-records-{seen}")))
            .flex()
            .flex_col()
            .max_h(px(300.))
            .overflow_y_scroll()
            .rounded(px(9.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL));
        for (index, (near, handle, label)) in found.iter().enumerate() {
            let (text, kin) = match self.identity(handle, cx) {
                Some(identity) => (
                    format!("{label} · {}", identity.summary()),
                    identity.parents_text(),
                ),
                None => (label.clone(), String::new()),
            };
            let who = Who::Mine(handle.clone());
            let id = format!("trace-record-{index}");
            let selector = id.clone();
            list = list.child(
                div()
                    .id(SharedString::from(id))
                    .debug_selector(move || selector.clone())
                    .role(Role::Button)
                    .aria_label(format!("{text}. {kin}"))
                    .flex()
                    .items_center()
                    .gap_4()
                    .px_3()
                    .py_2()
                    .when(index > 0, |d| d.border_t_1().border_color(rgb(RULE)))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let who = who.clone();
                        this.change_trace(|model| model.answer(seen, who), cx)
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(14.))
                            .child(text)
                            .child(muted(kin)),
                    )
                    .when(*near, |d| {
                        d.child(
                            muted(tr("Very close"))
                                .flex_none()
                                .text_color(rgb(theme::ACCENT)),
                        )
                    }),
            );
        }
        panel()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(tr("Search by name, year or ID")),
            )
            .child(div().max_w(px(420.)).child(Input::new(&self.trace.filter)))
            .child(muted(said))
            .when(!found.is_empty(), |d| d.child(list))
    }

    fn trace_surname(&self, seen: usize) -> String {
        let model = self.trace.model.as_ref();
        model
            .map(|model| model.trace.surname(seen).to_owned())
            .unwrap_or_default()
    }

    /// What someone to create has on their record, and whom they are linked to.
    fn render_trace_created(
        &self,
        model: &TraceModel,
        one: &Card,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let Fate::Create {
            facts: rows,
            family,
        } = &one.does
        else {
            return None;
        };
        let seen = one.seen;
        let part = |title: String| {
            div()
                .flex_1()
                .min_w(px(280.))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
        };
        let mut record = part(tr("On their record"));
        let facts = facts(rows);
        if facts.is_empty() {
            record = record.child(muted(tr("Their name alone: the online tree says no more.")));
        }
        for (index, fact) in facts.into_iter().enumerate() {
            let tick = checkbox(
                format!("trace-fact-{seen}-{index}"),
                String::new(),
                model.takes_fact(&fact),
            )
            .aria_label(fact.text.clone());
            let text = fact.text.clone();
            let tick = tick.on_click(cx.listener(move |this, _, _, cx| {
                this.change_trace(|model| model.toggle_fact(&fact), cx)
            }));
            record = record.child(boxed(tick.into_any_element(), text, String::new()));
        }
        let mut kin = part(tr("Linked to their family"));
        for (index, relative) in family.iter().enumerate() {
            let text = relative_text(relative);
            let tick = match &relative.kin {
                Kin::Offered(person) => {
                    let on = model.plan.takes_person(&model.ticks, person);
                    let person = person.clone();
                    checkbox(format!("trace-kin-{seen}-{index}"), String::new(), on)
                        .aria_label(text.clone())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.change_trace(|model| model.toggle_person(&person), cx)
                        }))
                        .into_any_element()
                }
                Kin::Known | Kin::Created => div()
                    .w(px(16.))
                    .text_color(rgb(theme::ACCENT))
                    .font_weight(FontWeight::BOLD)
                    .child("✓")
                    .into_any_element(),
                _ => no_box(),
            };
            kin = kin.child(boxed(tick, text, kin_text(&relative.kin)));
        }
        let warning = one.proposed.first().map(|near| {
            let who = format!("{} · {}", with_years(&near.name, near.years), near.saga_id);
            tr("You already have %s, very close. If it is the same person, you will have a duplicate.")
                .replace("%s", &who)
        });
        Some(
            panel()
                .children(warning.map(|text| banner(true, None, text)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_x_8()
                        .gap_y_4()
                        .child(record)
                        .when(!family.is_empty(), |d| d.child(kin)),
                ),
        )
    }

    fn render_trace_images(
        &self,
        model: &TraceModel,
        one: &Card,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        if one.images.is_empty() {
            return None;
        }
        let seen = one.seen;
        let mut list = div()
            .flex()
            .flex_wrap()
            .gap_x_6()
            .gap_y_2()
            .pt_3()
            .border_t_1()
            .border_color(rgb(RULE));
        for (index, image) in one.images.iter().enumerate() {
            let (title, about) = image_text(&model.trace, seen, image);
            let there = image.tick(seen).is_some();
            let tick = if there {
                let on = model.plan.takes(&model.ticks, seen, image);
                let image = image.clone();
                checkbox(format!("trace-image-{seen}-{index}"), String::new(), on)
                    .aria_label(title.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change_trace(|model| model.toggle_image(seen, &image), cx)
                    }))
                    .into_any_element()
            } else {
                no_box()
            };
            list = list.child(
                boxed(tick, title, about)
                    .max_w(px(420.))
                    .when(!there, |d| d.opacity(0.6)),
            );
        }
        Some(list)
    }

    /// What is to be added, and the button that adds it.
    fn render_trace_foot(
        &self,
        model: &TraceModel,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let total = totals_text(model.totals());
        let enabled = !total.is_empty() && !info.readonly && !model.stale;
        let title = match total.as_str() {
            "" => tr("Nothing to add"),
            total => tr("To add: %s").replace("%s", total),
        };
        let note = if info.readonly {
            tr("Your tree is open for reading only.")
        } else {
            footnote(model)
        };
        card("trace-foot").py_4().child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(muted(note)),
                )
                .child(
                    button("trace-add", tr("Add to my tree"), true)
                        .flex_none()
                        .when(!enabled, |d| d.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if enabled {
                                this.request(vec![ToolRequest::TraceAdd], cx);
                            }
                        })),
                ),
        )
    }
}
