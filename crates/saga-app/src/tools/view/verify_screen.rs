//! The Tools section: "Verify the data" and the loops in the tree.
//!
//! A part of [`ToolsView`], the Tools section (`tools/view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::tools::components::parts::{banner, card, header, id_text, small};

impl ToolsView {
    pub(super) fn render_verify(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::Verify;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        // verify.glade: the spin buttons of each page, in order.
        let pages: [(&str, &[(&str, &str)]); 4] = [
            (
                "General",
                &[
                    ("oldage", "Maximum _age"),
                    ("yngmar", "Mi_nimum age to marry"),
                    ("oldmar", "Ma_ximum age to marry"),
                    ("wedder", "Maximum number of _spouses for a person"),
                    (
                        "lngwdw",
                        "Maximum number of consecutive years of _widowhood before next marriage",
                    ),
                    ("oldunm", "Maximum age for an _unmarried person"),
                ],
            ),
            (
                "Women",
                &[
                    ("yngmom", "Mi_nimum age to bear a child"),
                    ("oldmom", "Ma_ximum age to bear a child"),
                    ("mxchildmom", "Maximum number of chil_dren"),
                ],
            ),
            (
                "Men",
                &[
                    ("yngdad", "Mi_nimum age to father a child"),
                    ("olddad", "Ma_ximum age to father a child"),
                    ("mxchilddad", "Maximum number of chil_dren"),
                ],
            ),
            (
                "Families",
                &[
                    ("hwdif", "Maximum husband-wife age _difference"),
                    ("cspace", "Maximum number of years _between children"),
                    ("cbspan", "Maximum _span of years for all children"),
                ],
            ),
        ];
        let mut options = card("verify-options")
            .w(px(400.))
            .flex_none()
            .gap_1()
            .overflow_y_scroll();
        for (page, fields) in pages {
            options = options.child(div().pt_2().child(label(tr(page))));
            for &(key, msgid) in fields.iter() {
                let value = self.verify_options.get(key).unwrap_or_default();
                let step = |delta: i64| {
                    cx.listener(move |this: &mut ToolsView, _: &ClickEvent, _, cx| {
                        let value = this.verify_options.get(key).unwrap_or_default();
                        this.verify_options.set(key, (value + delta).max(0));
                        cx.notify();
                    })
                };
                options = options.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .py_1()
                        .border_b_1()
                        .border_color(rgb(0xeef0ed))
                        .text_size(px(13.))
                        // The label wraps; the stepper keeps its width.
                        .child(div().flex_1().min_w_0().child(menu_label(msgid)))
                        .child(div().flex_none().child(
                            small(format!("verify-{key}-minus"), "−".into()).on_click(step(-1)),
                        ))
                        .child(
                            div()
                                .id(SharedString::from(format!("verify-{key}")))
                                .flex_none()
                                .w(px(30.))
                                .text_right()
                                .child(value.to_string()),
                        )
                        .child(div().flex_none().child(
                            small(format!("verify-{key}-plus"), "+".into()).on_click(step(1)),
                        )),
                );
            }
        }
        options = options
            .child(
                checkbox(
                    "verify-estimate",
                    menu_label("_Estimate missing or inexact dates"),
                    self.verify_options.estimate_age,
                )
                .pt_2()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.verify_options.estimate_age = !this.verify_options.estimate_age;
                    cx.notify();
                })),
            )
            .child(
                checkbox(
                    "verify-invdate",
                    menu_label("_Identify invalid dates"),
                    self.verify_options.invdate,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.verify_options.invdate = !this.verify_options.invdate;
                    cx.notify();
                })),
            );
        let run_label = if self.verify.is_some() {
            tr("Run again")
        } else {
            menu_label("_Run")
        };
        let run = button("verify-run", run_label, true).on_click(cx.listener(|this, _, _, cx| {
            let steps = this.verify_steps();
            this.request(steps, cx);
        }));
        let results = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_4()
            .when(!running, |d| d.children(self.render_loops(cx)))
            .child(self.render_verify_results(running, cx));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            // The button stands in the heading, as the other tools': under the limits, it was below the fold of the window.
            .child(self.render_heading(tool, None).child(run))
            .children(self.error_banner(tool))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_4()
                    .child(options)
                    .child(results),
            )
            .into_any_element()
    }

    fn render_verify_results(
        &self,
        running: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut panel = card("verify-results")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_0()
            .gap_0();
        if running {
            return panel.p_5().children(self.render_progress());
        }
        let Some(model) = &self.verify else {
            return panel.p_5().child(muted(tr(
                "Set the limits, then Run: the warnings will be listed here.",
            )));
        };
        let caption = tr("%(warnings)d warnings · %(marked)d marked")
            .replace("%(warnings)d", &model.rows.len().to_string())
            .replace("%(marked)d", &model.marked().to_string());
        let hide = model.hide_marked;
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .px_3()
                .py_3()
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::MUTED))
                        .child(caption.to_uppercase()),
                )
                .child(
                    small("verify-mark-all", menu_label("_Mark all")).on_click(
                        cx.listener(|this, _, _, cx| this.verify_marks_all(Some(true), cx)),
                    ),
                )
                .child(
                    small("verify-unmark-all", menu_label("_Unmark all")).on_click(
                        cx.listener(|this, _, _, cx| this.verify_marks_all(Some(false), cx)),
                    ),
                )
                .child(
                    small("verify-invert", menu_label("In_vert marks"))
                        .on_click(cx.listener(|this, _, _, cx| this.verify_marks_all(None, cx))),
                )
                .child(
                    checkbox("verify-hide", menu_label("_Hide marked"), hide).on_click(
                        cx.listener(move |this, _, _, cx| this.set_hide_marked(!hide, cx)),
                    ),
                ),
        );
        if model.rows.is_empty() {
            return panel.child(div().p_5().child(muted(tr("No warning was found."))));
        }
        let items = self.verify_items();
        panel
            .child(header(&[
                (gramps("Mark"), 0.08),
                (gramps("Warning"), 0.46),
                (tr("ID"), 0.12),
                (gramps("Name"), 0.34),
            ]))
            .child(
                uniform_list(
                    "verify-rows",
                    items.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_verify_rows(&items, range, cx)
                    }),
                )
                .track_scroll(&self.verify_scroll)
                .flex_1(),
            )
            .child(
                div()
                    .px_3()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(0xeef0ed))
                    .child(muted(format!(
                        "{} {}",
                        tr("Double-click on a row to view/edit data"),
                        tr("A marked warning stays marked at the next verification.")
                    ))),
            )
    }

    fn render_verify_rows(
        &self,
        items: &[VerifyItem],
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.verify else {
            return Vec::new();
        };
        range
            .filter_map(|index| items.get(index).copied())
            .map(|item| match item {
                VerifyItem::Group(group, shown) => {
                    let open = self.expanded.contains(&group);
                    let error = model.groups[group].error;
                    div()
                        .id(SharedString::from(format!("verify-group-{group}")))
                        .w_full()
                        .h(px(ROW))
                        .flex()
                        .items_center()
                        .px_3()
                        .border_b_1()
                        .border_color(rgb(0xeef0ed))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.expanded.remove(&group) {
                                this.expanded.insert(group);
                            }
                            cx.notify();
                        }))
                        .child(
                            div().w(gpui::relative(0.08)).child(
                                checkbox(
                                    format!("verify-group-mark-{group}"),
                                    String::new(),
                                    model.group_marked(group),
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_verify_group(group, cx);
                                    },
                                )),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::MEDIUM)
                                .when(error, |d| d.text_color(rgb(0xa3302a)))
                                .child(format!(
                                    "{} {}",
                                    if open { "▾" } else { "▸" },
                                    model.group_text(group, shown)
                                )),
                        )
                        .into_any_element()
                }
                VerifyItem::Row(row) => {
                    let (result, marked) = &model.rows[row];
                    let key = verify_key(result.the_type);
                    let handle = result.handle.clone();
                    div()
                        .id(SharedString::from(format!("verify-row-{row}")))
                        .w_full()
                        .h(px(ROW))
                        .flex()
                        .items_center()
                        .px_3()
                        .border_b_1()
                        .border_color(rgb(0xeef0ed))
                        .text_size(px(14.))
                        .when(*marked, |d| d.text_color(rgb(0x8a939b)))
                        .when(
                            result.severity == saga_calc::tool::verify::ERROR && !marked,
                            |d| d.text_color(rgb(0xa3302a)),
                        )
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                            if event.click_count() > 1 {
                                cx.emit(ToolsEvent::Open(key, handle.clone()));
                            }
                        }))
                        .child(
                            div().w(gpui::relative(0.08)).pl_4().child(
                                checkbox(format!("verify-mark-{row}"), String::new(), *marked)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_verify(row, cx);
                                    })),
                            ),
                        )
                        .child(div().w(gpui::relative(0.46)).child(result.msg.clone()))
                        .child(
                            div()
                                .w(gpui::relative(0.12))
                                .child(id_text(result.saga_id.clone())),
                        )
                        .child(div().w(gpui::relative(0.34)).child(result.name.clone()))
                        .into_any_element()
                }
            })
            .collect()
    }

    /// The loops found with the inconsistencies: a line when there is none, else a warning, the rows of Gramps' list, and what to do with the one chosen.
    fn render_loops(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let rows = self.loops.as_ref()?;
        let block = div().flex().flex_col().flex_none().gap_3();
        if rows.is_empty() {
            return Some(
                block.child(
                    div()
                        .debug_selector(|| "loop-none".to_owned())
                        .child(banner(
                            false,
                            None,
                            tr("No loop was found: no one is their own ancestor."),
                        )),
                ),
            );
        }
        let loops = rows
            .iter()
            .map(|r| r.loop_number.as_str())
            .collect::<HashSet<_>>()
            .len();
        let block = block.child(banner(
            true,
            Some(tr("Loops found: %d").replace("%d", &loops.to_string())),
            tr("A loop makes a person their own ancestor. It is almost always a wrong link, often after a merge or an import."),
        ));
        let columns = [
            (String::new(), 0.05),
            (saga_i18n::own("Gramps ID"), 0.15),
            (gramps("Parent"), 0.24),
            (saga_i18n::own("Gramps ID"), 0.15),
            (gramps("Child"), 0.24),
            (tr("Family ID"), 0.17),
        ];
        let mut table = card("loop-table")
            .p_0()
            .gap_0()
            .max_h(px(240.))
            .overflow_y_scroll()
            .child(header(&columns));
        for (index, row) in rows.iter().enumerate() {
            let selected = self.loop_selected == Some(index);
            let family = row.family_id.clone();
            table = table.child(
                div()
                    .id(SharedString::from(format!("loop-row-{index}")))
                    .debug_selector(move || format!("loop-row-{index}"))
                    .flex()
                    .items_center()
                    .px_3()
                    .h(px(ROW))
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(rgb(theme::ACCENT_TINT)))
                    .when(!selected, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        this.loop_selected = Some(index);
                        if event.click_count() > 1 {
                            cx.emit(ToolsEvent::OpenFamily(family.clone()));
                        }
                        cx.notify();
                    }))
                    .child(div().w(gpui::relative(0.05)).child(row.loop_number.clone()))
                    .child(
                        div()
                            .w(gpui::relative(0.15))
                            .child(id_text(row.parent_id.clone())),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.24))
                            .font_weight(FontWeight::MEDIUM)
                            .child(row.parent_name.clone()),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.15))
                            .child(id_text(row.child_id.clone())),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.24))
                            .font_weight(FontWeight::MEDIUM)
                            .child(row.child_name.clone()),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.17))
                            .child(id_text(row.family_id.clone())),
                    ),
            );
        }
        let selected = self.loop_selected.and_then(|i| rows.get(i)).cloned();
        Some(block.child(table).when_some(selected, |d, row| {
            let family = row.family_id.clone();
            let child = row.child_id.clone();
            d.child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        button(
                            "loop-open-family",
                            tr("Open the family %s").replace("%s", &row.family_id),
                            true,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ToolsEvent::OpenFamily(family.clone()))
                        })),
                    )
                    .child(
                        button("loop-show-tree", tr("Show in the tree"), false).on_click(
                            cx.listener(move |_, _, _, cx| {
                                cx.emit(ToolsEvent::ShowInTree(child.clone()))
                            }),
                        ),
                    ),
            )
        }))
    }
}
