//! The texts of the pages: titles, captions, links, actions written as links.

use gpui::{AnyElement, FontWeight, Role, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::ui::click::Navigate;
use crate::ui::selectable::{selectable, selectable_styled, unless_selecting};
use crate::ui::{colors, fonts, theme};

pub(crate) fn title_of_size(text: String, size: f32, actions: Vec<AnyElement>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .mb_2()
        .child(
            div()
                .min_w_0()
                .font_family(fonts::TITLE)
                .text_size(px(size))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::ACCENT))
                .child(text),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(12.))
                .h(px(1.))
                .bg(rgb(colors::RULE)),
        )
        .children(actions)
}

pub(crate) fn caption(text: String) -> impl IntoElement {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors::MUTED_2))
        .child(text.to_uppercase())
}

/// A text of the page's second line: muted and small.
pub(crate) fn small_text(text: impl IntoElement) -> gpui::Div {
    div()
        .min_w_0()
        .max_w_full()
        .text_size(px(13.))
        .text_color(rgb(colors::MUTED_2))
        .child(text)
}

/// An action written as a link, "+ Event".
pub(crate) fn text_action(
    id: impl Into<SharedString>,
    text: String,
    on_click: Navigate,
) -> Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(text.clone())
        .flex_none()
        .px_1()
        .rounded_md()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::ACCENT))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(on_click)
        .child(text)
}

/// The byte ranges of the web addresses (http and https) of a text, without the punctuation that ends a sentence.
pub fn url_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut ranges = Vec::new();
    let mut from = 0;
    while let Some(found) = ["https://", "http://"]
        .iter()
        .filter_map(|scheme| text[from..].find(scheme))
        .min()
    {
        let start = from + found;
        let len = text[start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>'))
            .unwrap_or(text.len() - start);
        let url =
            text[start..start + len].trim_end_matches(['.', ',', ';', ':', ')', ']', '!', '?']);
        if url.len() > "https://".len() {
            ranges.push(start..start + url.len());
        }
        from = start + len.max(1);
    }
    ranges
}

/// A text that can be selected, and whose web addresses are links, opened in the browser (a Saga addition: Gramps shows a citation's page as plain text).
pub(crate) fn linked_text(id: SharedString, text: String) -> AnyElement {
    let ranges = url_ranges(&text);
    if ranges.is_empty() {
        return selectable(id, text).into_any_element();
    }
    let urls: Vec<String> = ranges.iter().map(|r| text[r.clone()].to_owned()).collect();
    let style = gpui::HighlightStyle {
        color: Some(rgb(theme::ACCENT).into()),
        underline: Some(gpui::UnderlineStyle {
            thickness: px(1.),
            ..Default::default()
        }),
        ..Default::default()
    };
    let highlights: Vec<_> = ranges.iter().map(|r| (r.clone(), style)).collect();
    // GPUI's text with links cannot be selected: it lies over the one that can, without a colour, and gives the links their pointer; its layout says which one a click is on.
    let over = gpui::StyledText::new(text.clone());
    let layout = over.layout().clone();
    let links_id = SharedString::from(format!("{id}-links"));
    let links = gpui::InteractiveText::new("text", over).on_click(ranges.clone(), |_, _, _| {});
    let open: Navigate = Box::new(move |event, _, cx| {
        let Ok(at) = layout.index_for_position(event.position()) else {
            return;
        };
        if let Some(index) = ranges.iter().position(|range| range.contains(&at)) {
            cx.open_url(&urls[index]);
        }
    });
    selectable_styled(id, text, highlights)
        .relative()
        .child(
            div()
                .id(links_id.clone())
                .debug_selector(move || links_id.to_string())
                .absolute()
                .inset_0()
                .text_color(gpui::transparent_black())
                .on_click(unless_selecting(open))
                .child(links),
        )
        .into_any_element()
}

/// A muted text.
pub(crate) fn muted(text: String) -> gpui::Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}
