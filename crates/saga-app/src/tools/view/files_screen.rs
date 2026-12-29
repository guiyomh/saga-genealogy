//! The Tools section: "Tidy the files" (`saga_usecases::tidy_media_files`). The list of the new names comes first; the files are copied, and the former ones are only moved away when the user asks for it.

use super::*;
use crate::tools::components::parts::{banner, card};

impl ToolsView {
    pub(super) fn render_files(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::Files;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let intro = card("files-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Nothing changes until you agree. The files are copied, never moved nor replaced, and Undo gives the media their former files back.",
                    ))))
                    .child(
                        button("files-preview", tr("Preview"), self.files.is_none())
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request(vec![ToolRequest::FilesPreview], cx)
                            })),
                    ),
            );
        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .child(intro);
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some((title, text)) = self.messages.get(&tool) {
            column = column.child(banner(false, Some(title.clone()), text.clone()));
        }
        let Some(plan) = &self.files else {
            return column.into_any_element();
        };
        if plan.former > 0 {
            column = column.child(self.render_former_files(plan.former, info, cx));
        }
        let mut told = vec![tr("In %s.").replace("%s", &plan.folder)];
        if plan.right > 0 {
            told.push(tr("Already in their place: %d.").replace("%d", &plan.right.to_string()));
        }
        if plan.missing > 0 {
            told.push(tr("Files not found: %d.").replace("%d", &plan.missing.to_string()));
        }
        column = column.child(muted(told.join(" ")));
        if plan.names.is_empty() {
            return column
                .child(muted(tr("There is no file to tidy.")))
                .into_any_element();
        }
        let enabled = !info.readonly;
        let count = plan.names.len();
        let panel = card("files-results")
            .flex_1()
            .min_h(px(320.))
            .p_0()
            .gap_0()
            .child(
                uniform_list(
                    "files-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, _cx| {
                        this.render_files_rows(range)
                    }),
                )
                .track_scroll(&self.files_scroll)
                .flex_1(),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(0xeef0ed))
                    .child(div().flex_1().min_w_0().child(muted(
                        tr("Files to copy under a new name: %d.").replace("%d", &count.to_string()),
                    )))
                    .child(
                        button("files-apply", tr("Tidy the files"), enabled)
                            .flex_none()
                            .when(!enabled, |d| d.opacity(0.45))
                            .on_click(cx.listener(|this, _, _, cx| this.tidy_files(cx))),
                    ),
            );
        column.child(panel).into_any_element()
    }

    /// Copy the files of the list.
    pub fn tidy_files(&mut self, cx: &mut Context<Self>) {
        let Some(plan) = &self.files else {
            return;
        };
        let media = plan.names.iter().map(|name| name.media.clone()).collect();
        self.request(vec![ToolRequest::FilesApply(media)], cx);
    }

    fn render_former_files(
        &self,
        count: usize,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let enabled = !info.readonly;
        card("files-former")
            .py_3()
            .child(
                div()
                    .text_size(px(15.))
                    .child(tr("Former files Saga had made: %d").replace("%d", &count.to_string())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Your tree does not use them any more. Put them in the folder “Former files”, then delete it yourself when all is well. After that, Undo and the copies of the tree made before do not find these images, nor does another tree that uses the same files.",
                    ))))
                    .child(
                        button("files-put-aside", tr("Put them aside"), false)
                            .flex_none()
                            .when(!enabled, |d| d.opacity(0.45))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if enabled {
                                    this.request(vec![ToolRequest::FilesPutAside], cx);
                                }
                            })),
                    ),
            )
    }

    fn render_files_rows(&self, range: Range<usize>) -> Vec<gpui::AnyElement> {
        let names = self.files.as_ref().and_then(|plan| plan.names.get(range));
        let rows = names.unwrap_or_default().iter().map(|name| {
            div()
                .w_full()
                .h(px(ROW))
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .border_b_1()
                .border_color(rgb(0xeef0ed))
                .text_size(px(14.))
                .child(
                    div()
                        .w(gpui::relative(0.35))
                        .truncate()
                        .text_color(rgb(theme::MUTED))
                        .child(name.from.clone()),
                )
                .child(div().flex_none().text_color(rgb(theme::MUTED)).child("→"))
                .child(div().flex_1().min_w_0().truncate().child(name.to.clone()))
                .into_any_element()
        });
        rows.collect()
    }
}
