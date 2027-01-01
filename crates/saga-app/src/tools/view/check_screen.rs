//! The Tools section: "Check and repair", its findings, the maintenance and the other tools.
//!
//! A part of [`ToolsView`], the Tools section (`tools/view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::tools::components::parts::{
    banner, card, card_title, group_title, render_verifications, sentence, small, verification_row,
};

impl ToolsView {
    /// "Repair the tree": the verifications before a run, then what they found, then what was corrected.
    pub(super) fn render_check(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::Check;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let mut column = div()
            .flex()
            .flex_col()
            .gap_4()
            .max_w(px(960.))
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool));
        if let Some(Err(error)) = &self.backup_result {
            column = column.child(banner(
                true,
                Some(tr("The backup could not be made")),
                format!("{error} {}", tr("Nothing was corrected.")),
            ));
        }
        if running {
            return column
                .child(card("check-running").children(self.render_progress()))
                .into_any_element();
        }
        match &self.check {
            None => column
                .child(self.render_check_intro(cx))
                .child(render_verifications(None)),
            Some(done) => {
                let column = column.child(self.render_check_result(done, info, cx));
                if done.checked.findings.is_empty() && !done.repaired {
                    column
                        .child(render_verifications(Some(&done.checked)))
                        .child(self.render_maintenance(done, info, cx))
                } else {
                    // The corrections proposed are followed by the upkeep: nothing to choose there yet.
                    let upkeep = done.repaired || repair::corrections(&done.checked) == 0;
                    column
                        .children(self.render_findings(done, true, cx))
                        .children(self.render_findings(done, false, cx))
                        .when(upkeep, |d| d.child(self.render_maintenance(done, info, cx)))
                        .children(self.render_others(done, cx))
                }
            }
        }
        .into_any_element()
    }

    fn render_check_intro(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        card("check-card")
            .child(card_title(tr("Verify first, correct afterwards")))
            .child(sentence(tr("Saga goes through your tree and shows you what it found. Nothing is changed until you have accepted the corrections.")))
            .child(div().flex().child(verify_button("Verify the tree", true, cx)))
    }

    /// The head of the result: how many corrections, and what can be done.
    fn render_check_result(
        &self,
        done: &CheckDone,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let corrections = repair::corrections(&done.checked);
        let mut text = Vec::new();
        let mut buttons = Vec::new();
        if done.repaired {
            if let Some(Ok((path, time))) = &self.backup_result {
                text.push(
                    tr("Your tree as it was is kept in a copy, made at %s.").replace("%s", time),
                );
                let path = path.clone();
                buttons.push(
                    button("check-open-backup", tr("Open the copy"), false).on_click(cx.listener(
                        move |_, _, _, cx| cx.emit(ToolsEvent::OpenBackup(path.clone())),
                    )),
                );
            }
            let account = repair::account(&done.checked);
            buttons.push(
                button("check-copy", tr("Copy the account"), false).on_click(cx.listener(
                    move |_, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(account.clone()));
                    },
                )),
            );
            buttons.push(verify_button("Verify again", false, cx));
        } else if corrections == 0 {
            text.push(
                tr("%(count)d verifications made in %(seconds)d s.")
                    .replace("%(count)d", &repair::count().to_string())
                    .replace("%(seconds)d", &done.took.as_secs_f64().ceil().to_string()),
            );
            text.push(if done.checked.findings.is_empty() {
                tr("No problem found, nothing was changed.")
            } else {
                tr("Nothing was changed.")
            });
            buttons.push(verify_button("Verify again", false, cx));
        } else {
            text.push(tr(
                "Nothing has been changed yet. Look at the list, then decide.",
            ));
            buttons.push(
                button("check-leave", tr("Change nothing"), false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.check = None;
                        this.backup_result = None;
                        cx.notify();
                    },
                )),
            );
            if done.stale {
                buttons.push(verify_button("Verify again", true, cx));
            } else if !info.readonly {
                let label = if corrections == 1 {
                    tr("Make the correction")
                } else {
                    tr("Make the %d corrections").replace("%d", &corrections.to_string())
                };
                buttons.push(button("check-repair", label, true).on_click(cx.listener(
                    |this, _, _, cx| {
                        let steps = this.repair_steps();
                        this.request(steps, cx);
                    },
                )));
            }
        }
        let note = if done.repaired || corrections == 0 {
            None
        } else if done.stale {
            Some(tr(
                "The tree has changed since: verify it again before you correct.",
            ))
        } else if info.readonly {
            Some(tr(
                "This tree is open for reading only: Saga cannot correct it.",
            ))
        } else {
            Some(tr(
                "A copy of the tree is made just before, and Undo takes the correction back.",
            ))
        };
        card("check-result")
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(280.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(card_title(repair::headline(&done.checked, done.repaired)))
                            .when(!text.is_empty(), |d| d.child(sentence(text.join(" ")))),
                    )
                    .child(div().flex().flex_wrap().gap_3().children(buttons)),
            )
            .children(note.map(muted))
    }

    /// The problems corrected, or those only shown, by verification.
    fn render_findings(
        &self,
        done: &CheckDone,
        corrected: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        /// The problems listed for a verification; thousands would stop the window.
        const LISTED: usize = 100;
        let found: Vec<_> = repair::found(&done.checked)
            .into_iter()
            .filter(|(_, findings)| repair::is_corrected(findings[0]) == corrected)
            .collect();
        if found.is_empty() {
            return None;
        }
        let mut list = card(if corrected {
            "check-corrections"
        } else {
            "check-to-see"
        });
        for (line, findings) in found {
            let title = if corrected {
                line.name
            } else {
                repair::to_see(findings.len())
            };
            let mut group = div()
                .flex()
                .flex_col()
                .child(div().pb_2().child(group_title(title)));
            for (index, finding) in findings.iter().take(LISTED).enumerate() {
                let id = format!("check-open-{:?}-{index}", line.verification);
                group = group.child(self.render_finding(id, finding, done.repaired, cx));
            }
            if findings.len() > LISTED {
                group = group.child(muted(
                    tr("and %d more").replace("%d", &(findings.len() - LISTED).to_string()),
                ));
            }
            list = list.child(group);
        }
        Some(list)
    }

    fn render_finding(
        &self,
        id: String,
        finding: &Finding,
        done: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let (colour, tint) = if !repair::is_corrected(finding) {
            (0x1d5b8f, 0xe4eef6)
        } else if done {
            (theme::ACCENT, theme::ACCENT_TINT)
        } else {
            (0xa4440f, 0xfbefdf)
        };
        let mark = match (repair::is_corrected(finding), done) {
            (false, _) => "!",
            (true, true) => "✓",
            (true, false) => "→",
        };
        let open = finding
            .record
            .clone()
            .filter(|_| repair::can_open(finding, done))
            .map(|(key, handle)| {
                small(id, tr("Open the record"))
                    .flex_none()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(ToolsEvent::Open(key, handle.clone()));
                    }))
            });
        row()
            .items_start()
            .child(
                div()
                    .size(px(22.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(tint))
                    .text_color(rgb(colour))
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .child(mark),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .text_size(px(14.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(repair::title(finding)),
                    )
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(repair::state(finding, done)),
                    )
                    .child(
                        div()
                            .text_color(rgb(colour))
                            .child(repair::remedy(finding, done)),
                    ),
            )
            .children(open)
    }

    /// The indexes of the file: made again after the corrections, or on request.
    fn render_maintenance(
        &self,
        done: &CheckDone,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let text = if done.rebuilt {
            tr(
                "Made again: the search index, the table of the references, the statistics of the given names. Your records do not depend on them.",
            )
        } else if done.checked.bad_reference_map {
            tr(
                "The table of the references no longer matches your records. Saga can make it again without a change to your records.",
            )
        } else {
            tr(
                "Saga can make the search index, the table of the references and the statistics of the given names again, without a change to your records.",
            )
        };
        card("check-maintenance")
            .child(group_title(tr("Upkeep of the file")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(div().flex_1().min_w_0().child(sentence(text)))
                    .when(!done.rebuilt && !info.readonly, |d| {
                        d.child(
                            small("check-rebuild", tr("Make them again"))
                                .flex_none()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.request(vec![ToolRequest::Rebuild], cx);
                                })),
                        )
                    }),
            )
    }

    /// The verifications that found nothing, folded.
    fn render_others(
        &self,
        done: &CheckDone,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let with: Vec<_> = repair::found(&done.checked)
            .into_iter()
            .map(|(line, _)| line.verification)
            .collect();
        let without: Vec<_> = repair::groups(done.repaired)
            .into_iter()
            .flat_map(|(_, lines)| lines)
            .filter(|line| !with.contains(&line.verification))
            .collect();
        if without.is_empty() {
            return None;
        }
        let open = self.check_others;
        let head = div()
            .flex()
            .items_center()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .text_size(px(14.))
                    .child(repair::others(without.len())),
            )
            .child(
                small(
                    "check-others",
                    tr(if open {
                        "Hide the list"
                    } else {
                        "See the list"
                    }),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.check_others = !this.check_others;
                    cx.notify();
                })),
            );
        Some(card("check-others-card").child(head).when(open, |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .children(without.into_iter().map(|line| verification_row(line, true))),
            )
        }))
    }
}
