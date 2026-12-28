//! The screens of "Compare with another tree", a Saga addition (`port/notes.md`, M9), in the Tools section (`crate::tools::view`): choosing the file, what the other tree has more of the people of both trees, the people the user does not have, and those to confirm. `crate::tools::compare` holds what is ticked.

use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, FontWeight, PathPromptOptions, Role, SharedString,
    UniformListScrollHandle, Window, div, prelude::*, px, rgb, uniform_list,
};
use gpui_component::input::{Input, InputState};
use saga_calc::tool::comparetrees::{Category, Comparison, Offer, Part, Row, Side};
use saga_usecases::comparetrees::{Added, OtherTree, of_name, source_title};
use saga_usecases::exchange::ImportFailure;

use crate::i18n::tr;
use crate::media::thumbnails::{SIZE_NORMAL, Thumbnails};
use crate::records::editor::{button, label, text_input};
use crate::tools::compare::{
    CompareModel, CompareSource, CompareTab, Reply, alike_label, category_label, field_label,
    relation_label, tab_label, years_label,
};
use crate::tools::model::ToolId;
use crate::tools::view::{ToolRequest, ToolsView, TreeInfo, banner, card, small};
use crate::ui::checkbox::checkbox;
use crate::ui::picture::thumbnail;
use crate::ui::text::muted;
use crate::ui::{fonts, theme};

/// The height of a person in the list.
const PERSON: f32 = 52.;
/// What the user should look at before ticking.
pub(crate) const WARNING: u32 = 0x9a3412;
pub(crate) const RULE: u32 = 0xeef0ed;

/// The state of the tool.
pub struct CompareState {
    /// "Whose tree is it?"
    pub owner: Entity<InputState>,
    /// The folder of the photos, sent apart.
    pub folder: Option<PathBuf>,
    pub model: Option<CompareModel>,
    /// The first screen is shown again, to choose another file.
    pub choosing: bool,
    /// What the last Add added.
    pub done: Option<Added>,
    /// The next change of the tree is that Add.
    pub just_added: bool,
    scroll: UniformListScrollHandle,
}

impl CompareState {
    pub fn new(window: &mut Window, cx: &mut Context<ToolsView>) -> Self {
        CompareState {
            owner: text_input(window, cx, "", tr("First name and surname")),
            folder: None,
            model: None,
            choosing: false,
            done: None,
            just_added: false,
            scroll: UniformListScrollHandle::new(),
        }
    }

    /// Another tree of the user's is open.
    pub fn reset(&mut self) {
        self.model = None;
        self.choosing = false;
        self.done = None;
    }

    /// Another tree was read and compared. Without a name typed, it is its author's, or the file's.
    pub fn read(&mut self, theirs: OtherTree, owner: String, found: Comparison) {
        let stem = || {
            let stem = theirs.file.file_stem().unwrap_or_default();
            stem.to_string_lossy().into_owned()
        };
        let mut names = [owner.trim().to_owned(), theirs.author()].into_iter();
        let owner = names.find(|n| !n.is_empty()).unwrap_or_else(stem);
        self.model = Some(CompareModel::new(Rc::new(theirs), owner, found));
        self.choosing = false;
        self.done = None;
    }

    /// The user's tree changed: the comparison is to make again. Whether there is one.
    pub fn tree_changed(&mut self) -> bool {
        if !std::mem::take(&mut self.just_added) {
            self.done = None;
        }
        let model = self.model.as_mut();
        model.map(|model| model.stale = true).is_some()
    }
}

/// Why the file could not be read.
pub fn failure(failure: &ImportFailure) -> String {
    let messages = failure.messages().into_iter();
    let texts = messages.map(|m| match m.detail.as_str() {
        "" => m.title,
        detail => format!("{}: {detail}", m.title),
    });
    texts.collect::<Vec<_>>().join("\n")
}

/// The columns of the table of lines, as fractions of its width.
const COLUMNS: [f32; 4] = [0.07, 0.21, 0.30, 0.42];

pub(crate) fn cell(column: usize) -> gpui::Div {
    div()
        .w(gpui::relative(COLUMNS[column]))
        .flex_none()
        .min_w_0()
        .px_2()
}

