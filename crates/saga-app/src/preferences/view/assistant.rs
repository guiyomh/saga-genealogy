//! "AI assistant": how to connect an assistant to the open tree (`crate::preferences::assistant`).

use std::ops::Range;
use std::path::PathBuf;

use gpui::{
    AnyElement, ClipboardItem, Context, FontWeight, HighlightStyle, StyledText, div, prelude::*,
    px, rgb,
};

use crate::i18n::tr;
use crate::preferences::assistant::{Assistant, Missing, Server, Shell, Step, guide};
use crate::preferences::components::form::{choices, heading, hint, row};
use crate::preferences::view::Preferences;
use crate::ui::form::small_button;
use crate::ui::selectable::selectable;
use crate::ui::theme;

/// The font of what is typed in a terminal.
const CODE: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else if cfg!(windows) {
    "Consolas"
} else {
    "DejaVu Sans Mono"
};

/// The text without its `**`, and where it is bold.
fn bold_parts(text: &str) -> (String, Vec<Range<usize>>) {
    let mut plain = String::with_capacity(text.len());
    let mut bold = Vec::new();
    for (i, part) in text.split("**").enumerate() {
        let start = plain.len();
        plain.push_str(part);
        if i % 2 == 1 {
            bold.push(start..plain.len());
        }
    }
    (plain, bold)
}

/// A text where what is between two `**`, a name to click or to type, stands out. The tint does it where the font of the interface shows no bold, as on macOS.
fn rich(text: &str) -> StyledText {
    let (plain, bold) = bold_parts(text);
    let style = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        background_color: Some(rgb(theme::ACCENT_TINT).into()),
        ..HighlightStyle::default()
    };
    StyledText::new(plain).with_highlights(bold.into_iter().map(|range| (range, style)))
}

fn small_text() -> gpui::Div {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(rgb(theme::MUTED))
}

impl Preferences {
    /// What the assistant starts, or why there is nothing to copy.
    fn assistant_server(&self) -> Result<Server, Missing> {
        let tree = self.tree.as_ref().ok_or(Missing::Tree)?;
        if tree.visited {
            return Err(Missing::HostTree);
        }
        let program = self.command_line.clone().ok_or(Missing::CommandLine)?;
        let tree = PathBuf::from(&tree.path);
        Ok(Server {
            program,
            tree: std::path::absolute(&tree).unwrap_or(tree),
            write: self.assistant.write,
        })
    }

    pub(super) fn render_assistant(&self, cx: &mut Context<Self>) -> AnyElement {
        let panel = div()
            .flex()
            .flex_col()
            .child(heading(tr("AI assistant")))
            .child(div().text_size(px(14.)).line_height(px(20.)).child(tr(
                "An assistant can search your tree, read the image of a record and prepare corrections. This is optional.",
            )));
        let more = row(
            tr("To go further"),
            div().flex().child(
                small_button("pref-assistant-guide", tr("Open the guide"))
                    .on_click(|_, _, cx| cx.open_url(guide())),
            ),
        );
        let server = match self.assistant_server() {
            Ok(server) => server,
            Err(why) => {
                return panel
                    .child(row(
                        tr("Your tree"),
                        div()
                            .id("pref-assistant-nothing")
                            .debug_selector(|| "pref-assistant-nothing".to_owned())
                            .pt(px(5.))
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .child(why.text()),
                    ))
                    .child(more)
                    .into_any_element();
            }
        };
        let chosen = self.assistant.assistant;
        let steps = chosen.steps(&server, Shell::here());
        let assistants = choices(
            "pref-assistant",
            Assistant::ALL
                .into_iter()
                .map(|assistant| (assistant.name(), assistant == chosen))
                .collect(),
            cx,
            |this, i, cx| {
                this.assistant.assistant = Assistant::ALL[i];
                cx.notify();
            },
        )
        .into_any_element();
        let rights = choices(
            "pref-assistant-write",
            vec![
                (tr("Read only"), !server.write),
                (tr("Read and propose changes"), server.write),
            ],
            cx,
            |this, i, cx| {
                this.assistant.write = i == 1;
                cx.notify();
            },
        )
        .into_any_element();
        panel
            .child(row(tr("Your assistant"), assistants))
            .child(row(
                tr("What it may do"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(rights)
                    .child(hint(if server.write {
                        tr("It prepares a change, and you accept it in the assistant before it is saved: never let the assistant save without asking you. It can neither delete nor merge.")
                    } else {
                        tr("It searches and reads, and can change nothing.")
                    })),
            ))
            .child(row(
                tr("What is sent"),
                hint(format!(
                    "{} {}",
                    chosen.sent(),
                    tr("Living people and private records stay hidden from it, except a name written in a text, such as a note or the title of an image, or visible in an image.")
                )),
            ))
            .child(row(
                tr("To do once"),
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(
                        steps
                            .into_iter()
                            .enumerate()
                            .map(|(i, step)| self.assistant_step(i, step, cx)),
                    )
                    .children(chosen.needs().map(hint)),
            ))
            .child(more)
            .into_any_element()
    }

    fn assistant_step(&self, i: usize, step: Step, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .items_start()
            .gap_2p5()
            .child(
                div()
                    .size(px(20.))
                    .flex_none()
                    .rounded_full()
                    .bg(rgb(theme::ACCENT_TINT))
                    .text_color(rgb(theme::ACCENT))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child((i + 1).to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .child(rich(&step.text)),
                    )
                    .children(step.copy.map(|text| self.assistant_text(text, cx)))
                    .children(step.hint.map(|text| small_text().child(rich(&text)))),
            )
            .into_any_element()
    }

    /// The text to copy, and its button.
    fn assistant_text(&self, text: String, cx: &mut Context<Self>) -> AnyElement {
        let label = if self.assistant.copied.as_ref() == Some(&text) {
            tr("Copied")
        } else {
            tr("Copy")
        };
        div()
            .flex()
            .items_start()
            .gap_2p5()
            .px_3()
            .py_2p5()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(CODE)
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .child(selectable("pref-assistant-text", text.clone())),
            )
            .child(
                small_button("pref-assistant-copy", label)
                    .flex_none()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                        this.assistant.copied = Some(text.clone());
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::bold_parts;

    #[test]
    fn bold_is_between_two_pairs_of_stars() {
        let (plain, bold) = bold_parts("Tapez **été**, puis **/mcp**.");
        assert_eq!(plain, "Tapez été, puis /mcp.");
        let parts: Vec<&str> = bold.into_iter().map(|range| &plain[range]).collect();
        assert_eq!(parts, ["été", "/mcp"]);
    }
}
