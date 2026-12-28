//! The sources of an event on a person's sheet, or the search for one.

use gpui::{AnyElement, SharedString, div, prelude::*, px, rgb};
use saga_model::baseobj::Handle;

use super::{Navigate, colors, confidence_bars, icon, linked_text, record_links, text_action};
use crate::i18n::tr;
use crate::person::sheet::model::EventLine;

/// The sources of an event of the timeline, each with its confidence and the links to its record; without one, the search for the record on other sites.
pub(super) fn event_sources(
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
