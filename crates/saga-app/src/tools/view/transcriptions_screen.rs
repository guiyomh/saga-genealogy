//! The Tools section: "Tidy the transcriptions" (`saga_usecases::tidy_transcriptions`). Nothing moves before the user has seen the list; a copy of the tree is made first.

use saga_usecases::tidy_transcriptions::{Case, result};

use super::*;
use crate::media::document::made_thumbs;
use crate::media::thumbnails::Thumbnails;
use crate::tools::components::parts::{banner, card};
use crate::tools::model::transcriptions::Line;
use crate::ui::picture::thumbnail;

/// The lines of a text shown in the list.
const TEXT_LINES: usize = 8;

impl ToolsView {
    /// Show a preview, and make the thumbnails of its images in the background.
    pub(super) fn show_transcriptions(
        &mut self,
        model: TranscriptionsModel,
        cx: &mut Context<Self>,
    ) {
        let (paths, media) = (model.paths.clone(), model.media.clone());
        self.transcriptions = Some(model);
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { made_thumbs(&paths, &Thumbnails::from_config(), &media) });
        cx.spawn(async move |this, cx| {
            let made = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(model) = &mut this.transcriptions {
                    model.thumbs = made;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Choose the record of a line of the preview, or none.
    pub fn choose_transcription(&mut self, line: usize, choice: usize, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.transcriptions {
            model.choose(line, choice);
        }
        cx.notify();
    }

    pub(super) fn render_transcriptions(
        &self,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tool = ToolId::Transcriptions;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let intro = card("transcriptions-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Nothing moves until you agree. A copy of the tree is made first, no text takes the place of another, and Undo takes it all back.",
                    ))))
                    .child(
                        button(
                            "transcriptions-search",
                            tr("Preview"),
                            self.transcriptions.is_none(),
                        )
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.request(vec![ToolRequest::TranscriptionsPreview], cx)
                        })),
                    ),
            );
        let mut column = div()
            .flex()
            .flex_col()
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
        let Some(model) = &self.transcriptions else {
            return column.into_any_element();
        };
        if model.staying > 0 {
            column = column.child(muted(
                tr("%d transcriptions stay with their image, which no record uses.")
                    .replace("%d", &model.staying.to_string()),
            ));
        }
        if model.lines.is_empty() {
            return column
                .child(muted(tr("Every record has its own transcription already.")))
                .into_any_element();
        }
        let moves = model.moves();
        let enabled = !moves.is_empty() && !info.readonly;
        let count = moves.len();
        column
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div().flex_1().min_w_0().child(muted(
                            tr("%(chosen)d of %(all)d chosen")
                                .replace("%(chosen)d", &count.to_string())
                                .replace("%(all)d", &model.lines.len().to_string()),
                        )),
                    )
                    .child(
                        button("transcriptions-apply", tr("Tidy those chosen"), enabled)
                            .flex_none()
                            .when(!enabled, |d| d.opacity(0.45))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if enabled {
                                    let step = ToolRequest::TranscriptionsApply(moves.clone());
                                    this.request(vec![step], cx);
                                }
                            })),
                    ),
            )
            .children(
                model
                    .lines
                    .iter()
                    .enumerate()
                    .map(|(i, line)| self.render_transcription_line(i, line, cx)),
            )
            .into_any_element()
    }

    fn render_transcription_line(
        &self,
        i: usize,
        line: &Line,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let found = &line.found;
        let help = match found.case {
            Case::One => tr("One record on this image."),
            Case::SeveralImages => tr(
                "One record on several images: their texts are put together, in the order of the views. To check.",
            ),
            Case::SeveralRecords => {
                tr("Several records on this image: choose the one this text is of.")
            }
            Case::Both => tr(
                "This record has a transcription already: the text of the image comes after it. To check.",
            ),
        };
        let text = |name: String, text: &str| {
            let mut lines = text.lines();
            let shown: Vec<_> = lines.by_ref().take(TEXT_LINES).collect();
            let more = lines.next().is_some();
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(muted(name))
                .children(
                    shown
                        .into_iter()
                        .map(|line| div().text_size(px(13.)).child(line.to_owned())),
                )
                .when(more, |d| d.child(muted("…".to_owned())))
        };
        let model = self.transcriptions.as_ref();
        let images = found.texts.iter().map(|image| {
            let made = model.and_then(|m| m.thumbs.get(&image.media).cloned());
            let handle = image.media.clone();
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .id(SharedString::from(format!("transcriptions-image-{handle}")))
                        .role(Role::Button)
                        .aria_label(image.title.clone())
                        .cursor_pointer()
                        .child(thumbnail(made, 150., 110.))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ToolsEvent::ViewMedia(handle.clone()))
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(text(image.title.clone(), &image.text)),
                )
        });
        let before = line
            .choice
            .or((found.records.len() == 1).then_some(0))
            .and_then(|choice| found.records.get(choice)?.1.as_deref());
        let texts: Vec<&str> = found.texts.iter().map(|t| t.text.as_str()).collect();
        let whole = before.map(|before| result(Some(before), &texts));
        let records = line
            .names
            .iter()
            .enumerate()
            .map(|(choice, (title, cited))| {
                let name = if cited.is_empty() {
                    title.clone()
                } else {
                    format!("{title} · {cited}")
                };
                checkbox(
                    format!("transcriptions-record-{i}-{choice}"),
                    name,
                    line.choice == Some(choice),
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.choose_transcription(i, choice, cx)),
                )
            });
        card(format!("transcriptions-line-{i}"))
            .child(muted(help))
            .children(images)
            .children(before.map(|before| text(tr("The transcription this record has"), before)))
            .children(whole.map(|whole| text(tr("What it would become"), &whole)))
            .children(records)
            .into_any_element()
    }
}