pub(crate) fn table_header(texts: [String; 4]) -> gpui::Div {
    let mut row = div()
        .flex()
        .px_2()
        .py_2()
        .bg(rgb(0xfbfbf9))
        .border_b_1()
        .border_color(rgb(theme::LINE))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::MUTED));
    for (column, text) in texts.into_iter().enumerate() {
        row = row.child(cell(column).child(text));
    }
    row
}

pub(crate) fn title(text: String, size: f32) -> gpui::Div {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// A bar at the bottom of a panel.
pub(crate) fn footer() -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_4()
        .px_5()
        .py_3()
        .border_t_1()
        .border_color(rgb(theme::LINE))
}

impl ToolsView {
    fn tick(&mut self, change: impl FnOnce(&mut CompareModel), cx: &mut Context<Self>) {
        if let Some(model) = &mut self.compare.model {
            change(model);
            cx.notify();
        }
    }

    /// "Choose the file…", or the folder of the photos.
    fn choose_compared(&mut self, folder: bool, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: Some(SharedString::from(tr("Open"))),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    if folder {
                        this.compare.folder = Some(path);
                        cx.notify();
                    } else {
                        let source = CompareSource {
                            file: path,
                            folder: this.compare.folder.clone(),
                            owner: crate::records::editor::value(&this.compare.owner, cx),
                        };
                        this.request(vec![ToolRequest::CompareRead(source)], cx);
                    }
                });
            }
        })
        .detach();
    }

    /// Show a tab. The answers given so far are taken into account first.
    pub fn show_compare_tab(&mut self, tab: CompareTab, cx: &mut Context<Self>) {
        let mut again = false;
        self.tick(
            |model| {
                model.tab = tab;
                again = !model.replies.is_empty();
            },
            cx,
        );
        if again {
            self.request(vec![ToolRequest::CompareAgain], cx);
        }
    }

    /// Answer the question asked; after the last one, the trees are compared again.
    pub fn answer_compare(&mut self, reply: Reply, cx: &mut Context<Self>) {
        let mut last = false;
        self.tick(|model| last = model.reply(reply), cx);
        if last {
            self.request(vec![ToolRequest::CompareAgain], cx);
        }
    }

    /// "Compare with another tree".
    pub(crate) fn render_compare(
        &mut self,
        info: &TreeInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tool = ToolId::CompareTrees;
        let stale = self.compare.model.as_ref().is_some_and(|m| m.stale);
        if stale && self.running.is_none() {
            let this = cx.entity();
            window.defer(cx, move |_, cx| {
                this.update(cx, |this, cx| {
                    this.request(vec![ToolRequest::CompareAgain], cx)
                })
            });
        }
        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool));
        if self.running.as_ref().is_some_and(|r| r.tool == tool) {
            return column.children(self.render_progress()).into_any_element();
        }
        let model = self.compare.model.as_ref();
        let Some(model) = model.filter(|_| !self.compare.choosing) else {
            return column
                .child(self.render_compare_open(cx))
                .into_any_element();
        };
        column = column
            .child(self.render_compare_file(model, cx))
            .child(self.render_compare_tabs(model, cx));
        if let Some(done) = &self.compare.done {
            column = column.child(self.render_compare_done(model, done, cx));
        }
        match model.tab {
            CompareTab::Confirm => column.child(self.render_compare_confirm(model, cx)),
            tab => column.child(self.render_compare_people(model, tab, info, cx)),
        }
        .into_any_element()
    }

    /// The first screen: whose tree it is, their photos and the file.
    fn render_compare_open(&self, cx: &mut Context<Self>) -> gpui::Div {
        let folder = &self.compare.folder;
        let back = self.compare.model.is_some();
        let form = card("compare-open")
            .max_w(px(760.))
            .gap_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(label(tr("Whose tree is it?")))
                    .child(div().max_w(px(380.)).child(Input::new(&self.compare.owner)))
                    .child(muted(tr(
                        "This name is the source of everything you take from it.",
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(label(tr("Folder of the photos (optional)")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                button("compare-folder", tr("Choose the folder…"), false)
                                    .flex_none()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.choose_compared(true, cx)
                                    })),
                            )
                            .when_some(folder.as_ref(), |d, folder| {
                                d.child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(14.))
                                        .child(folder.display().to_string()),
                                )
                                .child(
                                    small("compare-no-folder", tr("Remove"))
                                        .flex_none()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.compare.folder = None;
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(muted(tr(
                        "If you were sent the photos apart, Saga finds them by the file names their tree gives.",
                    ))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        button("compare-choose", tr("Choose the file…"), true)
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.choose_compared(false, cx)
                            })),
                    )
                    .when(back, |d| {
                        d.child(
                            button("compare-back", tr("Back to the comparison"), false)
                                .flex_none()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.compare.choosing = false;
                                    cx.notify();
                                })),
                        )
                    })
                    .child(muted(tr("Your tree is not changed at this step."))),
            );
        let how = card("compare-how")
            .max_w(px(760.))
            .gap_2()
            .child(title(tr("How do you get this file?"), 16.))
            .child(div().text_size(px(14.)).child(tr(
                "Ask the person for a GEDCOM export of their tree, without the living people. Every genealogy program and site makes one.",
            )))
            .child(muted(tr(
                "The photos are not in this file: ask for their folder too. An export from Geneanet gives only a link to the portrait.",
            )))
            .child(muted(tr(
                "For a few people of a tree on Geneanet, Saga's browser extension saves a file to choose here: their dates, places, parents, photos and records.",
            )));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_size(px(15.))
                    .child(ToolId::CompareTrees.description()),
            )
            .child(form)
            .child(how)
    }

    /// Whose tree is compared, and its file.
    fn render_compare_file(&self, model: &CompareModel, cx: &mut Context<Self>) -> AnyElement {
        let file = model.theirs.file.file_name().unwrap_or_default();
        let people = tr("%(file)s, %(people)d people. The file stays apart: only what you tick goes into your tree.")
            .replace("%(file)s", &file.to_string_lossy())
            .replace("%(people)d", &model.theirs.people().to_string());
        card("compare-file")
            .flex_none()
            .py_3()
            .flex_row()
            .items_center()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(source_title(&model.owner)),
                    )
                    .child(muted(people)),
            )
            .child(
                button("compare-another", tr("Choose another file…"), false)
                    .flex_none()
                    .on_click(cx.listener(|this, _, window, cx| {
                        // The next file may be someone else's.
                        this.compare
                            .owner
                            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
                        this.compare.folder = None;
                        this.compare.choosing = true;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn render_compare_tabs(&self, model: &CompareModel, cx: &mut Context<Self>) -> AnyElement {
        let tabs = [
            ("compare-tab-common", CompareTab::Common),
            ("compare-tab-absent", CompareTab::Absent),
            ("compare-tab-confirm", CompareTab::Confirm),
        ];
        let mut bar = div()
            .id("compare-tabs")
            .role(Role::TabList)
            .flex()
            .flex_none()
            .flex_wrap()
            .gap_2();
        for (id, tab) in tabs {
            let on = model.tab == tab;
            let text = format!("{} · {}", tab_label(tab), model.count(tab));
            bar = bar.child(
                div()
                    .id(id)
                    .debug_selector(move || id.to_owned())
                    .role(Role::Tab)
                    .aria_selected(on)
                    .aria_label(text.clone())
                    .px_4()
                    .py_2()
                    .rounded_full()
                    .border_1()
                    .text_size(px(14.))
                    .cursor_pointer()
                    .map(|d| {
                        if on {
                            d.bg(rgb(theme::ACCENT_TINT))
                                .border_color(rgb(theme::ACCENT))
                                .text_color(rgb(0x0a4a44))
                        } else {
                            d.bg(rgb(theme::PANEL))
                                .border_color(rgb(theme::LINE))
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.show_compare_tab(tab, cx)))
                    .child(text),
            );
        }
        bar.into_any_element()
    }

    /// What Add added, and the button that takes it back.
    fn render_compare_done(
        &self,
        model: &CompareModel,
        done: &Added,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let added = tr("Added to your tree: %s.").replace("%s", &model.added_label(done));
        banner(false, Some(added), tr("Undo takes it all back."))
            .flex_none()
            .child(div().pt_1().flex().child(
                small("compare-undo", tr("Undo what was added")).on_click(cx.listener(
                    |this, _, window, cx| {
                        let workspace = this.workspace.clone();
                        window.defer(cx, move |window, cx| {
                            let _ = workspace.update(cx, |ws, cx| ws.undo(window, cx));
                        });
                    },
                )),
            ))
    }

    /// The people of a tab, with what is said of the one chosen, and Add.
    fn render_compare_people(
        &self,
        model: &CompareModel,
        tab: CompareTab,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let intro = tr(match tab {
            CompareTab::Common => {
                "These people are in both trees. Tick what you want to take. What you have already is neither replaced nor rewritten, except by a more exact date that you tick."
            }
            _ => {
                "These relatives of your people are not in your tree. Tick the people to add, then what to keep of each."
            }
        });
        let column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .child(div().flex_none().text_size(px(15.)).child(intro));
        let count = model.sides(tab).len();
        let panel = card("compare-results")
            .flex_1()
            .min_h(px(560.))
            .p_0()
            .gap_0()
            .overflow_hidden();
        let Some(shown) = model.shown(tab) else {
            let same =
                tr("%d people are in both trees, and the other one says nothing more of them.")
                    .replace("%d", &model.found.same.to_string());
            let text = match tab {
                CompareTab::Common if model.found.same > 0 => same,
                CompareTab::Common => tr("Nobody of your tree was found in the other one."),
                _ => tr("Nobody: you have all the relatives the other tree gives to your people."),
            };
            return column.child(panel.min_h(px(0.)).flex_none().p_5().child(muted(text)));
        };
        let mut categories = div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap_x_4()
            .gap_y_2()
            .px_5()
            .py_3()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("For everyone, take:")),
            );
        for category in model.categories(tab) {
            categories = categories.child(
                checkbox(
                    format!("compare-category-{category:?}"),
                    category_label(category),
                    model.category_ticked(tab, category),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tick(|model| model.toggle_category(tab, category), cx)
                })),
            );
        }
        let (ticked, all) = model.picked(tab);
        let list = div()
            .w(px(270.))
            .flex_none()
            .flex()
            .flex_col()
            .min_h_0()
            .bg(rgb(0xfbfcfa))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .h(px(44.))
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .child(
                        checkbox("compare-everyone", tr("Everyone"), ticked == all)
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.tick(|model| model.toggle_everyone(tab), cx)
                            })),
                    )
                    .child(muted(
                        tr("%(ticked)d of %(all)d")
                            .replace("%(ticked)d", &ticked.to_string())
                            .replace("%(all)d", &all.to_string()),
                    )),
            )
            .child(
                uniform_list(
                    "compare-people",
                    count,
                    cx.processor(move |this, range: Range<usize>, _, cx| {
                        this.render_compare_list(tab, range, cx)
                    }),
                )
                .track_scroll(&self.compare.scroll)
                .flex_1(),
            );
        let (_, totals) = model.choice();
        let enabled = totals != Default::default() && !info.readonly;
        let cited =
            tr("Everything added cites “%s”, with a low confidence: to check against the record.")
                .replace("%s", &source_title(&model.owner));
        let foot = footer()
            .flex_none()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("To add: %s").replace("%s", &model.total_label(&totals))),
                    )
                    .child(muted(if info.readonly {
                        tr("Your tree is open for reading only.")
                    } else {
                        cited
                    })),
            )
            .child(
                button("compare-add", tr("Add to my tree"), true)
                    .flex_none()
                    .when(!enabled, |d| d.opacity(0.45))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if enabled {
                            this.request(vec![ToolRequest::CompareAdd], cx);
                        }
                    })),
            );
        column.child(
            panel
                .child(categories)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .child(list)
                        .child(self.render_compare_side(model, tab, shown, cx)),
                )
                .child(foot),
        )
    }

    fn render_compare_list(
        &self,
        tab: CompareTab,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(model) = &self.compare.model else {
            return Vec::new();
        };
        let shown = model.shown(tab);
        let sides = model.sides(tab);
        range
            .filter_map(|index| Some((index, sides.get(index)?)))
            .map(|(index, side)| {
                let on = shown == Some(index);
                let under = relation_label(side).unwrap_or_else(|| years_label(side.years));
                div()
                    .id(SharedString::from(format!("compare-person-{index}")))
                    .debug_selector(move || format!("compare-person-{index}"))
                    .w_full()
                    .h(px(PERSON))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .cursor_pointer()
                    .when(on, |d| d.bg(rgb(theme::ACCENT_TINT)))
                    .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tick(|model| model.show(tab, index), cx)
                    }))
                    .child(
                        checkbox(
                            format!("compare-tick-{index}"),
                            String::new(),
                            model.person_ticked(&side.theirs),
                        )
                        .aria_label(tr("Take %s").replace("%s", &side.name))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.tick(|model| model.toggle_person(tab, index), cx)
                        })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(side.name.clone()),
                            )
                            .child(muted(under).truncate()),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// What is said of a person: the lines, then the relatives.
    fn render_compare_side(
        &self,
        model: &CompareModel,
        tab: CompareTab,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let side = &model.sides(tab)[index];
        let absent = tab == CompareTab::Absent;
        let ticked = model.person_ticked(&side.theirs);
        let why = match (absent, ticked) {
            (true, false) => tr("Not ticked: nothing will be added"),
            (true, true) => relation_label(side).unwrap_or_default(),
            _ => alike_label(side),
        };
        let by = |text: &str| tr(text).replace("%s", &model.owner);
        let info = tr("Information");
        let heads = if absent {
            [
                String::new(),
                info.clone(),
                by("Written by %s"),
                tr("Will be written in yours"),
            ]
        } else {
            [
                String::new(),
                info.clone(),
                tr("In your tree"),
                by("From %s, written your way"),
            ]
        };
        let family_heads = if absent {
            [String::new(), info, by("From %s"), tr("In your tree")]
        } else {
            [String::new(), info, tr("In your tree"), by("From %s")]
        };
        let mut facts = div().flex().flex_col().child(table_header(heads));
        let mut family = div().flex().flex_col().child(table_header(family_heads));
        let (mut any_fact, mut any_relative) = (false, false);
        for (r, row) in side.rows.iter().enumerate() {
            let line = self.render_compare_row(model, tab, index, side, r, row, cx);
            if row.category.is_family() {
                any_relative = true;
                family = family.child(line);
            } else {
                any_fact = true;
                facts = facts.child(line);
            }
        }
        let nothing = || div().px_4().py_3().child(muted(tr("Nothing more.")));
        let note = tr(if absent {
            "The name and the relationship always come with the person ticked."
        } else {
            "A relative ticked here is ticked too in “People you do not have”, where you choose what to keep of them."
        });
        let years = years_label(side.years);
        div()
            .id(SharedString::from(format!("compare-side-{tab:?}-{index}")))
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x_3()
                    .px_4()
                    .pt_4()
                    .pb_2()
                    .child(title(side.name.clone(), 20.))
                    .when(!years.is_empty(), |d| d.child(muted(years)))
                    .child(muted(why).max_w_full()),
            )
            .when(any_fact, |d| d.child(facts))
            .when(!any_fact && !any_relative, |d| d.child(nothing()))
            .when(any_relative, |d| {
                d.child(div().px_4().pt_5().pb_2().child(title(tr("Family"), 16.)))
                    .child(family)
                    .child(div().px_4().py_3().child(muted(note)))
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_compare_row(
        &self,
        model: &CompareModel,
        tab: CompareTab,
        index: usize,
        side: &Side,
        r: usize,
        row: &Row,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let open = matches!(row.offer, Offer::Take(_) | Offer::Person(_));
        let on = model.row_ticked(tab, side, row);
        let name = field_label(&row.field);
        let left = match tab {
            CompareTab::Absent => &row.written,
            _ => &row.mine,
        };
        let hints = model.hints(tab, row);
        let picture = match (&row.category, &row.offer) {
            (Category::Media, Offer::Take((_, Part::Media(media)))) => model.theirs.image(media),
            _ => None,
        };
        let picture = picture.and_then(|path| {
            let thumbs = Thumbnails::from_config();
            let made = thumbs.get_thumbnail_path(&path.to_string_lossy(), None, None, SIZE_NORMAL);
            made.file().map(PathBuf::from)
        });
        let tick = open.then(|| {
            checkbox(format!("compare-row-{r}"), String::new(), on)
                .aria_label(tr("Take: %s").replace("%s", &name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tick(|model| model.toggle_row(tab, index, r), cx)
                }))
        });
        div()
            .flex()
            .items_start()
            .px_2()
            .py_2()
            .border_b_1()
            .border_color(rgb(RULE))
            .text_size(px(14.))
            .child(cell(0).pt(px(2.)).flex().justify_center().children(tick))
            .child(cell(1).font_weight(FontWeight::SEMIBOLD).child(name))
            .child(if left.is_empty() {
                cell(2)
                    .text_color(rgb(theme::MUTED))
                    .child(tr("No information"))
            } else {
                cell(2).child(left.clone())
            })
            .child(
                cell(3)
                    .flex()
                    .gap_3()
                    .when_some(picture, |d, path| d.child(thumbnail(Some(path), 46., 56.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .when(on, |d| d.font_weight(FontWeight::MEDIUM))
                                    .when(open && !on, |d| d.text_color(rgb(theme::MUTED)))
                                    .child(row.theirs.clone()),
                            )
                            .when(!hints.note.is_empty(), |d| d.child(muted(hints.note)))
                            .when(!hints.warning.is_empty(), |d| {
                                d.child(muted(hints.warning).text_color(rgb(WARNING)))
                            }),
                    ),
            )
    }

    /// The people to confirm, one at a time.
    fn render_compare_confirm(&self, model: &CompareModel, cx: &mut Context<Self>) -> gpui::Div {
        let column = div().flex().flex_col().gap_4().child(
            div().text_size(px(15.)).child(tr(
                "Saga is not sure that these people are the same. Your answer puts them in one of the two other tabs. Nothing is added here.",
            )),
        );
        let panel = card("compare-confirm").max_w(px(860.));
        let Some((doubt, rank, count)) = model.question() else {
            let given: usize = model.given.iter().sum();
            if given == 0 {
                return column.child(panel.child(muted(tr("Nobody to confirm."))));
            }
            let [same, different, unknown] = model.given.map(|n| n.to_string());
            return column.child(
                panel
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("You have answered for everyone.")),
                    )
                    .child(
                        div().text_size(px(14.)).child(
                            tr("In both trees: %(same)d. Not in yours: %(different)d. Left aside: %(unknown)d.")
                                .replace("%(same)d", &same)
                                .replace("%(different)d", &different)
                                .replace("%(unknown)d", &unknown),
                        ),
                    )
                    .child(
                        div().flex().child(
                            button("compare-again", tr("Go over my answers"), false).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.tick(|model| model.forget_answers(), cx);
                                    this.request(vec![ToolRequest::CompareAgain], cx);
                                }),
                            ),
                        ),
                    ),
            );
        };
        let line = |texts: [String; 3], head: bool| {
            let mut row = div()
                .flex()
                .py_2()
                .border_b_1()
                .border_color(rgb(if head { theme::LINE } else { RULE }))
                .text_size(px(if head { 12. } else { 14. }));
            for (column, text) in texts.into_iter().enumerate() {
                let empty = text.is_empty() && column > 0;
                row = row.child(
                    div()
                        .w(gpui::relative([0.2, 0.4, 0.4][column]))
                        .flex_none()
                        .min_w_0()
                        .pr_3()
                        .when(head || column == 0, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .when(head || empty, |d| d.text_color(rgb(theme::MUTED)))
                        .child(if empty { tr("No information") } else { text }),
                );
            }
            row
        };
        let of = tr("From %s").replace("%s", &model.owner);
        let mut table = div()
            .flex()
            .flex_col()
            .child(line([String::new(), tr("In your tree"), of], true));
        for (name, (mine, theirs)) in [
            ("Name", &doubt.names),
            ("Birth", &doubt.birth),
            ("Parents", &doubt.parents),
            ("Siblings", &doubt.siblings),
            ("Spouses", &doubt.spouses),
        ] {
            table = table.child(line([tr(name), mine.clone(), theirs.clone()], false));
        }
        let more = tr("You will choose what %s has more.").replace("%s", &model.owner);
        let mut answers = div().flex().flex_wrap().gap_4();
        for (id, reply, text, under) in [
            (
                "compare-same",
                Reply::Same,
                tr("Yes, the same person"),
                more,
            ),
            (
                "compare-different",
                Reply::Different,
                tr("No, two people"),
                tr("They go among the people you do not have."),
            ),
            (
                "compare-unknown",
                Reply::Unknown,
                tr("I do not know"),
                tr("Nothing is taken for them."),
            ),
        ] {
            answers = answers.child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(button(id, text, false).flex().justify_center().on_click(
                        cx.listener(move |this, _, _, cx| this.answer_compare(reply, cx)),
                    ))
                    .child(muted(under)),
            );
        }
        let step = tr("%(ticked)d of %(all)d")
            .replace("%(ticked)d", &rank.to_string())
            .replace("%(all)d", &count.to_string());
        let question = of_name(&tr("%s: is it the same person?"), &doubt.names.1);
        column.child(
            panel
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(muted(step))
                        .child(title(question, 20.)),
                )
                .child(table)
                .child(answers),
        )
    }
}
