//! The sources of a page: how well something is sourced, the citations, the links to the records.

use gpui::{AnyElement, App, Role, SharedString, div, prelude::*, px, rgb};
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::person::sheet::model::Sourcing;
use crate::records::lines::{CitationLine, EventLine};
use crate::ui::click::Navigate;
use crate::ui::picture::icon;
use crate::ui::text::{linked_text, text_action};
use crate::ui::{colors, theme};

/// The colour of a sourcing level, for the dots of the list and the badge of the sheet.
pub fn sourcing_color(sourcing: Sourcing) -> u32 {
    match sourcing {
        Sourcing::Complete => theme::ACCENT,
        Sourcing::Partial => colors::PARTIAL,
        Sourcing::None => colors::NONE,
    }
}

/// What a sourcing level means, for the screen reader and the badge.
pub fn sourcing_label(sourcing: Sourcing) -> String {
    match sourcing {
        Sourcing::Complete => tr("Civil status complete and sourced"),
        Sourcing::Partial => tr("Civil status partly sourced"),
        Sourcing::None => tr("Civil status without source"),
    }
}

/// Five bars, as many lit as the confidence level plus one.
fn confidence_bars(id: SharedString, level: Option<i64>) -> impl IntoElement {
    let lit = level.map(|l| l + 1).unwrap_or(0);
    let label = match level {
        Some(level) => saga_calc::string::conf_strings()
            .into_iter()
            .find(|(l, _)| *l == level)
            .map(|(_, name)| gramps(&name))
            .unwrap_or_default(),
        None => tr("No source"),
    };
    div()
        .id(id)
        .role(Role::Image)
        .aria_label(label)
        .flex()
        .gap(px(2.))
        .children((0..5).map(move |i| {
            div()
                .w(px(4.))
                .h(px(12.))
                .rounded(px(2.))
                .bg(rgb(if i < lit {
                    theme::ACCENT
                } else {
                    colors::BAR_OFF
                }))
        }))
}

pub(crate) fn citations_line(id: SharedString, citations: &[CitationLine]) -> impl IntoElement {
    let best = citations.iter().map(|c| c.confidence).max();
    let text = if citations.is_empty() {
        tr("No source: to be researched")
    } else {
        citations
            .iter()
            .map(|c| c.text.clone())
            .collect::<Vec<_>>()
            .join(" · ")
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(13.))
        .text_color(rgb(if citations.is_empty() {
            colors::NONE_TEXT
        } else {
            colors::TEXT_2
        }))
        .child(confidence_bars(id.clone(), best))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(linked_text(SharedString::from(format!("{id}-text")), text)),
        )
}

/// "Open the record ↗": one link per web address of a citation's notes, opened in the browser.
fn record_links(id: SharedString, links: &[String]) -> Vec<AnyElement> {
    links
        .iter()
        .enumerate()
        .map(|(i, url)| {
            let url = url.clone();
            div()
                .id(SharedString::from(format!("{id}-{i}")))
                .flex_none()
                .text_color(rgb(theme::ACCENT))
                .cursor_pointer()
                .hover(|d| d.underline())
                .on_click(move |_, _, cx: &mut App| cx.open_url(&url))
                .child(tr("Open the record ↗"))
                .into_any_element()
        })
        .collect()
}

/// The sources of an event of the timeline, each with its confidence and the links to its record; without one, the search for the record on other sites.
pub(crate) fn event_sources(
    key: &str,
    event: &EventLine,
    search: Option<&dyn Fn(Option<Handle>) -> Navigate>,
) -> Vec<AnyElement> {
    if event.citations.is_empty() {
        return vec![
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1p5()
                .text_size(px(13.))
                .text_color(rgb(colors::NONE_TEXT))
                .child(icon("search", 13., colors::NONE_TEXT))
                .child(tr("No source: to be researched"))
                .children(search.map(|search| {
                    text_action(
                        format!("{key}-search"),
                        format!("{} ›", tr("Search for this record")),
                        search(Some(event.handle.clone())),
                    )
                }))
                .into_any_element(),
        ];
    }
    event
        .citations
        .iter()
        .enumerate()
        .map(|(k, citation)| {
            div()
                .flex()
                .items_start()
                .gap_1p5()
                .text_size(px(13.))
                .text_color(rgb(colors::MUTED_2))
                .child(div().mt(px(3.)).child(icon("source", 13., colors::MUTED_2)))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x_2()
                        .child(div().min_w_0().max_w_full().child(linked_text(
                            SharedString::from(format!("{key}-source{k}")),
                            citation.text.clone(),
                        )))
                        .children(record_links(
                            SharedString::from(format!("{key}-record{k}")),
                            &citation.links,
                        ))
                        .child(confidence_bars(
                            SharedString::from(format!("{key}-conf{k}")),
                            Some(citation.confidence),
                        )),
                )
                .into_any_element()
        })
        .collect()
}
